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
 // Above one half the same stream is shop light: three bands by closing time.
 if(input.alpha>.51){
  let band=min(2.,floor((input.alpha-.5195)/.16));let near=clamp((input.alpha-.52-band*.16)/.14,0.,1.);
  let hour=select(light.sky_ref.w,light.sky_ref.w+24.,light.sky_ref.w<6.);
  let lit=step(hour,array(22.5,26.,31.)[u32(band)])*light.control.z;
  if !window_falloff {return vec4(vec3(1.,.74,.44)*1.1,near*near*.44*lit);}
  // Keep the paving visible behind the light. The falloff across the
  // window and its jambs arrives in the same channel as the closing band.
  return vec4(vec3(1.,.74,.45),near*near*.12*lit*(1.-window_ground(input.world).y));
 }
 return vec4(colour,max(input.alpha,0.));
}
