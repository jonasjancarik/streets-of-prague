struct AirPose{model:mat4x4<f32>,normal:mat4x4<f32>,wear:vec4<f32>,material:vec4<f32>,specular:vec4<f32>,paint:vec4<f32>};
@group(1)@binding(0)var<storage,read> air:array<AirPose>;
struct AirOut{
 @builtin(position)clip:vec4<f32>,@location(0)n:vec3<f32>,@location(1)c:vec3<f32>,
 @location(2)world:vec3<f32>,@location(3)local:vec3<f32>,@location(4)local_n:vec3<f32>,
 @location(5)depth:f32,@location(6)alpha:f32,@location(7)@interpolate(flat)row:u32,
};
@vertex fn vs_air(@location(0)p:vec3<f32>,@location(1)n:vec3<f32>,@location(2)c:vec3<f32>,@location(3)alpha:f32,@location(4)part:f32,@location(5)paint:f32,@builtin(instance_index)i:u32)->AirOut{
 let pose=air[i];let world=pose.model*vec4(p,1.);var o:AirOut;
 o.clip=camera.view_projection*world;o.world=world.xyz;o.n=(pose.normal*vec4(n,0.)).xyz;
 o.local=p;o.local_n=n;o.c=select(c,pose.paint.xyz,pose.paint.w>.5);o.depth=o.clip.w;o.alpha=alpha*pose.material.w;o.row=i;return o;
}
fn air_wear(c0:vec3<f32>,p:vec3<f32>,n:vec3<f32>,fine:f32,k:vec4<f32>,mottle:f32)->vec3<f32>{
 let along=p.x*.83+p.z*1.07;let q=vec2(along,p.y);
 let m=tram_noise(q*1.6+3.1)*.65+mix(.5,tram_noise(q*4.3+7.7),fine)*.35;
 var c=c0*(1.+mottle*(m-.5)*2.);
 let s=tram_noise(vec2(along*9.,p.y*.7+along*.3));
 c=mix(c,vec3(.1,.095,.085),k.z*.6*(1.-abs(n.y))*fine*smoothstep(.5,.9,s)*(.5+m));
 let edge=(tram_noise(vec2(along*3.5,1.7))-.5)*k.x*.6;
 let g=(1.-smoothstep(0.,max(k.x,.001),p.y-edge))*(1.-.7*smoothstep(.6,.95,n.y));
 c=mix(c,vec3(.15,.125,.09),g*k.y*.85*(.7+.6*m));
 let d=smoothstep(.6,.92,n.y)*smoothstep(.3,.8,mix(.55,tram_noise(p.xz*1.9+5.3),fine));
 return mix(c0,(mix(c,vec3(.27,.24,.195),d*k.w*.5)),select(1.,0.,light.sun.w>.5));
}
@fragment fn fs_air(i:AirOut,@builtin(front_facing)front:bool)->@location(0)vec4<f32>{
 let material=air[i.row];var n=normalize(i.n);if !front{n=-n;}
 var c=i.c;let fine=1.-smoothstep(.04,.25,length(fwidth(i.local)));
 let face=transport_face(i.world,n);
 if material.material.y>.5{c=air_wear(c,i.local,face,fine,material.wear,material.material.z);}
 var colour=c;
 if material.material.x<.5{colour=source_lambert(c,n,i.world);}
 if material.specular.w>0.{
  colour+=base_phong_specular(n,normalize(camera.eye.xyz-i.world),light.sun.xyz,light.radiance.xyz,material.specular.xyz,material.specular.w,source_cloud(i.world));
 }
 return source_apply_fog(vec4(colour,i.alpha),i.depth);
}
