// Appended to dlss_nr_motion.wgsl. Skin the same indexed geometry at both
// endpoints, including the mesh translation correction used by avatar.wgsl.
struct SkinPose {
    vp: mat4x4f,
    model: mat4x4f,
    normal: array<vec4f, 3>,
    top: vec4f,
    bottom: vec4f,
    bones: array<mat4x4f, 80>,
};
struct SkinPair {
    now: SkinPose,
    previous: SkinPose,
};
@group(0) @binding(1) var<uniform> pair: SkinPair;
struct Vertex {
    @location(0) position: vec3f,
    @location(3) joints: vec4u,
    @location(4) weights: vec4f,
};
struct SkinPoint {
    @builtin(position) here: vec4f,
    @location(0) previous: vec4f,
};
@vertex fn vs_skin(v: Vertex) -> SkinPoint {
    var now = vec4f(0.0);
    var old = vec4f(0.0);
    for (var k = 0u; k < 4u; k++) {
        now += (pair.now.bones[v.joints[k]] * vec4f(v.position, 1.0)) * v.weights[k];
        old += (pair.previous.bones[v.joints[k]] * vec4f(v.position, 1.0)) * v.weights[k];
    }
    let n = pair.now.normal;
    let o = pair.previous.normal;
    let current = pair.now.model * vec4f(now.xyz + vec3f(n[0].w,n[1].w,n[2].w) * (1.0 - now.w), 1.0);
    let prior = pair.previous.model * vec4f(old.xyz + vec3f(o[0].w,o[1].w,o[2].w) * (1.0 - old.w), 1.0);
    return SkinPoint(pair.now.vp * current, pair.previous.vp * prior);
}
@fragment fn fs_skin(p: SkinPoint) -> Result {
    let d = nearest(vec2i(p.here.xy));
    // A single-sample pixel center may not coincide with the nearest MSAA
    // sample. Accept the depth slope across that pixel, bounded at silhouettes.
    let tolerance = clamp(fwidth(p.here.z) * 0.6, 0.000001, 0.00012);
    if abs(d - p.here.z) > tolerance || d >= 1.0 || p.previous.w <= 0.00001 { discard; }
    let size = vec2f(textureDimensions(source_depth));
    let before = (p.previous.xy / p.previous.w * vec2f(0.5, -0.5) + 0.5) * size;
    let delta = before - p.here.xy;
    if any(abs(delta) >= size) { discard; }
    return Result(d, delta);
}
