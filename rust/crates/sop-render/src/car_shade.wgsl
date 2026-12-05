// Source car.ts UNDER / webgpu/soft.ts; not a light-map or collision shadow.
struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
@group(1) @binding(0) var<uniform> cut:vec4<f32>;
struct SharedLight{sun:vec4<f32>,radiance:vec4<f32>,sky:vec4<f32>,ground:vec4<f32>,sky_ref:vec4<f32>,street_ref:vec4<f32>,cloud:vec4<f32>,control:vec4<f32>};
@group(3) @binding(0) var<uniform> light:SharedLight;
struct Out{@builtin(position)clip:vec4<f32>,@location(0)world:vec3<f32>,@location(1)alpha:f32};
@vertex fn vs_main(@location(0)p:vec3<f32>,@location(1)a:f32,@location(2)m0:vec4<f32>,@location(3)m1:vec4<f32>,@location(4)m2:vec4<f32>,@location(5)m3:vec4<f32>)->Out{var o:Out;let w=mat4x4(m0,m1,m2,m3)*vec4(p,1.);o.world=w.xyz;o.clip=camera.view_projection*w;o.alpha=a;return o;}
@fragment fn fs_main(i:Out)->@location(0)vec4<f32>{if distance(i.world.xz,cut.xy)<cut.z{discard;}let c=pow((vec3(.08,.07,.06)+.055)/1.055,vec3(2.4))/max(abs(light.control.x),.001);return vec4(c,i.alpha*i.alpha*.5);}
