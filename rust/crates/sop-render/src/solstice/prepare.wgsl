@group(0) @binding(0) var source: texture_depth_2d;
@group(0) @binding(1) var depth_out: texture_storage_2d<r32float, write>;
@group(0) @binding(2) var surface_out: texture_storage_2d<rgba16float, write>;

fn reversed(p: vec2i) -> f32 {
    let z = textureLoad(source, clamp(p, vec2i(0), vec2i(frame.viewport)-1), 0);
    // Convert finite forward-Z to near / distance using sop_core::Camera::FAR.
    return select(1.0-z + z * frame.near / 6000.0, 0.0, z >= 1.0);
}

fn tangent(p: vec2i, axis: vec2i, z: f32, world: vec3f) -> vec3f {
    let a = reversed(p-axis);
    let b = reversed(p+axis);
    let s = select(1, -1, abs(a-z) < abs(b-z));
    let q = reconstruct_world(frame, vec2f(p+axis*s)+0.5, select(b,a,s<0));
    return (q-world)*f32(s);
}

@compute @workgroup_size(8,8)
fn prepare(@builtin(global_invocation_id) id: vec3u) {
    let p = vec2i(id.xy);
    if any(id.xy >= vec2u(frame.viewport)) {
        textureStore(depth_out, p, vec4f(0.0));
        return;
    }
    let z = reversed(p);
    textureStore(depth_out,p,vec4f(z));
    if z <= 0.0 {
        textureStore(surface_out,p,vec4f(0.0));
        return;
    }
    let center = vec2f(p)+0.5;
    let world = reconstruct_world(frame, center, z);
    let dx = tangent(p,vec2i(1,0),z,world);
    let dy = tangent(p,vec2i(0,1),z,world);
    let n = cross(dy,dx);
    let normal = select(normalize(-world),normalize(n),dot(n,n)>1e-20);
    let prev = frame.prev_view_proj * vec4f(world,1.0);
    let uv = prev.xy / max(prev.w,0.001) * vec2f(0.5,-0.5)+0.5;
    let motion = clamp(uv-center*frame.inv_viewport,vec2f(-2.0),vec2f(2.0));
    textureStore(surface_out,p,vec4f(oct_encode(normal),motion));
}
