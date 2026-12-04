// Source src/webgpu/post.ts: the finished picture on High and Ultra.
// Motion blur (linear HDR, from depth and the camera's travel) -> optional
// ambient shading slot (not implemented here; see source_post.rs) -> bloom
// (Three187 BloomNode at a quarter of the picture) -> colour + glow ->
// source_render_output (grade.wgsl: one tone curve/grade + one OETF) -> the
// darker corners on the ENCODED picture. HUD/minimap draw afterwards in
// display space, so text never passes through the glow.
// Three translated portions: MIT, rust/licenses/three-LICENSE.txt.
// Requires grade.wgsl prepended (source_render_output) for fs_post only.

struct Post {
    proj: mat4x4<f32>,
    back: mat4x4<f32>,
    // Camera travel while the shutter is open, in view space (Source `travel`).
    travel: vec4<f32>,
    // Player vehicle: view-space middle (w>0 present), length axis, up axis, half size.
    player_mid: vec4<f32>,
    player_along: vec4<f32>,
    upright: vec4<f32>,
    player_half: vec4<f32>,
    others_mid: array<vec4<f32>, 4>,
    others_along: array<vec4<f32>, 4>,
    others_half: array<vec4<f32>, 4>,
    others_travel: array<vec4<f32>, 4>,
    // aspect, minSmear, reach, vignette
    view: vec4<f32>,
    // threshold, smoothWidth, glow on (0/1), vignette on (0/1)
    bloom: vec4<f32>,
    // full width, height, 1/width, 1/height
    extent: vec4<f32>,
    // bloom width, height, 1/width, 1/height (bright + composite targets)
    bloom_size: vec4<f32>,
    // strength * lerpBloomFactor(factor_i, radius), i = 0..4
    factors: array<vec4<f32>, 2>,
};

const POST_LIFT: f32 = 0.25;
const POST_TAPS: i32 = 8;
const POST_LUMA: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);

@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4(x * 2. - 1., y * 2. - 1., 0., 1.);
}

#ifdef POST_COLOUR
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var scene_depth: POST_DEPTH_TYPE;
@group(0) @binding(2) var linear_clamp: sampler;
@group(0) @binding(3) var<uniform> post: Post;

fn post_depth(at: vec2<f32>) -> f32 {
    let dims = vec2<i32>(textureDimensions(scene_depth));
    let c = clamp(vec2<i32>(at * vec2<f32>(dims)), vec2<i32>(0), dims - vec2<i32>(1));
    // Multisampled: sample 0, as Three's textureLoad of a multisampled depth.
    return textureLoad(scene_depth, c, 0);
}

// How far outside a vehicle this point is, 0 inside to 1 a fifth of a metre out
// (room for mirrors; the bottom a quarter metre off the road).
fn post_outside(here: vec3<f32>, mid: vec4<f32>, dir: vec3<f32>, size: vec3<f32>) -> f32 {
    let up = post.upright.xyz;
    let rel = here - mid.xyz - up * (POST_LIFT / 2.);
    let q = vec3(abs(dot(rel, dir)), abs(dot(rel, cross(up, dir))), abs(dot(rel, up))) - size
        - vec3(0.1, 0.25, POST_LIFT / -2.);
    return select(1., smoothstep(0., 0.2, length(max(q, vec3(0.)))), mid.w > 0.);
}

// The scene colour after motion blur, at `at` (top-left uv) for a fragment at
// pixel `coord` of whichever target is being drawn (Source evaluates this both
// in bloom's quarter-size high pass and in the full-size output).
fn post_colour(at: vec2<f32>, coord: vec2<f32>) -> vec4<f32> {
    var out = textureSampleLevel(scene, linear_clamp, at, 0.);
    let travel = post.travel.xyz;
    if (dot(travel, travel) > 1e-7) {
        let ndc = vec2(at.x, 1. - at.y) * 2. - 1.;
        let view = post.back * vec4(ndc, post_depth(at), 1.);
        let here = view.xyz / view.w;
        var moved = travel;
        for (var i = 0; i < 4; i++) {
            moved -= post.others_travel[i].xyz
                * (1. - post_outside(here, post.others_mid[i], post.others_along[i].xyz, post.others_half[i].xyz));
        }
        let clip = post.proj * vec4(here + moved, 1.);
        let was = vec2(clip.x / clip.w, -(clip.y / clip.w)) * 0.5 + 0.5;
        let keep = post_outside(here, post.player_mid, post.player_along.xyz, post.player_half.xyz);
        var smear = (was - at) * keep;
        let aspect = vec2(post.view.x, 1.);
        // (Behind the camera the sums turn over: nothing there is in the picture anyway.)
        smear *= min(1., post.view.z / max(length(smear * aspect), 1e-5)) * select(0., 1., clip.w > 0.05);
        let pixels = smear * aspect;
        if (dot(pixels, pixels) > post.view.y) {
            var sum = vec3(0.);
            let shift = (fract(fract(dot(coord, vec2(0.06711056, 0.00583715))) * 52.9829189) - 0.5) / f32(POST_TAPS);
            for (var i = 0; i < POST_TAPS; i++) {
                let t = shift + (f32(i) + 0.5) / f32(POST_TAPS) - 0.5;
                sum += textureSampleLevel(scene, linear_clamp, at + smear * t, 0.).rgb;
            }
            out = vec4(sum / f32(POST_TAPS), out.a);
        }
    }
    return out;
}

