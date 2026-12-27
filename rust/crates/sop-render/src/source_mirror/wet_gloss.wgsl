// A puddle reflects a sharp image. On rough wet stone the same reflection
// spreads mostly along the projected vertical, especially at grazing angles.
// Integrate premultiplied colour and coverage together, so a bright window
// can spread across the roof edge without darkening the reflected sky.
fn wet_reflection(hit:vec4<f32>,film:f32,n:vec3<f32>)->vec4<f32>{
 let tex=ground_mirror_map;
 let s=ground_mirror_sampler;
 if asphalt_frame.control.y<.5 {return textureSampleLevel(tex,s,hit.xy/hit.w,0.);}
 // Each mosaic stone already has its own tilt and bevel. Shift the reflected
 // lookup along those slopes while leaving the surface of puddles level.
 let tilt=clamp(n.xz,vec2(-.16),vec2(.16))*smoothstep(.6,.95,n.y);
 let offset_xz=tilt*(film*min(2.4,.48*max(hit.w,0.)));
 let q=hit+ground_mirror.matrix[0]*offset_xz.x+ground_mirror.matrix[2]*offset_xz.y;
 if q.w<=.01 {return vec4(0.);}
 let uv=q.xy/q.w;
 let edge=min(uv,vec2(1.)-uv);
 let fade=smoothstep(0.,.025,min(edge.x,edge.y));
 let center=textureSampleLevel(tex,s,uv,0.);
 let rough=film*film;
 if rough<.04 {return center*fade;}
 // Project one metre upward at the receiver. This follows camera roll and
 // field of view, rather than assuming a screen-space vertical direction.
 let vertical=ground_mirror.matrix[1];
 let dy=(vertical.xy-uv*vertical.w)/q.w;
 let radius=min(length(dy)*.20,.016)*rough;
 let offset=dy*(radius/max(length(dy),.00001));
 let across=vec2(-offset.y,offset.x)*.18;
 let a=offset*.55+across;
 let b=offset*1.65-across;
 let inner=textureSampleLevel(tex,s,uv+a,0.)+textureSampleLevel(tex,s,uv-a,0.);
 let outer=textureSampleLevel(tex,s,uv+b,0.)+textureSampleLevel(tex,s,uv-b,0.);
 return (center*.40+inner*.21+outer*.09)*fade;
}
