@fragment fn fs_windows(input:Output)->@location(0) vec4<f32>{
 cut(input.world);let f=facade_at(input.facade);let b=bays(input.facade,f);let kind=floor(input.detail.z+.5);
 let dx=dpdxCoarse(f);let dy=-dpdyCoarse(f);let dwx=dpdxCoarse(input.world);let dwy=-dpdyCoarse(input.world);
 var diffuse=module_at(input,f,b,dx,dy,true);if(kind==1.&&f.y<storey(f).x){diffuse=cloth_at(diffuse,input,f,b);}
 diffuse=diffuse*(input.detail.y*mix(1.,.84,frame.parameters.x));
 let n=normalize(input.geometry_normal);let slope=(scan(f,input.detail).gb-vec2(.5))*(frame.parameters.y*.16);let tangent=vec3(n.z,0.,-n.x);
 let perturbed=normalize((n+tangent*slope.x)+cross(tangent,n)*slope.y);let nv=normalize((transforms.view*vec4(transforms.relief_normal*perturbed,0.)).xyz);let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 let wall=diffuse;diffuse=window_behind(input,f,b,wall,length(abs(dx.xy)+abs(dy.xy)));
 var glow=vec3(0.);if(kind==1.){
  glow=window_glow(input,f,b,wall,nw,dwx,dwy,dx.x,dy.x);
 }
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=(vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud))))*(diffuse*vec3(.3183098861837907));
 let indirect=(hemi*(diffuse*vec3(.3183098861837907)))*(input.sky*.7+.3);let rgba=max(vec4(direct+indirect+glow+diffuse*source_lamp_light(input.world,nw,true),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
