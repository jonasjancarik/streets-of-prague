// Actual Source streetWallColor shopPaint11/canvas12; shared actual BARE.
// Joinery of the authored blocks. Detail w is 0 for oil paint and 5 for varnish, plus a
// quarter where the grain runs level, 9 for sheet metal and 13 for plastic windows. The paint is brushed along the grain, grey with dust
// in its corners, and flakes to bare wood first where water stands above the sill.
struct Joinery {color:vec3<f32>,slope:vec2<f32>,rough:f32};
fn joinery_at(base:vec3<f32>,input:Output,f:vec4<f32>)->Joinery{
 let code=relief_code(input.detail.x-1000.);let list=u32(code.x+.5);let cell=relief_cell(f);let n=normalize(input.geometry_normal);
 let varnished=input.detail.w>4.5;let level=fract(input.detail.w)>.12;
 let z=dot(input.world.xz,vec2(sin(code.y),cos(code.y)));let q=block_point(f.xy,z,n,code.y);var p=q;if(level){p=vec2(p.y,-p.x);}
 let dx=dpdxCoarse(p);let dy=dpdyCoarse(p);let width=length(abs(dpdxCoarse(f).xy)+abs(dpdyCoarse(f).xy));
 let bay=f.z/bays(input.facade,f);let which=floor(f.x/bay)*7.+floor(f.y-cell.y)+fract(f.w)*97.;let age=hash_of(which,3.);
 let leaf=floor(f.x*2.6);p=p+vec2(hash_of(which,leaf),hash_of(leaf,which+5.))*3.;
 var low=1.-smoothstep(.0,.45,f.y);if(list>0u){let open=relief_opening(list,cell.z);low=max(low,1.-smoothstep(.03,.26,cell.y-open.y));}
 let sheet=input.detail.w>8.5;let oiled=!varnished;let grain=select(1.,1.7,oiled);
 let close=fade(width,.008,.03);var s=Scan(1.,vec2(0.),.8);
 if(close>0.&&input.detail.w<=12.5){s=wall_scan(select(select(PAINTED_WOOD,OAK,varnished),METAL,sheet),select(p,q,sheet),dx*grain,dy*grain);}
 var c=base;var slope=vec2(0.);var rough=mix(.38,.68,age);
 if(input.detail.w>12.5){
  // Plastic keeps its colour: only a film of dirt, thicker low down, and a dull sheen.
  let film=vnoise(p*vec2(21.,3.))*.6+vnoise(p*vec2(5.,1.3))*.4;c=base*mix(1.02,.90,age);c=c*(1.-close*film*mix(.03,.16,low));rough=mix(.34,.55,film);
 }else if(sheet){
  // Zinc and painted sheet on the ledges: dull spangles, water stains, a little rust.
  c=base;rough=.62;if(close>0.){let run=vnoise(vec2(f.x*23.+which,z*9.+f.y*9.))*.6+vnoise(vec2(f.x*71.,z*17.))*.4;
   c=mix(c,c*mix(.62,1.25,run)*mix(1.,s.tone,.9),close);c=mix(c,vec3(.17,.075,.035)*s.tone,smoothstep(.80,1.,s.last)*.55*step(.5,age)*close);slope=s.slope*close;rough=mix(.45,.8,run);}
 }else if(varnished){
  // Varnish goes milky and pale where rain reaches it, and wears off the rails.
  if(close>0.){let g=mix(1.,s.tone,.86*close);c=c*vec3(pow(g,.85),g,pow(g,1.22));slope=s.slope*2.2;rough=mix(.34,.62,age)*mix(.8,1.25,s.last);}
  let dry=low*mix(.25,.85,age)*smoothstep(.35,.75,vnoise(p*vec2(9.,1.6))*.6+vnoise(p*vec2(41.,5.))*.4);
  c=mix(c,vec3(luma(c))*vec3(1.55,1.42,1.22)+vec3(.012),dry*.7);rough=mix(rough,.9,dry);
 }else{
  c=base*mix(1.04,.86,age);c=mix(c,vec3(luma(c))*vec3(1.02,1.,.94),age*.25);
  if(close>0.){
   // How far the coat has gone: a hair here and there, most of it low on an old window.
   let brush_=vnoise(p*vec2(90.,16.));let worn=mix(1.12,.40,low*mix(.25,1.,age)+.18*age*age);let gone=smoothstep(worn,worn+.34,1.-s.last+(brush_-.5)*.12)*close;
   let brush=vnoise(p*vec2(310.,7.))*.6+vnoise(p*vec2(120.,3.))*.4-.5;
   let bare=mix(vec3(.225,.195,.155),vec3(.155,.115,.075),hash_of(which,8.))*s.tone;
   c=mix(c*(1.+brush*.16*close),bare,gone);slope=s.slope*mix(.30,1.,gone)*close;rough=mix(rough+brush*.10,.93,gone);
  }
 }
 // Dust lies on ledges and in the angles that no cloth reaches.
 let corner=1.-smoothstep(.55,.94,input.detail.y);let dust=clamp(corner*.62+smoothstep(.5,.95,n.y)*.45+low*.16,0.,.85)*(.45+.55*vnoise(f.xy*vec2(23.,17.)))*fade(width,.02,.07);
 if(level){slope=vec2(-slope.y,slope.x);}
 return Joinery(mix(c,vec3(luma(c)*.42)+vec3(.030,.027,.022),dust),slope,mix(rough,.95,dust));
}
@fragment fn fs_paint(input:Output)->@location(0) vec4<f32>{
 cut(input.world);let f=facade_at(input.facade);let kind=floor(input.detail.z+.5);
 var wall=input.color.rgb;var made=Joinery(wall,vec2(0.),1.);
 if(kind==11.&&abs(input.detail.w-7.)<.5){wall=mix(wall,vec3(.20,.15,.11),frame.parameters.w);}
 let joined=kind==11.&&input.detail.x>=999.5;let plate=kind==11.&&input.detail.x>299.5&&input.detail.x<399.5;let near=joined||plate;
 if(joined){made=joinery_at(wall,input,f);wall=made.color;}
 if(plate){let glass=enamel_at(wall,input.detail.x,input.detail.w,input.facade.xy);made=Joinery(glass.color,glass.slope,glass.rough);wall=made.color;}
 wall=wall*(input.detail.y*mix(1.,.84,frame.parameters.x));
 let n=normalize(input.geometry_normal);let slope=(scan(f,input.detail).gb-vec2(.5))*(frame.parameters.y*.16);let tangent=vec3(n.z,0.,-n.x);
 let perturbed=normalize((n+tangent*slope.x)+cross(tangent,n)*slope.y);let nv=normalize((transforms.view*vec4(transforms.relief_normal*perturbed,0.)).xyz);let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 var nb=nw;var gloss=vec3(1.);var sheen=vec3(0.);if(near){let turn=relief_code(max(input.detail.x-1000.,0.)).y;nb=block_normal(n,made.slope,turn);gloss=vec3(1.)+dull_shine(nb,input.world,made.rough,wall);sheen=light.sky.rgb*(.3183*sky_sheen(nb,input.world,made.rough)*input.sky);if(plate){sheen=enamel_mirror(nb,input.world,made.rough,street_bounce(-nb,0.))*input.sky;}}
 let hemi=mix(light.ground.rgb,light.sky.rgb,nb.y*.5+.5);let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=vec3(clamp(select(dot(nv,direction),dot(nb,sun_way()),near),0.,1.))*(light.radiance.rgb*source_sun_visibility(input.world,nw)*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud)))*(wall*vec3(.3183098861837907));
 var fill=hemi;if(near){fill=hemi+street_bounce(nb,-input.view_position.z);}
 let indirect=(fill*(wall*vec3(.3183098861837907)))*(input.sky*.7+.3);var relief=vec2(1.);if(input.detail.x>=999.5){let code=relief_code(input.detail.x-1000.);let cell=relief_cell(f);let dx=dpdxCoarse(f);let dy=dpdyCoarse(f);relief=relief_light(u32(code.x+.5),vec3(cell.xy,-100.),cell.z,sun_way(),code.y,length(abs(dx.xy)+abs(dy.xy)));}
 let rgba=max(vec4(direct*gloss*relief.x+(indirect+sheen)*relief.y+wall*source_lamp_light(input.world,nw,true),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
