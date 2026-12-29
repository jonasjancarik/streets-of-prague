// One instance for the static scene followed by projected moving volumes.
// All coordinates are top-left origin, motion is current -> previous in pixels.
@group(0) @binding(0) var source_depth: texture_depth_multisampled_2d;

struct Input {
    @location(0) rect: vec4f,
    @location(1) prev0: vec4f, @location(2) prev1: vec4f,
    @location(3) prev2: vec4f, @location(4) prev3: vec4f,
    @location(5) local0: vec4f, @location(6) local1: vec4f,
    @location(7) local2: vec4f, @location(8) local3: vec4f,
};
struct Raster {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) kind: u32,
    @location(1) @interpolate(flat) prev0: vec4f,
    @location(2) @interpolate(flat) prev1: vec4f,
    @location(3) @interpolate(flat) prev2: vec4f,
    @location(4) @interpolate(flat) prev3: vec4f,
    @location(5) @interpolate(flat) local0: vec4f,
    @location(6) @interpolate(flat) local1: vec4f,
    @location(7) @interpolate(flat) local2: vec4f,
    @location(8) @interpolate(flat) local3: vec4f,
};
@vertex fn vs_main(row: Input, @builtin(vertex_index) v: u32, @builtin(instance_index) index: u32) -> Raster {
    let uv = vec2f(f32(v & 1u), f32(v >> 1u));
    return Raster(vec4f(mix(row.rect.xy, row.rect.zw, uv), 0.0, 1.0), index,
        row.prev0, row.prev1, row.prev2, row.prev3, row.local0, row.local1, row.local2, row.local3);
}
fn nearest(p: vec2i) -> f32 {
    var d = textureLoad(source_depth, p, 0);
    for (var s = 1u; s < textureNumSamples(source_depth); s++) {
        d = min(d, textureLoad(source_depth, p, i32(s)));
    }
    return d;
}
struct Result {
    @location(0) depth: f32,
    @location(1) motion: vec2f,
};
@fragment fn fs_main(row: Raster) -> Result {
    let size = vec2f(textureDimensions(source_depth));
    let d = nearest(vec2i(row.position.xy));
    let here = vec4f((row.position.xy / size - 0.5) * vec2f(2.0, -2.0), d, 1.0);
    let local = mat4x4f(row.local0, row.local1, row.local2, row.local3) * here;
    var old = mat4x4f(row.prev0, row.prev1, row.prev2, row.prev3) * here;
    if row.kind != 0u {
        // Test the actual visible sample in object space. This rejects the
        // foreground occluder, the road below the actor and the background.
        if d >= 1.0 || any(abs(local.xyz) > vec3f(local.w)) { discard; }
    } else if d >= 1.0 {
        // The second matrix in row zero has no camera translation.
        old = local;
    }
    var motion = vec2f(0.0);
    if old.w > 0.00001 {
        let delta = (old.xy / old.w - here.xy) * size * vec2f(0.5, -0.5);
        if all(abs(delta) < size) {
            motion = delta;
        }
    }
    return Result(d, motion);
}
