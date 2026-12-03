@group(1) @binding(0) var landmark_atlas:texture_2d<f32>;
@group(1) @binding(1) var landmark_sampler:sampler;
struct LandmarkCut {value:vec4<f32>};
@group(1) @binding(2) var<uniform> landmark_cut:LandmarkCut;
@fragment fn fs_landmark(input:Output)->@location(0) vec4<f32>{
 let color=textureSample(landmark_atlas,landmark_sampler,input.landmark_uv).rgb;
 if(input.world.y>landmark_cut.value.y&&distance(input.world.xz,landmark_cut.value.xz)<landmark_cut.value.w){discard;}
 return source_apply_fog(vec4(source_lambert(color,normalize(input.normal),input.world),1.),input.view_depth);
}
