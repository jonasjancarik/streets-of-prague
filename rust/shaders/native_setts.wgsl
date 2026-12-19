// Actual Source pSetts pattern2; raw scan/laid normal, procedural far joints.
fn setts_blocks(p:vec2<f32>)->vec2<f32>{let row=floor(p.y/.14);let q=vec2(p.x/.17+fract(row*.5),p.y/.14);let f=fract(q);let e=min(f,vec2(1.)-f)*vec2(.17,.14);return vec2(min(e.x,e.y),road_hash(floor(q)));}
fn setts_surface(input:Output,n0:vec3<f32>,dig:bool)->vec4<f32>{
 let p=vec2(input.world.x,-input.world.z);let pixel=length(fwidth(p));let d=1.-smoothstep(.034,.119,pixel);let dg=1.-smoothstep(.12,.42,pixel);let dr=1.-smoothstep(.024,.084,pixel);
 let axes=vec2(cos(input.lay),-sin(input.lay));let q=vec2(p.x*axes.x-p.y*axes.y,p.x*axes.y+p.y*axes.x);
 let scan=textureSample(asphalt_scan,asphalt_sampler,q/2.5);var c=input.color*.85;
 if(asphalt_frame.control.y>.5){c=input.color*((scan.r-.5)*1.72+.9);
  let jw=road_noise(q*9.+vec2(31.))*.18+.1;
  c=mix(c,input.color*.32,(1.-smoothstep(jw-.04,jw+.04,scan.a))*.8);
 }else if(d>0.){let b=setts_blocks(q);let stone=input.color*(b.y*.4+.8)*(road_noise(p*9.)*.16+.92);c=mix(c,mix(input.color*.5,stone,smoothstep(.004,.02,b.x)),d);}
 let broad=road_fbm(p*.2);c*=(broad*.12+.94)*(smoothstep(.5,.68,broad)*.1+.97);
 let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;if(asphalt_frame.control.z>.5){c*=(1.-grit.x*.22)*(1.-grit.y*.12*dg);}
 c*=source_ground_relief(p);
 let w=asphalt_frame.weather;var wet=w.x;var shine=0.;if(w.y>.01){wet=max(wet,w.y*(1.-w.z)*.8);}
 if(wet>.01){c*=mix(1.,.6,wet);let puddle=smoothstep(.66,.71,road_fbm2(p*.3+vec2(31.))*.75+road_fbm2(p*.04+vec2(7.))*.35)*smoothstep(.35,.9,wet);var gloss=1.;if(asphalt_frame.control.y>.5){gloss=smoothstep(.35,.65,scan.r)*1.1+.45;}shine=(puddle*.4+gloss*.1)*wet;c*=1.-puddle*.35;if(w.w>.01&&dr*puddle>0.){shine+=road_ripples(p,asphalt_frame.control.x)*w.w*.8*dr*puddle;}}
 if(w.y>.01){let edge=road_fbm2(p*.3+vec2(9.))*.6;let cover=smoothstep(edge,edge+.25,w.y*w.z*1.15);var snow=vec3(.78,.8,.84)*(road_noise(p*4.)*.06+.94);snow=mix(snow*vec3(.72,.7,.68),snow,w.z*w.z);c=mix(c,snow,cover);shine*=1.-cover;}

 var n=n0;if(asphalt_frame.control.y>.5){let v=(scan.gb-vec2(.5))*1.5;let xy=vec2(v.x*axes.x+v.y*axes.y,v.y*axes.x-v.x*axes.y);n=normalize(n+vec3(xy.x,0.,-xy.y)*abs(n.y));}
 c=source_dig_colour(c,input.world,dig);
 var lit=source_ground_lit(c,n,input.world,shine);
 // Source mirrorOf: the sky, under the wet-street mirror where drawn (source_mirror).
 let slant=1.-max(normalize(asphalt_frame.eye.xyz-input.world).y,0.);let s2=slant*slant;
 lit+=source_wet_mirror(input.world,shine)*shine+source_atmosphere.horizon.rgb*(s2*s2*s2)*min(shine*2.5,.6);
 return source_apply_fog(vec4(max(lit,vec3(0.)),1.),input.view_depth);
}

@fragment fn fs_setts(input:Output)->@location(0) vec4<f32>{return setts_surface(input,normalize(input.normal),true);}
@fragment fn fs_setts_double(input:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return setts_surface(input,normalize(select(-input.normal,input.normal,front)),true);}
