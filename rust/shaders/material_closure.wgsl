// Inactive Three187 PhysicalLightingModel standard isotropic closure helpers.
// Copyright (c) 2010-2026 three.js authors, MIT; rust/licenses/three-LICENSE.txt.
// Explicit input radiances/irradiances only: no environment/default light exists here.
// DFG is the authored 16x16 RG16F clamp-linear sample at (final roughness,clamp(N.V)).
fn source_fresnel(f0:vec3<f32>,f90:f32,vh:f32)->vec3<f32>{
 let f=exp2((vh*(-5.55473)-6.98316)*vh);return f0*(1.-f)+vec3(f90*f);
}
fn source_single_scatter(dfg:vec2<f32>,f0:vec3<f32>,f90:f32)->vec3<f32>{
 return f0*dfg.x+vec3(f90*dfg.y);
}
fn source_multi_scatter(dfg:vec2<f32>,f0:vec3<f32>,f90:f32)->vec3<f32>{
 let ss=source_single_scatter(dfg,f0,f90);let ems=1.-(dfg.x+dfg.y);
 let favg=f0+(vec3(1.)-f0)*.047619;let fms=(ss*favg)/(vec3(1.)-ems*favg);return fms*ems;
}
fn source_direct_compensation(dfg:vec2<f32>,blended_f0:vec3<f32>)->vec3<f32>{
 let ess=dfg.x+dfg.y;return blended_f0*(1./ess-1.)+vec3(1.);
}
fn source_direct_diffuse(n:vec3<f32>,v:vec3<f32>,l:vec3<f32>,radiance:vec3<f32>,diffuse:vec3<f32>,dielectric_f0:vec3<f32>,f90:f32)->vec3<f32>{
 let irradiance=clamp(dot(n,l),0.,1.)*radiance;let half_dir=normalize(l+v);
 let f=source_fresnel(dielectric_f0,f90,clamp(dot(v,half_dir),0.,1.));
 return (irradiance*(diffuse*(1./3.141592654)))*(vec3(1.)-f);
}
// GGX is a separate already-qualified source BRDF input, not an environment sample.
fn source_direct_specular(n:vec3<f32>,l:vec3<f32>,radiance:vec3<f32>,brdf:vec3<f32>,compensation:vec3<f32>)->vec3<f32>{
 let irradiance=clamp(dot(n,l),0.,1.)*radiance;return (irradiance*brdf)*compensation;
}
fn source_indirect_diffuse(irradiance:vec3<f32>,diffuse:vec3<f32>,dielectric_ss:vec3<f32>,dielectric_ms:vec3<f32>)->vec3<f32>{
 return (irradiance*(diffuse*(1./3.141592654)))*(vec3(1.)-(dielectric_ss+dielectric_ms));
}
fn source_ibl_diffuse(irradiance:vec3<f32>,diffuse:vec3<f32>,dielectric_ss:vec3<f32>,dielectric_ms:vec3<f32>)->vec3<f32>{
 let albedo=diffuse*(vec3(1.)-(dielectric_ss+dielectric_ms));return albedo*(irradiance*(1./3.141592654));
}
fn source_ibl_specular(radiance:vec3<f32>,irradiance:vec3<f32>,dielectric_ss:vec3<f32>,dielectric_ms:vec3<f32>,metallic_ss:vec3<f32>,metallic_ms:vec3<f32>,metalness:f32)->vec3<f32>{
 let ss=mix(dielectric_ss,metallic_ss,metalness);let ms=mix(dielectric_ms,metallic_ms,metalness);
 return radiance*ss+ms*(irradiance*(1./3.141592654));
}
fn source_specular_occlusion(nv:f32,rough:f32,ao:f32)->f32{
 let ao_nv=nv+ao;let ao_exp=exp2(-(1.-rough*(-16.)));
 return clamp(ao-(1.-pow(ao_nv,ao_exp)),0.,1.);
}
