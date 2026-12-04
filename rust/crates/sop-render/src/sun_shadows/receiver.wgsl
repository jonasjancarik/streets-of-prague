struct SourceSunShadow{matrix:mat4x4<f32>,control:vec4<f32>};
@group(3) @binding(12) var<uniform> source_sun_shadow:SourceSunShadow;
@group(3) @binding(13) var source_sun_depth:texture_depth_2d;
@group(3) @binding(14) var source_sun_sampler:sampler_comparison;
fn source_sun_visibility(world:vec3<f32>,normal:vec3<f32>)->f32{
 if(source_sun_shadow.control.w<.5){return 1.;}
 let p=source_sun_shadow.matrix*vec4(world+normal*source_sun_shadow.control.y,1.);
 let uv=vec2(p.x*.5+.5,.5-p.y*.5);let z=p.z+source_sun_shadow.control.x;
 if(any(uv<vec2(0.))||any(uv>vec2(1.))||z<0.||z>1.){return 1.;}
 let d=source_sun_shadow.control.z;
 return (textureSampleCompareLevel(source_sun_depth,source_sun_sampler,uv,z)+textureSampleCompareLevel(source_sun_depth,source_sun_sampler,uv+vec2(-d,-d),z)+textureSampleCompareLevel(source_sun_depth,source_sun_sampler,uv+vec2(d,-d),z)+textureSampleCompareLevel(source_sun_depth,source_sun_sampler,uv+vec2(-d,d),z)+textureSampleCompareLevel(source_sun_depth,source_sun_sampler,uv+vec2(d,d),z))*.2;
}
