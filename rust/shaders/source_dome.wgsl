// Actual source skyAt LOD0 sampling; canonical bank is complete before Ready.
// No fog, grading, alpha blending or depth writes; background alpha is1.
struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct DomeVertex {@builtin(position) clip:vec4<f32>,@location(0) ndc:vec2<f32>};
@vertex fn vs_main(@builtin(vertex_index) i:u32)->DomeVertex {
 let x=f32((i<<1u)&2u)*2.0-1.0;let y=f32(i&2u)*2.0-1.0;
 return DomeVertex(vec4<f32>(x,y,1.0,1.0),vec2<f32>(x,y));
}
fn dome_noise(p:vec2<f32>)->f32 {return textureSampleLevel(source_noise,cloud_sampler,sky_noise_uv(p),0.0).r;}
fn dome_bank(point:vec2<f32>,view:vec2<f32>)->vec4<f32> {return textureSampleLevel(cloud_bank,dfg_sampler,sky_bank_uv(point,view),0.0);}
@fragment fn fs_main(in:DomeVertex)->@location(0) vec4<f32> {
 let a=source_atmosphere;
 let view=a.inverse_projection[0]*in.ndc.x+a.inverse_projection[1]*in.ndc.y+a.inverse_projection[2]*0.5+a.inverse_projection[3];
 let direction=normalize(a.rotation[0].xyz*view.x+a.rotation[1].xyz*view.y+a.rotation[2].xyz*view.z);
 let d=normalize(direction);let elevation=max(d.y,0.04);
 let deck_at=camera.eye.xz+d.xz*(1800.0/elevation)+light.cloud.xy*(2400.0*0.6);
 let p=deck_at/1900.0;let q=deck_at/580.0;
 let noise=vec4<f32>(dome_noise(p),dome_noise(p*2.03+vec2<f32>(11.7)),dome_noise(q),dome_noise(q*2.03+vec2<f32>(11.7)));
 var bank_a=vec4<f32>(0.0);var bank_b=vec4<f32>(0.0);var bank_c=vec4<f32>(0.0);var bank_d=vec4<f32>(0.0);var cloud=vec3<f32>(0.0);
 if a.air.x>0.005 && d.y>0.02 {
  let origin=sky_origin(camera.eye.xz,a.shade.xyz,light.cloud.xy);let along=sky_along(d);let point=sky_point(origin,along);let angles=sky_angles(d);let views=sky_views(angles.x,angles.y);
  bank_a=dome_bank(point,views.xz);bank_b=dome_bank(point,views.yz);bank_c=dome_bank(point,views.xw);bank_d=dome_bank(point,views.yw);
  let at_cloud=origin+along*1100.0;
  cloud=vec3<f32>(textureSampleLevel(clouds,cloud_sampler,at_cloud*4.7+vec2<f32>(0.17,0.29),0.0).r,textureSampleLevel(clouds,cloud_sampler,at_cloud*13.2,0.0).r,0.0);
 }
 let u=SourceDome(a.zenith.rgb,a.horizon.rgb,a.lit.rgb,a.base.rgb,a.disc.rgb,a.glow.rgb,a.dusk.rgb,a.sun,a.shade,a.air);
 let samples=SourceSkySamples(noise,bank_a,bank_b,bank_c,bank_d,cloud,true);
 return sky_compose(direction,u,samples);
}
