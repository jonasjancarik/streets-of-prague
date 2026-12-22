@group(2) @binding(2)var bump_map:texture_2d<f32>;
@group(2) @binding(3) var<uniform> market_season:vec4<f32>;
fn fir_noise(p:vec2<f32>)->f32{
 let cell=floor(p);let f=p-cell;let wrapped=cell-floor(cell/256.)*256.;
 return textureSampleLevel(source_noise,cloud_sampler,(wrapped+f*f*(3.-2.*f)+.5)/256.,0.).r;
}
@fragment fn fs_festive_shadow(i:Out){
 let alpha=textureSample(timber,grain,i.uv).a;
 if i.season.x==1. && alpha<.32 {discard;}
}
@fragment fn fs_umbrella(i:Out,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 let kind=i.season.x;let dark=market_season.x;let snow=market_season.y;
 let texel=textureSample(timber,grain,i.uv);
 let bump=textureSample(bump_map,grain,i.uv).xyz*2.-1.;
 let px=dpdx(i.world);let py=dpdy(i.world);let u=dpdx(i.uv);let v=dpdy(i.uv);
 if kind>=7.{
   if kind==7. && texel.a<.4{discard;}
   let paint=select(i.colour.rgb,i.colour.rgb*texel.rgb,kind==7.);
   let facing=normalize(select(-i.normal,i.normal,front));
   return source_apply_fog(vec4(source_lambert(paint,facing,i.world),1.),i.depth);
 }
 if kind==6.{return vec4(i.colour.rgb*.13*dark,1.);}
 if kind==5.{
   let day=vec3(.456411,.434154,.332452);
   let night=vec3(1.,.64448,.258183)*2.4;
   return source_apply_fog(vec4(mix(day,night,dark),1.),i.depth);
 }
 let leaves=kind==1.;
 if leaves && texel.a<.32{discard;}
 var n=normalize(i.normal);
 var rgb=i.colour.rgb;
 if kind>0.{rgb*=texel.rgb;}
 if kind==2. || kind==3.{
   let r1=cross(py,n);let r2=cross(n,px);
   let t=r1*u.x+r2*v.x;let b=r1*u.y+r2*v.y;
   let d=max(dot(t,t),dot(b,b));
   if d>0.{n=normalize(n*bump.z+(t*bump.x-b*bump.y)*inverseSqrt(d));}
 }
 if kind==0.{
   let across=i.world.x*47.+i.world.z*61.;
   let g=fir_noise(vec2(across,i.world.y*2.2))*.55+fir_noise(vec2(across*.23,i.world.y*.6)+7.7)*.45;
   rgb*=mix(1.,g*.36+.82,smoothstep(.04,.14,rgb.r-rgb.b));
 }
 let cover=smoothstep(select(.3,.5,leaves),select(.8,.9,leaves),normalize(i.normal).y)*smoothstep(.2,.8,snow);
 let patches=smoothstep(.4,.62,fir_noise(i.world.xz*1.7+i.world.y*.9))*.6;
 rgb=mix(rgb,vec3(.78,.8,.84),cover*select(select(.8,.85,kind>=2.),patches,leaves));
 let warm=rgb*vec3(1.,.75,.45)*(.07*dark)*select(1.,6.,kind==4.);
 return source_apply_fog(vec4(source_lambert(rgb,n,i.world)+warm,1.),i.depth);
}
