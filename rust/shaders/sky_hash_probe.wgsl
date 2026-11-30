// Qualification-only diagnostic. Concatenate after sky_composition.wgsl.
// No renderer pipeline/layout/resources or star-precision admission.
@group(0) @binding(0) var<storage,read> points:array<vec2<f32>>;
@group(0) @binding(1) var<storage,read_write> hashes:array<f32>;
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id:vec3<u32>) {
    if(id.x<256u) { hashes[id.x]=sky_hash12(points[id.x]); }
}
