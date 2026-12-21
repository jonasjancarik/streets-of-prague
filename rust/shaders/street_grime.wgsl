// Street dirt and wear shared by the roads and pavements. Every mark fades out
// before it is smaller than a pixel, so seen from above only broad tone is left.
struct Street{kerb:f32,road:f32,wall:f32,busy:f32,tree:f32,lane:f32};
fn street_at(p:vec2<f32>)->Street{
 let c=ground_cue(p);
 let k=(c.r-.5)*6.4;
 return Street(abs(k),step(0.,k),c.g*2.5,clamp(c.b*2.-1.,0.,1.),clamp(1.-c.b*2.,0.,1.),c.a*2.5);
}
fn grime_hash(p:vec2<f32>)->vec3<f32>{
 var q=fract(vec3(p.x,p.y,p.x)*vec3(.1031,.1030,.0973));
 q+=vec3(dot(q,q.yxz+vec3(33.33)));
 return fract((q.xxy+q.yzz)*q.zyx);
}
// Rainwater stays by the kerb and in the wheel paths rather than on the crown.
fn street_puddle(p:vec2<f32>,s:Street,wet:f32)->f32{
 let low=s.road*(1.-smoothstep(.1,.9,s.kerb))*.13+(1.-smoothstep(.1,.45,abs(s.lane-.85)))*.045;
 return smoothstep(.66,.71,road_fbm2(p*.3+vec2(31.))*.75+road_fbm2(p*.04+vec2(7.))*.35+low)*smoothstep(.35,.9,wet);
}
// Round spots, one at most in each cell. `share` of the cells have one.
fn grime_spot(p:vec2<f32>,cell:f32,share:f32,small:f32,large:f32,pixel:f32)->f32{
 let q=p/cell;let i=floor(q);let h=grime_hash(i);
 if(h.x>=share){return 0.;}
 let r=mix(small,large,h.x/max(share,.001));
 let room=max(0.,1.-2.*r/cell);
 let off=(fract(q)-vec2(.5)-(h.yz-vec2(.5))*room)*cell;
 return 1.-smoothstep(r*.75-pixel*.5,r+pixel*.5,length(off));
}
// Dry leaves lying singly: colour, and how much of the pixel they cover.
fn grime_leaves(c:vec3<f32>,p:vec2<f32>,share:f32,pixel:f32)->vec3<f32>{
 let cell=.1;let q=p/cell;let i=floor(q);let h=grime_hash(i+vec2(71.,13.));
 if(h.x>=share||pixel>.03){return c;}
 let more=fract(h*vec3(17.3,29.7,41.9));
 let a=more.x*6.2832;let off=(fract(q)-vec2(.5)-(h.yz-vec2(.5))*.4)*cell;
 let v=vec2(off.x*cos(a)+off.y*sin(a),off.y*cos(a)-off.x*sin(a));
 let long=.022+.014*more.y;let width=long*.55*(1.-v.x*v.x/(long*long))*(1.+.25*sin(v.x*260.));
 let edge=max(pixel*.6,.0015);
 let cover=(1.-smoothstep(width-edge,width+edge,abs(v.y)))*step(abs(v.x),long);
 var leaf=mix(vec3(.2,.115,.045),vec3(.42,.27,.07),more.z);
 leaf*=1.-.35*(1.-smoothstep(.0008,.0008+edge,abs(v.y)));
 return mix(c,leaf,cover*(1.-smoothstep(.012,.03,pixel)));
}
// Sand, broken glass and gravel dust lying loose.
fn grime_grit(c:vec3<f32>,p:vec2<f32>,amount:f32,pixel:f32)->vec3<f32>{
 let seen=1.-smoothstep(.004,.013,pixel);
 var out=c*mix(vec3(1.),vec3(.8,.75,.68),amount*.8);
 if(seen*amount>.01){
  // Grains of all sizes, each off its own cell so no rows show.
  let q=p/.013+vec2(road_noise(p*31.),road_noise(p*31.+vec2(8.)))*1.7;
  let h=grime_hash(floor(q));let r=length(fract(q)-vec2(.5)-(h.yz-vec2(.5))*.5);
  let grain=step(1.-amount*.42,h.x)*(1.-smoothstep(.08+.3*h.z*h.z,.2+.3*h.z*h.z,r));
  out=mix(out,mix(vec3(.05,.043,.036),vec3(.24,.215,.18),h.y*h.y),grain*seen*.7);
 }
 return out;
}
// Distance to the nearest edge of an irregular crazing cell, in cells.
fn grime_craze(p:vec2<f32>)->f32{
 let i=floor(p);let f=fract(p);var a=8.;var b=8.;
 for(var y=-1;y<=1;y++){for(var x=-1;x<=1;x++){
  let g=vec2(f32(x),f32(y));let r=g+grime_hash(i+g).xy*.86+vec2(.07)-f;let d=dot(r,r);
  if(d<a){b=a;a=d;}else if(d<b){b=d;}
 }}
 return sqrt(b)-sqrt(a);
}
// Set by a mend before it shades as road: metres to the edge, seal, and
// 1 once it is as old as the road, 2 while fresh.
var<private> road_mend:vec3<f32>;
struct Worn{colour:vec3<f32>,smooth_:f32,shine:f32};
fn grime_moss(c:vec3<f32>,amount:f32,p:vec2<f32>)->vec3<f32>{
 return mix(c,mix(vec3(.035,.042,.02),vec3(.085,.098,.04),road_noise(p*37.)),amount);
}
// Asphalt: wheel paths, cracks, sealed cracks, crazing, drips and the gutter.
fn worn_asphalt(c0:vec3<f32>,p:vec2<f32>,s:Street,pixel:f32)->Worn{
 var c=c0;var flat_=0.;var shine=0.;
 // A fresh mend has not cracked yet.
 let age=smoothstep(.3,.7,road_noise(p*.019+vec2(17.)))*step(road_mend.z,1.5);
 let wheel=1.-smoothstep(.12,.5,abs(s.lane-.85));
 c*=1.+age*.1-wheel*(.06+.08*age);
 flat_=wheel*.45;
 let seen=1.-smoothstep(.03,.12,pixel);
 let bend=vec2(road_noise(p*1.9),road_noise(p*1.9+vec2(37.)))-vec2(.5);
 if(seen>0.&&age>0.){
  // Long cracks follow the edges of big irregular plates and die out midway.
  let jink=vec2(road_noise(p*8.3+vec2(3.)),road_noise(p*8.3+vec2(29.)))-vec2(.5);
  let q=p+bend*.8+jink*.12;
  let here=smoothstep(.36,.52,road_noise(p*.21+vec2(2.)))*(.35+.65*age)*seen*step(road_mend.z,1.5);
  if(here>0.){
   let d=grime_craze(q*.22)*2.7;
   let sealed=smoothstep(.55,.57,road_noise(p*.035+vec2(51.)));
   let ragged=.002+.007*road_noise(p*5.);
   let line=(1.-smoothstep(ragged,ragged+max(pixel,.004),d))*min(1.,.01/max(pixel,.006));
   c*=1.-line*here*(1.-sealed)*.7;
   let tar=(1.-smoothstep(.03,.036+pixel,d+jink.x*.025))*step(.35,here)*sealed*seen;
   c=mix(c,vec3(.03,.03,.032),tar*.9);flat_=max(flat_,tar);shine=tar*.25;
  }
  // Loaded, tired asphalt breaks into plates along the wheel path.
  let tired=smoothstep(.56,.72,road_noise(p*.11+vec2(23.)))*age*(wheel*.8+.2);
  if(tired>.03&&pixel<.05){
   let e=grime_craze((p+bend*.1)*6.);
   c*=1.-(1.-smoothstep(.03,.07+pixel*6.,e))*tired*.55*(1.-smoothstep(.015,.05,pixel));
  }
 }
 if(road_mend.z>.5){
  // Bitumen brushed along the saw cut, or a bare joint that opens up.
  let e=road_mend.x;let brushed=step(.4,road_mend.y);
  let reach=.022+.03*road_mend.y+bend.x*.012;
  let band=(1.-smoothstep(reach-.004-pixel*.5,reach+pixel*.5,e))*brushed*min(1.,.05/max(pixel,.05));
  c=mix(c,vec3(.026,.026,.028),band*.88);flat_=max(flat_,band);shine=max(shine,band*.2);
  c*=1.-(1.-smoothstep(.005,.012+pixel,e))*(1.-brushed)*.6*min(1.,.02/max(pixel,.02));
 }
 // Parked cars drip oil; the bay under them darkens with it.
 let parked=smoothstep(.55,.8,s.busy)*s.road;
 if(parked>0.){
  c*=1.-parked*.07*smoothstep(.35,.7,road_noise(p*.8+vec2(5.)));
  if(pixel<.08){
   let gather=smoothstep(.45,.7,road_noise(p*.7+vec2(83.)));
   let drips=max(grime_spot(p,.62,.4*gather,.03,.13,pixel),grime_spot(p+bend*.02+vec2(3.7),.17,.5*gather,.006,.03,pixel));
   c=mix(c,c*vec3(.42,.41,.43),drips*parked*(1.-smoothstep(.03,.08,pixel)));shine+=drips*parked*.1;
  }
 }
 // Under trees the road is stained and leaves collect.
 c*=1.-s.tree*.1;
 let gutter=s.road*(1.-smoothstep(.02,.55+.5*bend.x,s.kerb));
 if(gutter>0.){
  c*=mix(vec3(1.),vec3(.72,.69,.64),gutter*.8);
  let drift=gutter*smoothstep(.3,.65,road_noise(p*.55+vec2(61.)));
  c=grime_grit(c,p,drift,pixel);
  c=grime_leaves(c,p,drift*(.05+.4*s.tree),pixel);
  let tufts=smoothstep(.5,.75,road_noise(p*13.)*.6+road_noise(p*.8+vec2(19.))*.55);
  c=grime_moss(c,(1.-smoothstep(.01,.07,s.kerb+bend.y*.09))*tufts*.85*seen,p);
 }else if(s.tree>.05){c=grime_leaves(c,p,s.tree*.05,pixel);}
 return Worn(c,flat_,shine);
}
// Any pavement: damp at the wall, dust at the kerb, gum and drips where people wait.
fn worn_pavement(c0:vec3<f32>,p:vec2<f32>,s:Street,joint:f32,pixel:f32)->vec3<f32>{
 var c=c0;
 let patch_=road_noise(p*.8+vec2(43.));
 // Years of shoes: a grey film in broad clouds, darkest in the joints.
 let film=smoothstep(.25,.8,road_noise(p*.23+vec2(91.))*.6+patch_*.4);
 c*=mix(vec3(.93,.93,.94),vec3(.64,.65,.655),film);
 let foot=1.-smoothstep(.03,.22+.38*patch_,s.wall);
 c*=mix(vec3(1.),vec3(.7,.69,.64),foot*(.35+.5*patch_));
 let seen=1.-smoothstep(.02,.07,pixel);
 c*=1.-joint*seen*(.25+.35*film);
 let damp=smoothstep(.5,.72,road_noise(p*.06+vec2(3.)));
 c=grime_moss(c,joint*seen*(1.-smoothstep(.05,.7,s.wall))*damp*.75,p);
 let edge=(1.-s.road)*(1.-smoothstep(.3,.75,s.kerb));
 c*=1.-edge*.1*patch_;
 c=grime_grit(c,p,(foot*.35+edge*.3)*smoothstep(.45,.75,patch_),pixel);
 // The trodden middle is cleaner than the margins.
 c=grime_leaves(c,p,s.tree*.1+foot*.03*patch_,pixel);
 c*=1.-s.tree*.12*smoothstep(.3,.7,patch_);
 if(s.busy>.02&&pixel<.02){
  let crowd=s.busy*(1.-s.road);let fade=1.-smoothstep(.007,.02,pixel);
  let gum=grime_spot(p,.23,.05+.3*crowd,.008,.016,pixel);
  let pale=grime_hash(floor(p/.23)+vec2(9.)).y;
  c=mix(c,mix(vec3(.05,.048,.045),vec3(.42,.4,.37),step(.8,pale)),gum*fade*.8);
  let spill=grime_spot(p+vec2(road_noise(p*9.),road_noise(p*9.+vec2(7.)))*.05,.9,crowd*.35,.03,.16,pixel);
  c*=1.-spill*fade*.28;
 }
 return c;
}
// Mosaic taken up and relaid: x is the kind (0 none, 1 relaid, 2 filled with
// asphalt), y a tone for the whole repair, z how close its edge is in metres.
fn mosaic_repair(q:vec2<f32>)->vec3<f32>{
 let cell=floor(q/7.68);let h=grime_hash(cell+vec2(311.,47.));
 if(h.x>.36){return vec3(0.);}
 let size=floor(vec2(10.,8.)+vec2(h.y*46.,h.z*22.))*.06;
 let more=fract(h*vec3(53.1,37.7,91.3));
 let corner=cell*7.68+floor(more.xy*(vec2(7.6)-size)/.06)*.06;
 // Whole stones are lifted, so the outline steps by a stone here and there.
 let stone=floor(q/.06);let row=floor((grime_hash(vec2(stone.y,cell.x)).x-.5)*3.)*.06;let col=floor((grime_hash(vec2(stone.x,cell.y)).y-.5)*3.)*.06;
 let r=q-corner+vec2(row,col);let e=min(min(r.x,r.y),min(size.x-r.x,size.y-r.y));
 if(e<=0.){return vec3(0.);}
 return vec3(select(1.,2.,h.x>.31),more.z,e);
}
