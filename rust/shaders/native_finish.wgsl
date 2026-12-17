// Actual Source7/10/14/16 opaque Lambert; same native Window glow/reflection.
@fragment fn fs_finish(input:Output)->@location(0) vec4<f32>{
 cut(input.world);let f=facade_at(input.facade);let b=bays(input.facade,f);let kind=floor(input.detail.z+.5);
 let dx=dpdxCoarse(f);let dy=-dpdyCoarse(f);let dwx=dpdxCoarse(input.world);let dwy=-dpdyCoarse(input.world);
 var diffuse=vec3(.022,.032,.040);
 if(kind==10.){
  diffuse=input.color.rgb*.79;
  if((u32(frame.parameters.z)&2u)==0u){diffuse=mix(diffuse,grime(diffuse,f,length(abs(dx.xy)+abs(dy.xy))),mix(.90,.40,smoothstep(.2,1.6,f.y)));
   diffuse=wall_tags(diffuse,f,input.world,dx.xy,dy.xy,0.);
  }
 }else if(kind==14.){diffuse=mix(vec3(luma(input.color.rgb)),vec3(.66,.65,.60),.55);}
 else if(kind==16.){diffuse=select(vec3(.046,.070,.083),vec3(.16,.21,.24),floor(input.detail.x+.5)==125.);}
 diffuse=diffuse*(input.detail.y*mix(1.,.84,frame.parameters.x));
 let n=normalize(input.geometry_normal);let slope=(scan(f,input.detail).gb-vec2(.5))*(frame.parameters.y*.16);let tangent=vec3(n.z,0.,-n.x);
 let perturbed=normalize((n+tangent*slope.x)+cross(tangent,n)*slope.y);let nv=normalize((transforms.view*vec4(transforms.relief_normal*perturbed,0.)).xyz);let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 var glow=vec3(0.);if(kind==7.||kind==16.){
  let view=normalize(camera.eye.xyz-input.world);let ray=reflect(-view,n);let style=floor(f.w);let zone=select(select(select(1.,3.,style==4.),2.,style==3.),0.,style==1.);
  let height=.806*(1.-ray.y/max(length(ray.xz),.001)/.7);var street=vec4(0.);if((u32(frame.parameters.z)&2u)==0u){street=textureSampleLevel(strips,strip_sampler,vec2(atan2(ray.z,ray.x)/6.283185307179586+.5,1.-(zone+clamp(height,.01,.99))/7.),1.5);}
  let fresnel=pow(1.-abs(dot(view,n)),4.)*.48+.10;let reflection=street.rgb*street.a*fresnel*(1.-smoothstep(.42,.77,ray.y))*(1.-light.control.w*.8);
  glow=window_glow(input,f,b,diffuse,nw,dwx,dwy,dx.x,dy.x)*.72+reflection;
 }
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=(vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*source_sun_visibility(input.world,nw)*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud))))*(diffuse*vec3(.3183098861837907));
 let indirect=(hemi*(diffuse*vec3(.3183098861837907)))*(input.sky*.7+.3);let rgba=max(vec4(direct+indirect+glow+diffuse*source_lamp_light(input.world,nw,true),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
