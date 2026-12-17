
struct PassageFinish {code:vec4<u32>};
@group(1) @binding(0) var<uniform> passage_finish:PassageFinish;
@group(1) @binding(1) var passage_atlas:texture_2d<f32>;
@group(1) @binding(2) var passage_stock:texture_2d<f32>;
@group(1) @binding(3) var passage_sampler:sampler;
@group(1) @binding(4) var passage_stock_sampler:sampler;
@fragment fn fs_passage(input:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 let finish=f32(passage_finish.code.x);var c=input.color;
 if(finish<3.5){
  let at=(clamp(fract(input.passage_uv),vec2(.003),vec2(.997))+vec2(finish-2.*floor(finish*.5),1.-floor(finish*.5)))*.5;
  c*=textureSampleGrad(passage_atlas,passage_sampler,at,dpdx(input.passage_uv)*.5,dpdy(input.passage_uv)*.5).rgb;
 }else if(finish>4.5&&finish<24.5){
  let slot=finish-5.;let x=input.passage_uv.x;
  let section=clamp(vec2(1.-abs(x-2.*floor(x*.5)-1.),input.passage_uv.y),vec2(.012),vec2(.988));
  let at=(section+vec2(slot-2.*floor(slot*.5),9.-floor(slot*.5)))/vec2(2.,10.);
  c*=textureSample(passage_stock,passage_stock_sampler,at).rgb;
 }else if(finish>24.5){c=source_lambert(c,normalize(select(-input.normal,input.normal,front)),input.world)+vec3(.022,.019,.015);}
 return source_apply_fog(vec4(c,1.),input.view_depth);
}
