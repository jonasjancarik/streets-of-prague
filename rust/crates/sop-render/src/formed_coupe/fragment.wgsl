// Actual Coupe: cars-close (.065/68), passengerGlass, coachGlass, CAR_WEAR.
// NativeSunHemi plus car.ts carCoat (the Source car environment atlas):
// coupePaint x vWheelCoat, passengerGlass and coachGlass x 1. No probe (High).
fn coupe_fog(c:vec4<f32>,depth:f32)->vec4<f32>{COUPE_FOG}
fn wear_hash(p:vec2<f32>)->f32{var q=fract(vec3(p.x,p.y,p.x)*.1031);q+=vec3(dot(q,q.yzx+vec3(33.33)));return fract((q.x+q.y)*q.z);}
fn wear_noise(p:vec2<f32>)->f32{let i=floor(p);let t=p-i;let u=t*t*(t*(-2.)+vec2(3.));return mix(mix(wear_hash(i),wear_hash(i+vec2(1.,0.)),u.x),mix(wear_hash(i+vec2(0.,1.)),wear_hash(i+vec2(1.)),u.x),u.y);}
fn car_wear(c0:vec3<f32>,p:vec3<f32>,world:vec3<f32>,original:vec3<f32>)->vec3<f32>{
 let face=normalize(cross(dpdx(world),dpdy(world)));let n=face*select(1.,-1.,dot(face,camera.eye.xyz-world)<0.);
 let fine=1.-smoothstep(.04,.25,length(fwidth(p)));let along=p.x*.83+p.z*1.07;let q=vec2(along,p.y);
 let m=wear_noise(q*1.6+vec2(3.1))*.65+mix(.5,wear_noise(q*4.3+vec2(7.7)),fine)*.35;
 var c=c0*((m-.5)*.08+1.);let s=wear_noise(vec2(along*9.,p.y*.7+along*.3));
 c=mix(c,vec3(.1,.095,.085),.09*(1.-abs(n.y))*fine*smoothstep(.5,.9,s)*(m+.5));
 let edge=(wear_noise(vec2(along*3.5,1.7))-.5)*.33;
 let g=(1.-smoothstep(0.,.55,p.y-edge))*(1.-smoothstep(.6,.95,n.y)*.7);
 c=mix(c,vec3(.15,.125,.09),g*.68*(m*.6+.7));
 let d=smoothstep(.6,.92,n.y)*smoothstep(.3,.8,mix(.55,wear_noise(p.xz*1.9+vec2(5.3)),fine));
 c=mix(c,vec3(.27,.24,.195),d*.1);
 let glass=dot(original,vec3(.3,.59,.11))<.04&&original.z>original.x*1.2;
 return select(mix(c0,c,weather.z),c0,glass);
}
fn coupe_shade(i:Output,front:bool,glass:bool)->vec4<f32>{
 let n=normalize(select(-i.normal,i.normal,front));let v=normalize(camera.eye.xyz-i.world);
 let uv=vec2(i.plate.x,1.-i.plate.y);let dx=dpdx(uv);let dy=dpdy(uv);var c=i.color;
 if(!glass&&i.plate.x>=0.){c*=textureSampleGrad(registration,registration_sampler,uv,dx,dy).rgb;}
 if(i.lit<-.5){c=vec3(.05,.05,.055);}
 let snow=smoothstep(.75,.95,n.y)*smoothstep(.1,.6,weather.y)*.6;c=mix(c,vec3(.8,.82,.86),snow);
 c*=mix(1.,.85,weather.x*smoothstep(.35,.9,n.y));
 c=car_wear(c,i.local,i.world,i.original_color);
 let cloud=source_cloud(i.world)*source_sun_visibility(i.world,n);let spec=select(.065*i.coat,.22,glass);let shine=select(68.,45.,glass);
 let lit=base_lambert(c,n,light.sun.xyz,light.radiance.xyz,base_hemi(n,light.sky.xyz,light.ground.xyz),cloud,1.)+base_phong_specular(n,v,light.sun.xyz,light.radiance.xyz,vec3(spec),shine,cloud)+c*max(i.lit,0.)*1.6
  +select(i.coat,1.,glass)*car_coat(c,n,v,CAR_LAMP,f32(i.car_area));
 var alpha=1.;if(glass){alpha=.7;if(round(i.finish)==8.){let grazing=pow(1.-abs(dot(n,v)),3.);alpha=.085+grazing*.26;}}
 return coupe_fog(vec4(lit,alpha),i.view_depth);
}
@fragment fn fs_opaque(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return coupe_shade(i,front,false);}
@fragment fn fs_glazing(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return coupe_shade(i,front,true);}
