// Three187 Lambert/Phong/Hemisphere + source cloud attenuation.
// MIT Three portions: rust/licenses/three-LICENSE.txt. Uses source_fresnel.
fn base_hemi(n:vec3<f32>,sky:vec3<f32>,ground:vec3<f32>)->vec3<f32>{return mix(ground,sky,n.y*.5+.5);}
fn base_cloud_lit(sample:f32,strength:f32)->f32{return 1.-strength*smoothstep(.56,.66,sample);}
fn base_cloud_uv(world:vec2<f32>,offset:vec2<f32>,span:f32)->vec2<f32>{return world/span+offset;}
fn base_lambert(color:vec3<f32>,n:vec3<f32>,sun:vec3<f32>,radiance:vec3<f32>,hemi:vec3<f32>,cloud:f32,ao:f32)->vec3<f32>{
 let irradiance=clamp(dot(n,sun),0.,1.)*(radiance*cloud);let diffuse=color*(1./3.141592654);
 return irradiance*diffuse+(hemi*diffuse)*ao;
}
fn base_phong_brdf(n:vec3<f32>,v:vec3<f32>,sun:vec3<f32>,f0:vec3<f32>,shine:f32)->vec3<f32>{
 let half_dir=normalize(sun+v);let nh=clamp(dot(n,half_dir),0.,1.);let vh=clamp(dot(v,half_dir),0.,1.);
 let f=source_fresnel(f0,1.,vh);let d=((shine*.5+1.)*(1./3.141592654))*pow(nh,shine);return (f*.25)*d;
}
fn base_phong_specular(n:vec3<f32>,v:vec3<f32>,sun:vec3<f32>,radiance:vec3<f32>,f0:vec3<f32>,shine:f32,cloud:f32)->vec3<f32>{
 let irradiance=clamp(dot(n,sun),0.,1.)*(radiance*cloud);return irradiance*base_phong_brdf(n,v,sun,f0,shine);
}
fn base_transform_normal(model:mat4x4<f32>,n:vec3<f32>)->vec3<f32>{
 let a=model[0].xyz;let b=model[1].xyz;let c=model[2].xyz;let bc=cross(b,c);
 return (bc*n.x+cross(c,a)*n.y+cross(a,b)*n.z)/dot(a,bc);
}
