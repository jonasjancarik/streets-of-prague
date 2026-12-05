// src/webgpu/shadows.ts + pinned Three PostProcessingUtils.js (MIT).
var<private> source_shadow_pixel:vec2<f32>;
fn source_sun_vogel(i:u32,n:u32,phi:f32)->vec2<f32>{
 let r=sqrt((f32(i)+.5)/f32(n));let theta=f32(i)*2.399963229728653+phi;
 return vec2(cos(theta),sin(theta))*r;
}
fn source_sun_taps(uv:vec2<f32>,z:f32,n:u32,r:f32,phi:f32,texel:vec2<f32>)->f32{
 var sum=0.;for(var i=0u;i<n;i++){sum+=textureSampleCompareLevel(source_sun_depth,source_sun_sampler,uv+source_sun_vogel(i,n,phi)*r*texel,z);}return sum/f32(n);
}
fn source_sun_visibility(world:vec3<f32>,normal:vec3<f32>)->f32{
 if(source_sun_shadow.control.w<.5){return 1.;}
 let p=source_sun_shadow.matrix*vec4(world+normal*source_sun_shadow.control.y,1.);
 let uv=vec2(p.x*.5+.5,.5-p.y*.5);let z=p.z+source_sun_shadow.control.x;
 if(any(uv<vec2(0.))||any(uv>vec2(1.))||z<0.||z>1.){return 1.;}
 let mapSize=vec2<f32>(textureDimensions(source_sun_depth));let texel=vec2(1.)/mapSize;
 let m=source_sun_shadow.matrix;
 let texelM=2./(length(vec3(m[0].x,m[1].x,m[2].x))*mapSize.x);
 let radius=source_sun_shadow.control.z*mapSize.x;
 let phi=fract(52.9829189*fract(dot(source_shadow_pixel,vec2(.06711056,.00583715))))*6.28318530718;
 let here=textureSampleCompareLevel(source_sun_depth,source_sun_sampler,uv,z);
 let reach=1.3/texelM;var above=0.;var high=0.;var found=0.;
 for(var i=0u;i<5u;i++){
  let at=uv+source_sun_vogel(i,5u,phi+1.7)*reach*texel;
  let depth=textureLoad(source_sun_depth,vec2<i32>(clamp(at,vec2(0.),vec2(.9999))*mapSize),0);
  let gap=(z-depth)*1399.5;
  if(gap>.06){found+=1.;}if(gap>.25){above+=gap;high+=1.;}
 }
 if(found<.5&&here>.999){return 1.;}if(found>4.5&&here<.001){return 0.;}
 var r=radius;if(high>.5){r=max(radius,min(above/high*.036,1.6)/texelM);}
 if(r>radius*1.6){return source_sun_taps(uv,z,10u,r,phi,texel);}
 return source_sun_taps(uv,z,5u,radius,phi,texel);
}
