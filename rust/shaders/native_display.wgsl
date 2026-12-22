diagnostic(off, derivative_uniformity);
struct LampFrame {box_xz:vec4<f32>,control:vec4<f32>};
@group(3) @binding(8) var<uniform> lamp_frame:LampFrame;
@group(3) @binding(9) var lamp_map:texture_2d<f32>;
@group(3) @binding(10) var lamp_high:texture_2d<f32>;
@group(3) @binding(11) var lamp_sampler:sampler;
fn source_lamp_from(l:vec4<f32>,world_y:f32,normal_y:f32,roofs:bool,low:vec2<f32>)->vec3<f32>{
 let dy=world_y-(l.a/max(dot(l.rgb,vec3(.3,.59,.11)),.0001)+lamp_frame.control.x);
 let facing=select(vec2(.5,.8),vec2(.34,.57),roofs);let over=select(vec2(3.5,5.5),vec2(1.2,2.2),roofs);
 let k=(1.-smoothstep(3.,11.,dy))*smoothstep(low.x,low.y,dy)*(1.-smoothstep(facing.x,facing.y,normal_y)*smoothstep(over.x,over.y,dy));return l.rgb*k;
}
fn source_lamp_light(w:vec3<f32>,n:vec3<f32>,roofs:bool)->vec3<f32>{
 if lamp_frame.control.y<=.005 {return vec3(0.);}
 let uv=(w.xz-lamp_frame.box_xz.xy)*lamp_frame.box_xz.zw*.5+vec2(.5);
 if any(uv<vec2(0.))||any(uv>vec2(1.)){return vec3(0.);}
 let at=vec2(uv.x,1.-uv.y);
 var c=source_lamp_from(textureSampleLevel(lamp_map,lamp_sampler,at,0.),w.y,n.y,roofs,vec2(-22.,-16.));
 if lamp_frame.control.w>.5 {c+=source_lamp_from(textureSampleLevel(lamp_high,lamp_sampler,at,0.),w.y,n.y,roofs,vec2(-5.,-2.5));}
 c*=lamp_frame.control.y;
 return c/(1.+dot(c,vec3(.3,.59,.11))/.85*(1.-smoothstep(.3,.7,n.y)));
}

