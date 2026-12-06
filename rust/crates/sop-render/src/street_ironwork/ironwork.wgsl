// Source StreetIronwork's Standard metal: photographed cast lids and grates.
struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct Frame{eye_wet:vec4<f32>,surface:vec4<f32>,pad:vec4<f32>};
@group(1) @binding(0) var<uniform> frame:Frame;
@group(1) @binding(1) var base_picture:texture_2d<f32>;
@group(1) @binding(2) var normal_picture:texture_2d<f32>;
@group(1) @binding(3) var picture_sampler:sampler;
struct Out{@builtin(position) clip:vec4<f32>,@location(0) world:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) uv:vec2<f32>,@location(3) depth:f32};
@vertex fn vs_main(@location(0) p:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) uv:vec2<f32>,@location(3) a:vec4<f32>,@location(4) b:vec4<f32>,@location(5) c:vec4<f32>,@location(6) d:vec4<f32>)->Out{let model=mat4x4(a,b,c,d);var o:Out;o.world=(model*vec4(p,1.)).xyz;o.normal=normalize((model*vec4(normal,0.)).xyz);o.uv=uv;o.clip=camera.view_projection*vec4(o.world,1.);o.depth=o.clip.w;return o;}
@fragment fn fs_main(i:Out,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 let du=dpdx(i.uv);let dv=dpdy(i.uv);let colour=textureSampleGrad(base_picture,picture_sampler,i.uv,du,dv).rgb;let map=textureSampleGrad(normal_picture,picture_sampler,i.uv,du,dv).xyz*2.-vec3(1.);let n=tangent_normal(i.normal,dpdx(i.world),dpdy(i.world),du,dv,map,front);
 // Same view-space geometric normal used by Three Standard roughness.
 let m=camera.view_projection;let right=normalize(vec3(m[0][0],m[1][0],m[2][0]));let up=normalize(vec3(m[0][1],m[1][1],m[2][1]));let geometry=normalize(i.normal);let vn=vec3(dot(right,geometry),dot(up,geometry),dot(normalize(cross(right,up)),geometry));let rough=material_roughness(.77-frame.eye_wet.w*.38,dpdx(vn),dpdy(vn));
 let v=normalize(camera.eye.xyz-i.world);let metallic=.18;let dielectric=vec3(.04);let f0=mix(dielectric,colour,metallic);let diffuse=colour*(1.-metallic);let fab=textureSampleLevel(dfg,dfg_sampler,vec2(rough,clamp(dot(n,v),0.,1.)),0.).rg;let ss=source_single_scatter(fab,dielectric,1.);let ms=source_multi_scatter(fab,dielectric,1.);let radiance=light.radiance.xyz*source_cloud(i.world)*source_sun_visibility(i.world,n);
 let result=source_direct_diffuse(n,v,light.sun.xyz,radiance,diffuse,dielectric,1.)+source_direct_specular(n,light.sun.xyz,radiance,ggx_brdf(f0,rough,n,v,light.sun.xyz),source_direct_compensation(fab,f0))+source_indirect_diffuse(base_hemi(n,light.sky.xyz,light.ground.xyz),diffuse,ss,ms)+colour*source_lamp_light(i.world,n,false);
 return source_apply_fog(vec4(max(result,vec3(0.)),1.),i.depth);
}
