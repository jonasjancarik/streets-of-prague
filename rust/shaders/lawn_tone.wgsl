// The colour of a lawn over metres, for the ground and for the blades that stand on it.
// `seen` is how much of a metre-sized change the picture still shows.
fn lawn_tone(c0:vec3<f32>,p:vec2<f32>,season:vec4<f32>,clump:f32,seen:f32)->vec3<f32>{
 var c=c0*season.rgb*mix(vec3(.72,.68,.70),vec3(1.20,1.14,1.02),smoothstep(.22,.78,road_fbm(p*.18)));
 let dry=clamp(smoothstep(.55,.75,road_fbm(p*.04+vec2(7.)))*season.w,0.,1.);
 c=mix(c,c*vec3(1.12,1.05,.78),dry);
 c=mix(c,c*vec3(1.05,.9,.7),smoothstep(.6,.8,road_fbm2(p*.15+vec2(3.)))*.6);
 c=mix(c,c*vec3(.84,.92,.96),smoothstep(.55,.8,clump)*seen*.7);
 return mix(c,c*vec3(1.1,1.04,.86),(1.-smoothstep(.2,.45,clump))*seen*.45);
}
fn lawn_clump(p:vec2<f32>)->f32{return road_noise(p*.85+vec2(41.));}
// What the lawn sheet (assets/ground/lawn.py) shows, from thatch over green to dry blades.
fn lawn_blade(c:vec3<f32>,v:f32)->vec3<f32>{
 let grey=dot(c,vec3(.3,.59,.11));
 var o=mix(grey*vec3(.56,.46,.28),c*vec3(.80,.86,.88),smoothstep(.10,.34,v));
 o=mix(o,c*vec3(1.52,1.44,1.30),smoothstep(.34,.70,v));
 return mix(o,grey*vec3(2.15,1.85,1.18),smoothstep(.74,.92,v));
}
