// Actual Source webgpu/mosaic.ts pavementStones/layout/pavementNormal, pattern16.
@group(1) @binding(5) var pavement_far:texture_2d<f32>;
@group(1) @binding(6) var pavement_relief:texture_2d<f32>;
@group(1) @binding(7) var pavement_far_sampler:sampler;
fn pavement_layout(p:vec2<f32>,s:vec4<f32>)->f32{let pick=road_hash(floor(p/44.+vec2(.37,.71))+vec2(9.1));return select(select(s.b,s.g,pick<.78),s.r,pick<.45);}
fn pavement_surface(input:Output,n0:vec3<f32>,dig:bool)->vec4<f32>{
 let p=vec2(input.world.x,-input.world.z);let pixel=length(fwidth(p));let dg=1.-smoothstep(.12,.42,pixel);let dr=1.-smoothstep(.024,.084,pixel);
 let axes=vec2(cos(input.lay),-sin(input.lay));let q=vec2(p.x*axes.x-p.y*axes.y,p.x*axes.y+p.y*axes.x);
 var factor=vec3(1.);var relief=vec4(0.);
 if(asphalt_frame.control.y>.5){let sample=textureSample(asphalt_scan,asphalt_sampler,q/1.92);relief=textureSample(pavement_relief,asphalt_sampler,q/1.92);let warm=relief.b-.5;factor=(vec3(.23,.025,-.19)*warm+vec3(1.))*(pavement_layout(q,sample)*1.6);}
 else{factor=vec3(pavement_layout(q,textureSample(pavement_far,pavement_far_sampler,q/2.))*1.25);}
 let mend=mosaic_repair(q);
 if(mend.x>.5&&asphalt_frame.control.y>.5){
  let plain=textureSampleLevel(asphalt_scan,asphalt_sampler,q/1.92,0.).r;
  factor=mix(vec3(.98,.99,1.02),vec3(1.05,1.,.93),mend.y)*(.86+.3*mend.y)*vec3(mix(.92,plain*1.6,.5*dg));
 }
 // Straight double borders on a subset of the 44 m stretches.
 if(road_hash(floor(q/44.+vec2(.37,.71))+vec2(9.1))>.80){
  let cell=fract(q/1.92);
  let edge=min(cell,vec2(1.)-cell)*1.92;
  let d=min(edge.x,edge.y);
  let aa=clamp(pixel*.45,.003,.055);
  let band=1.-smoothstep(.06-aa,.06+aa,d)+1.-smoothstep(.03-aa,.03+aa,abs(d-.15));
  let stone=dot(factor,vec3(.25,.55,.2));
  factor=vec3(.88+.27*(stone-.8))*mix(.69,1.-.56*band,dg);
 }
 var c=vec3(.6866853124288864,.5972017883558645,.46778379610254284)*factor*(road_fbm(q*.25)*.1+.95);
 let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;if(asphalt_frame.control.z>.5){c*=(1.-grit.x*.22)*(1.-grit.y*.12*dg);}
 let street=street_at(p);
 let joint=smoothstep(.1,.3,length(relief.rg-vec2(.5)));
 if(mend.x>1.5){c=worn_asphalt(vec3(.13,.13,.132)*(.8+.4*road_noise(p*31.)),p,Street(9.,0.,9.,0.,0.,9.),pixel).colour*(1.-.45*(1.-smoothstep(.02,.05,mend.z)));}
 c=worn_pavement(c,p,street,joint,pixel);
 c*=source_ground_relief(p);
 let w=asphalt_frame.weather;var wet=w.x;var shine=0.;if(w.y>.01){wet=max(wet,w.y*(1.-w.z)*.8);}
 if(wet>.01){c*=mix(1.,.6,wet);let puddle=street_puddle(p,street,wet);
 // Sloping joints scatter light, polished faces carry the reflection.
 let face=1.-smoothstep(.045,.29,length(relief.rg-vec2(.5)));
 let polish=road_hash(floor(q/.06)+vec2(5.,17.));
 let gloss=mix(1.,.32+face*(.52+1.12*polish),dr*asphalt_frame.control.y);
 shine=(puddle*.4+gloss*.1)*wet;c*=1.-puddle*.35;if(w.w>.01&&dr*puddle>0.){shine+=road_ripples(p,asphalt_frame.control.x)*w.w*.8*dr*puddle;}}
 if(w.y>.01){let edge=road_fbm2(p*.3+vec2(9.))*.6;let cover=smoothstep(edge,edge+.25,w.y*(.15+.85*w.z)*1.15);var snow=vec3(.78,.8,.84)*(road_noise(p*4.)*.06+.94);snow=mix(snow*vec3(.72,.7,.68),snow,w.z*w.z);c=mix(c,snow,cover);shine*=1.-cover;}
 var n=n0;if(asphalt_frame.control.y>.5){let v=(relief.rg-vec2(.5))*select(1.6,.12,mend.x>1.5);let xy=vec2(v.x*axes.x+v.y*axes.y,v.y*axes.x-v.x*axes.y);n=normalize(n+vec3(xy.x,0.,-xy.y)*abs(n.y));}
 c=source_dig_colour(c,input.world,dig);
 var lit=source_ground_lit(c,n,input.world,shine)+road_lamp_glints(input.world,n,shine,.018);
 // Source mirrorOf: the sky, under the wet-street mirror where drawn (source_mirror).
 let slant=1.-max(normalize(asphalt_frame.eye.xyz-input.world).y,0.);let s2=slant*slant;
 let reflected=input.world+vec3(n.x,0.,n.z)*(.19*dr*wet);
 lit+=source_wet_mirror(reflected,shine)*shine+source_atmosphere.horizon.rgb*(s2*s2*s2)*min(shine*2.5,.6);
 return source_apply_fog(vec4(max(lit,vec3(0.)),1.),input.view_depth);
}
@fragment fn fs_pavement(input:Output)->@location(0) vec4<f32>{return pavement_surface(input,normalize(input.normal),true);}
@fragment fn fs_pavement_double(input:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return pavement_surface(input,normalize(select(-input.normal,input.normal,front)),true);}
