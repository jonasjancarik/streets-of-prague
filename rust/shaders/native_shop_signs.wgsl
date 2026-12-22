// Source streetWallColor shopSign13 and exact original 38-row RED letter mask.
@group(1) @binding(11) var sign_mask:texture_2d<f32>;
@group(1) @binding(12) var sign_sampler:sampler;
@fragment fn fs_shop_signs(input:Output)->@location(0) vec4<f32>{
 cut(input.world);let f=facade_at(input.facade);if(input.detail.x>1999.5){return shop_kit(input,f);}let b=bays(input.facade,f);let bay=f.z/b;
 let u=clamp((.5-fract(f.x/bay))*1.55+.5,.004,.996);
 let word=modulo(floor(input.detail.w),64.);
 let v=(37.-word+fract(input.detail.w))/38.;
 let ink=textureSample(sign_mask,sign_sampler,vec2(u,v)).r;
 let styles=array<u32,38>(0u,0u,0u,0u,3u,2u,1u,5u,4u,1u,6u,0u,0u,5u,0u,0u,0u,0u,0u,0u,0u,0u,1u,0u,2u,0u,0u,0u,0u,0u,0u,0u,0u,0u,0u,0u,0u,0u);
 let colors=array(vec3(1.,.82,.58),vec3(1.,.16,.52),vec3(1.,.12,.07),vec3(.22,.48,1.),vec3(.18,1.,.42),vec3(1.,.58,.12),vec3(.25,1.,.5));
 let style=styles[min(37u,u32(word))];
 let neon=style>0u&&style<6u;
 let tint=colors[style];
 let pos=vec2(u,v);
 // Art from the sheet carries its own place in the vertex colour, and in detail.w
 // -(1 + closing hour + 32 * tile): tile 0 is a picture, the rest repeat.
 let art=input.detail.w<-.5;let code=max(0.,-floor(input.detail.w+.5)-1.);let tile=floor(code/32.);
 let ax=dpdx(input.color.xy);let ay=dpdy(input.color.xy);
 let repeated=(vec2(1280.+96.*(tile-1.),1928.)+fract(input.color.xy)*94.+vec2(1.))/vec2(2048.,5568.);
 let scale=select(vec2(1.),94./vec2(2048.,5568.),tile>.5);
 let picture=textureSampleGrad(shop_art,shop_sampler,select(input.color.xy,repeated,tile>.5),ax*scale,ay*scale);
 if(art&&picture.a<.25){discard;}
 let glow=textureSampleGrad(sign_mask,sign_sampler,pos,dpdx(pos)*24.,dpdy(pos)*24.).r;
 let tubes=mix(tint,vec3(1.),.3)*ink*4.5+tint*glow*2.4;
 let lettered=tint*(ink*1.5+glow*.22);
 let until=modulo(select(23.5,2.5,neon)-light.sky_ref.w,24.);
 let power=select(0.,light.control.z,until<18.&&f.y>1.5);
 var signage=select(lettered,tubes,neon)*power;
 var wall=mix(input.color.rgb,vec3(.81,.72,.53),ink);
 if(art){
  wall=picture.rgb;
  signage=picture.rgb*(max(0.,picture.a*2.-1.01)*2.6*light.control.z*shop_open(code));
 }
 wall=wall*(input.detail.y*mix(1.,.84,frame.parameters.x));
 let n=normalize(input.geometry_normal);let slope=(scan(f,input.detail).gb-vec2(.5))*(frame.parameters.y*.16);let tangent=vec3(n.z,0.,-n.x);
 let perturbed=normalize((n+tangent*slope.x)+cross(tangent,n)*slope.y);let nv=normalize((transforms.view*vec4(transforms.relief_normal*perturbed,0.)).xyz);let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let sun=light.radiance.rgb*source_sun_visibility(input.world,nw)*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud));
 let direct=vec3(clamp(dot(nv,direction),0.,1.))*sun*(wall*vec3(.3183098861837907));
 // Acrylic, and paper seen through the pane, mirror the street; glazed tiles a little less.
 let night=source_lamp_light(input.world,nw,true);
 var gloss=Gloss(1.,vec3(0.));
 if(art){gloss=facade_gloss(input,f,wall,normalize(mix(n,nw,.4)),0.,select(.14,.30,tile>.5),sun,night,input.detail.y*(input.sky*.7+.3));}
 let indirect=(hemi*(wall*vec3(.3183098861837907)))*(input.sky*.7+.3);let rgba=max(vec4((direct+indirect+wall*night)*gloss.diffuse+gloss.light+signage,1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
