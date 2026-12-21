// Source streetWallColor kind0 specialization. Existing native_windows helpers
// supply literal facadeModules/tables/vertex, not a second geometry producer.
@group(1) @binding(11) var masonry_mask:texture_2d<f32>;
@group(1) @binding(12) var masonry_mask_sampler:sampler;
fn facade_mask(layer:f32,u:f32,v:f32)->vec4<f32>{return textureSample(masonry_mask,masonry_mask_sampler,vec2(modulo(layer,6.)+clamp(u,.016,.984),floor(layer/6.)+clamp(v,.009,.991))/vec2(6.,24.));}
fn masonry_hash12(p:vec2<f32>)->f32{var q=fract(vec3(p.x,p.y,p.x)*.1031);q=q+vec3(dot(q,q.yzx+vec3(33.33)));return fract((q.x+q.y)*q.z);}
fn masonry_blocks(p:vec2<f32>,size:vec2<f32>)->vec2<f32>{let qy=p.y/size.y;let qx=p.x/size.x+step(1.,modulo(floor(qy),2.))*.5;let q=vec2(qx,qy);let f=fract(q);let e=min(f,vec2(1.)-f)*size;return vec2(min(e.x,e.y),masonry_hash12(floor(q)));}
fn sill_runs(c:vec3<f32>,f:vec4<f32>,world:vec3<f32>,marks:f32,bay:f32,width:f32)->vec3<f32>{
 let seed=modulo(floor(fract(f.w)*32768.),997.);
 let column=masonry_hash12(vec2(floor(f.x/bay)+seed,seed*.37+5.));
 let amount=smoothstep(.15,.6,column+(vnoise(world.xz*.0045+vec2(17.3))-.5)*.6)
  *(vnoise(f.xy*vec2(.9,.45)+vec2(seed))*.6+.6);
 let run=smoothstep(.12,.6,marks*(vnoise(f.xy*vec2(26.,1.6)+vec2(seed))*.8+.6));
 return mix(c,c*vec3(.46,.43,.40),run*amount*.8*fade(width,.06,.21));
}
// Plaster of the authored façade blocks: detail x is 200 + twice the finish +
// how much rain runs down here. Render ages by house: old coats are blotched,
// patched and streaked, a new one is nearly clean.
fn block_plaster(input:Output,f:vec4<f32>,width:f32)->vec3<f32>{
 let code=input.detail.x-200.;let finish=floor(code*.5+.001);let rain=clamp(code-finish*2.,0.,1.);
 let seed=modulo(floor(fract(f.w)*32768.),997.);
 let worn=masonry_hash12(vec2(look_of(f)*3.+composition(f)*17.,floor(input.color.r*63.)+floor(input.color.b*63.)*5.));
 var c=input.color.rgb*.79;
 // Old lime render dries in clouds a metre or two across.
 let cloud=fbm2(f.xy*vec2(.55,.42)+vec2(seed*.37,seed*.11))-.5;
 c=c*(1.+cloud*mix(.10,.34,worn));
 // The sun has bleached the coat on the south and west sides.
 let facing=normalize(input.geometry_normal);let sunny=smoothstep(.1,.95,facing.z*.85-facing.x*.5);
 c=mix(c,(c*.55+vec3(luma(c))*.45)*1.14,sunny*mix(.25,.75,worn));
 // Repairs never quite match the coat round them: trowelled patches, a fine rim
 // of filler where each was feathered out.
 let spot=f.xy/vec2(2.9,2.2)+vec2(seed*.31,seed*.17);let home=floor(spot);let luck=masonry_hash12(home+vec2(seed,seed*.7));
 if(luck<.05+worn*.24){
  let reach=vec2(mix(.28,1.05,masonry_hash12(home.yx+vec2(seed))),mix(.22,.80,masonry_hash12(home+vec2(3.,seed))));
  let at=(fract(spot)-vec2(.5)-(vec2(luck*3.4,masonry_hash12(home+vec2(8.)))-vec2(.5))*.2)*vec2(2.9,2.2);
  let ragged=(vnoise(f.xy*2.6+vec2(seed))-.5)*.20+(vnoise(f.xy*13.)-.5)*.05;let e=max(abs(at.x)-reach.x,abs(at.y)-reach.y)+ragged;
  let patched=1.-smoothstep(-.012-width,.012+width,e);let rim=(1.-smoothstep(.006,.022+width,abs(e)))*fade(width,.01,.04);
  c=mix(c,mix(c,vec3(luma(c))*vec3(1.06,1.02,.95),.62)*mix(.80,1.17,masonry_hash12(home.yx+vec2(seed,2.))),patched*.9)*(1.-rim*.13);
 }
 let code_=relief_code(max(input.detail.w,0.));let list=u32(code_.x+.5);
 if(list>0u&&(u32(frame.parameters.z)&2u)==0u){
  let cell=relief_cell(f);let open=relief_opening(list,cell.z);
  if(open.z>open.x){
   let bay=f.z/bays(input.facade,f);let which=vec2(floor(f.x/bay)+seed,floor(f.y-cell.y)+seed*.3);
   // Water leaves a sill at its two ends.
   let d=open.y-cell.y;
   if(d>.02){
    for(var k=0;k<2;k++){
     let end=select(open.x-.11,open.z+.11,k==1);let much=masonry_hash12(which+vec2(f32(k)*5.,1.7));
     let x=cell.x-end+(vnoise(vec2(f.y*3.,which.x+f32(k)))-.5)*.05;let broad=mix(.018,.055,much)*(1.+d*.7);
     let run=exp(-x*x/(broad*broad))*exp(-d/mix(.35,1.3,much))*(.55+.45*vnoise(vec2(f.x*60.,f.y*2.)));
     c=mix(c,c*vec3(.46,.43,.39),run*mix(.25,.95,much)*mix(.5,1.,worn)*fade(width,.05,.16));
    }
   }
   // Settlement cracks leave the corners of openings at a slant.
   let fine=fade(width,.0045,.014);
   if(fine>0.){
    let r=masonry_hash12(which+vec2(9.1,4.));
    if(r<.10+worn*.40){
     let right=masonry_hash12(which+vec2(2.,6.))<.5;let up=r*7.-floor(r*7.)<.45;let corner=vec2(select(open.x,open.z,right),select(open.y,open.w,up));
     let way=normalize(vec2(select(-1.,1.,right)*mix(.35,.9,luck),select(-1.,1.,up)));let rel=cell.xy-corner;let s=dot(rel,way);
     let off=dot(rel,vec2(-way.y,way.x))+(vnoise(vec2(s*6.,seed+which.x))-.5)*.16*smoothstep(0.,.3,s)+(vnoise(vec2(s*34.,seed))-.5)*.022;
     let long=mix(.45,1.5,masonry_hash12(which+vec2(7.)));let gap=mix(.0016,.0005,clamp(s/long,0.,1.));
     let crack=(1.-smoothstep(gap,gap+.0010+width*.7,abs(off)))*step(0.,s)*(1.-smoothstep(long*.8,long,s));c=c*(1.-crack*.62*fine);
    }
   }
  }
 }
 let close=fade(width,.0035,.012);
 if(close>0.){
  // Sand in the float coat, and crazing where the coat has gone hollow.
  let grain=vnoise(f.xy*260.)*.5+vnoise(f.xy*118.+vec2(seed))*.5-.5;c=c*(1.+grain*.24*close);
  let hollow=smoothstep(.60,.74,vnoise(f.xy*.62+vec2(seed*.7)))*step(.35,worn);
  let web=abs(vnoise(f.xy*4.3+(vec2(vnoise(f.xy*9.),vnoise(f.xy*9.+vec2(31.)))-.5)*1.1)-.5);c=c*(1.-(1.-smoothstep(.003,.009+width*2.,web))*hollow*.40*close);
 }
 if(f.y<.70){
  // Rain throws grit and road dirt up the foot of the wall.
  let high=.26+vnoise(vec2(f.x*1.7,seed))*.42;let wet=1.-smoothstep(high*.25,high,f.y);
  let foot=1.-smoothstep(0.,high,f.y);let drops=smoothstep(.74-foot*.30,.86-foot*.22,vnoise(f.xy*vec2(131.,118.))*.55+vnoise(f.xy*vec2(290.,260.)+vec2(seed))*.25+vnoise(f.xy*vec2(9.,14.))*.20)*fade(width,.004,.016);
  c=mix(c,vec3(luma(c))*vec3(.50,.45,.39)+vec3(.012,.010,.008),wet*(.26+.30*vnoise(f.xy*vec2(7.,11.)+vec2(seed))+.34*drops));
 }
 if(finish==1.){
  // Courses ruled into the render, 370 mm apart, their lower lip catching light.
  let y=fract(f.y/.37)*.37;let line=1.-smoothstep(.005,.007+width*.8,abs(y-.012));
  let lip=1.-smoothstep(.004,.006+width*.8,abs(y-.024));
  c=c*(1.+fade(width,.02,.09)*(lip*.10-line*.42));
 }
 if(finish==2.){
  // Ceramic tiles, 240 by 65 mm, in straight joints, each fired a little differently.
  let size=vec2(.244,.069);let at=f.xy/size;let cell=floor(at);let e=(vec2(.5)-abs(fract(at)-.5))*size;
  let joint=1.-smoothstep(.0025,.0035+width*.7,min(e.x,e.y));let tile=masonry_hash12(cell+vec2(seed))-.5;
  c=c*(1.+fade(width,.03,.12)*tile*.26)*(1.-fade(width,.02,.07)*joint*.34);
 }
 if(finish==4.){
  // Chippings a thumb wide, dark in the gaps.
  let q=f.xy*34.;let cell=floor(q+vec2(vnoise(q*.6)*.9,vnoise(q*.6+vec2(7.))*.9));let e=fract(q+vec2(vnoise(q*.6)*.9,vnoise(q*.6+vec2(7.))*.9))-.5;
  let stone=1.-smoothstep(.12,.30,dot(e,e)*1.25);let near=fade(width,.006,.03);
  c=c*mix(.70,mix(.38,.72+.5*masonry_hash12(cell),stone),near);
 }
 if(finish==3.){
  // Thrown render: grit that shows close to, soot in it further off.
  let grit=vnoise(f.xy*92.)*.6+vnoise(f.xy*41.+vec2(seed))*.4-.5;
  c=c*(1.+fade(width,.01,.05)*grit*.42)*(.94+.12*vnoise(f.xy*vec2(1.7,1.1)+vec2(seed)));
 }
 if((u32(frame.parameters.z)&2u)==0u&&rain>.001){
  // Rain washes a ledge clean in stripes and leaves soot between them.
  let stripe=vnoise(vec2(f.x*13.+seed,f.y*.55))*.65+vnoise(vec2(f.x*37.+seed,f.y*.9))*.35;
  let run=smoothstep(1.-rain*mix(.75,1.05,worn),1.25-rain*.5,stripe+.12)*fade(width,.08,.3);
  c=mix(c,c*vec3(.55,.52,.48),run*mix(.35,.85,worn));
 }
 return c;
}
@fragment fn fs_masonry(input:Output)->@location(0) vec4<f32>{
 cut(input.world);let f=facade_at(input.facade);let b=bays(input.facade,f);let info=input.detail;let layer=floor(info.x+.5);
 let dx=dpdxCoarse(f);let dy=-dpdyCoarse(f);let width=length(abs(dx.xy)+abs(dy.xy));
 var wall=module_at(input,f,b,dx,dy,true);let stone=input.color.rgb*.79;let bay=f.z/b;
 if(info.x>=199.5){wall=block_plaster(input,f,width);
 }else if(layer>=0.&&floor(f.w)!=3.){
  let mw=min(f_street_width(u32(layer)),bay);let raw_u=(fract(f.x/bay)-.5)*bay/mw+.5;
  let st=storey(f);let ground=f.y<st.x;let v=1.-fract(select((f.y-st.x)/st.y,clamp(f.y/st.x,0.,.999),ground));
  let mask=facade_mask(layer,raw_u,v);let local=mask.r*(1.-smoothstep(.47,.506,abs(raw_u-.5)));
  let seed=modulo(floor(fract(f.w)*32768.),997.);let look=look_of(f);let comp=composition(f);
  let residential=f.w<2.&&comp>=5.;let datum=select(f_wall(u32(look*4.+floor(pick(seed,0.,3.)*4.))),f_elevation(u32(look*10.+8.)),residential);
  let row=facade_mask(select(layer,datum,ground),.5,v).g*1.25+.25;var pier=stone*row;
  if(look==8.&&comp<6.){
   let size=select(vec2(.92,.44),vec2(.25,.075),modulo(comp,2.)==0.);let block=masonry_blocks(f.xy,size);
   let joint=1.-smoothstep(.001,width*.55+.006,block.x);let finish=(block.y-.5)*.15-joint*.25;
   let visible=1.-smoothstep(size.y*.2,size.y*.7,width);pier=pier*(1.+finish*visible);
  }
  wall=mix(pier,wall,local);
  if((u32(frame.parameters.z)&2u)==0u && !ground){
   wall=sill_runs(wall,f,input.world,mask.b,bay,width);
  }
 }else if(layer<0. && (u32(frame.parameters.z)&2u)==0u && f.y>=storey(f).x){
  let st=storey(f);let q=vec2(f.x/f.z*b,(f.y-st.x)/st.y);
  let data=module_layout(f,b,floor(q),layer,(u32(frame.parameters.z)&4u)==0u,true);
  let marks=facade_mask(data.x,(fract(q.x)-.5)*bay/data.y+.5,1.-fract(q.y)).b;
  wall=sill_runs(wall,f,input.world,marks,bay,width);
 }
 if((u32(frame.parameters.z)&2u)==0u){wall=mix(wall,grime(wall,f,width),mix(.90,.40,smoothstep(.2,1.6,f.y)));
  wall=wall_tags(wall,f,input.world,dx.xy,dy.xy,0.);
 }
 var at_wall=info;var relief=vec2(1.);if(info.x>=199.5){at_wall.w=0.;let code=relief_code(max(info.w,0.));let cell=relief_cell(f);let n0=normalize(input.geometry_normal);relief=relief_light(u32(code.x+.5),vec3(cell.xy,0.),cell.z,sun_way(),atan2(n0.x,n0.z),width);}
 var sample=scan(f,at_wall);if(info.x>=199.5){let k=fade(width,.002,.007);if(k>0.){let e=vec2(.0022,0.);let q=f.xy;sample=vec4(sample.r,sample.g+(vnoise((q+e.xy)*190.)-vnoise((q-e.xy)*190.))*.34*k,sample.b+(vnoise((q+e.yx)*190.)-vnoise((q-e.yx)*190.))*.34*k,sample.a);}}wall=wall*((sample.r-.5)*.52+1.);wall=wall*(info.y*mix(1.,.84,frame.parameters.x));
 let n=normalize(input.geometry_normal);let slope=(sample.gb-vec2(.5))*.41;let tangent=vec3(n.z,0.,-n.x);
 let perturbed=normalize((n+tangent*slope.x)+cross(tangent,n)*slope.y);let nv=normalize((transforms.view*vec4(transforms.relief_normal*perturbed,0.)).xyz);let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*source_sun_visibility(input.world,nw)*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud)))*(wall*vec3(.3183098861837907));
 let indirect=(hemi*(wall*vec3(.3183098861837907)))*(input.sky*.7+.3);let rgba=max(vec4(direct*relief.x+indirect*relief.y+wall*source_lamp_light(input.world,nw,true),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
