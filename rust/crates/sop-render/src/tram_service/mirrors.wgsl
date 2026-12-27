@group(0) @binding(0) var rear: texture_2d<f32>;
struct Screen { @builtin(position) clip: vec4f, @location(0) uv: vec2f };
@vertex fn vertex(@builtin(vertex_index) n:u32) -> Screen {
    let v = vec2f(f32((n << 1u) & 2u), f32(n & 2u));
    return Screen(vec4f(v*2.-1.,0.,1.), vec2f(1.)-v);
}
@fragment fn fragment(s: Screen) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(rear));
    let q = abs(s.uv-.5)*size - size*.5 + 21.;
    let rim = length(max(q,vec2f(0.))) + min(max(q.x,q.y),0.) - 21.;
    if rim > 0. { discard; }
    if rim > -6. { return vec4f(vec3f(select(.075,.26,rim > -1.6)),1.); }
    let hdr = max(textureLoad(rear,vec2i(s.uv*size),0).rgb,vec3f(0.));
    let rgb = pow(hdr/(hdr+.78),vec3f(0.4545));
    return vec4f(rgb*vec3f(.94,.99,1.)+.022,1.);
}
