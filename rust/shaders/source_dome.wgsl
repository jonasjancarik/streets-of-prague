// Actual source skyAt LOD0 sampling; canonical bank is complete before Ready.
// No fog, grading, alpha blending or depth writes; background alpha is1.
struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct DomeVertex {@builtin(position) clip:vec4<f32>,@location(0) ndc:vec2<f32>};
@vertex fn vs_main(@builtin(vertex_index) i:u32)->DomeVertex {
 let x=f32((i<<1u)&2u)*2.0-1.0;let y=f32(i&2u)*2.0-1.0;
 return DomeVertex(vec4<f32>(x,y,1.0,1.0),vec2<f32>(x,y));
}
@fragment fn fs_main(in:DomeVertex)->@location(0) vec4<f32> {
 let a=source_atmosphere;
 let view=a.inverse_projection[0]*in.ndc.x+a.inverse_projection[1]*in.ndc.y+a.inverse_projection[2]*0.5+a.inverse_projection[3];
 let direction=normalize(a.rotation[0].xyz*view.x+a.rotation[1].xyz*view.y+a.rotation[2].xyz*view.z);
 let sky=source_sky_at(direction,camera.eye.xz);
 // Paving, lawns and walls do not always meet. Seen steeply, the gap between
 // them is shaded soil and not the sky behind the world.
 return vec4(mix(sky.rgb,a.horizon.rgb*vec3(.055,.048,.04),smoothstep(.04,.12,-direction.y)),sky.a);
}
