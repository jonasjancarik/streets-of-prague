// Actual Source streetWallColor shopPaint11/canvas12; shared actual BARE.
@fragment fn fs_paint(input:Output)->@location(0) vec4<f32>{
 cut(input.world);let f=facade_at(input.facade);let kind=floor(input.detail.z+.5);
 var wall=input.color.rgb;
 if(kind==11.&&abs(input.detail.w-7.)<.5){wall=mix(wall,vec3(.20,.15,.11),frame.parameters.w);}
 wall=wall*(input.detail.y*mix(1.,.84,frame.parameters.x));
 let n=normalize(input.geometry_normal);let slope=(scan(f,input.detail).gb-vec2(.5))*(frame.parameters.y*.16);let tangent=vec3(n.z,0.,-n.x);
 let perturbed=normalize((n+tangent*slope.x)+cross(tangent,n)*slope.y);let nv=normalize((transforms.view*vec4(transforms.relief_normal*perturbed,0.)).xyz);let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*source_sun_visibility(input.world,nw)*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud)))*(wall*vec3(.3183098861837907));
 let indirect=(hemi*(wall*vec3(.3183098861837907)))*(input.sky*.7+.3);var relief=vec2(1.);if(input.detail.x>=999.5){let code=relief_code(input.detail.x-1000.);let cell=relief_cell(f);let dx=dpdxCoarse(f);let dy=dpdyCoarse(f);relief=relief_light(u32(code.x+.5),vec3(cell.xy,-100.),cell.z,sun_way(),code.y,length(abs(dx.xy)+abs(dy.xy)));}
 let rgba=max(vec4(direct*relief.x+indirect*relief.y+wall*source_lamp_light(input.world,nw,true),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
