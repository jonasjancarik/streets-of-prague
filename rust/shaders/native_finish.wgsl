// Actual Source7/10/14/16 opaque Lambert; same native Window glow/reflection.
// The window behind an authored block's glass. Detail x is 300 + the place across
// the opening, w is twice the household's number + the height in the opening.
struct Pane {color:vec3<f32>,cloth:f32,open_air:f32};
fn pane_hash(n:f32,salt:f32)->f32{return fract(sin(n*12.9898+salt*78.233)*43758.5453);}
fn behind_glass(input:Output,width:f32)->Pane{
 let household=floor(input.detail.w*.5+.001);let u=clamp(relief_modulo(input.detail.x,2.),0.,1.);let v=clamp((input.detail.w-household*2.)/.98,0.,1.);
 let n=normalize(input.geometry_normal);let eye=normalize(camera.eye.xyz-input.world);
 let along=vec3(n.z,0.,-n.x);let toward=max(dot(eye,n),.2);
 // A room is dark by day; its ceiling and the far wall show a little.
 let deep=vec2(u,v)-vec2(dot(eye,along),eye.y)/toward*vec2(.5,.35);
 var c=mix(vec3(.030,.030,.030),vec3(.070,.064,.054),smoothstep(.75,1.25,deep.y));
 c=c+vec3(.020,.017,.012)*step(.35,fract(deep.x*1.3+pane_hash(household,7.)))*smoothstep(.1,.9,deep.y);
 if(household<.5){return Pane(c*.55,0.,1.);}
 let kind=pane_hash(household,1.);let tone=pane_hash(household,2.);var cloth=0.;
 // Cloth hangs a hand's breadth behind the glass and slides against the frame.
 let near=vec2(u,v)-vec2(dot(eye,along),eye.y)/toward*vec2(.07,.05);
 let fold=.5+.5*sin(near.x*mix(60.,95.,tone)+sin(near.x*23.+household)*1.6+vnoise(vec2(near.x*9.,near.y*1.5)+vec2(household))*2.);
 let soft=fade(width,.006,.03);
 let linen=mix(vec3(.40,.385,.34),vec3(.52,.52,.50),tone);
 if(kind<.40){
  // Net curtains, the common case, sometimes only over the lower part.
  let top=select(1.02,.70,pane_hash(household,3.)<.22);
  cloth=(1.-smoothstep(top-.012,top,near.y))*mix(.42,.78,fold*soft+.5*(1.-soft));
  c=mix(c,linen*mix(.84,1.,fold),cloth);
 }else if(kind<.58){
  // Curtains drawn to the sides, over a paler net.
  let gap=mix(.16,.36,pane_hash(household,4.))+(1.-near.y)*.03;
  c=mix(c,linen*.8,.34);
  let side=1.-smoothstep(gap,gap+.02,min(near.x,1.-near.x));
  let dyed=mix(vec3(.23,.17,.13),mix(vec3(.19,.22,.22),vec3(.37,.33,.26),step(.5,tone)),step(.33,tone));
  c=mix(c,dyed*mix(.62,1.,fold),side);cloth=max(.34,side);
 }else if(kind<.70){
  // A roller blind part of the way down.
  let low=mix(.28,.86,pane_hash(household,5.));cloth=smoothstep(low,low+.01,near.y);
  let edge=(1.-smoothstep(low+.02,low+.03,near.y))*cloth;
  c=mix(c,mix(vec3(.50,.47,.39),vec3(.42,.36,.27),tone)*mix(1.,.72,edge),cloth*.96);
 }else if(kind<.80){
  // Slatted blinds between the panes.
  let low=select(0.,mix(.2,.7,tone),pane_hash(household,6.)<.6);let slat=abs(fract(v*62.)-.5)*2.;
  cloth=step(low,v)*mix(.72,.55+.45*slat,soft);c=mix(c,vec3(.46,.46,.44)*mix(.8,1.,slat*soft+.5*(1.-soft)),cloth);
 }
 if(pane_hash(household,8.)<.20){
  // Pots on the inner sill.
  let x=fract(near.x*3.+tone);let tall=mix(.10,.27,pane_hash(household+floor(near.x*3.+tone),9.));
  let leaf=vnoise(near*vec2(26.,34.)+vec2(household))*.6+vnoise(near*vec2(60.,70.))*.4;
  let plant=step(near.y,tall)*step(abs(x-.5)*2.,mix(.42,.95,leaf*smoothstep(.02,tall,near.y)+.1))*step(.24,leaf+step(near.y,.055));
  c=mix(c,select(mix(vec3(.05,.085,.030),vec3(.10,.15,.055),leaf),vec3(.30,.15,.09),near.y<.055),plant*.9);cloth=max(cloth,plant);
 }
 // The inner casement of a box window stands a hand and a half behind the glass.
 if(pane_hash(household,10.)<.86){
  let q=vec2(u,v)-vec2(dot(eye,along),eye.y)/toward*vec2(.13,.09);let e=max(width*.6,.004);
  let bars=max(max(1.-smoothstep(.030,.030+e,abs(q.x-.5)),smoothstep(.945-e,.945,max(q.x,1.-q.x))),max(1.-smoothstep(.022,.022+e,abs(q.y-.70)),smoothstep(.955-e,.955,max(q.y,1.-q.y))));
  let lit=mix(.10,.27,(1.-smoothstep(.2,1.05,q.y)))*(1.-.45*(1.-smoothstep(0.,.012,abs(abs(q.x-.5)-.026))));
  c=mix(c,vec3(1.,.97,.90)*lit,bars*(1.-cloth*.35));
 }
 return Pane(c,cloth,0.);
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
 else if(input.detail.x>=299.5){pane=behind_glass(input,length(abs(dx.xy)+abs(dy.xy)));diffuse=pane.color;}
 else if(kind==16.){diffuse=select(vec3(.046,.070,.083),vec3(.16,.21,.24),floor(input.detail.x+.5)==125.);}
 diffuse=diffuse*(input.detail.y*mix(1.,.84,frame.parameters.x));
 let n=normalize(input.geometry_normal);let slope=(scan(f,input.detail).gb-vec2(.5))*(frame.parameters.y*.16);let tangent=vec3(n.z,0.,-n.x);
 let perturbed=normalize((n+tangent*slope.x)+cross(tangent,n)*slope.y);let nv=normalize((transforms.view*vec4(transforms.relief_normal*perturbed,0.)).xyz);let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 var glow=vec3(0.);if(kind==7.||kind==16.){
  let view=normalize(camera.eye.xyz-input.world);let ray=reflect(-view,n);let style=floor(f.w);let zone=select(select(select(1.,3.,style==4.),2.,style==3.),0.,style==1.);
  let height=.806*(1.-ray.y/max(length(ray.xz),.001)/.7);var street=vec4(0.);if((u32(frame.parameters.z)&2u)==0u){street=textureSampleLevel(strips,strip_sampler,vec2(atan2(ray.z,ray.x)/6.283185307179586+.5,1.-(zone+clamp(height,.01,.99))/7.),1.5);}
  let fresnel=pow(1.-abs(dot(view,n)),4.)*.48+.10;let reflection=street.rgb*street.a*fresnel*(1.-smoothstep(.42,.77,ray.y))*(1.-light.control.w*.8);
  glow=window_glow(input,f,b,select(diffuse,vec3(.022,.032,.040),input.detail.x>=299.5),nw,dwx,dwy,dx.x,dy.x)*.72+reflection;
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
