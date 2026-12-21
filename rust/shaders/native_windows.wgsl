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
@group(1) @binding(8) var facade_atlas:texture_2d_array<f32>;
@group(1) @binding(9) var facade_sampler:sampler;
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
 if((u32(frame.parameters.z)&2u)!=0u){return base;}
 let seed=fract(f.w)*97.;var c=base*(fbm2(vec2(f.x*.1+seed,f.y*.07))*.34+.76);
 let streak=vnoise(vec2(f.x*3.4+seed,f.y*.09));
 let run=smoothstep(.35,.75,vnoise(vec2(f.x*.8+seed,f.y*.32)));
 c=c*(1.-smoothstep(.55,.8,streak)*run*.3*fade(width,.05,.175));c=c*mix(.66,1.,smoothstep(0.,1.4,f.y));
 if(f.y<.75){let edge=fbm2(vec2(f.x*1.1+seed,3.7))*.55+.16;let splash=(1.-smoothstep(edge*.35,edge,f.y))*fade(width,.1,.35);c=mix(c,c*vec3(.74,.71,.66),splash*.75)*mix(.6,1.,smoothstep(0.,.14,f.y));}
 if(width<.085){let mottle=(vnoise(vec2(f.x*.9,f.y*1.2)+vec2(seed))-.5)*.2*fade(width,.024,.08399999999999999);let grain=(vnoise(f.xy*47.)-.5)*.09*fade(width,.008,.027999999999999997);c=c*(1.+mottle+grain);}return c;
}
fn modulo(a:f32,b:f32)->f32{return a-b*floor(a/b);}
fn storey(f:vec4<f32>)->vec2<f32>{
 let style=u32(min(floor(f.w),4.));
 let fit=modulo(floor(fract(f.w)*1024.),32.);return vec2(f_ground(style),f_storey(style)*(fit*(.45/31.)+.8));
}
fn bays(raw:vec4<f32>,f:vec4<f32>)->f32{
 let st=storey(f);let row=select(floor((f.y-st.x)/st.y)+1.,0.,f.y<st.x);
 let rows=floor(raw.z/1024.);let style=floor(f.w);if(style>=5.||(rows>.5&&row>rows-1.5)){return 0.;}
 let look=min(modulo(floor(fract(f.w)*32768.),16.),13.);
 let pitch=select(f_bay(u32(min(style,4.))),3.8,look==13.);return floor(f.z/pitch+.5);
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
fn interior(f:vec4<f32>,b:f32,frontage:f32,eye:vec3<f32>,n:vec3<f32>,world:vec3<f32>)->vec3<f32>{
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
 let trim=mix(vec3(.155,.115,.078),vec3(.30,.265,.213),smoothstep(.12,.16,v));
 let flat=select(vec3(.125,.081,.055),vec3(.39,.35,.28),ray.y>0.);
 let lining=select(flat,trim,tx<ty)*mix(1.,.62,hit.z/depth);let rear=step(tz,min(tx,ty)+.0001);
 let open=step(.33,pick(seed,column,10.));let night=smoothstep(.01,.09,light.control.w);
 return mix(lining,stock,rear)*mix(.68,mix(.07,.6,open),night);
}
fn emission(input:Output,f:vec4<f32>,b:f32,n:vec3<f32>)->vec3<f32>{
 let view=normalize(camera.eye.xyz-input.world);let ray=reflect(-view,n);let style=floor(f.w);
 let zone=select(select(select(1.,3.,style==4.),2.,style==3.),0.,style==1.);
 let height=.806*(1.-ray.y/max(length(ray.xz),.001)/.7);
 var street=vec4(0.);if((u32(frame.parameters.z)&2u)==0u){street=textureSampleLevel(strips,strip_sampler,vec2(atan2(ray.z,ray.x)/6.283185307179586+.5,1.-(zone+clamp(height,.01,.99))/7.),1.5);}
 let fresnel=pow(1.-abs(dot(view,n)),4.)*.48+.10;
 let reflection=street.rgb*street.a*fresnel*(1.-smoothstep(.42,.77,ray.y))*(1.-light.control.w*.80);
 let sky=mix(atmosphere.horizon.rgb,atmosphere.zenith.rgb,smoothstep(0.,1.,ray.y))*smoothstep(.01,.40,ray.y)*fresnel*input.sky;
 let stock=interior(f,b,input.detail.w,-view,n,input.world);
 return (stock*(1.-fresnel)+reflection+sky)*(1.-shutter(f,b));
}

// Same dense source uniform tables; never initialize local arrays per pixel.
struct FacadeTables {values:array<vec4<f32>,136>};
@group(1) @binding(10) var<uniform> tables:FacadeTables;
fn table_at(i:u32)->f32{return tables.values[i/4u][i%4u];}
fn f_up(i:u32)->f32{return table_at(0u+i);}
fn f_door(i:u32)->f32{return table_at(84u+i);}
fn f_wall(i:u32)->f32{return table_at(126u+i);}
fn f_mod(i:u32)->f32{return table_at(182u+i);}
fn f_panel(i:u32)->f32{return table_at(196u+i);}
fn f_elevation(i:u32)->f32{return table_at(244u+i);}
fn f_street_width(i:u32)->f32{return table_at(384u+i);}
fn f_bay(i:u32)->f32{return table_at(528u+i);}
fn f_ground(i:u32)->f32{return table_at(533u+i);}
fn f_storey(i:u32)->f32{return table_at(538u+i);}
fn look_of(f:vec4<f32>)->f32{return min(modulo(floor(fract(f.w)*32768.),16.),13.);}
fn composition(f:vec4<f32>)->f32{return floor(fract(f.w*32768.)*8.);}
fn seed_of(f:vec4<f32>)->f32{return (floor(fract(f.w)*32768.)+.5)/32768.;}
fn hash_of(a:f32,b:f32)->f32{return fract(sin(a*127.1+b*311.7)*43758.5453);}
fn luma(c:vec3<f32>)->f32{return dot(c,vec3(.299,.587,.114));}
fn street_layer(f:vec4<f32>,b:f32,cell:vec2<f32>)->f32{
 let seed=modulo(floor(fract(f.w)*32768.),997.);let look=look_of(f);let comp=composition(f);let ground=f.y<storey(f).x;
 if(floor(f.w)==3.){
  let renovated=look==10.;let offset=select(0u,24u,renovated)+select(0u,12u,fract(f.w)>=.5)+select(6u,0u,ground);
  let end=select(select(27.,33.,ground),select(120.,127.,ground),renovated);
  var layer=select(f_panel(offset+u32(modulo(cell.x,6.))),end,b<3.);
  if((layer==122.||layer==123.)&&pick(seed,cell.x+(cell.y+1.)*23.,11.)<.38){layer=125.;}return layer;
 }
 if(ground){
  let run=min(b,8.);let door=floor(pick(seed,0.,1.)*run);let residential=floor(f.w)<2.&&comp>=5.;
  if(modulo(cell.x,run)==door){let portal=f_door(u32(look*3.+floor(pick(seed,floor(cell.x/run),2.)*3.)));return select(select(portal,18.,portal==19.),f_door(u32(look*3.)),residential);}
  if(residential){let plain=modulo(cell.x,run)==modulo(door+1.,run);return f_elevation(u32(look*10.)+select(8u,9u,plain));}
  return f_wall(u32(look*4.+floor(pick(seed,floor(cell.x/3.),3.)*4.)));
 }
 if(look==13.){return select(77.,113.,b>=4.&&(cell.x==0.||cell.x==b-1.));}
 if(look==4.){return f_up(u32(look*6.+floor(pick(seed,cell.y+1.,4.)*6.)));}
 let edge=min(cell.x,b-1.-cell.x);let rhythm=modulo(comp,3.);
 let accent=b>=3.&&select(select(modulo(edge,2.)==1.,edge==floor((b-1.)/2.),rhythm==1.),edge==0.,rhythm==0.);
 let role=select(select(3.,2.,cell.y==1.),select(0.,1.,accent),cell.y==0.||look==8.);
 return f_elevation(u32(look*10.+modulo(comp,2.)*4.+role));
}
// Source webgpu/buildings.ts facadeModules without an explicit close layer.
// Ordinary overhead varies a building by floor, or by column on panel looks.
fn overhead_layer(f:vec4<f32>,cell:vec2<f32>)->f32{
 let seed=seed_of(f)*97.;let look=look_of(f);
 if(f.y<storey(f).x){
  let r=hash_of(seed,cell.x);
  if(r<.18){return f_door(u32(look*3.+floor(r/.18*3.)));}
  return f_wall(u32(look*4.+floor(hash_of(cell.x,seed)*4.)));
 }
 let key=select(cell.y+7.,cell.x+50.,look==3.||look==10.);
 return f_up(u32(look*6.+floor(hash_of(seed,key)*6.)));
}
fn module_layout(f:vec4<f32>,b:f32,cell:vec2<f32>,specified:f32,street:bool,close_layer:bool)->vec3<f32>{
 let look=look_of(f);let st=storey(f);var layer=specified;
 if(!close_layer||specified<0.){
  if(close_layer||street||floor(f.w)==3.||look==13.){layer=street_layer(f,b,cell);}
  else{layer=overhead_layer(f,cell);}
 }
 let width=select(f_mod(u32(look)),f_street_width(u32(layer)),street||look==13.);
 return vec3(layer,min(f.z/b,width),select(st.y,st.x,street&&f.y<st.x));
}
fn module_at(input:Output,f:vec4<f32>,b:f32,dx:vec4<f32>,dy:vec4<f32>,close_layer:bool)->vec3<f32>{
 let st=storey(f);let q=vec2(f.x/f.z*b,select((f.y-st.x)/st.y,clamp(f.y/st.x,0.,.999),f.y<st.x));let cell=floor(q);let uv=fract(q);let bay=f.z/b;
 let layout_data=module_layout(f,b,cell,floor(input.detail.x+.5),(u32(frame.parameters.z)&4u)==0u,close_layer);
 let layer=layout_data.x;let mw=layout_data.y;let edge=select(.016,.001,floor(f.w)==3.);
 let u=clamp((uv.x-.5)*bay/mw+.5,edge,1.-edge);let k=vec2(1./mw,1./layout_data.z);
 let tm=textureSampleGrad(facade_atlas,facade_sampler,vec2(u,1.-uv.y),i32(layer),dx.xy*k,dy.xy*k);let t=tm.rgb;let base=input.color.rgb;
 let two=modulo(floor(fract(f.w)*2048.),2.);let plaster=mix(base,mix(base,vec3(.85,.79,.67),.6),tm.a*two);
 let hi=max(t.r,max(t.g,t.b));let sat=(hi-min(t.r,min(t.g,t.b)))/max(hi,.001);var result=mix(t,t*plaster/.55,1.-smoothstep(.08,.2,sat));
 if(floor(f.w)==3.){
  var coat=mix(vec3(luma(base)),vec3(.66,.65,.60),.55);
  if(look_of(f)==10.&&layer>=120.&&layer<=124.&&layer!=122.&&layer!=123.){
   let tone=modulo(composition(f),4.);let accent=select(select(select(vec3(.23,.38,.53),vec3(.25,.43,.37),tone<3.),vec3(.69,.40,.11),tone<2.),vec3(.49,.17,.11),tone<1.);
   coat=mix(base,accent,.80);
  }result=mix(t,t*coat/.55,tm.a);
 }return result;
}
fn cloth_at(wall:vec3<f32>,input:Output,f:vec4<f32>,b:f32)->vec3<f32>{
 if(!(input.detail.w>0.&&input.detail.w<.74)){return wall;}
 let n=normalize(input.geometry_normal);let eye=normalize(camera.eye.xyz-input.world);let shift=.12/max(.19,dot(eye,n));let bay=f.z/b;
 let x=(fract(f.x/bay)-.5)*bay-dot(eye,vec3(-n.z,0.,n.x))*shift;let st=storey(f);let y=f.y-eye.y*shift;
 let h=select((y-st.x)/st.y-floor((f.y-st.x)/st.y),y/st.x,f.y<st.x);let blind=input.detail.w<.35;let p=fract(input.detail.w*17.7);
 let covered=select(smoothstep(0.,.025,abs(x)-mix(.12,.53,p)),smoothstep(0.,.012,h-mix(.32,.71,p)),blind);
 let fold=select(cos(x*42.)*.15+.82,.88,blind);let cloth=mix(vec3(.24,.21,.16),vec3(.47,.45,.39),p)*fold;
 return mix(wall,cloth,covered*.82);
}
fn room_at(at:vec2<f32>,size:vec2<f32>,along:vec3<f32>,ray:vec3<f32>,n:vec3<f32>,p:f32)->vec3<f32>{
 let d=vec3(dot(ray,along),ray.y,max(-dot(ray,n),.02));let pos=at*size;
 let tx=select(pos.x,size.x-pos.x,d.x>0.)/max(abs(d.x),.0001);let ty=select(pos.y,size.y-pos.y,d.y>0.)/max(abs(d.y),.0001);let tz=4.2/d.z;
 let travel=clamp(min(min(tx,ty),tz),0.,tz);let hit=vec3(pos,0.)+d*travel;let deep=hit.z/4.2;let across=hit.x/size.x;let up=hit.y/size.y;
 let thing=step(abs(across-mix(.25,.75,fract(p*5.7))),.11)*step(up,mix(.55,.78,fract(p*3.1)))*step(mix(.02,.4,step(.5,fract(p*9.3))),up);
 let back=vec3(.8,.74,.62)*mix(.6,1.,smoothstep(.3,.34,up))*mix(1.,.45,thing);let side=vec3(.6,.55,.46);
 let glow=max(1.5-length(vec2(hit.x-size.x*.5,hit.z-4.2*.45))*.4,.7);let flat=select(vec3(.36,.25,.16),vec3(.95,.93,.88)*glow,d.y>0.);
 let surface=select(select(flat,side,tx<=travel+.001),back,tz<=travel+.001);let lit=surface*mix(1.1,.6,deep);
 let blind=step(p,.28)*step(mix(.45,.75,fract(p*17.3)),at.y);return mix(lit,vec3(.85,.8,.7),blind);
}
// What a house window mirrors: the houses over the way, sky above their roofs and
// the street below. `high` metres up the wall, `pane` tells windows apart, `part`
// is the place across the bay, `pixel` metres to a pixel.
fn pane_mirror(world:vec3<f32>,high:f32,wall:vec3<f32>,pane:vec2<f32>,part:f32,pixel:f32)->vec3<f32>{
 let view=normalize(camera.eye.xyz-world);let along=vec3(wall.z,0.,-wall.x);
 // No two casements hang quite true, so each shows its own piece of the street.
 let leaf=pane+vec2(step(.5,part)*.37,0.);let near=1.-smoothstep(.10,.45,pixel);
 let n=normalize(wall+(along*(hash_of(leaf.x,leaf.y)-.5)*.050+vec3(0.,(hash_of(leaf.y+7.3,leaf.x)-.5)*.034,0.))*near);
 let share=mirror_fresnel(dot(view,n),.15);let r=reflect(-view,n);
 let out=max(dot(r,wall),.02);let far=14./out;
 // Follow the mirrored line of sight across a street of ordinary width.
 let hit=high+r.y*far;let place=dot(world,along)+dot(r,along)*far;
 let house=floor(place/19.);let roof=17.+4.*(hash_of(house,3.1)-.5);
 let open=smoothstep(-.3-pixel*8.,.3+pixel*8.,hit-roof);
 let sky=mirror_sky(vec3(r.x,max(r.y,.02),r.z));
 var front=vec3(.42);
 if((u32(frame.parameters.z)&2u)==0u){
  let lod=clamp(log2(max(pixel*(1.+far*.06)*7.,1.)),.5,5.);
  front=textureSampleLevel(strips,strip_sampler,vec2(place/150.,1.-(1.+mix(.96,.37,clamp(hit/roof,0.,1.)))/7.),lod).rgb;
 }
 // Between two house fronts the shaded one is lit by the sunny one.
 let wall_light=mirror_wall(r)+light.radiance.rgb*(.12*.31831);
 let lit=mix(mirror_ground(r),front*wall_light*1.25,smoothstep(-.4,.4,hit));
 let sun=light.radiance.rgb*(24.*pow(max(dot(r,light.sun.xyz),0.),1800.)*open*near);
 return (mix(lit,sky,open)+sun)*share;
}
// By day a pane isn't black behind: net curtains, drapes at the sides, a blind part
// way down or the pale back of a room, in the light that falls through the window.
fn pane_cloth(at:vec2<f32>,pane:vec2<f32>,view:vec3<f32>,wall:vec3<f32>,wide:f32)->vec3<f32>{
 let p=hash_of(pane.x+1.7,pane.y);let q=hash_of(pane.y+5.1,pane.x);
 let slip=vec2(dot(view,vec3(wall.z,0.,-wall.x)),view.y)/max(dot(view,wall),.25);
 let near=at-slip*vec2(.06/max(wide,.5),.03);let fine=1.-smoothstep(.004,.03,fwidth(at.x));
 let fold=1.+.09*fine*cos(near.x*wide*(30.+q*22.)+q*9.+2.2*sin(near.x*wide*(5.+q*4.)+p*20.));
 let net=select(0.,mix(.10,.24,q)*fold*(1.-smoothstep(.0,.02,near.y-select(1.1,.62,q<.3))),p<.52);
 let drapes=select(0.,.13*fold*smoothstep(0.,.02,abs(near.x-.5)-mix(.17,.30,q)),p>.40&&p<.72);
 let blind=select(0.,.26*smoothstep(0.,.012,near.y-mix(.35,.8,q)),p>.72&&p<.86);
 let deep=at-slip*vec2(.45,.40);let room=.030*smoothstep(.35,1.1,deep.y)+.012*step(.5,fract(deep.x*1.4+q));
 let tone=mix(vec3(1.,.93,.80),vec3(.95,.98,1.),q);
 return tone*(max(max(net,drapes),blind)+room);
}
fn window_glow(input:Output,f:vec4<f32>,b:f32,diffuse:vec3<f32>,bn:vec3<f32>,dwx:vec3<f32>,dwy:vec3<f32>,dfx:f32,dfy:f32)->vec3<f32>{
 var g=vec3(0.);let windows=light.control.w;let st=storey(f);let cell=vec2(floor(f.x/f.z*b),floor((f.y-st.x)/st.y));
 let dark=1.-smoothstep(.13,.22,luma(diffuse)/max(luma(input.color.rgb),.02));let glass=select(dark*smoothstep(1.03,1.12,diffuse.b/max(diffuse.r,.01)),dark,f.y<st.x);
 if(windows>.005&&bn.y<.15&&f.z>.1&&b>.5){
  let wall0=vec3(bn.z,0.,-bn.x);let turned=dot(wall0,dwx)*dfx+dot(wall0,dwy)*dfy;let along=wall0*select(1.,-1.,turned<0.);let eye=normalize(input.world-camera.eye.xyz);
  let lit=step(hash_of(cell.x+seed_of(f)*97.,cell.y),windows*select(1.,1.6,f.y<st.x));
  let lamp=mix(vec3(1.,.62,.3),vec3(1.,.8,.55),hash_of(cell.y,cell.x));
  let in_bay=vec2(fract(f.x/f.z*b),select(fract((f.y-st.x)/st.y),clamp(f.y/st.x,0.,1.),f.y<st.x));
  var seen=vec3(1.);if((u32(frame.parameters.z)&1u)!=0u){seen=room_at(in_bay,vec2(f.z/b,select(st.y,st.x,f.y<st.x)),along,eye,bn,hash_of(cell.x+3.7,cell.y+seed_of(f)*31.))*.78;}
  g=lamp*lit*glass*.55*seen;
 }
 if(bn.y<.15&&f.z>.1&&b>.5){
  g=g+pane_mirror(input.world,f.y,bn,vec2(cell.x+seed_of(f)*53.,cell.y),fract(f.x/f.z*b),length(dwx)+length(dwy))*glass*mix(.45,1.,input.sky);
  // Panes that carry their own cloth, and authored rooms, keep them.
  if(input.detail.x<299.5&&!(input.detail.w>0.&&input.detail.w<.74)){
   let at=vec2(fract(f.x/f.z*b),select(fract((f.y-st.x)/st.y),clamp(f.y/st.x,0.,1.),f.y<st.x));
   g=g+pane_cloth(at,vec2(cell.x+seed_of(f)*53.,cell.y),normalize(camera.eye.xyz-input.world),bn,f.z/b)*(light.sky.rgb+light.ground.rgb)*(glass*.12*mix(.5,1.,input.sky));
  }
 }return g;
}
@fragment fn fs_windows(input:Output)->@location(0) vec4<f32>{
 cut(input.world);let f=facade_at(input.facade);let b=bays(input.facade,f);let kind=floor(input.detail.z+.5);
 let dx=dpdxCoarse(f);let dy=-dpdyCoarse(f);let dwx=dpdxCoarse(input.world);let dwy=-dpdyCoarse(input.world);
 var diffuse=module_at(input,f,b,dx,dy,true);if(kind==1.){diffuse=cloth_at(diffuse,input,f,b);}
 diffuse=diffuse*(input.detail.y*mix(1.,.84,frame.parameters.x));
 let n=normalize(input.geometry_normal);let slope=(scan(f,input.detail).gb-vec2(.5))*(frame.parameters.y*.16);let tangent=vec3(n.z,0.,-n.x);
 let perturbed=normalize((n+tangent*slope.x)+cross(tangent,n)*slope.y);let nv=normalize((transforms.view*vec4(transforms.relief_normal*perturbed,0.)).xyz);let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 var glow=vec3(0.);if(kind==1.){
  let view=normalize(camera.eye.xyz-input.world);let ray=reflect(-view,n);let style=floor(f.w);let zone=select(select(select(1.,3.,style==4.),2.,style==3.),0.,style==1.);
  let height=.806*(1.-ray.y/max(length(ray.xz),.001)/.7);var street=vec4(0.);if((u32(frame.parameters.z)&2u)==0u){street=textureSampleLevel(strips,strip_sampler,vec2(atan2(ray.z,ray.x)/6.283185307179586+.5,1.-(zone+clamp(height,.01,.99))/7.),1.5);}
  let fresnel=pow(1.-abs(dot(view,n)),4.)*.48+.10;let reflection=street.rgb*street.a*fresnel*(1.-smoothstep(.42,.77,ray.y))*(1.-light.control.w*.8);
  glow=window_glow(input,f,b,diffuse,nw,dwx,dwy,dx.x,dy.x)*.72+reflection;
 }
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=(vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud))))*(diffuse*vec3(.3183098861837907));
 let indirect=(hemi*(diffuse*vec3(.3183098861837907)))*(input.sky*.7+.3);let rgba=max(vec4(direct+indirect+glow+diffuse*source_lamp_light(input.world,nw,true),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
