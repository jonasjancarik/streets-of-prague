// Where a sky ray meets the clouds, and how the cloud volume is stored. No bindings.
// The bank (assets/sky/cloud_volume.py) is RGBA8Unorm linear data, clamp-linear LOD0: the
// distance in metres to the nearest cloud surface, negative inside, in 25 heights over a
// repeating 2400 m square. Eight tiles, four across, hold four heights each; the last
// height of a tile is the first of the next. NOISE and the cloud map are R8Unorm
// repeat-linear LOD0. d is normalized.
const SKY_SPAN: f32 = 2400.0;
const SKY_BOTTOM: f32 = 930.0;
const SKY_DEPTH: f32 = 360.0;
// The height whose clouds stand exactly over their shadows on the ground.
const SKY_SHADOW: f32 = 1100.0;
fn sky_origin(over: vec2<f32>, shade: vec3<f32>, cloud: vec2<f32>) -> vec2<f32> {
    return (over - shade.xz * SKY_SHADOW / max(shade.y, 0.20)) / SKY_SPAN + cloud;
}
// Metres along the ray to the base of the clouds and to the top of their layer.
fn sky_reach(d: vec3<f32>) -> vec2<f32> {
    return vec2<f32>(SKY_BOTTOM, SKY_BOTTOM + SKY_DEPTH) / max(d.y, 0.02);
}
// Atlas position (xy) of a point: at is in repeats of the square, up in 0..1 through the
// layer. z: where the height lies among the tile's four, 0..3.
fn sky_volume_uv(at: vec2<f32>, up: f32) -> vec3<f32> {
    let level = clamp(up, 0.0, 1.0) * 24.0;
    let tile = min(floor(level / 3.0), 7.0);
    let corner = vec2<f32>(tile - 4.0 * floor(tile / 4.0), floor(tile / 4.0)) * vec2<f32>(690.0, 805.0);
    let inner = fract(at) * vec2<f32>(684.0, 799.0) + vec2<f32>(3.0);
    return vec3<f32>((corner + inner) / vec2<f32>(2760.0, 1610.0), level - tile * 3.0);
}
fn sky_volume_distance(texel: vec4<f32>, within: f32) -> f32 {
    let w = clamp(vec3<f32>(within, within - 1.0, within - 2.0), vec3<f32>(0.0), vec3<f32>(1.0));
    let packed = mix(mix(mix(texel.r, texel.g, w.x), texel.b, w.y), texel.a, w.z);
    // 45*sinh((2v-1)*asinh(260/45))
    let e = exp((packed * 2.0 - 1.0) * 2.4543);
    return 22.5 * (e - 1.0 / e);
}
fn sky_noise_uv(p: vec2<f32>) -> vec2<f32> {
    let i = floor(p);
    let f = p - i;
    return (i - vec2<f32>(256.0) * floor(i / vec2<f32>(256.0)) + f * f * (f * -2.0 + vec2<f32>(3.0)) + vec2<f32>(0.5)) / 256.0;
}
