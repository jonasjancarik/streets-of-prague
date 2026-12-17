
// Source shopSigns.ts. Each slot contains the day painting above its light mask.
@group(1) @binding(13) var print_atlas:texture_2d<f32>;
fn print_level(dx:vec2<f32>,dy:vec2<f32>,blur:f32)->f32{
 let scale=vec2(512.,64.);
 return clamp(log2(max(1e-6,max(length(dx*scale),length(dy*scale))))+blur,0.,6.);
}
fn print_origin(slot:f32)->vec2<f32>{return vec2(modulo(slot,4.)*512.,floor(slot*.25)*128.);}
fn print_sample(slot:f32,at:vec2<f32>,half_id:f32,level:f32)->vec3<f32>{
 let pos=vec2(clamp(at.x,8./512.,1.-2./512.)*512.,(half_id+1.-clamp(at.y,.03,.97))*64.);
 return textureSampleLevel(print_atlas,shop_sampler,(print_origin(slot)+pos)/2048.,level).rgb;
}
fn print_open(slot:f32)->f32{
 let red=textureSampleLevel(print_atlas,shop_sampler,(print_origin(slot)+vec2(1.5,32.))/2048.,0.).r;
 let close_hour=select(pow(red,1./2.4)*1.055-.055,red*12.92,red<.0031308)*51.;
 let hour=light.sky_ref.w;
 return step(select(hour,hour+24.,hour<6.),close_hour);
}
