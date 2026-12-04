// Authenticated beacons.ts Garbage bars, canonical Spec.H3.3/W2.5.
// Source amber faces stay visible between pulses; no corona is produced.
struct RefuseAmber{pose:u32,bar:u32,on:u32,pad:u32};
@group(1) @binding(2) var<storage,read> refuse_amber:array<RefuseAmber>;
const REFUSE_BARS:array<vec3<f32>,4>=array<vec3<f32>,4>(vec3(2.99,-.6,-.24),vec3(2.99,.6,-.24),vec3(-3.98,-.64,.04),vec3(-3.98,.64,.04));
struct RefuseLampOutput{@builtin(position)clip:vec4<f32>,@location(0)colour:vec3<f32>,@location(1)depth:f32};
@vertex fn vs_refuse_led(@builtin(vertex_index)v:u32,@builtin(instance_index)i:u32)->RefuseLampOutput{
 let corners=array<vec3<f32>,8>(vec3(-1.,-1.,-1.),vec3(1.,-1.,-1.),vec3(1.,1.,-1.),vec3(-1.,1.,-1.),vec3(-1.,-1.,1.),vec3(1.,-1.,1.),vec3(1.,1.,1.),vec3(-1.,1.,1.));
 let indices=array<u32,36>(0u,2u,1u,0u,3u,2u,4u,5u,6u,4u,6u,7u,0u,1u,5u,0u,5u,4u,3u,7u,6u,3u,6u,2u,0u,4u,7u,0u,7u,3u,1u,2u,6u,1u,6u,5u);
 let row=refuse_amber[i];let bar=REFUSE_BARS[row.bar];let offset=corners[indices[v]]*vec3(.13,.07,.15)*.55;
 let world=heavy_poses[row.pose].model*vec4(vec3(bar.x,3.3+bar.z,-bar.y*1.25)+offset,1.);
 var o:RefuseLampOutput;o.clip=camera.view_projection*world;o.depth=o.clip.w;o.colour=select(vec3(0.042311410621,0.017641954488,0.002428215868),vec3(1.000000000000,0.361306779784,0.013702083047),row.on!=0u);return o;
}
@fragment fn fs_refuse_led(i:RefuseLampOutput)->@location(0)vec4<f32>{return source_apply_fog(vec4(i.colour,1.),i.depth);}
