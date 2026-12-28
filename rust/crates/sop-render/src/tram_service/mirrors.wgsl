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
    let t=s.uv-.5;
    let bevel=clamp(1.-abs(rim+3.)*.28,0.,1.);
    let shine=bevel*(.12-.108*t.y);
    if rim > -7. {
        let seal=select(.058,.136+shine,rim > -5.);
        return vec4f(vec3f(seal*.94,seal,seal*1.12),1.);
    }
    let texel=(.5+t*(.921+.23*dot(t,t)))*size-.5;
    let xy=vec2i(floor(texel));
    let f=fract(texel);
    let a=mix(textureLoad(rear,xy,0).rgb,textureLoad(rear,xy+vec2i(1,0),0).rgb,f.x);
    let b=mix(textureLoad(rear,xy+vec2i(0,1),0).rgb,textureLoad(rear,xy+vec2i(1,1),0).rgb,f.x);
    let hdr=max(mix(a,b,f.y),vec3f(0.));
    let rgb=pow(hdr/(hdr+.78),vec3f(.4545));
    let shadow=.66+.34*smoothstep(7.,15.,-rim);
    return vec4f((rgb*vec3f(.94,.99,1.)+.022)*shadow,1.);
}
