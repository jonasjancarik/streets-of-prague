// Source characters.ts picker portraits over the native HUD (sop-render
// portraits.rs). Screen-space instanced quads: solid poster shapes, the cast's
// heads from one single-level atlas and the one in view large. Colours are
// authored sRGB. Minified pictures are filtered here (alpha-weighted 4x4 taps
// over the pixel's footprint, clamped to the head's own atlas slot) instead of
// a mip chain, which keeps the GPU invoice at the agreed 6,362,496 bytes.
// One pipeline per target: srgb_output = true for an sRGB surface (the
// hardware encodes on write), false for the Source HDR display pass's UNORM
// outputs (encode() below is then the one and only OETF of the picture).
override srgb_output: bool = false;
@group(0) @binding(0) var heads: texture_2d<f32>;
@group(0) @binding(1) var large: texture_2d<f32>;
@group(0) @binding(2) var filtered: sampler;

struct Instance {
    @location(0) rect: vec4<f32>,
    @location(1) uv: vec4<f32>,
    @location(2) color: vec4<f32>,
    @location(3) mode: u32,
    @location(4) slope: f32,
    @location(5) shear: f32,
};
struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) local: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) @interpolate(flat) mode: u32,
    // The picture's texel rectangle (half-texel inset): taps never leave it.
    @location(4) @interpolate(flat) bounds: vec4<f32>,
};

@vertex fn vs_main(@builtin(vertex_index) v: u32, i: Instance) -> Out {
    let corner = vec2(f32(v & 1u), f32((v >> 1u) & 1u));
    let x0 = mix(i.rect.x, i.rect.z, corner.x);
    let y0 = mix(i.rect.y, i.rect.w, corner.y);
    let x = x0 + i.shear * (y0 - i.rect.y);
    let y = y0 + i.slope * (x0 - i.rect.x);
    var out: Out;
    out.clip = vec4(x, y, 0., 1.);
    out.uv = mix(i.uv.xy, i.uv.zw, corner);
    out.local = corner;
    out.color = i.color;
    out.mode = i.mode;
    out.bounds = i.uv;
    return out;
}

fn linear(c: vec3<f32>) -> vec3<f32> {
    return select(c / 12.92, pow((c + .055) / 1.055, vec3(2.4)), c > vec3(.04045));
}
fn encode(c: vec3<f32>) -> vec3<f32> {
    let k = clamp(c, vec3(0.), vec3(1.));
    return select(k * 12.92, 1.055 * pow(k, vec3(1. / 2.4)) - .055, k > vec3(.0031308));
}
// CSS filter saturate(0.55) brightness(0.8), on sRGB values as browsers apply it.
fn dim(c: vec3<f32>) -> vec3<f32> {
    let s = .55;
    let m = mat3x3<f32>(
        vec3(.213 + .787 * s, .213 - .213 * s, .213 - .213 * s),
        vec3(.715 - .715 * s, .715 + .285 * s, .715 - .715 * s),
        vec3(.072 - .072 * s, .072 - .072 * s, .072 + .928 * s),
    );
    return clamp(m * c, vec3(0.), vec3(1.)) * .8;
}
fn tap(head: bool, uv: vec2<f32>) -> vec4<f32> {
    if (head) {
        return textureSampleLevel(heads, filtered, uv, 0.);
    }
    return textureSampleLevel(large, filtered, uv, 0.);
}
// Linear straight-alpha colour of the picture over this pixel.
fn picture(head: bool, uv: vec2<f32>, bounds: vec4<f32>, du: vec2<f32>, dv: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(select(textureDimensions(large), textureDimensions(heads), head));
    let texels = max(length(du * size), length(dv * size));
    if (texels <= 1.) {
        return tap(head, clamp(uv, bounds.xy, bounds.zw));
    }
    var rgb = vec3(0.);
    var a = 0.;
    for (var j = 0u; j < 4u; j++) {
        for (var i = 0u; i < 4u; i++) {
            let o = (vec2(f32(i), f32(j)) + .5) / 4. - .5;
            let t = tap(head, clamp(uv + o.x * du + o.y * dv, bounds.xy, bounds.zw));
            rgb += t.rgb * t.a;
            a += t.a;
        }
    }
    return vec4(rgb / max(a, 1e-6), a / 16.);
}

@fragment fn fs_main(in: Out) -> @location(0) vec4<f32> {
    // Derivatives in uniform control flow; the mode then selects.
    let du = dpdx(in.uv);
    let dv = dpdy(in.uv);
    let kind = in.mode & 3u;
    var c = vec4(linear(in.color.rgb), in.color.a);
    if (kind != 0u) {
        let s = picture(kind == 1u, in.uv, in.bounds, du, dv);
        var rgb = s.rgb;
        if ((in.mode & 4u) != 0u) {
            rgb = linear(dim(encode(rgb)));
        }
        c = vec4(rgb * c.rgb, s.a * c.a);
        // Source .cp-big clip-path: polygon(... 100% 22%, 94% 100%, 6% 100%, 0 22%).
        if ((in.mode & 8u) != 0u && in.local.y > .22) {
            let inset = .06 * (in.local.y - .22) / .78;
            if (in.local.x < inset || in.local.x > 1. - inset) {
                discard;
            }
        }
    }
    if (c.a <= 0.) {
        discard;
    }
    return vec4(select(encode(c.rgb), c.rgb, srgb_output), c.a);
}
