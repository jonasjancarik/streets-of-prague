@group(1) @binding(0) var landmark_atlas:texture_2d<f32>;
@group(1) @binding(1) var landmark_sampler:sampler;
struct LandmarkCut {value:vec4<f32>};
@group(1) @binding(2) var<uniform> landmark_cut:LandmarkCut;
struct LandmarkStyle {value:vec4<u32>};
@group(1) @binding(3) var<uniform> landmark_style:LandmarkStyle;
// Survey landmarks use the same staggered Source tile pattern as slate,
// with the size selected by the brightness-scaled photograph palette.
fn lm_noise(p:vec2<f32>)->f32{let i=floor(p);let f=p-i;return textureSampleLevel(source_noise,landmark_sampler,((i-256.*floor(i/256.))+f*f*(vec2(3.)-2.*f)+vec2(.5))/256.,0.).r;}
fn lm_roof(color:vec3<f32>,world:vec3<f32>)->vec3<f32>{
 let face=cross(dpdxCoarse(world),dpdyCoarse(world));
 let w=lm_width(world.xz);
 let n=face*select(-1.,1.,face.y>=0.)*inverseSqrt(max(dot(face,face),1e-20));
 let mx=max(color.r,max(color.g,color.b));let mn=min(color.r,min(color.g,color.b));let hue=(color.g-color.b)/max(mx-mn,.001)/6.;let lightness=dot(color,vec3(.299,.587,.114));let warm=max(smoothstep(.18,.3,(mx-mn)/max(mx,.001))*(1.-smoothstep(.11,.16,hue)),1.-smoothstep(.02,.06,lightness))*step(max(color.g,color.b),color.r+.01)*smoothstep(.15,.3,n.y)*(1.-smoothstep(.94,.98,n.y));let c=vec3(.41828947,.11987420,.06709923)*clamp(lightness/.15,.15,1.7);
 let slate=max(c.r,max(c.g,c.b))-min(c.r,min(c.g,c.b))<=.08;
 return mix(color,lm_tiles(c,vec2(world.x,-world.z),n,w,slate),warm);
}
@group(1)@binding(4)var<uniform>landmark_roof_weather:vec4<f32>;
@fragment fn fs_landmark(input:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 var color=textureSample(landmark_atlas,landmark_sampler,input.landmark_uv).rgb;
 if landmark_style.value.x==2u&&landmark_roof_weather.y<.5{color=lm_roof(color,input.world);}
 if(input.world.y>landmark_cut.value.y&&distance(input.world.xz,landmark_cut.value.xz)<landmark_cut.value.w){discard;}
 var normal=normalize(input.normal);if input.color.g>.5&&!front{normal=-normal;}
 return source_apply_fog(vec4(source_lambert(color,normal,input.world),input.color.r),input.view_depth);
}
