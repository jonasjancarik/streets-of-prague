struct Output {@builtin(position) clip:vec4<f32>,@location(0) color:vec3<f32>};
@vertex fn vs_main(@location(0) position:vec3<f32>,@location(2) color:vec3<f32>)->Output{var out:Output;out.clip=vec4(position,1.);out.color=color;return out;}
@fragment fn fs_main(in:Output)->@location(0) vec4<f32>{return vec4(in.color,1.);}
