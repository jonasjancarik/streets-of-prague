// Source streetWallColor shopSign13 and exact original32-row RED letter mask.
@group(1) @binding(11) var sign_mask:texture_2d<f32>;
@group(1) @binding(12) var sign_sampler:sampler;
@fragment fn fs_shop_signs(input:Output)->@location(0) vec4<f32>{
 cut(input.world);let f=facade_at(input.facade);let b=bays(input.facade,f);let bay=f.z/b;
 let u=clamp((.5-fract(f.x/bay))*1.55+.5,.004,.996);
 let v=(31.-floor(input.detail.w)+fract(input.detail.w))/32.;
 let ink=textureSample(sign_mask,sign_sampler,vec2(u,v)).r;
 var wall=mix(input.color.rgb,vec3(.81,.72,.53),ink);
 wall=wall*(input.detail.y*mix(1.,.84,frame.parameters.x));
 let n=normalize(input.geometry_normal);let slope=(scan(f,input.detail).gb-vec2(.5))*(frame.parameters.y*.16);let tangent=vec3(n.z,0.,-n.x);
 let perturbed=normalize((n+tangent*slope.x)+cross(tangent,n)*slope.y);let nv=normalize((transforms.view*vec4(transforms.relief_normal*perturbed,0.)).xyz);let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*source_sun_visibility(input.world,nw)*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud)))*(wall*vec3(.3183098861837907));
 let indirect=(hemi*(wall*vec3(.3183098861837907)))*(input.sky*.7+.3);let rgba=max(vec4(direct+indirect+wall*source_lamp_light(input.world,nw,true),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
