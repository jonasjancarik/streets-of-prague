// Actual Source streetWallColor shopPaint11/canvas12; shared actual BARE.
// Oil paint on the joinery of the authored blocks: brushed along the grain, grey
// with dust in its corners, flaking first where water stands above the sill.
fn joiners_paint(base:vec3<f32>,input:Output,f:vec4<f32>,width:f32)->vec3<f32>{
 let list=u32(relief_code(input.detail.x-1000.).x+.5);let cell=relief_cell(f);let n=normalize(input.geometry_normal);
 let bay=f.z/bays(input.facade,f);let which=floor(f.x/bay)*7.+floor(f.y-cell.y)+fract(f.w)*97.;let age=hash_of(which,3.);
 var c=base*mix(1.04,.86,age);c=mix(c,vec3(luma(c))*vec3(1.02,1.,.94),age*.25);
 var low=1.-smoothstep(.05,.7,f.y);if(list>0u){let open=relief_opening(list,cell.z);low=max(low,1.-smoothstep(.02,.45,cell.y-open.y));}
 let close=fade(width,.003,.010);
 if(close>0.){
  let hair=vnoise(vec2(f.x*420.,f.y*11.))*.6+vnoise(vec2(f.x*13.,f.y*420.))*.4-.5;c=c*(1.+hair*.13*close);
  let flake=vnoise(f.xy*vec2(74.,41.)+vec2(which))*.62+vnoise(f.xy*vec2(210.,150.))*.38;let worn=mix(.90,.67,clamp(low*.75+age*.35,0.,1.));
  let gone=smoothstep(worn,worn+.018,flake)*close;let lip=smoothstep(worn-.035,worn,flake)*(1.-gone)*close;
  let wood=mix(vec3(.22,.175,.125),vec3(.33,.30,.25),vnoise(vec2(f.x*300.,f.y*14.)));c=mix(c*(1.-lip*.22),wood,gone);
 }
 // Dust lies on ledges and in the angles that no cloth reaches.
 let corner=1.-smoothstep(.55,.94,input.detail.y);let dust=clamp(corner*.62+smoothstep(.5,.95,n.y)*.45+low*.16,0.,.85)*(.45+.55*vnoise(f.xy*vec2(23.,17.)));
 return mix(c,vec3(luma(c)*.42)+vec3(.030,.027,.022),dust*fade(width,.02,.07));
}
@fragment fn fs_paint(input:Output)->@location(0) vec4<f32>{
 cut(input.world);let f=facade_at(input.facade);let kind=floor(input.detail.z+.5);
 var wall=input.color.rgb;
 if(kind==11.&&abs(input.detail.w-7.)<.5){wall=mix(wall,vec3(.20,.15,.11),frame.parameters.w);}
 if(kind==11.&&input.detail.x>=999.5){let dx=dpdxCoarse(f);let dy=dpdyCoarse(f);wall=joiners_paint(wall,input,f,length(abs(dx.xy)+abs(dy.xy)));}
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
