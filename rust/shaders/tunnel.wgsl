struct Camera { view_projection: mat4x4<f32> };
@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var finish: texture_2d<f32>;
@group(1) @binding(1) var finish_sampler: sampler;
struct Output {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};
@vertex fn vs_main(@location(0) position: vec3<f32>, @location(3) uv: vec2<f32>) -> Output {
    var out: Output;
    out.clip = camera.view_projection * vec4(position, 1.0);
    // TextureLoader.flipY defaults true. Decoded rows have their origin at top.
    out.uv = vec2(uv.x, 1.0 - uv.y);
    return out;
}
@fragment fn fs_main(in: Output) -> @location(0) vec4<f32> {
    // Source MeshBasicMaterial is unlit and white once its sRGB map is ready.
    return textureSample(finish, finish_sampler, in.uv);
}
