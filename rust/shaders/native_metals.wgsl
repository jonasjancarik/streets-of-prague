// Actual Source streetWallColor kinds6/8/15, with shared Window wet/CloseRelief.
@fragment fn fs_metals(input:Output)->@location(0) vec4<f32>{
 cut(input.world);let f=facade_at(input.facade);let kind=floor(input.detail.z+.5);
 var wall=vec3(.131,.102,.064);if(kind==8.){wall=vec3(.031,.034,.033);}else if(kind==15.){wall=vec3(.66,.69,.68);}
 // Close to, thick paint on iron with rust at the joints and low down, zinc in dull
 // spangles streaked by rain, and bronze browned where no hand polishes it.
 let q=vec2(f.x+input.detail.w,f.y);let qx=dpdxCoarse(q);let qy=dpdyCoarse(q);let near=fade(length(abs(qx)+abs(qy)),.006,.03);
 var dent=vec2(0.);var rough=.7;
 if(near>0.){
  let s=wall_scan(METAL,q,qx,qy);dent=s.slope*near;let house=vnoise(vec2(fract(f.w)*3277.,3.));
  if(kind==8.){let rust=smoothstep(.62,.95,s.last*.8+(1.-smoothstep(0.,.8,f.y))*.18+(1.-input.detail.y)*.25)*near*mix(.25,.95,house);wall=mix(wall*mix(1.,s.tone,.6),vec3(.150,.062,.026)*mix(1.,s.tone,1.6),rust);rough=mix(.45,.95,rust);}
  else if(kind==15.){let run=smoothstep(.45,.85,vnoise(vec2(q.x*47.,q.y*.9))*.65+vnoise(vec2(q.x*160.,q.y*2.3))*.35);wall=wall*mix(1.,mix(s.tone,1.,.2)*mix(.62,.86,run),near);rough=mix(.42,.7,run);}
  else{wall=wall*mix(vec3(1.),mix(vec3(1.06),vec3(.74,.72,.68),smoothstep(0.,1.,s.last*.55+vnoise(q*vec2(9.,6.))*.45))*s.tone,near);rough=mix(.38,.7,s.last);}
 }
 wall=wall*(input.detail.y*mix(1.,.84,frame.parameters.x));
 let n=normalize(input.geometry_normal);let slope=(scan(f,input.detail).gb-vec2(.5))*(frame.parameters.y*.16)+dent;let tangent=vec3(n.z,0.,-n.x);
 let perturbed=normalize((n+tangent*slope.x)+cross(tangent,n)*slope.y);let nv=normalize((transforms.view*vec4(transforms.relief_normal*perturbed,0.)).xyz);let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*source_sun_visibility(input.world,nw)*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud)))*(wall*vec3(.3183098861837907));
 let indirect=(hemi*(wall*vec3(.3183098861837907))+light.sky.rgb*(.3183*sky_sheen(nw,input.world,rough)*near))*(input.sky*.7+.3);let gloss=vec3(1.)+dull_shine(nw,input.world,rough,wall)*near;let rgba=max(vec4(direct*gloss+indirect+wall*source_lamp_light(input.world,nw,true),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