// Three BloomNode luminosityHighPass at the bloom's own (quarter) size.
@fragment fn fs_high(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let c = post_colour(p.xy * post.bloom_size.zw, p.xy);
    let a = smoothstep(post.bloom.x, post.bloom.x + post.bloom.y, dot(c.rgb, POST_LUMA));
    return mix(vec4(0.), c, a);
}
#endif

#ifdef POST_OUTPUT
@group(0) @binding(4) var glow: texture_2d<f32>;
struct Grade { control: vec4<f32>, shadow: vec4<f32>, light: vec4<f32> };
@group(0) @binding(5) var<uniform> grade: Grade;

@fragment fn fs_post(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let at = p.xy * post.extent.zw;
    var c = post_colour(at, p.xy);
    if (post.bloom.z > 0.5) {
        c += textureSampleLevel(glow, linear_clamp, at, 0.);
    }
    let lit = source_render_output(c, grade.control.x, grade.shadow.xyz, grade.light.xyz,
        grade.shadow.w, grade.light.w, grade.control.y > .5);
    let q = (at - 0.5) * vec2(1., 0.85);
    let shade = select(1., 1. - smoothstep(0.38, 0.82, length(q)) * post.view.w, post.bloom.w > 0.5);
    return vec4(lit.rgb * shade, 1.);
}
#endif

#ifdef POST_BLUR
// Three BloomNode separable Gaussian: one direction of one mip.
struct Blur {
    // 1/width, 1/height of this pass's target; direction x, y
    size: vec4<f32>,
    // centre weight, pair count
    control: vec4<f32>,
    offsets: array<vec4<f32>, 3>,
    weights: array<vec4<f32>, 3>,
};
@group(0) @binding(0) var blur_input: texture_2d<f32>;
@group(0) @binding(1) var blur_sampler: sampler;
@group(0) @binding(2) var<uniform> blur: Blur;

@fragment fn fs_blur(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let at = p.xy * blur.size.xy;
    var sum = textureSampleLevel(blur_input, blur_sampler, at, 0.).rgb * blur.control.x;
    let n = i32(blur.control.y);
    for (var i = 0; i < n; i++) {
        let off = blur.size.zw * blur.size.xy * blur.offsets[i / 4][i % 4];
        let w = blur.weights[i / 4][i % 4];
        sum += (textureSampleLevel(blur_input, blur_sampler, at + off, 0.).rgb
            + textureSampleLevel(blur_input, blur_sampler, at - off, 0.).rgb) * w;
    }
    return vec4(sum, 1.);
}
#endif

#ifdef POST_COMPOSITE
@group(0) @binding(0) var blur0: texture_2d<f32>;
@group(0) @binding(1) var blur1: texture_2d<f32>;
@group(0) @binding(2) var blur2: texture_2d<f32>;
@group(0) @binding(3) var blur3: texture_2d<f32>;
@group(0) @binding(4) var blur4: texture_2d<f32>;
@group(0) @binding(5) var composite_sampler: sampler;
@group(0) @binding(6) var<uniform> post: Post;

@fragment fn fs_composite(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let at = p.xy * post.bloom_size.zw;
    return textureSampleLevel(blur0, composite_sampler, at, 0.) * post.factors[0].x
        + textureSampleLevel(blur1, composite_sampler, at, 0.) * post.factors[0].y
        + textureSampleLevel(blur2, composite_sampler, at, 0.) * post.factors[0].z
        + textureSampleLevel(blur3, composite_sampler, at, 0.) * post.factors[0].w
        + textureSampleLevel(blur4, composite_sampler, at, 0.) * post.factors[1].x;
}
#endif
