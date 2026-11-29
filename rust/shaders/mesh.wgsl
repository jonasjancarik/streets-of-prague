struct Camera { view_projection: mat4x4<f32> };
@group(0) @binding(0) var<uniform> camera: Camera;
struct Output {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec3<f32>,
};
@vertex fn vs_main(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) color: vec3<f32>) -> Output {
    var out: Output;
    out.clip = camera.view_projection * vec4(position, 1.0);
    out.normal = normal;
    out.color = color;
    return out;
}
@fragment fn fs_main(in: Output) -> @location(0) vec4<f32> {
    let sun = normalize(vec3(-0.4, 0.8, 0.3));
    let light = 0.48 + 0.52 * max(dot(normalize(in.normal), sun), 0.0);
    return vec4(in.color * light, 1.0);
}
@fragment fn fs_double_sided(in: Output, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let sun = normalize(vec3(-0.4, 0.8, 0.3));
    let normal = select(-in.normal, in.normal, front);
    let light = 0.48 + 0.52 * max(dot(normalize(normal), sun), 0.0);
    return vec4(in.color * light, 1.0);
}
