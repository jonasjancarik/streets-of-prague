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

// Source Three187 stone2..4 specialization. MIT source credit: three-LICENSE.
// Keep actual source mask/derivative order; do not move derivatives before cut.
struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct StoneFrame {cut:vec4<f32>,parameters:vec4<f32>};
@group(1) @binding(0) var<uniform> frame:StoneFrame;
@group(1) @binding(1) var plaster:texture_2d<f32>;
@group(1) @binding(2) var plaster_sampler:sampler;
@group(1) @binding(3) var noise_sampler:sampler;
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
// Houses paint their ornament apart from the wall: cream, peach, near white, or
// only a shade lighter. One choice for the whole building.
fn trim_hash(p:vec2<f32>)->f32{var q=fract(vec3(p.x,p.y,p.x)*.1031);q=q+vec3(dot(q,q.yzx+vec3(33.33)));return fract((q.x+q.y)*q.z);}
fn trim_colour(stone:vec3<f32>,base:vec3<f32>,f:vec4<f32>)->vec3<f32>{
 let t=trim_hash(vec2(f32(u32(fract(f.w)*32768.)),5.));
 let light=dot(stone,vec3(.299,.587,.114));let level=clamp(light*1.5+.06,.12,.66);
 if(t<.30){return mix(stone*1.1,vec3(1.10,1.0,.80)*level,.62);}
 if(t<.52){return mix(stone*1.1,vec3(1.24,.96,.72)*level,.66);}
 if(t<.76){return mix(stone*1.1,vec3(1.03,1.01,.95)*level*1.12,.72);}
 return stone*1.16;
}
fn color_at(input:Output,f:vec4<f32>,width:f32)->vec4<f32>{
 let kind=floor(input.detail.z+.5);let base=input.color.rgb;var stone=base*.79;stone=mix(stone,vec3(dot(stone,vec3(.299,.587,.114))),select(.10,.30,kind==4.));
 let dressed=mix(stone,vec3(.67,.61,.50),(floor(fract(f.w)*2048.)-2.*floor(floor(fract(f.w)*2048.)/2.))*.24);
 var wall=stone;if(kind==3.){wall=dressed*1.1;if(input.detail.x>=999.5){wall=trim_colour(stone,base,f);}}else if(kind==4.){wall=stone*.76;
  // Steps of the authored blocks are worn granite, whatever the wall is painted.
  if(input.detail.x>=999.5){let at=input.world.xz*1.0+vec2(input.world.y*.73,input.world.y*.41);let fine=fade(width,.002,.008);let fleck=vnoise(at*310.)*.6+vnoise(at*140.)*.4-.5;let frame_=step(input.detail.w,.031);let warm=mix(vec3(.335,.325,.305),vec3(.46,.40,.315),frame_*(.35+.65*trim_hash(vec2(f32(u32(fract(f.w)*32768.)),3.))));
   wall=warm*(.86+.28*vnoise(at*1.9))*(1.+fleck*.62*fine);}}
 if(frame.parameters.y>.5){wall=mix(wall,grime(wall,f,width),mix(.90,.40,smoothstep(.2,1.6,f.y)));}
 if(kind==3.&&f.y>4.){
  // Dust and soot lie on top of ledges and gather where the rain can't reach.
  let up=normalize(input.geometry_normal).y;
  wall=wall*(1.-.34*smoothstep(.45,.95,up))*mix(vec3(1.),vec3(.80,.77,.73),smoothstep(.35,.95,-up));
 }
 if(kind==3.&&input.detail.x>=999.5&&frame.parameters.y>.5){
  // Run mouldings: sand in the skim, water let through at the joints between
  // lengths, and soot in stripes below everything that sheds rain.
  let house=f32(u32(fract(f.w)*32768.)%997u);let age=trim_hash(vec2(house*1.37+3.,house*.61+11.));let upright=1.-abs(normalize(input.geometry_normal).y);
  let close=fade(width,.0035,.012);wall=wall*(1.+(vnoise(f.xy*240.)*.6+vnoise(f.xy*97.)*.4-.5)*.17*close);
  let run=smoothstep(.58,.80,vnoise(vec2(f.x*11.+house,f.y*.8))*.7+vnoise(vec2(f.x*37.,f.y*1.7+house))*.3);
  wall=mix(wall,wall*vec3(.60,.57,.53),run*upright*mix(.25,.75,age)*fade(width,.05,.18));
  let length_=1.24;let k=floor(f.x/length_+house*.137);let away=abs(fract(f.x/length_+house*.137)-.5)*length_;let leak=trim_hash(vec2(k,house+floor(f.y*.33)));let run_on=step(.045,abs(input.detail.w));
  let seam=run_on*smoothstep(length_*.5-.0022-width*.6,length_*.5-.0008,away)*fade(width,.004,.013);
  let below=run_on*exp(-pow((length_*.5-away)/mix(.02,.09,leak),2.))*step(.55,leak);
  wall=wall*(1.-seam*.38);wall=mix(wall,wall*vec3(.50,.47,.42),below*mix(.35,.85,age)*(.4+.6*upright)*fade(width,.05,.18));
 }
 // NATIVE_STREET_TAGS
 wall=wall*((scan(f,input.detail).r-.5)*.52+1.);var contact=1.;if(kind==2.){contact=clamp(input.detail.w*1.25+1.,.60,1.);}
 // Rain wets the whole wall, and what splashes up from the pavement soaks its foot.
 wall=wall*(input.detail.y*contact*mix(1.,.84-.26*(1.-smoothstep(.08+.05*sin(f.x*2.3),.4+.07*sin(f.x*3.7)+.04*sin(f.x*9.1),f.y)),frame.parameters.x));return vec4(wall,1.);
}
fn relief_view(input:Output,f:vec4<f32>)->vec3<f32>{let n=normalize(input.geometry_normal);let tangent=vec3(n.z,0.,-n.x);let slope=(scan(f,input.detail).gb-vec2(.5))*.41;let perturbed=normalize((n+tangent*vec3(slope.x))+cross(tangent,n)*vec3(slope.y));return normalize((transforms.view*vec4(transforms.relief_normal*perturbed,0.)).xyz);}
@fragment fn fs_hdr(input:Output)->@location(0) vec4<f32>{cut(input.world);let f=facade_at(input.facade);let width=width_at(f);let diffuse=color_at(input,f,width);let nv=relief_view(input,f);let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 let hemi=mix(light.ground.rgb,light.sky.rgb,dot(nw,normalize(vec3(0.,1.,0.)))*.5+.5);
 let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/vec2(2400.)+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=(vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud))))*(diffuse.rgb*vec3(.3183098861837907));
 let indirect=(hemi*(diffuse.rgb*vec3(.3183098861837907)))*(input.sky*.7+.3);let rgba=max(vec4(direct+indirect+diffuse.rgb*source_lamp_light(input.world,nw,true),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),rgba.a);
}
@fragment fn fs_coverage(input:Output)->@location(0) vec4<f32>{cut(input.world);return vec4(1.);}
@fragment fn fs_color(input:Output)->@location(0) vec4<f32>{cut(input.world);let f=facade_at(input.facade);return color_at(input,f,width_at(f));}
@fragment fn fs_emissive(input:Output)->@location(0) vec4<f32>{cut(input.world);return vec4(0.,0.,0.,1.);}
@fragment fn fs_normal_geometry(input:Output)->@location(0) vec4<f32>{cut(input.world);return vec4(normalize(input.geometry_normal),1.);}
@fragment fn fs_normal_relief_view(input:Output)->@location(0) vec4<f32>{cut(input.world);return vec4(relief_view(input,facade_at(input.facade)),1.);}
@fragment fn fs_plaster(input:Output)->@location(0) vec4<f32>{cut(input.world);return scan(facade_at(input.facade),input.detail);}
@fragment fn fs_plaster_uv_footprint(input:Output)->@location(0) vec4<f32>{cut(input.world);let f=facade_at(input.facade);return vec4(plaster_uv(f,input.detail),width_at(f),1.);}
@fragment fn fs_depth_ao(input:Output)->@location(0) vec4<f32>{cut(input.world);return vec4(-input.view_position.z,input.sky*.7+.3,0.,1.);}
