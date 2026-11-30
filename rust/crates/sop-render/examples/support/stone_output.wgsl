struct Grade {control:vec4<f32>,shadow:vec4<f32>,light:vec4<f32>};
@group(0) @binding(0) var hdr:texture_2d<f32>;
@group(0) @binding(1) var<uniform> grade:Grade;
@vertex fn vs_output(@builtin(vertex_index) id:u32)->@builtin(position) vec4<f32>{
 let p=array<vec2<f32>,3>(vec2(-1.,-1.),vec2(3.,-1.),vec2(-1.,3.));return vec4(p[id],0.,1.);
}
@fragment fn fs_output(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32>{
 return source_render_output(textureLoad(hdr,vec2<i32>(p.xy),0),grade.control.x,grade.shadow.rgb,grade.light.rgb,grade.shadow.w,grade.light.w,grade.control.y>.5);
}
