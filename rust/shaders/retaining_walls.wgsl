// Quay walls, retaining walls, parapets and garden walls. sop-world/src/masonry.rs gives each
// its stone, metres along the wall to the viewer's right and metres down from the top; what is
// below nought there belongs to a cap stone. World positions are only read for broad tones.
struct Masonry{colour:vec3<f32>,slope:vec2<f32>,rough:f32};
// Metres over the foot of the wall.
fn wall_over(c:vec3<f32>)->f32{return max((c.b/max(c.r,.01)-.70)*40.,0.);}
// The grain of a dressed or cast face: its height and how it climbs.
fn wall_grain(q:vec2<f32>,size:f32,dx:vec2<f32>,dy:vec2<f32>)->vec3<f32>{return textureSampleGrad(asphalt_scan,asphalt_sampler,q/size,dx/size,dy/size).rgb-vec3(.5);}
// How a hand-worked face swells and is pitted, by `deep`: its shade, and how it climbs.
fn wall_rough(q:vec2<f32>,pixel:f32,deep:f32)->vec3<f32>{
 let near=1.-smoothstep(.003,.014,pixel);if(near*deep<=0.){return vec3(0.);}
 let p=q*mat2x2<f32>(.8,.6,-.6,.8)*21.;let close=1.-smoothstep(.0012,.005,pixel);
 let b=road_noise(p);let climb=vec2(road_noise(p+vec2(.5,0.)),road_noise(p+vec2(0.,.5)))-vec2(b);
 var c=.5;if(close>0.){c=road_noise(p*3.7+vec2(5.));}
 return vec3(((b-.5)*.20+(c-.5)*.16*close-smoothstep(.70,.86,c)*close*.20)*near*deep,vec2(climb.x*.8+climb.y*.6,climb.x*.6-climb.y*.8)*.17*near*deep);
}
// The scan of a real quay wall, too soft for its own joints to show: only its stains.
fn wall_stains(q:vec2<f32>,pixel:f32)->f32{return textureSampleLevel(quay_map,quay_sampler,vec2(q.x,.38+.22*sin(q.y*.9))/vec2(5.8,1.),max(4.6,log2(pixel*177.)+1.)).g/.19;}
// Dressed blocks in courses of two heights, their upright joints never above each other.
fn wall_ashlar(q:vec2<f32>,pixel:f32,dx:vec2<f32>,dy:vec2<f32>)->Masonry{
 let pair=floor(q.y/.84);let y=q.y-pair*.84;let low=step(.46,y);let row=pair*2.+low;
 let tall=select(.46,.38,low>.5);let down=y-low*.46;let course=grime_hash(vec2(row,71.));
 let wide=mix(.78,1.2,course.x);let x=q.x/wide+course.y*7.;let k=floor(x+.5);
 let side=x-k-(grime_hash(vec2(k,row+13.)).x-.5)*.36;let stone=select(k-1.,k,side>=0.);let own=grime_hash(vec2(stone,row));
 let ex=abs(side)*wide;let ey=min(down,tall-down);let e=min(ex,ey);
 let seen=1.-smoothstep(.03,.13,pixel);let near=1.-smoothstep(.004,.018,pixel);
 // Buff grey, each stone a little its own; one in eighteen was put in lately.
 let fresh=step(.945,own.z);let bank=road_noise(vec2(q.x*.021,3.));
 var c=mix(vec3(.232,.218,.190),vec3(.262,.224,.164),clamp(own.x*.7+(bank-.5)*1.2,0.,1.));
 c=mix(c*(.80+.36*own.y),vec3(.325,.300,.245),fresh*.8);
 let stains=wall_stains(q+own.xy*4.,pixel);c*=mix(1.,clamp(stains,.55,1.35),.75);
 let patch_=road_noise(q*vec2(1.9,2.6)+own.yz*37.);c*=.88+.24*patch_;
 var slope=vec2(0.);var rough=.93;
 if(near>0.){
  let g=wall_grain(q+own.xy*3.,.95,dx,dy);c*=1.+g.x*1.9*near;slope+=g.yz*vec2(1.,-1.)*.8*near;
  let face=wall_rough(q+own.xy*7.,pixel,1.-fresh*.6);c*=1.+face.x;slope+=face.yz*vec2(1.,-1.);
 }
 // Joints lie back behind worn edges; the mortar is darker than the stone, here and there gone.
 let ragged=.0035+.0045*road_noise(q*vec2(23.,31.));let soft=max(pixel*.8,.0018);
 let joint=(1.-smoothstep(ragged,ragged+soft,e))*min(1.,2.2*ragged/max(pixel,.002));
 c=mix(c,vec3(.150,.142,.124)*(.7+.7*patch_),joint*seen*.85);
 let fall=(1.-smoothstep(ragged*.6,ragged+.017,e))*near;
 slope+=select(vec2(0.,select(-1.,1.,down>tall*.5)),vec2(select(-1.,1.,side>=0.),0.),ex<ey)*fall*.55;
 c*=1.+smoothstep(.004,.012,e)*(1.-smoothstep(.012,.03,e))*.10*near;
 return Masonry(c,slope,rough);
}
// Stones of any shape in mortar: `size` is how large they are.
fn wall_rubble(q:vec2<f32>,size:vec2<f32>,pixel:f32,dx:vec2<f32>,dy:vec2<f32>)->Masonry{
 let bend=vec2(road_noise(q*3.1),road_noise(q*3.1+vec2(19.)))-vec2(.5);
 let p=(q+bend*.05)/size;let i=floor(p);let f=p-i;
 var first=vec3(9.,0.,0.);var second=vec3(9.,0.,0.);var own=vec3(0.);
 for(var y=-1;y<=1;y++){for(var x=-1;x<=1;x++){
  let g=vec2(f32(x),f32(y));let h=grime_hash(i+g);let r=(g+h.xy*.72+vec2(.14)-f)*size;let d=dot(r,r);
  if(d<first.x){second=first;first=vec3(d,r);own=h;}else if(d<second.x){second=vec3(d,r);}
 }}
 let across=second.yz-first.yz;let apart=max(length(across),.001);let way=across/apart;let ragged=(road_noise(q*19.+vec2(3.))-.5)*.030;let e=(second.x-first.x)*.5/apart+ragged*min(1.,size.y*2.4);
 let seen=1.-smoothstep(.025,.11,pixel);let near=1.-smoothstep(.004,.018,pixel);
 var c=mix(vec3(.225,.210,.180),vec3(.256,.219,.162),smoothstep(.15,.95,own.z));
 c=mix(c,vec3(.190,.160,.125),step(.86,fract(own.z*7.7)));c*=.78+.42*fract(own.x*5.3+own.y);
 c*=mix(1.,clamp(wall_stains(q,pixel),.6,1.3),.6);
 var slope=vec2(0.);let a=road_noise(q*9.7+own.xy*41.);c*=.90+.20*a;
 if(near>0.){
  let g=wall_grain(q+own.xy*2.,1.3,dx,dy);c*=1.+g.x*1.8*near;slope+=g.yz*vec2(1.,-1.)*.8*near;
  let face=wall_rough(q+own.xy*7.,pixel,1.35);c*=1.+face.x;slope+=face.yz*vec2(1.,-1.);
 }
 let bed=.006+.015*road_noise(q*6.1+vec2(7.));let soft=max(pixel*.8,.003);let mortar=(1.-smoothstep(bed,bed+soft,e))*min(1.,1.6*bed/max(pixel,.004));
 c=mix(c,vec3(.245,.232,.202)*(.62+.6*road_noise(q*17.)),mortar*seen*.92);
 // Each stone bulges and falls off to its bed; `way` points out of it, down the wall as +y.
 slope+=vec2(-way.x,way.y)*smoothstep(bed*.7,bed+.004,e)*(1.-smoothstep(bed+.004,bed+.040,e))*.55*near;
 c*=1.-(1.-smoothstep(bed,bed+.018,e))*(1.-mortar)*.30*near;
 return Masonry(c,slope,.94);
}
fn wall_concrete(q:vec2<f32>,pixel:f32,dx:vec2<f32>,dy:vec2<f32>)->Masonry{
 let s=vec2(6.,4.5);var c=textureSampleGrad(concrete_map,asphalt_sampler,q/s,dx/s,dy/s).rgb;
 c*=.88+.24*road_noise(q*vec2(.55,.8)+vec2(5.));var slope=vec2(0.);let near=1.-smoothstep(.003,.013,pixel);
 if(near>0.){
  let g=wall_grain(q,1.7,dx,dy);c*=1.+g.x*.45*near;slope=g.yz*vec2(1.,-1.)*.22*near;
  // Air bubbles left by the boards.
  let cell=floor(q*31.);let h=grime_hash(cell);let d=length(q*31.-cell-vec2(.3)-h.xy*.4);let hole=step(h.z,.06)*(1.-smoothstep(.05+h.x*.13,.09+h.x*.13+pixel*31.,d));c*=1.-hole*.6*near;
 }
 // The joints between the panels lie back.
 let e=abs(fract(q/vec2(2.,1.5)+vec2(.5))-vec2(.5))*vec2(2.,1.5);let j=1.-smoothstep(.002,.012,min(e.x,e.y));
 c*=1.-j*.35*(1.-smoothstep(.01,.05,pixel));
 return Masonry(c,slope,.92);
}
fn wall_plaster(q:vec2<f32>,over:f32,world:vec3<f32>,pixel:f32,dx:vec2<f32>,dy:vec2<f32>)->Masonry{
 let tint=road_noise(world.xz*.011+vec2(41.));
 var c=mix(vec3(.31,.295,.255),vec3(.36,.285,.175),smoothstep(.35,.62,tint));c=mix(c,vec3(.40,.37,.305),smoothstep(.66,.80,tint));
 c*=.80+.40*road_noise(q*vec2(.7,.9)+vec2(3.));let m=road_noise(q*4.7);c*=.93+.14*m;
 var slope=vec2(0.);let near=1.-smoothstep(.003,.014,pixel);
 // By the foot and in patches the coat has come off.
 let lobe=road_noise(q*vec2(1.1,1.4)+vec2(61.))*.72+m*.20+road_noise(q*19.)*.08+.13*(1.-smoothstep(.05,.55,over));
 let off=smoothstep(.690,.700+pixel*.8,lobe);let lip=smoothstep(.665,.695,lobe)*(1.-off);
 // Bricks behind it, where it has gone altogether.
 let row=floor(over/.078);let bx=q.x/.27+.5*(row-2.*floor(row*.5));let brick=grime_hash(vec2(floor(bx),row));
 let bed=min((.5-abs(fract(bx)-.5))*.27,(.5-abs(fract(over/.078)-.5))*.078);let laid=smoothstep(.004,.008+pixel,bed);
 let clay=mix(vec3(.235,.215,.18),vec3(.235,.118,.075)*(.72+.5*brick.x),laid);
 let under=mix(vec3(.25,.225,.185),clay,smoothstep(.705,.735,lobe))*(.80+.4*road_noise(q*47.));
 c=mix(c,under,off*(1.-smoothstep(.05,.25,pixel)*.5));c*=1.+lip*.10;
 if(near>0.){let g=wall_grain(q,mix(1.5,.8,off),dx,dy);c*=1.+g.x*.9*near;slope=g.yz*vec2(1.,-1.)*mix(.45,.8,off)*near;let face=wall_rough(q,pixel,.55);c*=1.+face.x;slope+=face.yz*vec2(1.,-1.);}
 return Masonry(c,slope,.94);
}
// Cap stones: `v` runs over the edge and down the front, or from -1 back across the top.
fn wall_cap(q0:vec2<f32>,kind:u32,world:vec3<f32>,pixel:f32,dx:vec2<f32>,dy:vec2<f32>)->Masonry{
 let tiled=kind==3u;let long=select(select(1.1,1.2,kind==2u),.48,tiled);let top=q0.y<-.9;let q=vec2(q0.x,q0.y+select(0.,.93,top));let x=q.x/long;let k=floor(x+.5);let side=x-k;let e=abs(side)*long;
 let own=grime_hash(vec2(select(k-1.,k,side>=0.),23.));let edge=select(-q.y-.02,9.,top);let near=1.-smoothstep(.004,.018,pixel);
 var c=select(vec3(.255,.242,.212),vec3(.290,.278,.250),kind==2u);
 if(tiled){c=mix(c,vec3(.275,.128,.082),smoothstep(.50,.54,road_noise(world.xz*.013+vec2(9.))));}
 c*=.80+.36*own.x;let broad=road_noise(q*vec2(1.7,5.)+own.yz*31.);c*=.82+.34*broad;
 var slope=vec2(0.);
 if(near>0.){let g=wall_grain(q+own.xy*3.,1.05,dx,dy);c*=1.+g.x*1.7*near;slope=g.yz*vec2(1.,-1.)*.6*near;let face=wall_rough(q+own.xy*7.,pixel,.55);c*=1.+face.x;slope+=face.yz*vec2(1.,-1.);}
 // Grey and yellow lichen in rounds, moss where the top stays wet.
 let spots=road_noise(q*43.+vec2(17.))*.45+road_noise(q*13.)*.35+road_noise(q*121.)*.20;let lichen=smoothstep(.60,.65,spots)*smoothstep(.42,.62,broad)*(1.-smoothstep(.01,.05,pixel));
 c=mix(c,mix(vec3(.31,.31,.265),vec3(.27,.205,.065),step(.72,own.y)),lichen*.5);
 let joint=(1.-smoothstep(.003,.0045+pixel*.8,e))*min(1.,.007/max(pixel,.002));c=mix(c,vec3(.10,.095,.082),joint*.85);
 slope.x+=select(-1.,1.,side>=0.)*(1.-smoothstep(.002,.014,e))*.8*near;
 // Hands, weather and swinging bags have worn the edge round and light.
 let round=1.-smoothstep(0.,.014,edge);slope.y-=round*.9*near;c*=1.+.16*(1.-smoothstep(.004,.03,edge));
 let under=smoothstep(.09,.13,edge)*step(edge,1.);c*=1.-under*.35;
 if(top){c=mix(c,c*vec3(.70,.72,.62),smoothstep(.45,.75,broad)*.6);}
 return Masonry(c,slope,.9);
}
// What years of rain, rust and damp leave on any of them, and now and then a spray can.
fn wall_weather(m0:Masonry,q:vec2<f32>,over:f32,capped:bool,pixel:f32)->Masonry{
 var m=m0;var c=m.colour;let below=select(q.y,max(q.y-.13,0.),capped);
 let wide=1.-smoothstep(.06,.30,pixel);let bend=(road_noise(vec2(q.x*.9,q.y*1.3))-.5)*.10;let x=q.x+bend;
 // Soot and rain in tongues below the cap, lime that seeped out of the joints.
 let tongue=road_noise(vec2(x*3.7,q.y*.30+3.))*.65+road_noise(vec2(x*17.,q.y*1.3+31.))*.35;
 c*=1.-smoothstep(.42,.70,tongue)*exp(-below*.75)*.50*mix(.5,1.,wide);
 let seep=road_noise(vec2(x*5.9+40.,q.y*.45));
 if(seep>.66&&wide>0.){let grit=road_noise(q*vec2(41.,13.));let lime=smoothstep(.70,.84,seep*.9+grit*.1)*smoothstep(.0,.25,below)*exp(-below*.45)*(.5+.5*grit);c=mix(c,vec3(.41,.40,.365),lime*.55*wide);}
 let post=floor(x/2.7);let r=grime_hash(vec2(post,5.));
 if(r.x<.34){
  let off=abs(x-(post+.2+.6*r.y)*2.7);let thin=.012+.05*r.z*(1.-exp(-below*2.));
  let rust=(1.-smoothstep(thin*.4,thin+pixel,off))*exp(-below/(.35+.9*r.z))*(.55+.45*road_noise(vec2(x*61.,q.y*5.)));
  c=mix(c,vec3(.235,.098,.036),rust*.72*wide);
 }
 // Water drawn up from the ground, green where it never dries.
 if(over<.96){
  let tide=.16+.62*road_noise(vec2(q.x*.41,11.))+.16*road_noise(vec2(q.x*3.3,29.));let damp=1.-smoothstep(tide*.35,tide,over);
  c*=mix(vec3(1.),vec3(.56,.555,.52),damp*.85);m.rough=mix(m.rough,.80,damp*.5);
  let wetter=damp*smoothstep(.40,.66,road_noise(q*vec2(1.3,2.1)+vec2(77.)));
  if(wetter>.01){grime_close=1.-smoothstep(.002,.007,pixel);c=grime_moss(c,wetter*.62,q);}
 }
 // Contact shade under the cap and where the wall meets the ground.
 if(capped){c*=1.-.62*exp(-below*17.);}
 c*=1.-.38*exp(-over*13.);
 let place=floor(q.x/7.);let h=grime_hash(vec2(place,43.));let high=q.y+over;
 if(h.x<.17&&high>.7&&pixel<.09){
  let size=mix(.38,.62,h.y)*min(1.,high*.6);let p0=vec2(q.x-(place+.25+.5*h.z)*7.,over-min(1.15,high*.47))/size;let p=vec2(p0.x-p0.y*.35,p0.y);
  let inside=1.-smoothstep(.75,1.,length(p*vec2(.62,1.15)));
  if(inside>0.){
   // One quick line: a level line of soft noise, drawn at an even width.
   let s=p*vec2(2.1,1.5)+h.yz*90.;let a=road_noise(s);let g=vec2(road_noise(s+vec2(.06,0.))-a,road_noise(s+vec2(0.,.06))-a)/.06;
   let d=abs(a-.5)/max(length(g*vec2(2.1,1.5)),.35)*size;
   let line=(1.-smoothstep(.014,.017+pixel,d))*step(.02,inside);
   let under=(1.-smoothstep(.011,.014+pixel,abs(p.y+.62+.10*sin(p.x*2.3))*size))*step(abs(p.x),1.05);
   var ink=vec3(.014,.014,.017);if(h.y>.55){ink=vec3(.50,.51,.52);}if(h.y>.72){ink=vec3(.34,.03,.028);}if(h.y>.86){ink=vec3(.03,.065,.27);}
   c=mix(c,ink,max(line,under)*.86);
  }
 }
 m.colour=c;return m;
}
// What shows through the cracks between the faces of a terrace.
@fragment fn fs_wall_behind(i:Output)->@location(0) vec4<f32>{
 let tone=select(select(vec3(.29,.28,.25),vec3(.25,.22,.175),i.color.r<.30),vec3(.25,.24,.21),i.color.r<.23);
 let c=source_apply_fog(vec4(source_ground_lit(source_dig_colour(tone,i.world,true),normalize(i.normal),i.world,0.),1.),i.view_depth);
 if(source_cut_hidden(i.world)){discard;}
 return c;
}
// `panel` is a wall that stands free and wears cap stones.
fn wall_surface(i:Output,n:vec3<f32>,panel:bool)->vec3<f32>{
 let q=i.wear_local.xy;let dx=dpdx(q);let dy=dpdy(q);let pixel=max(length(dx),length(dy));let over=wall_over(i.color);
 let red=i.color.r;let kind=select(select(select(3u,2u,red<.39),1u,red<.30),0u,red<.23);
 var m:Masonry;
 if(q.y<-.001){m=wall_cap(q,kind,i.world,pixel,dx,dy);}
 else{
  if(kind==0u){m=wall_ashlar(q,pixel,dx,dy);}
  else if(kind==1u){m=wall_rubble(q,select(vec2(.60,.46),vec2(.38,.20),panel),pixel,dx,dy);}
  else if(kind==2u){m=wall_concrete(q,pixel,dx,dy);}
  else{m=wall_plaster(q,over,i.world,pixel,dx,dy);}
  m=wall_weather(m,q,over,panel,pixel);
 }
 var c=source_dig_colour(m.colour,i.world,!panel);let w=asphalt_frame.weather;
 c*=1.-.34*max(w.x,w.y*(1.-w.z)*.6)*select(.6,1.,n.y>.5);
 if(n.y>.5&&w.y>.01){let edge=road_noise(q*vec2(.9,3.))*.5;c=mix(c,vec3(.78,.8,.84),smoothstep(edge,edge+.25,w.y*w.z*1.15));}
 let flat_=n.y>.5;let right=select(normalize(vec3(n.z,0.,-n.x)+vec3(1e-6,0.,0.)),vec3(1.,0.,0.),abs(n.y)>.5);let up=select(vec3(0.,1.,0.),vec3(0.,0.,1.),abs(n.y)>.5);
 let bent=normalize(n-right*m.slope.x-up*m.slope.y);
 return ground_finish(c,select(bent,normalize(n+vec3(m.slope.x,0.,m.slope.y)*.6),flat_),n,i.world,m.rough,0.);
}
