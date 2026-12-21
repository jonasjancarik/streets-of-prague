// What a shiny surface in the street mirrors, at the brightness of the street
// itself: sky with clouds, the houses' sunny and shaded sides, the ground.
// Shared by vehicles and glass. Needs `light`, `clouds` and `cloud_sampler`,
// which every lit family binds; adds no binding of its own.
fn mirror_fresnel(nv:f32,straight_on:f32)->f32{
 let s=1.-clamp(nv,0.,1.);let s2=s*s;return straight_on+(1.-straight_on)*s2*s2*s;
}
fn mirror_sky(r:vec3<f32>)->vec3<f32>{
 let up=clamp(r.y,0.,1.);let low=(1.-up)*(1.-up);let base=light.sky.rgb*.31831;
 let clear=base*mix(vec3(.25,.55,1.),vec3(1.85,1.95,2.),low*low);
 let seen=textureSampleLevel(clouds,cloud_sampler,r.xz/max(r.y,.12)*.13+light.cloud.xy,0.).r;
 let cover=smoothstep(.50,.66,seen)*min(light.cloud.z*1.5,1.)*smoothstep(.06,.30,up);
 return mix(clear,vec3(dot(base,vec3(.3,.59,.11)))*vec3(3.2,3.4,3.6),cover*.75);
}
// Light leaving a pale wall that faces the viewer from direction r. The side of
// the street the sun reaches is several times brighter than the other.
fn mirror_wall(r:vec3<f32>)->vec3<f32>{
 let sunny=max(-dot(r.xz,light.sun.xz),0.)/max(length(r.xz),.001);
 return ((light.sky.rgb+light.ground.rgb)*.5+light.radiance.rgb*(sunny*.75))*.31831;
}
fn mirror_ground(r:vec3<f32>)->vec3<f32>{
 let open=light.sky.rgb*.8+light.radiance.rgb*(max(light.sun.y,0.)*.45);
 // Close under the body its own shadow fills the picture.
 return open*(.31831*.13)*mix(1.,.30,smoothstep(.12,.85,-r.y));
}
