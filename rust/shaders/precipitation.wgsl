// src/weather.ts WeatherFx + webgpu/weather.ts. No gameplay random or timer.
struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct Frame{view:mat4x4<f32>,centre:vec4<f32>,wind_time:vec4<f32>,rain:vec4<f32>,snow:vec4<f32>,extent:vec4<f32>,cover:vec4<f32>,reserved:array<vec4<f32>,2>};
@group(1) @binding(0) var<uniform> f:Frame;
@group(1) @binding(1) var<storage,read> seeds:array<vec4<f32>>;
@group(1) @binding(2) var cover:texture_2d<f32>;
struct Out{@builtin(position) position:vec4<f32>,@location(0) colour:vec4<f32>,@location(1) corner:vec2<f32>};
fn drop_at(seed:vec4<f32>,fall:f32,sway:f32)->vec3<f32>{let own=fract((seed.x+seed.y+seed.z)*97.);let size=pow(1.5,ceil(log(f.centre.w)/log(1.5)-own)+own);let t=f.wind_time.w;let drift=f.wind_time.yz*t+sway*vec2(sin(t*.9+seed.w*6.28),cos(t*.7+seed.w*4.1));let lo=f.centre.xz-size*.5;let xz=lo+fract(seed.xz+(drift-lo)/size)*size;let y=f.centre.y+fract(seed.y-(t*fall+f.centre.y)/f.wind_time.x)*f.wind_time.x;return vec3(xz.x,y,xz.y);}
fn exposure(p:vec3<f32>)->f32{if f.extent.w<.5{return 1.;}let a=smoothstep(.45,1.8,distance(p,camera.eye.xyz));let uv=(p.xz-f.cover.xy)/f.cover.z;if f.cover.w<.5||any(uv<vec2(0.))||any(uv>=vec2(1.)){return a;}let rg=textureLoad(cover,vec2<i32>(floor(uv*36.)),0).rg;let top=dot(rg,vec2(65280.,255.))/16.-1024.;return a*smoothstep(-.08,.22,p.y-top);}

// Actual current Source grade, after display tint + per-drop lamplight. Existing
// frame192 reserved[0] carries raw display tint/exposure; no extra buffer.
fn weather_display_to_scene(d:vec3<f32>)->vec3<f32>{
 let seen=min(select(pow((d+.055)/1.055,vec3(2.4)),d/12.92,d<=vec3(.04045)),vec3(.7));
 let exposure=f.reserved[0].w;if exposure<0.{return seen/max(-exposure,.001);}
 let l=dot(seen,vec3(.2126,.7152,.0722));let y=clamp((seen-l)/.9+l,vec3(0.),vec3(.999));let a=2.51-2.43*y;let b=.15-.59*y;
 return(-b+sqrt(b*b+4.*a*.14*y))/(2.*a)/max(exposure,.001);
}

// Both ends of a streak and all six flake vertices share the same seed.
// Only reject a whole primitive when Source step(seed.w, amount) is zero.
fn dry_particle()->Out {
 return Out(vec4(0.,0.,-1.,1.),vec4(0.),vec2(0.));
}
@vertex fn rain_vertex(@builtin(vertex_index) v:u32,@builtin(instance_index) i:u32)->Out{let seed=seeds[i];
 if seed.w>f.rain.w {return dry_particle();}
 let tail=f32(v);
 let start=drop_at(seed,9.,0.);
 var span=mix(.9+seed.w*.6,.15+seed.w*.14,f.extent.w);
 var opacity=1.;
 let lens=f.reserved[1];
 if lens.x>0. {
  // Distant drops retain their speed. The nearest drops would otherwise
  // become solid white dashes through a long lens or against a shop.
  let depth=max(.05,-(f.view*vec4(start,1.)).z);
  span=min(span*lens.x,depth*lens.z);
  opacity=lens.y;
 }
 let p=start-normalize(vec3(f.wind_time.y,-9.,f.wind_time.z))*tail*span;
 var o:Out;o.position=camera.view_projection*vec4(p,1.);
 let lit=1.-exp(source_lamp_particle(vec3(p.x,f.centre.y,p.z))*(-2.5));
 o.colour=vec4(weather_display_to_scene(f.reserved[0].rgb+lit),(1.-tail*.7)*exposure(p)*(.35+max(lit.r,lit.g)*.6)*opacity);
 o.corner=vec2(0.);return o;}
@fragment fn rain_fragment(i:Out)->@location(0) vec4<f32>{return i.colour;}
@vertex fn snow_vertex(@builtin(vertex_index) v:u32,@builtin(instance_index) i:u32)->Out{let seed=seeds[13000u+i];
 if seed.w>f.snow.w {return dry_particle();}
 let p=drop_at(seed,1.1*(.7+seed.w*.6),.8);let mv=f.view*vec4(p,1.);let scale=f.extent.z;let size=select(max(1.5,scale*(.12+.1*seed.w)/max(.1,-mv.z)),clamp(scale*(.017+.024*seed.w)/max(.1,-mv.z),1.,scale*.007),f.extent.w>.5);let corners=array<vec2<f32>,6>(vec2(-1.,-1.),vec2(1.,-1.),vec2(-1.,1.),vec2(-1.,1.),vec2(1.,-1.),vec2(1.,1.));let corner=corners[v];var o:Out;let clip=camera.view_projection*vec4(p,1.);o.position=vec4(clip.xy+corner*size/f.extent.xy*clip.w,clip.zw);let lit=1.-exp(source_lamp_particle(vec3(p.x,f.centre.y,p.z))*(-1.5));let colour=min(max(f.reserved[0].rgb*1.3,vec3(.32,.34,.38))+lit,vec3(1.));o.colour=vec4(weather_display_to_scene(colour),exposure(p)*.9);o.corner=corner;return o;}
@fragment fn snow_fragment(i:Out)->@location(0) vec4<f32>{return vec4(i.colour.rgb,i.colour.a*(1.-smoothstep(.3,1.,length(i.corner))));}
