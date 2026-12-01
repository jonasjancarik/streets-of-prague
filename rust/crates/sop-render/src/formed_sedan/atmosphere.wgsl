// Same existing SourceScene group3 ABI, no new world layout or fog policy.
struct SharedAtmosphere {
 zenith:vec4<f32>,horizon:vec4<f32>,lit:vec4<f32>,base:vec4<f32>,disc:vec4<f32>,glow:vec4<f32>,dusk:vec4<f32>,
 sun:vec4<f32>,shade:vec4<f32>,air:vec4<f32>,fog_color:vec4<f32>,fog_control:vec4<f32>,
 inverse_projection:mat4x4<f32>,rotation:array<vec4<f32>,3>,
};
@group(3) @binding(5) var<uniform> source_atmosphere:SharedAtmosphere;
fn formed_fog(c:vec4<f32>,depth:f32)->vec4<f32>{
 if source_atmosphere.fog_control.z<0.5{return c;}
 return vec4(mix(c.rgb,source_atmosphere.fog_color.rgb,smoothstep(source_atmosphere.fog_control.x,source_atmosphere.fog_control.y,depth)),c.a);
}
