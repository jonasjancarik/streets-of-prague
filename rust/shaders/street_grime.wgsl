// Street dirt and wear shared by the roads and pavements. Every mark fades out
// before it is smaller than a pixel, so seen from above only broad tone is left.
struct Street{kerb:f32,road:f32,wall:f32,busy:f32,tree:f32,lane:f32};
fn street_at(p:vec2<f32>)->Street{
 let c=ground_cue(p);
 let k=(c.r-.5)*6.4;
 return Street(abs(k),step(0.,k),c.g*2.5,clamp(c.b*2.-1.,0.,1.),clamp(1.-c.b*2.,0.,1.),c.a*2.5);
}
fn grime_hash(p0:vec2<f32>)->vec3<f32>{
 // Cell numbers grow far out in the city; wrapped, they keep their precision.
 let p=p0-4096.*floor(p0/4096.);
 var q=fract(vec3(p.x,p.y,p.x)*vec3(.1031,.1030,.0973));
 q+=vec3(dot(q,q.yxz+vec3(33.33)));
 return fract((q.xxy+q.yzz)*q.zyx);
}
// One of the noise tile's own values, unblended.
fn grime_grain(p:vec2<f32>)->f32{let i=floor(p);return textureLoad(source_noise,vec2<i32>(i-256.*floor(i/256.)),0).r;}
// Rainwater stays by the kerb and in the wheel paths rather than on the crown.
fn street_puddle(p:vec2<f32>,s:Street,wet:f32)->f32{
 let low=s.road*(1.-smoothstep(.1,.9,s.kerb))*.13+(1.-smoothstep(.1,.45,abs(s.lane-.85)))*.045;
 return smoothstep(.66,.71,road_fbm2(p*.3+vec2(31.))*.75+road_fbm2(p*.04+vec2(7.))*.35+low)*smoothstep(.35,.9,wet);
}
// Spots, one at most in each cell. `share` of the cells have one; where the
// share runs out they shrink away instead of being cut off.
fn grime_spot(p:vec2<f32>,cell:f32,share:f32,small:f32,large:f32,pixel:f32)->f32{
 let q=p/cell;let i=floor(q);let h=grime_hash(i);
 if(h.x>=share){return 0.;}
 let r=mix(small,large,fract(h.x*91.7))*smoothstep(0.,.25*share,share-h.x);if(r<=0.){return 0.;}
 let room=max(0.,1.-2.*r/cell);
 let off=(fract(q)-vec2(.5)-(h.yz-vec2(.5))*room)*cell;
 let ragged=(road_noise(p*3.2/large)-.5)*.5+(road_noise(p*9./large)-.5)*.22;
 return 1.-smoothstep(r*.62-pixel*.5,r+pixel*.5,length(off)*(1.+ragged));
}
// Dry leaves lying singly: colour, and how much of the pixel they cover.
fn grime_leaves(c:vec3<f32>,p:vec2<f32>,share:f32,pixel:f32)->vec3<f32>{
 let cell=.1;let q=p/cell;let i=floor(q);let h=grime_hash(i+vec2(71.,13.));
 if(h.x>=share||pixel>.1){return c;}
 let more=fract(h*vec3(17.3,29.7,41.9));
 let a=more.x*6.2832;let off=(fract(q)-vec2(.5)-(h.yz-vec2(.5))*.4)*cell;
 let v=vec2(off.x*cos(a)+off.y*sin(a),off.y*cos(a)-off.x*sin(a));
 let long=.022+.014*more.y;let width=long*.55*(1.-v.x*v.x/(long*long))*(1.+.25*sin(v.x*260.));
 let edge=clamp(pixel*.6,.0015,.012);
 let cover=(1.-smoothstep(width-edge,width+edge,abs(v.y)))*step(abs(v.x),long)*min(1.,.03/pixel);
 var leaf=mix(vec3(.2,.115,.045),vec3(.42,.27,.07),more.z);
 leaf*=1.-.35*(1.-smoothstep(.0008,.0008+edge,abs(v.y)));
 return mix(c,leaf,cover*(1.-smoothstep(.04,.1,pixel)));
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
// Distance to the nearest edge of an irregular crazing cell, in cells, and the
// way it grows.
fn grime_craze(p:vec2<f32>)->vec3<f32>{
 let i=floor(p);let f=fract(p);var a=8.;var b=8.;var ra=vec2(0.);var rb=vec2(0.);
 for(var y=-1;y<=1;y++){for(var x=-1;x<=1;x++){
  let g=vec2(f32(x),f32(y));let r=g+grime_hash(i+g).xy*.86+vec2(.07)-f;let d=dot(r,r);
  if(d<a){b=a;rb=ra;a=d;ra=r;}else if(d<b){b=d;rb=r;}
 }}
 return vec3(sqrt(b)-sqrt(a),ra/max(sqrt(a),.001)-rb/max(sqrt(b),.001));
}
// Distance to the nearest plate edge in cells, even where several edges meet,
// and the way towards it.
fn grime_plates(p:vec2<f32>)->vec3<f32>{
 let i=floor(p);let f=fract(p);var near=8.;var to=vec2(0.);var at=vec2(0.);
 for(var y=-1;y<=1;y++){for(var x=-1;x<=1;x++){
  let g=vec2(f32(x),f32(y));let r=g+grime_hash(i+g).xy*.86+vec2(.07)-f;let d=dot(r,r);
  if(d<near){near=d;to=r;at=g;}
 }}
 var e=vec3(8.,0.,0.);
 for(var y=-2;y<=2;y++){for(var x=-2;x<=2;x++){
  let g=at+vec2(f32(x),f32(y));let r=g+grime_hash(i+g).xy*.86+vec2(.07)-f;let v=r-to;
  if(dot(v,v)>.0001){let m=normalize(v);let d=dot(.5*(to+r),m);if(d<e.x){e=vec3(d,m);}}
 }}
 return e;
}
// Set by a mend before it shades as road: metres to the edge, seal, and
// 1 once it is as old as the road, 2 while fresh.
var<private> road_mend:vec3<f32>;
// The way in from that edge.
var<private> road_mend_way:vec2<f32>;
// `slope` is how the surface climbs along x and north; `rough` its gloss.
struct Worn{colour:vec3<f32>,smooth_:f32,shine:f32,slope:vec2<f32>,rough:f32};
// How a value given per pixel climbs along the ground.
fn ground_gradient(p:vec2<f32>,f:f32)->vec2<f32>{
 let a=dpdx(p);let b=dpdy(p);let u=dpdx(f);let v=dpdy(f);let det=a.x*b.y-a.y*b.x;
 return vec2(u*b.y-v*a.y,v*a.x-u*b.x)/select(1e9,det,abs(det)>1e-12);
}
fn ground_tilt(n:vec3<f32>,slope:vec2<f32>)->vec3<f32>{return normalize(n+vec3(-slope.x,0.,slope.y)*abs(n.y));}
// Water darkens the hollows first and leaves the high grains last.
fn ground_soak(wet:f32,high:f32,near:f32)->f32{return mix(wet,smoothstep(high*.6,high*.6+.4,wet*1.2),near);}
// Sun with a real lobe, lamps, and the sky at a low angle. From above the
// plain light is enough. `face` is the ground without its stones, for the shadow.
fn ground_finish(c:vec3<f32>,n:vec3<f32>,face:vec3<f32>,world:vec3<f32>,rough:f32,shine:f32)->vec3<f32>{
 if(asphalt_frame.control.y*asphalt_frame.control.w<.5){return source_ground_lit(c,n,world,shine);}
 let v=normalize(asphalt_frame.eye.xyz-world);let e=1.-clamp(dot(n,v),0.,1.);let e2=e*e;
 let sky=source_atmosphere.horizon.rgb*source_ground_sky(world)*.55;
 return surface_standard(c,n,face,world,rough,0.,shine)+sky*(.02+max(0.,.96-rough)*e2*e2*e);
}
// Close up moss is a crowd of small cushions, not a green haze. How close is set by
// the surface that asks.
var<private> grime_close:f32=0.;
fn grime_moss(c:vec3<f32>,amount:f32,p:vec2<f32>)->vec3<f32>{
 if(amount<=.004){return c;}
 var cover=amount;var tuft=road_noise(p*37.);
 if(grime_close>0.){
  let fine=road_noise(p*96.)*.55+road_noise(mat2x2<f32>(.6,.8,-.8,.6)*p*231.)*.45;
  cover=mix(cover,smoothstep(.56,.7,amount*.62+fine*.5),grime_close);tuft=mix(tuft,smoothstep(.3,.75,fine),grime_close);
 }
 return mix(c,mix(vec3(.03,.036,.017),vec3(.085,.098,.04),tuft),cover);
}
// Asphalt: wheel paths, cracks, sealed cracks, crazing, drips and the gutter.
fn worn_asphalt(c0:vec3<f32>,p:vec2<f32>,s:Street,pixel:f32)->Worn{
 var c=c0;var flat_=0.;var shine=0.;var slope=vec2(0.);var rough=.9;
 grime_close=1.-smoothstep(.002,.007,pixel);
 // A fresh mend has not cracked yet.
 // Some stretches were resurfaced lately, and only a carriageway cracks.
 let fresh=smoothstep(.52,.6,road_noise(p*.006+vec2(67.)));
 let age=smoothstep(.3,.7,road_noise(p*.019+vec2(17.)))*(1.-fresh)*s.road*step(road_mend.z,1.5);
 let wheel=1.-smoothstep(.12,.5,abs(s.lane-.85));
 c*=1.+age*.1-fresh*s.road*.1-wheel*(.06+.08*age);
 // The binder of a fresh mend still shines; years of sun leave it dull.
 rough-=.2*step(1.5,road_mend.z)+.06*fresh*s.road;
 flat_=wheel*.45;rough-=wheel*.07;let near=1.-smoothstep(.006,.022,pixel);
 let seen=1.-smoothstep(.03,.12,pixel);
 let bend=vec2(road_noise(p*1.9),road_noise(p*1.9+vec2(37.)))-vec2(.5);
 if(seen>0.&&age>0.){
  // Long cracks follow the edges of big irregular plates and die out midway.
  let jink=vec2(road_noise(p*8.3+vec2(3.)),road_noise(p*8.3+vec2(29.)))-vec2(.5);
  let q=p+bend*.8+jink*.12;
  // They thin out towards their ends.
  let here=smoothstep(.54,.76,road_noise(p*.16+vec2(2.)))*smoothstep(.05,.5,age);
  if(here>0.){
   let plate=grime_plates(q*.22);let d=plate.x*4.5;
   let sealed=smoothstep(.55,.57,road_noise(p*.035+vec2(51.)));
   let ragged=here*(.0025+.011*road_noise(p*5.)*road_noise(p*37.+vec2(8.))*2.);
   let line=(1.-smoothstep(ragged,ragged+max(pixel,.004),d))*min(1.,2.*ragged/max(pixel,.003));
   c*=1.-line*seen*(1.-sealed)*.85;
   // The lips have crumbled and fall away into the crack.
   slope-=plate.yz*(1.-smoothstep(ragged,ragged+.014,d))*(1.-sealed)*here*near*.9;
   let wide=here*(.026+.02*jink.x);
   let tar=(1.-smoothstep(wide-pixel*.5,wide+.003+pixel*.5,d))*min(1.,2.*wide/max(pixel,.004))*sealed*seen;
   c=mix(c,vec3(.022,.022,.024)*(.8+.5*road_noise(p*21.)),tar*.94);flat_=max(flat_,tar);shine=tar*.25;
   // Poured bitumen stands proud with a rounded shoulder.
   rough=mix(rough,.34+.2*road_noise(p*9.),tar);
   slope+=(plate.yz*smoothstep(wide*.35,wide,d)*.55+bend*.12)*tar*near;
  }
  // Fatigue: hairlines a few centimetres apart, in patches of a metre or two under the
  // wheels and round old mends, on a few stretches of street only.
  let weak=smoothstep(.62,.7,road_noise(p*.013+vec2(23.)))*age;
  let beside=step(.5,road_mend.z)*(1.-smoothstep(.02,.12,road_mend.x));
  let tired=smoothstep(.78,.9,road_noise(p*.4+vec2(23.))+(road_noise(p*3.1+vec2(5.))-.5)*.22)*weak*max(wheel,beside);
  if(tired>.03&&pixel<.05){
   let craze=grime_craze((q+jink*.05)*15.);let e=craze.x;let fine=1.-smoothstep(.0025,.012,pixel);
   // Some of the hairlines are closed, and none is as dark as an open crack.
   let open=tired*smoothstep(.25,.7,road_noise(p*19.+vec2(7.)))*(.4+.6*road_noise(p*61.));
   slope+=craze.yz*(1.-smoothstep(.01,.12,e))*open*fine*.22;
   c*=1.-(1.-smoothstep(.015,.045+pixel*15.,e))*open*.72*fine-tired*.07;
  }
 }
 if(road_mend.z>.5){
  // Bitumen brushed along the saw cut, or a bare joint that opens up.
  let e=road_mend.x;let brushed=step(.4,road_mend.y);
  let reach=.022+.03*road_mend.y+bend.x*.012;
  // The brush ran unevenly and traffic has worn it since, so it fades out.
  let kept=smoothstep(.25,.6,road_noise(p*2.7+vec2(19.))*.6+road_noise(p*23.)*.4);
  let band=(1.-smoothstep(reach-.016-pixel*.5,reach+pixel*.5,e))*brushed*kept*min(1.,.05/max(pixel,.05));
  c=mix(c,vec3(.034,.034,.036)*(.8+.5*road_noise(p*21.)),band*.7);flat_=max(flat_,band);shine=max(shine,band*.2);
  rough=mix(rough,.36+.2*road_noise(p*9.),band);
  // New fill stands a little high; old fill has sunk under the wheels.
  let level=select(-.5,.4,road_mend.z>1.5);
  let inward=road_mend_way*near;
  slope+=inward*(level*(1.-smoothstep(.004,.022,e))+brushed*.4*((1.-smoothstep(0.,.008,e))-smoothstep(reach*.6,reach,e)*band));
  c*=1.-(1.-smoothstep(.005,.014+pixel,e))*(1.-brushed)*.5*min(1.,.02/max(pixel,.02));
 }
 // Parked cars drip oil; the bay under them darkens with it.
 let parked=smoothstep(.55,.8,s.busy)*s.road;
 if(parked>0.){
  c*=1.-parked*.07*smoothstep(.35,.7,road_noise(p*.8+vec2(5.)));
  if(pixel<.08){
   let gather=smoothstep(.45,.7,road_noise(p*.7+vec2(83.)));
   let drips=max(grime_spot(p,.62,.4*gather,.03,.13,pixel),grime_spot(p+bend*.02+vec2(3.7),.17,.5*gather,.006,.03,pixel));
   c=mix(c,c*vec3(.42,.41,.43),drips*parked*(.45+.55*road_noise(p*47.))*(1.-smoothstep(.03,.08,pixel)));rough-=drips*parked*.05;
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
 return Worn(c,flat_,shine,slope,clamp(rough,.2,1.));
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
 // Low ground quality keeps the broad dirt and leaves out the small.
 if(asphalt_frame.control.w<.5){return c;}
 let damp=smoothstep(.5,.72,road_noise(p*.06+vec2(3.)));grime_close=1.-smoothstep(.002,.007,pixel);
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
