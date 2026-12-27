// Positions use the current camera as origin to retain precision across Prague.
struct Frame {
    unjittered_view_proj: mat4x4f,
    inv_view_proj: mat4x4f,
    prev_view_proj: mat4x4f,
    camera_position: vec3f,
    near: f32,
    viewport: vec2f,
    inv_viewport: vec2f,
    frame_index: u32,
    frame_seconds: f32,
}
@group(0) @binding(8) var<uniform> frame: Frame;

fn reconstruct_world(f: Frame, p: vec2f, depth: f32) -> vec3f {
    let xy = (p * f.inv_viewport - 0.5) * vec2f(2.0, -2.0);
    let pos = f.inv_view_proj * vec4f(xy, depth, 1.0);
    return pos.xyz / max(pos.w, 1e-8);
}
