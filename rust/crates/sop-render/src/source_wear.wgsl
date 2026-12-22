// Source wear.ts / webgpu/wear.ts CAR_WEAR, shared by genuine car families.
// Whether the surface is a window, from the mesh's own colour: no paint, dust or
// snow has touched it yet. Glass is 0x1e2830 and its like in every vehicle.
var<private> car_pane:bool=false;
// How much of the paint dirt and dust hide: they are dull and never metallic.
var<private> car_soil:f32=0.;
fn source_car_wear_hash(p:vec2<f32>)->f32{var q=fract(vec3(p.x,p.y,p.x)*.1031);q+=vec3(dot(q,q.yzx+vec3(33.33)));return fract((q.x+q.y)*q.z);}
fn source_car_wear_noise(p:vec2<f32>)->f32{let i=floor(p);let t=p-i;let u=t*t*(t*(-2.)+vec2(3.));return mix(mix(source_car_wear_hash(i),source_car_wear_hash(i+vec2(1.,0.)),u.x),mix(source_car_wear_hash(i+vec2(0.,1.)),source_car_wear_hash(i+vec2(1.)),u.x),u.y);}
fn source_car_wear(c0:vec3<f32>,p:vec3<f32>,world:vec3<f32>,original:vec3<f32>,fallback_normal:vec3<f32>,amount:f32)->vec3<f32>{
 car_pane=dot(original,vec3(.3,.59,.11))<.06&&original.z>original.x*1.45&&original.y>original.z*.64;
 // Close fragments at large map coordinates can have identical f32 world
 // derivatives. Normalize only a genuine finite geometric normal; otherwise
 // use this material's existing shading normal, with the same camera side.
 let geometric=cross(dpdx(world),dpdy(world));let length2=dot(geometric,geometric);
 var face=fallback_normal;
 if length2>0. && length2<=bitcast<f32>(0x7f7fffffu){face=normalize(geometric);}
 let n=face*select(1.,-1.,dot(face,camera.eye.xyz-world)<0.);
 let fine=1.-smoothstep(.04,.25,length(fwidth(p)));let along=p.x*.83+p.z*1.07;let q=vec2(along,p.y);
 let m=source_car_wear_noise(q*1.6+vec2(3.1))*.65+mix(.5,source_car_wear_noise(q*4.3+vec2(7.7)),fine)*.35;
 var c=c0*((m-.5)*.08+1.);let s=source_car_wear_noise(vec2(along*9.,p.y*.7+along*.3));
 c=mix(c,vec3(.1,.095,.085),.09*(1.-abs(n.y))*fine*smoothstep(.5,.9,s)*(m+.5));
 let edge=(source_car_wear_noise(vec2(along*3.5,1.7))-.5)*.33;
 let g=(1.-smoothstep(0.,.55,p.y-edge))*(1.-smoothstep(.6,.95,n.y)*.7);
 c=mix(c,vec3(.15,.125,.09),g*.68*(m*.6+.7));
 let d=smoothstep(.6,.92,n.y)*smoothstep(.3,.8,mix(.55,source_car_wear_noise(p.xz*1.9+vec2(5.3)),fine));
 c=mix(c,vec3(.27,.24,.195),d*.1);
 car_soil=select(clamp(g*.68*(m*.6+.7)+d*.1,0.,1.)*amount*select(1.,0.,light.sun.w>.5),0.,car_pane);
 let glass=dot(original,vec3(.3,.59,.11))<.04&&original.z>original.x*1.2;
 return select(mix(c0,c,amount*select(1.,0.,light.sun.w>.5)),c0,glass);
}
