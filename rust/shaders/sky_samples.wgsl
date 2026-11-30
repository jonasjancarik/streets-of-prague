// Inactive source skyAt texture/ray helpers; caller supplies normalized d.
// Bank is RGBA8Unorm linear data (alpha is a lighting term), clamp-linear LOD0.
// NOISE/cloud are R8Unorm repeat-linear LOD0. No resource/layout admission here.
fn sky_along(d: vec3<f32>) -> vec2<f32> {
    return d.xz / max(d.y, 0.04) / 2400.0;
}
fn sky_origin(over: vec2<f32>, shade: vec3<f32>, cloud: vec2<f32>) -> vec2<f32> {
    return (over - shade.xz * 1100.0 / max(shade.y, 0.20)) / 2400.0 + cloud;
}
fn sky_point(origin: vec2<f32>, along: vec2<f32>) -> vec2<f32> {
    return fract(origin + along * 1100.0) * (224.0 / 230.0) + vec2<f32>(3.0 / 230.0);
}
// az and el are source continuous view indices, [left,right,lo,hi] are integer-valued.
fn sky_views(az: f32, el: f32) -> vec4<f32> {
    let left = floor(az);
    let lo = floor(el);
    let right = left + 1.0;
    return vec4<f32>(left, right - 12.0 * floor(right / 12.0), lo, min(6.0, lo + 1.0));
}
fn sky_angles(d: vec3<f32>) -> vec2<f32> {
    return vec2<f32>(fract(atan2(d.z, d.x) / (2.0 * 3.141592653589793)) * 12.0,
        clamp((d.y - 0.10) / 0.15, 0.0, 6.0));
}
fn sky_bank_uv(point: vec2<f32>, view: vec2<f32>) -> vec2<f32> {
    return (point + view) / vec2<f32>(12.0, 7.0);
}
fn sky_view_mix(a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>, az: f32, el: f32) -> vec4<f32> {
    return mix(mix(a, b, fract(az)), mix(c, d, fract(az)), fract(el));
}
fn sky_cover(sample: vec4<f32>, details: f32) -> f32 {
    return clamp(sample.r + details * sample.r * (1.0 - sample.r) * 1.5, 0.0, 1.0);
}
fn sky_lit(sample: vec4<f32>, shade: vec3<f32>, details: f32) -> f32 {
    let facing = dot((sample.ba - vec2<f32>(0.5)) / 0.74, shade.xz);
    return clamp((sample.g + facing) / max(0.012, sample.r) + details * 0.09, 0.0, 1.0);
}
fn sky_noise_uv(p: vec2<f32>) -> vec2<f32> {
    let i = floor(p);
    let f = p - i;
    return (i - vec2<f32>(256.0) * floor(i / vec2<f32>(256.0)) + f * f * (f * -2.0 + vec2<f32>(3.0)) + vec2<f32>(0.5)) / 256.0;
}
