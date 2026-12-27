// HUD quads already have normal.y = 1. Use that channel for opacity.
// A full-screen hurt vignette uses clip coordinates. The district backing
// uses its own unit quad coordinates packed into the two unused channels.
@group(0) @binding(0) var glyphs:texture_2d<f32>;
@group(0) @binding(1) var linear_filter:sampler;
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
    if normal.x<0. {
        out.style=3u;
        out.local=vec2(-normal.x-1.,normal.z);
    } else if normal.x>5.5 {
        // The clipped start menu stores pixel distances from both slanted edges.
        out.style=5u;
        out.local=vec2(normal.x-7.,normal.z);
    } else if normal.x>3.5 {
        // Menu discs and pill ends: a hard circle with one smoothed pixel.
        out.style=4u;
        out.local=vec2(normal.x-4.,normal.z)*2.-1.;
    } else if normal.x>1.5 {
        out.style=2u;
        out.local=vec2(normal.x-2.,normal.z)*2.-1.;
    } else if normal.x>0.5 {
        out.style=1u;
    }
    return out;
}
@fragment fn fs_main(in:Output)->@location(0) vec4<f32>{
    var alpha=in.color.a;
    let reach=length(in.local);
    let pixel=max(fwidth(reach),1e-5);
    if in.style==3u {
        alpha*=textureSampleLevel(glyphs,linear_filter,in.local,0.).r;
    } else if in.style==5u {
        alpha*=smoothstep(-.65,.65,min(in.local.x,in.local.y));
    } else if in.style==1u {
        alpha*=clamp((length(in.local)*0.70710678-0.45)/0.55,0.,1.);
    } else if in.style==2u {
        alpha*=max(0.,1.-reach);
    } else if in.style==4u {
        alpha*=clamp((1.-reach)/pixel,0.,1.);
    }
    return vec4(in.color.rgb,alpha);
}