// Source Three187 display9 specialization. MIT source credit: three-LICENSE.
// Keep actual source mask/derivative order; do not move derivatives before cut.
struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct StoneFrame {cut:vec4<f32>,parameters:vec4<f32>};
@group(1) @binding(0) var<uniform> frame:StoneFrame;
@group(1) @binding(1) var plaster:texture_2d<f32>;
@group(1) @binding(2) var plaster_sampler:sampler;
@group(1) @binding(3) var noise_sampler:sampler;
@group(1) @binding(4) var shops:texture_2d<f32>;
@group(1) @binding(5) var shop_sampler:sampler;
@group(1) @binding(6) var strips:texture_2d<f32>;
@group(1) @binding(7) var strip_sampler:sampler;
struct StoneTransforms {projection:mat4x4<f32>,view:mat4x4<f32>,sun_position:vec4<f32>,sun_target:vec4<f32>,model:mat4x4<f32>,geometry_normal:mat3x3<f32>,relief_normal:mat3x3<f32>};
@group(2) @binding(0) var<uniform> transforms:StoneTransforms;
struct Light {sun:vec4<f32>,radiance:vec4<f32>,sky:vec4<f32>,ground:vec4<f32>,sky_ref:vec4<f32>,street_ref:vec4<f32>,cloud:vec4<f32>,control:vec4<f32>};
@group(3) @binding(0) var<uniform> light:Light;
@group(3) @binding(1) var dfg:texture_2d<f32>;
@group(3) @binding(2) var dfg_sampler:sampler;
@group(3) @binding(3) var clouds:texture_2d<f32>;
@group(3) @binding(4) var cloud_sampler:sampler;
struct Atmosphere {zenith:vec4<f32>,horizon:vec4<f32>,lit:vec4<f32>,base:vec4<f32>,disc:vec4<f32>,glow:vec4<f32>,dusk:vec4<f32>,sun:vec4<f32>,shade:vec4<f32>,air:vec4<f32>,fog_color:vec4<f32>,fog_control:vec4<f32>,inverse_projection:mat4x4<f32>,rotation:array<vec4<f32>,3>};
@group(3) @binding(5) var<uniform> atmosphere:Atmosphere;
@group(3) @binding(6) var cloud_bank:texture_2d<f32>;
@group(3) @binding(7) var source_noise:texture_2d<f32>;
struct Output {@location(0) view_position:vec3<f32>,@location(1) world:vec3<f32>,@location(2) geometry_normal:vec3<f32>,@location(3) facade:vec4<f32>,@location(4) detail:vec4<f32>,@location(5) color:vec4<f32>,@location(6) sky:f32,@builtin(position) clip:vec4<f32>};
@vertex fn vs_main(@location(0) position:vec3<f32>,@location(1) facade:vec4<f32>,@location(2) detail:vec4<f32>,@location(3) color:vec3<f32>,@location(4) normal:vec3<f32>,@location(5) sky:f32)->Output{
 var out:Output;out.world=(transforms.model*vec4(position,1.)).xyz;out.facade=facade;out.detail=detail;out.color=vec4(color,1.);
 let first=normalize((transforms.view*vec4(transforms.geometry_normal*normal,0.)).xyz);let normal_view_geometry=normalize(first);
 out.geometry_normal=normalize((vec4(normal_view_geometry,0.)*transforms.view).xyz);out.sky=sky;
 let model_view=transforms.view*transforms.model;out.view_position=(model_view*vec4(position,1.)).xyz;
 out.clip=transforms.projection*vec4(out.view_position,1.);return out;
}
fn cut(world:vec3<f32>){if(world.y>frame.cut.y&&distance(world.xz,frame.cut.xz)<frame.cut.w){discard;}}
fn facade_at(raw:vec4<f32>)->vec4<f32>{return vec4(raw.xy,raw.z-1024.*floor(raw.z/1024.),raw.w);}
// Pinned Chrome158 Dawn HLSL ddx/ddy -> pinned DXC DerivCoarseX/Y.
// Plain Vulkan OpDPdx/OpDPdy permits a different implementation choice.
fn width_at(f:vec4<f32>)->f32{let dx=dpdxCoarse(f);let dy=-dpdyCoarse(f);return length(abs(dx.xy)+abs(dy.xy));}
fn plaster_uv(f:vec4<f32>,d:vec4<f32>)->vec2<f32>{return (f.xy+vec2(.71,.83)*vec2(d.w))*.5;}
fn scan(f:vec4<f32>,d:vec4<f32>)->vec4<f32>{return textureSample(plaster,plaster_sampler,plaster_uv(f,d));}
fn fade(width:f32,lower:f32,upper:f32)->f32{return 1.-smoothstep(lower,upper,width);}
fn vnoise(p:vec2<f32>)->f32{let i=floor(p);let f=fract(p);return textureSampleLevel(source_noise,noise_sampler,((i-256.*floor(i/256.))+f*f*(f*(-2.)+vec2(3.))+vec2(.5))/256.,0.).r;}
fn fbm2(p:vec2<f32>)->f32{return (vnoise(p)*2.+vnoise(p*2.03+vec2(11.7)))/3.;}
fn grime(base:vec3<f32>,f:vec4<f32>,width:f32)->vec3<f32>{
 let seed=fract(f.w)*97.;var c=base*(fbm2(vec2(f.x*.1+seed,f.y*.07))*.34+.76);
 let streak=vnoise(vec2(f.x*3.4+seed,f.y*.09));
 let run=smoothstep(.35,.75,vnoise(vec2(f.x*.8+seed,f.y*.32)));
 c=c*(1.-smoothstep(.55,.8,streak)*run*.3*fade(width,.05,.175));c=c*mix(.66,1.,smoothstep(0.,1.4,f.y));
 if(f.y<.75){let edge=fbm2(vec2(f.x*1.1+seed,3.7))*.55+.16;let splash=(1.-smoothstep(edge*.35,edge,f.y))*fade(width,.1,.35);c=mix(c,c*vec3(.74,.71,.66),splash*.75)*mix(.6,1.,smoothstep(0.,.14,f.y));}
 if(width<.085){let mottle=(vnoise(vec2(f.x*.9,f.y*1.2)+vec2(seed))-.5)*.2*fade(width,.024,.08399999999999999);let grain=(vnoise(f.xy*47.)-.5)*.09*fade(width,.008,.027999999999999997);c=c*(1.+mottle+grain);}return c;
}
fn modulo(a:f32,b:f32)->f32{return a-b*floor(a/b);}
fn storey(f:vec4<f32>)->vec2<f32>{
 let style=i32(min(floor(f.w),4.));let ground=array(4.4,4.,3.6,2.9,3.);let floor_height=array(3.7,3.4,3.1,2.85,2.9);
 let fit=modulo(floor(fract(f.w)*1024.),32.);return vec2(ground[style],floor_height[style]*(fit*(.45/31.)+.8));
}
fn bays(raw:vec4<f32>,f:vec4<f32>)->f32{
 let st=storey(f);let row=select(floor((f.y-st.x)/st.y)+1.,0.,f.y<st.x);
 let rows=floor(raw.z/1024.);let style=floor(f.w);if(style>=5.||(rows>.5&&row>rows-1.5)){return 0.;}
 let pitches=array(2.9,3.1,2.6,3.6,2.8);let look=min(modulo(floor(fract(f.w)*32768.),16.),13.);
 let pitch=select(pitches[i32(min(style,4.))],3.8,look==13.);return floor(f.z/pitch+.5);
}
fn pick(seed:f32,column:f32,salt:f32)->f32{let n=modulo(seed*97.+column*53.+salt*181.,997.);return modulo(n*(n+71.)+241.,997.)/997.;}
fn shutter_at(f:vec4<f32>,b:f32,windows:f32)->f32{
 let column=floor(f.x/(f.z/b*2.));let seed=floor(fract(f.w)*32768.);
 return smoothstep(.01,.09,windows)*(1.-step(.33,pick(seed,column,10.)))*step(pick(seed,column,24.),.75);
}
fn shutter(f:vec4<f32>,b:f32)->f32{return shutter_at(f,b,light.control.w);}
fn display_color(height:f32,contact:f32,wet:f32,closed:f32)->vec3<f32>{
 let steel=mix(vec3(.24,.25,.245),vec3(.38,.39,.385),smoothstep(.18,.32,abs(fract(height*14.)-.5)));
 return mix(vec3(.010,.014,.016),steel,closed)*(contact*mix(1.,.84,wet));
}
fn box_times(face:vec2<f32>,size:vec2<f32>,depth:f32,ray:vec3<f32>)->vec4<f32>{
 let tx=select(face.x,size.x-face.x,ray.x>0.)/max(.001,abs(ray.x));
 let ty=select(face.y,size.y-face.y,ray.y>0.)/max(.001,abs(ray.y));let tz=depth/ray.z;
 return vec4(tx,ty,tz,max(0.,min(tz,min(tx,ty))));
}
fn lining_at(v:f32,tx:f32,ty:f32,up:f32,deep:f32)->vec3<f32>{
 let trim=mix(vec3(.155,.115,.078),vec3(.30,.265,.213),smoothstep(.12,.16,v));
 let flat=select(vec3(.125,.081,.055),vec3(.39,.35,.28),up>0.);
 return select(flat,trim,tx<ty)*mix(1.,.62,deep);
}
// The room behind a modelled front: a photographed back wall that carries on round the
// sides, a lowered ceiling with light panels, a hard floor and goods close to the glass.
fn shop_room(f:vec4<f32>,b:f32,frontage:f32,eye:vec3<f32>,n:vec3<f32>,world:vec3<f32>)->vec3<f32>{
 let width=f.z/b*2.;let column=floor(f.x/width);let seed=floor(fract(f.w)*32768.);
 let design=modulo(frontage,64.)-1.;let code=floor(frontage/64.)-1.;
 let height=3.05;let depth=1.5+.9*pick(seed,column,46.);
 let face=vec2(width*(1.-fract(f.x/width)),min(f.y,height-.01));
 let ray=vec3(dot(eye,vec3(n.z,0.,-n.x)),eye.y,max(.001,-dot(eye,n)));
 let t=box_times(face,vec2(width,height),depth,ray);let hit=vec3(face,0.)+ray*t.w;
 let rear=t.z<=min(t.x,t.y);let level=!rear&&t.y<t.x;
 let along=select(select(-hit.z,width+hit.z,ray.x>0.),hit.x,rear||level);
 let sx=(along-width*.25)/2.7+.5;
 let section=clamp(vec2(1.-abs(modulo(sx,2.)-1.),hit.y/2.7),vec2(.012),vec2(.985));
 let lod=clamp(log2(max(distance(camera.eye.xyz,world)/4.,1.)),0.,5.);
 let extra=design-20.;var room=vec3(0.);
 if(extra>-.5){
  room=textureSampleLevel(shop_art,shop_sampler,(vec2(modulo(extra,4.),4.+floor(extra/4.))+vec2(section.x,1.-section.y))/vec2(4.,10.875),lod).rgb;
 }else{
  room=textureSampleLevel(shops,shop_sampler,(vec2(modulo(design,2.),9.-floor(design*.5))+section)/vec2(2.,10.),lod).rgb;
 }
 // Which light the trade keeps: warm where people sit, cold where goods are sold.
 let warm=design==4.||design==5.||design==20.||design==21.||design==0.;
 let cold=design==11.||design==22.||design==24.||design==8.||design==13.||design==17.;
 let tint=select(select(vec3(1.,.93,.83),vec3(.92,.98,1.05),cold),vec3(1.05,.80,.55),warm);
 let night=smoothstep(.01,.09,light.control.w);let open=shop_open(code);
 let lamps=mix(1.,open,night);
 var shown=room;
 if(level&&ray.y>0.){
  let at=vec2(fract(hit.x/1.25),hit.z/depth);
  let panel=smoothstep(.12,.15,at.x)*(1.-smoothstep(.55,.58,at.x))*smoothstep(.25,.3,at.y)*(1.-smoothstep(.62,.67,at.y));
  shown=vec3(.52,.51,.48)*(.55+.45*lamps)+tint*panel*select(2.6,.7,warm)*lamps;
 }else if(level){
  let tile=abs(fract(vec2(hit.x,hit.z)/.45)-.5);let joint=smoothstep(.485,.495,max(tile.x,tile.y));
  let stone=mix(vec3(.30,.27,.23),vec3(.42,.40,.37),pick(seed,column,47.));
  shown=stone*(1.-joint*.35)*mix(1.,.6,hit.z/depth);
 }else if(!rear){shown=room*mix(.78,.62,hit.z/depth);}
 // Corners gather shade; daylight reaches in from the window and fades towards the back.
 let edge=min(min(hit.x,width-hit.x)+select(1.,0.,rear||level),min(min(hit.y,height-hit.y)+select(0.,1.,level),depth-hit.z+select(0.,1.,rear)));
 shown*=mix(.62,1.,smoothstep(0.,.32,edge));
 let day=mix(.30,.44,1.-hit.z/depth);
 var gain=mix(vec3(day)+tint*.13,tint*mix(.035,.62,open),night);
 let podium=modulo(floor(code/512.),16.);
 if(podium>.5&&t.w*ray.z>.3){
  let near=face+ray.xy*(.3/ray.z);let base=podium*.1;
  let rows=array<f32,28>(3.,1.,2.,7.,5.,5.,0.,5.,4.,5.,5.,6.,5.,4.,4.,5.,0.,6.,7.,4.,5.,5.,4.,5.,6.,0.,4.,3.);
  let row=rows[u32(clamp(design,0.,27.))];
  let across=fract(near.x/2.2+pick(seed,column,44.));let up=(near.y-base)/1.1;
  if(up>0.&&up<1.){
   let place=vec2(modulo(row,4.)*512.,4096.+floor(row/4.)*256.);
   let goods=textureSampleLevel(shop_art,shop_sampler,(place+clamp(vec2(across,1.-up)*vec2(512.,256.),vec2(2.),vec2(510.,254.)))/vec2(2048.,5568.),min(lod,3.));
   if(goods.a>.25){shown=goods.rgb*mix(.72,1.,smoothstep(0.,.12,up));gain=mix(vec3(.62),tint*mix(.04,.78,open),night);}
  }else if(up<=0.){
   shown=mix(vec3(.40,.35,.28),vec3(.62,.60,.56),step(.5,pick(seed,column,45.)))*mix(.5,.95,smoothstep(-.35,0.,up));
   gain=mix(vec3(.5),tint*mix(.03,.5,open),night);
  }
 }
 return shown*gain;
}
fn interior(f:vec4<f32>,b:f32,frontage:f32,eye:vec3<f32>,n:vec3<f32>,world:vec3<f32>)->vec3<f32>{
 if(frontage>63.5){return shop_room(f,b,frontage,eye,n,world);}
 let width=f.z/b*2.;let height=storey(f).x;let column=floor(f.x/width);let seed=floor(fract(f.w)*32768.);
 let design=modulo(floor(frontage),64.)-1.;
 let depth=1.05;let face=vec2(width*(1.-fract(f.x/width)),f.y);
 let ray=vec3(dot(eye,vec3(n.z,0.,-n.x)),eye.y,max(.001,-dot(eye,n)));
 let times=box_times(face,vec2(width,height),depth,ray);let tx=times.x;let ty=times.y;let tz=times.z;
 let hit=vec3(face,0.)+ray*times.w;
 let v=hit.y/height;let sx=(hit.x-width*.25)/2.2+.5;
 let sy=clamp((hit.y-height*.52)/2.2+.5,v*.28,v*.2+.8);
 let section=clamp(vec2(1.-abs(modulo(sx,2.)-1.),sy),vec2(.012),vec2(.988));
 let uv=(vec2(modulo(design,2.),9.-floor(design*.5))+section)/vec2(2.,10.);
 let lod=clamp(log2(max(distance(camera.eye.xyz,world)/4.,1.)),0.,5.);
 let stock=textureSampleLevel(shops,shop_sampler,uv,lod).rgb;
 let back=mix(lining_at(v,tx,ty,ray.y,hit.z/depth),stock,step(tz,min(tx,ty)+.0001));
 let open=step(.33,pick(seed,column,10.));let night=smoothstep(.01,.09,light.control.w);
 return back*mix(.68,mix(.07,.6,open),night);
}
@group(1) @binding(11) var vinyl:texture_2d<f32>;
struct Film {colour:vec3<f32>,cover:f32,frost:f32};
fn film_box(at:vec2<f32>,a:vec2<f32>,b:vec2<f32>,aa:f32)->f32{
 let edges=smoothstep(a-aa,a+aa,at)*(vec2(1.)-smoothstep(b-aa,b+aa,at));
 return edges.x*edges.y;
}
fn window_film(f:vec4<f32>,bay:f32,frontage:f32)->Film{
 let seed=floor(fract(f.w)*32768.);let index=floor(f.x/bay);let slot=floor(frontage/64.);
 let at=vec2((.5-fract(f.x/bay))*bay,f.y);let dx=dpdx(at);let dy=dpdy(at);
 let aa=max(.002,max(length(dx),length(dy)));
 let choice=pick(seed,index,31.);
 var cover=0.;var colour=vec3(0.);var frost=0.;
 // A modelled front carries its own paper; only frosted film is drawn here.
 if(slot>.5){
  let film=modulo(floor((slot-1.)/32.),4.);
  if(film>1.5){frost=1.-smoothstep(1.55-aa,1.55+aa,at.y);}
  else if(film>.5){frost=film_box(at,vec2(-bay,.95),vec2(bay,1.5),aa);}
  return Film(vec3(.84,.86,.88),frost*.95,frost);
 }
 if(choice>.12&&choice<.37){
  frost=film_box(at,vec2(-bay*.5,.9),vec2(bay*.5,1.5),aa);
  cover=frost*.93;colour=vec3(.84,.86,.88);
   let lines=step(.42,fract((at.y-.95)*24.))*film_box(at,vec2(-bay*.5,1.08),vec2(bay*.5,1.32),aa);
   cover*=1.-lines*.7;
 }else if(choice<.5){
  frost=1.-smoothstep(1.4-aa,1.4+aa,at.y);cover=frost*.95;colour=vec3(.84,.86,.88);
 }
 if(pick(seed,index,36.)<.5){
  let words=array<u32,20>(0u,1u,2u,3u,4u,24u,14u,10u,34u,35u,19u,16u,20u,30u,36u,25u,15u,17u,21u,37u);
  let word=f32(words[u32(clamp(modulo(floor(frontage),64.)-1.,0.,19.))]);
  let wide=min(bay*.8,1.9);let tall=wide/8.;
  let uv=vec2(.5+at.x/wide,(at.y-2.08)/tall+.5);let k=vec2(1./wide,1./(tall*38.));
  let ink=textureSampleGrad(vinyl,shop_sampler,vec2(clamp(uv.x,0.,1.),(37.-word+clamp(uv.y,0.,1.))/38.),dx*k,dy*k).r*film_box(uv,vec2(0.),vec2(1.),aa/wide);
  colour=mix(colour,vec3(.93),ink);cover=max(cover,ink*.95);
 }
 if(pick(seed,index,33.)<.7){
  let v=at-vec2(-bay*.3,1.25);
  let visa=film_box(v,vec2(0.),vec2(.085,.055),aa);let card=film_box(v,vec2(.1,0.),vec2(.185,.055),aa);
  let hours=film_box(v,vec2(0.,.08),vec2(.16,.24),aa);
  let lines=step(.5,fract(v.y*55.))*film_box(v,vec2(.015,.1),vec2(.145,.22),aa);
  colour=mix(colour,vec3(.08,.15,.45),visa);colour=mix(colour,vec3(.92,.92,.9),card);
  colour=mix(colour,vec3(.85,.1,.06),(1.-smoothstep(.015,.019,length(v-vec2(.13,.0275))))*card);
  colour=mix(colour,vec3(.95,.6,.05),(1.-smoothstep(.015,.019,length(v-vec2(.155,.0275))))*card);
  colour=mix(colour,mix(vec3(.9,.9,.88),vec3(.15),lines),hours);cover=max(cover,max(max(visa,card),hours));
 }
 return Film(colour,cover,frost);
}
fn closed_shop(f:vec4<f32>,b:f32,slot:f32,width:f32)->f32{
 if(slot<.5){return shutter(f,b);}
 let guard=modulo(floor((slot-1.)/128.),4.);
 let down=smoothstep(.01,.09,light.control.w)*(1.-shop_open(slot-1.));
 if(guard<1.5){return down*guard;}
 // A roller grille: rods every ten centimetres with staggered links between them.
 let rod=abs(fract(f.y*10.)-.5)*.1;let row=floor(f.y*10.);
 let link=abs(fract(f.x*5.+.5*modulo(row,2.))-.5)*.2;
 let wire=max(1.-smoothstep(.005,.005+max(width,.001),rod),1.-smoothstep(.004,.004+max(width,.001),link));
 return down*mix(.17,wire,1.-smoothstep(.02,.06,width));
}
fn emission(input:Output,f:vec4<f32>,b:f32,frontage:f32,n:vec3<f32>,film:Film,closed:f32)->vec3<f32>{
 let view=normalize(camera.eye.xyz-input.world);let ray=reflect(-view,n);let style=floor(f.w);
 let zone=select(select(select(1.,3.,style==4.),2.,style==3.),0.,style==1.);
 let height=.806*(1.-ray.y/max(length(ray.xz),.001)/.7);
 var street=vec4(0.);if((u32(frame.parameters.z)&2u)==0u){street=textureSampleLevel(strips,strip_sampler,vec2(atan2(ray.z,ray.x)/6.283185307179586+.5,1.-(zone+clamp(height,.01,.99))/7.),1.5);}
 let fresnel=pow(1.-abs(dot(view,n)),4.)*.48+.10;
 let reflection=street.rgb*street.a*fresnel*(1.-smoothstep(.42,.77,ray.y))*(1.-light.control.w*.80);
 let sky=mix(atmosphere.horizon.rgb,atmosphere.zenith.rgb,smoothstep(0.,1.,ray.y))*smoothstep(.01,.40,ray.y)*fresnel*input.sky;
 let stock=interior(f,b,frontage,-view,n,input.world);
 let behind=stock*(1.-film.cover)+vec3(dot(stock,vec3(.3,.59,.11)))*film.frost*.55*smoothstep(.01,.09,light.control.w);
 return (behind*(1.-fresnel)+reflection+sky)*(1.-closed);
}
/// Modelled shopfronts: their glass and rooms are drawn later by shop_glass.wgsl. What mirrors
/// the street without that pass sees the room as a plain wall in the shop's light.
fn shop_stand_in(input:Output)->vec4<f32>{
 if(input.detail.x<2999.5){discard;}
 let open=shop_open(floor(fract(input.detail.x+.002)*100.));let high=smoothstep(.2,2.6,input.color.y);
 let rgb=vec3(.26,.17,.08)*mix(.7,1.3,high)*(open*mix(.25,1.,light.control.z))+(light.sky.rgb+light.ground.rgb)*.03;
 return vec4(max(rgb,vec3(0.)),1.);
}
@fragment fn fs_display(input:Output)->@location(0) vec4<f32>{
 cut(input.world);if(input.detail.x>1999.5){return shop_stand_in(input);}let f=facade_at(input.facade);let b=bays(input.facade,f);
 // Whole numbers only survive interpolation once rounded.
 let frontage=floor(input.detail.w+.5);let closed=closed_shop(f,b,floor(frontage/64.),width_at(f));
 let film=window_film(f,f.z/b,frontage);
 let dx=dpdxCoarse(f.xy);let dy=-dpdyCoarse(f.xy);
 var surface=display_color(f.y,1.,0.,closed)+(film.colour-vec3(.010,.014,.016))*film.cover*(1.-closed);
 if closed>.5 && (u32(frame.parameters.z)&2u)==0u {
  surface=wall_tags(surface,f,input.world,dx,dy,.8);
 }
 let diffuse=surface*input.detail.y*mix(1.,.84,frame.parameters.x);
 let n=normalize(input.geometry_normal);let slope=(scan(f,input.detail).gb-vec2(.5))*(frame.parameters.y*.16);
 let tangent=vec3(n.z,0.,-n.x);let perturbed=normalize((n+tangent*slope.x)+cross(tangent,n)*slope.y);
 let nv=normalize((transforms.view*vec4(transforms.relief_normal*perturbed,0.)).xyz);let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 let hemi=mix(light.ground.rgb,light.sky.rgb,dot(nw,vec3(0.,1.,0.))*.5+.5);
 let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=(vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud))))*(diffuse*vec3(.3183098861837907));
 let indirect=(hemi*(diffuse*vec3(.3183098861837907)))*(input.sky*.7+.3);
 let rgba=max(vec4(direct+indirect+emission(input,f,b,frontage,n,film,closed)+diffuse*source_lamp_light(input.world,nw,true),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}
 return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
