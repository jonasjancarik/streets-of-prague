// Solstice probe directions and hierarchical traversal, fed by this frame's
// shaded HDR. Misses leave the game's existing environment lighting intact.
@group(0) @binding(0) var normal_tex: texture_2d<f32>;
@group(0) @binding(1) var depth_pyramid: texture_2d<f32>;
@group(0) @binding(2) var scene: texture_2d<f32>;
@group(0) @binding(3) var output: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8,8)
fn trace(@builtin(global_invocation_id) id: vec3u) {
    let tile = id.xy / PROBE_RAYS;
    let p = probe_pixel(tile,frame.viewport,frame.frame_index);
    let z = textureLoad(depth_pyramid,p,0).r;
    var bounce = vec3f(0.0);
    if z > 0.0 {
        let n = oct_decode(textureLoad(normal_tex,p,0).xy);
        let world = reconstruct_world(frame,vec2f(p)+0.5,z);
        let dir = probe_ray_direction(tile,id.xy % PROBE_RAYS,n,frame.frame_index);
        let hit = trace_screen(world+n*0.03,dir,8.0,32u,0.15);
        if hit.hit {
            let light = textureLoad(scene,vec2i(hit.uv*frame.viewport),0).rgb;
            bounce = clamp(light,vec3f(0.0),vec3f(1.5))*hit.weight;
        }
    }
    textureStore(output,id.xy,vec4f(bounce,1.0));
}
