// Shop art sheet: alpha is the cut-out below one half and the glow above it.
@group(1) @binding(13) var shop_art:texture_2d<f32>;
// The low five bits of a shop code are its closing hour, past midnight from 24; 31 never closes.
fn shop_open(code:f32)->f32{
 let hour=light.sky_ref.w;
 return step(select(hour,hour+24.,hour<6.),modulo(code,32.));
}
