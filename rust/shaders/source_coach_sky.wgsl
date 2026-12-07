// Source webgpu/vehicles.ts hero/coachglass coat, before finish multiplication.
fn source_coach_probe_active()->bool{return false;}
fn source_coach_reflection(base:vec3<f32>,n:vec3<f32>,v:vec3<f32>,world:vec3<f32>,enabled:bool,glass:bool)->vec3<f32>{
 let ray=reflect(-v,n);let weight=smoothstep(.26,.67,ray.y)*select(1.,0.,source_coach_probe_active());
 if !enabled || weight<=.01{return base;}
 let rim=pow(clamp(1.-abs(dot(n,v)),0.,1.),4.);
 let reflectance=select(.075+rim*.60,.36+rim*.52,glass);
 return mix(base,min(source_sky_at(ray,world.xz).rgb,vec3(4.))*reflectance,weight);
}
