// src/webgpu/shadows.ts + pinned Three PostProcessingUtils.js (MIT).
var<private> source_shadow_pixel:vec2<f32>;
// Each tap is the last one turned by the golden angle: one sine for the whole disc.
const SOURCE_SUN_TURN=mat2x2<f32>(-.7373688780783197,.6754902942615238,-.6754902942615238,-.7373688780783197);
fn source_sun_taps(uv:vec2<f32>,z:f32,r:f32,first:vec2<f32>,texel:vec2<f32>)->f32{
 var sum=0.;var way=first;
 for(var i=0u;i<16u;i++){sum+=textureSampleCompareLevel(source_sun_depth,source_sun_sampler,uv+way*(sqrt((f32(i)+.5)/16.)*r)*texel,z);way=SOURCE_SUN_TURN*way;}
 return sum/16.;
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
 let reach=1.3/texelM;let first=vec2(cos(phi),sin(phi));var way=vec2(cos(phi+1.7),sin(phi+1.7));var above=0.;var high=0.;var found=0.;
 for(var i=0u;i<5u;i++){
  let at=uv+way*(sqrt((f32(i)+.5)/5.)*reach)*texel;way=SOURCE_SUN_TURN*way;
  let depth=textureLoad(source_sun_depth,vec2<i32>(clamp(at,vec2(0.),vec2(.9999))*mapSize),0);
  let gap=(z-depth)*1399.5;
  if(gap>.06){found+=1.;}if(gap>.25){above+=gap;high+=1.;}
 }
 if(found<.5&&here>.999){return 1.;}if(found>4.5&&here<.001){return 0.;}
 var r=radius;if(high>.5){r=max(radius,min(above/high*.036,1.6)/texelM);}
 // Sixteen taps at every width: fewer left the pattern of their turning in the edge.
 return source_sun_taps(uv,z,r,first,texel);
}
