// Actual Source7/10/14/16 opaque Lambert; same native Window glow/reflection.
// The window behind an authored block's glass. Detail x is 300 + twice the relief
// list + the place across the opening, w twice the household + the height in it.
fn behind_glass(input:Output,f:vec4<f32>,width:f32)->Pane{
 let household=floor(input.detail.w*.5+.001);let u=clamp(relief_modulo(input.detail.x,2.),0.,1.);let v=clamp((input.detail.w-household*2.)/.98,0.,1.);
 var size=vec2(1.15,2.05);let list=u32(floor((input.detail.x-300.)*.5));
 if(list>0u){let open=relief_opening(list,relief_cell(f).z);if(open.z>open.x){size=open.zw-open.xy;}}
 let n=normalize(input.geometry_normal);let along=vec3(n.z,0.,-n.x);let eye=normalize(camera.eye.xyz-input.world);
 return household_pane(household,vec2(u,v),size,vec3(-dot(eye,along),-eye.y,dot(eye,n)),select(-1.,1.,dot(sun_way(),along)>0.),width);
}
@fragment fn fs_finish(input:Output)->@location(0) vec4<f32>{
 cut(input.world);let f=facade_at(input.facade);let b=bays(input.facade,f);let kind=floor(input.detail.z+.5);
 let dx=dpdxCoarse(f);let dy=-dpdyCoarse(f);let dwx=dpdxCoarse(input.world);let dwy=-dpdyCoarse(input.world);
 var diffuse=vec3(.022,.032,.040);var pane=Pane(vec3(0.),0.,0.);
 if(kind==10.){
  diffuse=input.color.rgb*.79;
  if((u32(frame.parameters.z)&2u)==0u){diffuse=mix(diffuse,grime(diffuse,f,length(abs(dx.xy)+abs(dy.xy))),mix(.90,.40,smoothstep(.2,1.6,f.y)));
   diffuse=wall_tags(diffuse,f,input.world,dx.xy,dy.xy,0.);
  }
 }else if(kind==14.){diffuse=mix(vec3(luma(input.color.rgb)),vec3(.66,.65,.60),.55);}
 else if(input.detail.x>=299.5){pane=behind_glass(input,f,length(abs(dx.xy)+abs(dy.xy)));diffuse=pane.color;}
 else if(kind==16.){diffuse=select(vec3(.046,.070,.083),vec3(.16,.21,.24),floor(input.detail.x+.5)==125.);}
 diffuse=diffuse*(input.detail.y*mix(1.,.84,frame.parameters.x));
 let n=normalize(input.geometry_normal);let slope=(scan(f,input.detail).gb-vec2(.5))*(frame.parameters.y*.16);let tangent=vec3(n.z,0.,-n.x);
 let perturbed=normalize((n+tangent*slope.x)+cross(tangent,n)*slope.y);let nv=normalize((transforms.view*vec4(transforms.relief_normal*perturbed,0.)).xyz);let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 var glow=vec3(0.);if(kind==7.||kind==16.){
  glow=window_glow(input,f,b,select(diffuse,vec3(.022,.032,.040),input.detail.x>=299.5),nw,dwx,dwy,dx.x,dy.x);
  if(input.detail.x>=299.5){
   // Curtains take the lamplight behind them; an open window has no reflection.
   let day=1.-smoothstep(.01,.12,light.control.w);
   glow=glow*mix(vec3(1.),vec3(.92,.80,.62),pane.cloth*(1.-day))*(1.-pane.open_air*day*.94);
  }
 }
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=(vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*source_sun_visibility(input.world,nw)*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud))))*(diffuse*vec3(.3183098861837907));
 let indirect=(hemi*(diffuse*vec3(.3183098861837907)))*(input.sky*.7+.3);var relief=vec2(1.);if(input.detail.x>=301.5){let cell=relief_cell(f);let n0=normalize(input.geometry_normal);relief=relief_light(u32(floor((input.detail.x-300.)*.5)),vec3(cell.xy,-100.),cell.z,sun_way(),atan2(n0.x,n0.z),length(abs(dx.xy)+abs(dy.xy)));}
 let rgba=max(vec4(direct*relief.x+indirect*relief.y+glow+diffuse*source_lamp_light(input.world,nw,true),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
