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
