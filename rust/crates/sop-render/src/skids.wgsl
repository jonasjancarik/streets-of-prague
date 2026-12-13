struct SkidFrame { view:mat4x4<f32>, tint:vec4<f32>, control:vec4<f32> };
@group(1) @binding(1) var<uniform> skid_frame: SkidFrame;
struct SkidOut {
 @builtin(position) clip:vec4<f32>,
 @location(0) alpha:f32,
 @location(1) across:f32,
 @location(2) depth:f32,
};
@vertex fn vs_skid(@builtin(vertex_index) v:u32,
 @location(0) a:vec3<f32>, @location(1) b:vec3<f32>,
 @location(2) c:vec3<f32>, @location(3) d:vec3<f32>,
 @location(4) mark:vec3<f32>)->SkidOut {
 let index=array<u32,6>(0u,1u,2u,2u,1u,3u)[v];
 let p=vec4(array<vec3<f32>,4>(a,b,c,d)[index],1.);
 var o:SkidOut;
 o.clip=camera.view_projection*p;
 o.depth=-(skid_frame.view*p).z;
 o.across=select(-1.,1.,index%2u==1u);
 o.alpha=select(mark.y,mark.z,index>=2u)*(1.-smoothstep(18.,60.,skid_frame.control.z-mark.x));
 return o;
}
@fragment fn fs_skid(i:SkidOut)->@location(0) vec4<f32>{
 var fog=0.;
 if source_atmosphere.fog_control.z>=0.5 {
   fog=smoothstep(source_atmosphere.fog_control.x,source_atmosphere.fog_control.y,i.depth);
 }
 let u2=i.across*i.across;
 let alpha=i.alpha*(1.-u2*u2)*(1.-fog);
 if alpha<.004 {discard;}
 return vec4(0.,0.,0.,alpha);
}
