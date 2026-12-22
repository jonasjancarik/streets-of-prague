// Shared rigid traffic stream: original source body/paint mask, one model+paint.
fn traffic_transform_normal(m:mat4x4<f32>,n:vec3<f32>)->vec3<f32>{let a=m[0].xyz;let b=m[1].xyz;let c=m[2].xyz;let bc=cross(b,c);return (bc*n.x+cross(c,a)*n.y+cross(a,b)*n.z)/dot(a,bc);}
// Cars from the close bank carry their kit word above half their blue (city_cars/kit.rs):
// three bits of dirt, then one for each numbered part of the body that shows.
fn far_fit(paint:vec4<f32>)->u32{return select(0u,u32(max(paint.b,0.)),paint.w>=2048.);}
fn far_paint(paint:vec4<f32>)->vec3<f32>{return select(paint.rgb,vec3(paint.rg,fract(paint.b)*2.),paint.w>=2048.);}
@vertex fn vs_traffic(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) color:vec3<f32>,@location(3) painted:f32,@location(4) m0:vec4<f32>,@location(5) m1:vec4<f32>,@location(6) m2:vec4<f32>,@location(7) m3:vec4<f32>,@location(8) paint:vec4<f32>)->Output{
 let model=mat4x4<f32>(m0,m1,m2,m3);let world=model*vec4(position,1.);var traffic_out:Output;
 traffic_out.clip=camera.view_projection*world;traffic_out.normal=traffic_transform_normal(model,normal);traffic_out.color=color*mix(vec3(1.),far_paint(paint),select(0.,1.,painted==1.));traffic_out.world=world.xyz;if paint.w==2. || (select(u32(paint.w),bitcast<u32>(paint.w),paint.w>=8192.)&128u)!=0u {let g=.02+.05*(traffic_out.color.r+traffic_out.color.g+traffic_out.color.b)/3.;traffic_out.color=vec3(g,g,g*1.05);}if painted>=16. && ((far_fit(paint)>>(2u+u32(painted)/16u))&1u)==0u {traffic_out.clip=vec4(0.,0.,2.,1.);}return traffic_out;
}
