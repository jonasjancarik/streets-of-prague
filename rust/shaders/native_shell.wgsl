// Native no-cache Source wall shell. Existing NativeWindow atlas/tables and
// clock snapshot; no local time, texture owner or frame packet.
@fragment fn fs_shell(input:Output)->@location(0) vec4<f32>{
 cut(input.world);let f=facade_at(input.facade);let b=bays(input.facade,f);
 let dx=dpdxCoarse(f);let dy=-dpdyCoarse(f);let dwx=dpdxCoarse(input.world);let dwy=-dpdyCoarse(input.world);
 let width=length(abs(dx.xy)+abs(dy.xy));
 // The Source base wall keeps its atlas while an optional close facade is
 // absent/preparing, including mapped shop fronts. Only genuine zero-bay
 // party walls and producer row masks stay bare; accepted close masks replace
 // these base triangles after their complete paid packet publishes.
 let modules=b>.5;
 var diffuse=input.color.rgb*(.77+.06*vnoise(f.xy*vec2(.9,.6)));
 if(modules){diffuse=module_at(input,f,b,dx,dy,false);}
 diffuse=grime(diffuse,f,width)*mix(1.,.84,frame.parameters.x);
 let n=normalize(input.geometry_normal);let nv=normalize((transforms.view*vec4(transforms.relief_normal*n,0.)).xyz);
 let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 var glow=vec3(0.);if(modules){glow=window_glow(input,f,b,diffuse,nw,dwx,dwy,dx.x,dy.x);}
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);
 let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*source_sun_visibility(input.world,nw)*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud)))*(diffuse*vec3(.3183098861837907));
 let indirect=(hemi*(diffuse*vec3(.3183098861837907)))*(input.sky*.7+.3);
 let rgba=max(vec4(direct+indirect+glow+diffuse*source_lamp_light(input.world,nw,true),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}
 return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
