// HUD quads already have normal.y = 1. Use that channel for opacity.
// A full-screen hurt vignette uses clip coordinates. The district backing
// uses its own unit quad coordinates packed into the two unused channels.
struct Output {
    @builtin(position) clip:vec4<f32>,
    @location(0) color:vec4<f32>,
    @location(1) local:vec2<f32>,
    @location(2) @interpolate(flat) style:u32,
};
@vertex fn vs_main(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) color:vec3<f32>)->Output{
    var out:Output;
    out.clip=vec4(position,1.);
    out.color=vec4(color,normal.y);
    out.local=position.xy;
    out.style=0u;
    if normal.x>1.5 {
        out.style=2u;
        out.local=vec2(normal.x-2.,normal.z)*2.-1.;
    } else if normal.x>0.5 {
        out.style=1u;
    }
    return out;
}
@fragment fn fs_main(in:Output)->@location(0) vec4<f32>{
    var alpha=in.color.a;
    if in.style==1u {
        alpha*=clamp((length(in.local)*0.70710678-0.45)/0.55,0.,1.);
    } else if in.style==2u {
        alpha*=max(0.,1.-length(in.local));
    }
    return vec4(in.color.rgb,alpha);
}
