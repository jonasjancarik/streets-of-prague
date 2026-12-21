// Road film by car, over the wear every car shares (source_wear.wgsl). `dirt` is 0 for
// bodies without a kit, 1 straight from the wash and 7 for a winter without one.
fn car_worn(dirt:u32)->f32 {return select(min(1.,.25+.19*f32(dirt)),1.,dirt==0u);}
fn car_film(p:vec3<f32>,dirt:u32)->f32 {
 let amount=max(0.,f32(dirt)-2.)/5.;
 let along=p.x*.83+p.z*1.07;
 let cloud=source_car_wear_noise(vec2(along*2.3,p.y*2.9)+vec2(11.7));
 let streak=source_car_wear_noise(vec2(along*13.,p.y*.9));
 // Spray climbs from the sills and settles on the tail, where the air drags it down.
 let sill=1.-smoothstep(.22,.86,p.y+(cloud-.5)*.34);
 let tail=smoothstep(-1.25,-2.1,p.x)*(1.-smoothstep(1.0,1.5,p.y));
 return amount*clamp(.07+.48*sill*(.55+.6*cloud)+.30*tail*(.5+.8*streak)+.06*streak,0.,.72);
}
fn car_matt(p:vec3<f32>,dirt:u32)->f32 {return 1.-.85*car_film(p,dirt);}
fn car_dust(c0:vec3<f32>,p:vec3<f32>,original:vec3<f32>,n:vec3<f32>,dirt:u32)->vec3<f32>{
 let spot=p.xz*vec2(5.2,4.6);let cell=floor(spot);let pixel=max(fwidth(spot.x),fwidth(spot.y));
 let glass=dot(original,vec3(.3,.59,.11))<.04&&original.z>original.x*1.2;
 if light.sun.w>.5 {return c0;}
 var c=mix(c0,vec3(.205,.18,.145),car_film(p,dirt)*select(1.,.35,glass));
 // Cars left under the lime trees collect pigeon droppings.
 if dirt>4u && n.y>.35 && p.y>.6 && pixel<.6 {
  let seed=cell+vec2(f32(dirt)*17.,floor(p.x*.31)*3.);
  let h=source_car_wear_hash(seed);
  if h>.90 {
   let at=vec2(source_car_wear_hash(seed+vec2(3.1,7.7)),source_car_wear_hash(seed+vec2(9.2,1.3)))*.5+vec2(.25);
   let d=length((spot-cell-at)*vec2(1.,1.+h))+.05*source_car_wear_noise(spot*9.);
   let size=.05+.9*(h-.90);
   c=mix(c,mix(vec3(.55,.55,.50),vec3(.10,.10,.08),1.-smoothstep(size*.2,size*.45,d)),(1.-smoothstep(size-.02,size+.02+pixel,d))*.85);
  }
 }
 return c;
}
