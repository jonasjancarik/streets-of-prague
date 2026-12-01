// Native render-only conforming decal. Source black vertex-alpha Basic material,
// cut/fog and polygonOffset(-2,-2); source XY/alpha was preserved by cold clipping.
struct FootShadeOutput {
 @builtin(position) clip:vec4<f32>,
 @location(0) world:vec3<f32>,
 @location(1) view_position:vec3<f32>,
 @location(2) alpha:f32,
};
@vertex fn vs_foot_shade(@location(0) position:vec3<f32>,@location(1) alpha:f32)->FootShadeOutput {
 var out:FootShadeOutput;
 out.world=(transforms.model*vec4(position,1.)).xyz;
 out.view_position=(transforms.view*vec4(out.world,1.)).xyz;
 out.clip=transforms.projection*vec4(out.view_position,1.);
 out.alpha=alpha;
 return out;
}
@fragment fn fs_foot_shade(input:FootShadeOutput)->@location(0) vec4<f32> {
 if(input.world.y>frame.cut.y&&distance(input.world.xz,frame.cut.xz)<frame.cut.w){discard;}
 var colour=vec3(0.);
 if(atmosphere.fog_control.z>.5){colour=mix(colour,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z));}
 return vec4(colour,input.alpha);
}
