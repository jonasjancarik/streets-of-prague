@group(0) @binding(0) var indirect: texture_2d<f32>;

@vertex fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let xy = vec2f(f32((i<<1u)&2u),f32(i&2u));
    return vec4f(xy*2.0-1.0,0.0,1.0);
}

// A bounded modulation of already-lit HDR, preserving zero emission and sky.
@fragment fn resolve(@builtin(position) p: vec4f) -> @location(0) vec4f {
    let gi = textureLoad(indirect,vec2i(p.xy),0);
    let bounce = min(gi.rgb / 3.14159265,vec3f(0.5));
    return vec4f((1.0 + 0.55*bounce) * mix(0.35,1.0,gi.a),1.0);
}
