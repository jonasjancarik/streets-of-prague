struct LampFrame {box_xz:vec4<f32>,control:vec4<f32>,shadow:vec4<f32>,near:vec4<f32>};
@group(3) @binding(8) var<uniform> lamp_frame:LampFrame;
@group(3) @binding(9) var lamp_map:texture_2d<f32>;
@group(3) @binding(10) var lamp_high:texture_2d<f32>;
@group(3) @binding(11) var lamp_sampler:sampler;
@group(3) @binding(15) var lamp_open:texture_2d<f32>;
@group(3) @binding(16) var lamp_near:texture_2d<f32>;
fn source_lamp_near_sample(w:vec3<f32>,l:vec4<f32>)->vec4<f32>{
 if(lamp_frame.near.w<.5){return l;}let q=(w.xz-lamp_frame.near.xy)*lamp_frame.near.z;
 let k=1.-smoothstep(.8,1.,max(abs(q.x),abs(q.y)));
 if(k<=0.){return l;}return mix(l,textureSampleLevel(lamp_near,lamp_sampler,vec2(q.x*.25+.25,.5-q.y*.5),0.),k);
}
struct SourceLampLow {light:vec4<f32>,reference:vec4<f32>};
fn source_lamp_low(w:vec3<f32>,at:vec2<f32>)->SourceLampLow{
 var l=source_lamp_near_sample(w,textureSampleLevel(lamp_map,lamp_sampler,at,0.));var reference=l;
 if(lamp_frame.shadow.z>.5){let o=textureSampleLevel(lamp_open,lamp_sampler,at,0.);let oy=w.y-(o.a/max(dot(o.rgb,vec3(.3,.59,.11)),.0001)+lamp_frame.control.x);l=vec4(mix(l.rgb,o.rgb,smoothstep(2.2,3.4,oy)),l.a);reference=o;}
 return SourceLampLow(l,reference);
}
fn source_lamp_from(l:vec4<f32>,reference:vec4<f32>,world_y:f32,normal_y:f32,roofs:bool,low:vec2<f32>)->vec3<f32>{
 let dy=world_y-(reference.a/max(dot(reference.rgb,vec3(.3,.59,.11)),.0001)+lamp_frame.control.x);
 let facing=select(vec2(.5,.8),vec2(.34,.57),roofs);let over=select(vec2(3.5,5.5),vec2(1.2,2.2),roofs);
 let k=(1.-smoothstep(3.,11.,dy))*smoothstep(low.x,low.y,dy)*(1.-smoothstep(facing.x,facing.y,normal_y)*smoothstep(over.x,over.y,dy));return l.rgb*k;
}
fn source_lamp_base(w:vec3<f32>,normal_y:f32,roofs:bool)->vec3<f32>{
 if lamp_frame.control.y<=.005 {return vec3(0.);}
 let uv=(w.xz-lamp_frame.box_xz.xy)*lamp_frame.box_xz.zw*.5+vec2(.5);
 if any(uv<vec2(0.))||any(uv>vec2(1.)){return vec3(0.);}
 let at=vec2(uv.x,1.-uv.y);
 let low=source_lamp_low(w,at);var c=source_lamp_from(low.light,low.reference,w.y,normal_y,roofs,vec2(-22.,-16.));
 if lamp_frame.control.w>.5 {let h=textureSampleLevel(lamp_high,lamp_sampler,at,0.);c+=source_lamp_from(h,h,w.y,normal_y,roofs,vec2(-5.,-2.5));}
 return c*lamp_frame.control.y;
}
fn source_lamp_particle(w:vec3<f32>)->vec3<f32>{return source_lamp_base(w,-1.,false);}
fn source_lamp_light(w:vec3<f32>,n:vec3<f32>,roofs:bool)->vec3<f32>{
 let c=source_lamp_base(w,n.y,roofs);return c/(1.+dot(c,vec3(.3,.59,.11))/.85*(1.-smoothstep(.3,.7,n.y)));
}
