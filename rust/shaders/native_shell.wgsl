// buildings.ts bareWall. The coarse repair grid and the brickwork use
// independent course shifts. The scan is shared with the close facade.
fn facade_hash(p:vec2<f32>)->f32{
 var v=fract(p.xyx*.1031);v+=vec3(dot(v,v.yzx+vec3(33.33)));return fract((v.x+v.y)*v.z);
}
fn bare_wall(base:vec3<f32>,f:vec4<f32>,width:f32,grain:f32)->vec3<f32>{
 // A wall in one coat reflects as much as the fronts beside it: any darker, and it is black
 // on the shady side.
 var c=base*(1.03+.08*vnoise(f.xy*vec2(.9,.6)));
 if frame.parameters.y<=.5 || width>=.11{return c;}
 let near_weight=fade(width,.03,.105);
 let seed=fract(f.w)*97.;
 let course=floor(f.y/.9);
 let stretch=facade_hash(vec2(course,seed))*1.4+.6;
 let size=vec2(stretch*1.3,.9);
 let cell=f.xy/size+vec2(facade_hash(vec2(seed,course)),0.);
 let mended=step(.68,vnoise(floor(cell)*.61+vec2(seed)));
 let distances=min(fract(cell),vec2(1.)-fract(cell))*size;
 let edge=min(distances.x,distances.y)+grain*.25;
 let seam=(1.-smoothstep(.004,width*.8+.008,edge))*mended;
 c*=1.+grain*mix(2.2,.9,mended)*near_weight;
 c=mix(c,luma(c)*vec3(1.05,1.06,1.08),mended*.45*near_weight)*(1.-seam*.12*near_weight);
 let bare=vnoise(f.xy*vec2(1.1,1.5)+vec2(seed+7.))+grain*2.5;
 let aa=width*1.2+.002;
 let at=mix(.8,1.2,smoothstep(.5,1.8,f.y));
 let shown=smoothstep(at-aa,at+aa,bare)*near_weight;
 let rim=smoothstep(at-.04,at-aa,bare)*(1.-shown)*near_weight;
 let brick_size=vec2(.29,.077);
 var q=f.xy/brick_size;
 q.x+=step(1.,modulo(floor(q.y),2.))*.5;
 let edges=min(fract(q),vec2(1.)-fract(q))*brick_size;
 let joint=1.-smoothstep(.004,width*.7+.008,min(edges.x,edges.y));
 let brick=mix(vec3(.37,.19,.12),vec3(.44,.27,.17),facade_hash(floor(q)))*(grain*1.6+1.);
 return mix(c*(1.-rim*.3),mix(brick,vec3(.40,.38,.34),joint),shown);
}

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
 let overhead=(u32(frame.parameters.z)&4u)!=0u;
 var diffuse=input.color.rgb;
 var n=normalize(input.geometry_normal);
 if(modules){diffuse=module_at(input,f,b,dx,dy,false);}
 else if(!overhead){
  var texel=vec3(.5);
  if frame.parameters.y>.5 && (width<.11 || abs(n.y)<.15){
   texel=textureSampleGrad(plaster,plaster_sampler,f.xy*.5,dx.xy*.5,dy.xy*.5).rgb;
   if abs(n.y)<.15 {
    let slope=(texel.gb-vec2(.5))*.2;
    let tangent=vec3(n.z,0.,-n.x);
    n=normalize(n+tangent*slope.x+cross(tangent,n)*slope.y);
   }
  }
  diffuse=bare_wall(diffuse,f,width,texel.r-.5);
 }
 // Rain wets the whole wall, and what splashes up from the pavement soaks its foot.
 if(overhead){
  diffuse*=mix(1.,.84,frame.parameters.x)*mix(.68,1.,smoothstep(0.,1.4,f.y));
 }else{
  diffuse=grime(diffuse,f,width)*mix(1.,.84-.26*(1.-smoothstep(.08+.05*sin(f.x*2.3),.4+.07*sin(f.x*3.7)+.04*sin(f.x*9.1),f.y)),frame.parameters.x);
 }
 let nv=normalize((transforms.view*vec4(transforms.relief_normal*n,0.)).xyz);
 let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 var glow=vec3(0.);
 if(modules){
  if(overhead){
   // A few pixels per window. Keep the atlas and occupied rooms, skip
   // parallax interiors, reflected shop strips and individual glass normals.
   if(light.control.w>.005){
    let st=storey(f);let ground=f.y<st.x;
    let cell=floor(vec2(f.x/f.z*b,(f.y-st.x)/st.y));
    glow=window_lamp(f,cell,ground)*glass_part(diffuse,input.color.rgb,ground)*.35;
   }
  }else{
   let wall=diffuse;
   diffuse=window_behind(input,f,b,wall,width);
   glow=window_glow(input,f,b,wall,nw,dwx,dwy,dx.x,dy.x);
  }
 }
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);
 let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*source_sun_visibility(input.world,nw)*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud)))*(diffuse*vec3(.3183098861837907));
 let indirect=(hemi*(diffuse*vec3(.3183098861837907)))*(input.sky*.7+.3);
 let rgba=max(vec4(direct+indirect+glow+diffuse*source_lamp_light(input.world,nw,true),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}
 return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
