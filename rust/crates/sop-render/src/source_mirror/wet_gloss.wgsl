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
 if rough<.004 {return center*fade;}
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

fn source_wet_image(w:vec3f,lean:vec2f,film:f32,n:vec3f)->vec4f{
 if ground_mirror.control.x<.5 {return vec4f(0.,0.,0.,-1.);}
 let p=vec2f(w.x,-w.z);
 let time=asphalt_frame.control.x;
 let street=asphalt_frame.control.y;
 let rain=asphalt_frame.weather.w;
 let wave=vec2f(road_noise(p*3.+vec2f(time*.7)),road_noise(p*3.+vec2f(17.)-vec2f(time*.6)))-vec2f(.5);
 let o=wave*(rain*.1+.02)*mix(1.,.55,street)+lean*.35;
 // High-frequency offsets otherwise move a reflected window by metres
 // between adjacent pixels. Resolve only the facets the pixel can cover.
 let fine=road_noise(p*97.)-.5;
 let medium=road_noise(p*41.)-.5;
 var variation=(fine+medium)*1.7;
 if street>.5 {
  let coarse=road_noise(p*6.7+vec2f(23.))-.5;
  variation=fine*.38*(1.-smoothstep(.003,.011,wet_pixel))
           +medium*.64*(1.-smoothstep(.008,.025,wet_pixel))
           +coarse*.46*(1.-smoothstep(.04,.18,wet_pixel));
 }
 let to=w.xz-asphalt_frame.eye.xz;
 let along=to/max(length(to),.01)*(variation*film);
 let q=ground_mirror.matrix*vec4f(w.x+o.x+along.x,w.y,w.z-o.y+along.y,1.);
 return clamp(wet_reflection(q,film,n),vec4f(0.),vec4f(24.,24.,24.,1.));
}
