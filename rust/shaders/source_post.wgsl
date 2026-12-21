// Source src/webgpu/post.ts: the finished picture on High and Ultra.
// Motion blur (linear HDR, from depth and the camera's travel) -> optional
// ambient shading (from Three187 GTAONode at half size, smoothed by a window over
// its own 4x4 sample pattern where the colour is read) -> bloom (Three187 BloomNode at a
// quarter of the picture) -> colour + glow -> source_render_output (grade.wgsl:
// one tone curve/grade + one OETF) -> the darker corners on the ENCODED
// picture. HUD/minimap draw afterwards in display space, so text never passes
// through the glow or the shading.
// Three translated portions: MIT, rust/licenses/three-LICENSE.txt.
// Requires grade.wgsl prepended (source_render_output) for fs_post only.
// Sections: POST_PLAIN or POST_AMBIENT_MATH+POST_AMBIENT_COLOUR choose the
// pipeline variant, so the shading's code exists only where it was asked for.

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
fn post_moved(at: vec2<f32>, coord: vec2<f32>) -> vec4<f32> {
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
// Corners hold back light from the sky, not from the sun, lamps or lit windows: the
// brighter the surface, the more of its light is direct and the less it darkens.
// (Colour is scene light; the exposure stays near 1 at every hour.)
fn post_shaded(c: vec4<f32>, open: f32) -> vec4<f32> {
    let direct = smoothstep(0.25, 1.5, dot(c.rgb, POST_LUMA));
    return vec4(c.rgb * mix(open, 1., direct * 0.7), c.a);
}
// What the glow reads.
fn post_colour(at: vec2<f32>, coord: vec2<f32>) -> vec4<f32> {
    return post_shaded(post_moved(at, coord), post_ambient_rough(at));
}
// The picture itself.
fn post_picture(at: vec2<f32>, coord: vec2<f32>) -> vec4<f32> {
    return post_shaded(post_moved(at, coord), post_ambient(at));
}

// Three BloomNode luminosityHighPass at the bloom's own (quarter) size.
@fragment fn fs_high(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let c = post_colour(p.xy * post.bloom_size.zw, p.xy);
    // One invalid pixel would otherwise blur over the whole picture and turn it black.
    // Tested on the bits, since a compiler may assume that c == c.
    if any((bitcast<vec4<u32>>(c) & vec4(0x7f800000u)) == vec4(0x7f800000u)) { return vec4(0.); }
    let a = smoothstep(post.bloom.x, post.bloom.x + post.bloom.y, dot(c.rgb, POST_LUMA));
    return mix(vec4(0.), c, a);
}
#endif

#ifdef POST_PLAIN
// Ambient shading off (Source default): nothing of it is compiled in.
fn post_ambient(at: vec2<f32>) -> f32 {
    return 1.;
}
fn post_ambient_rough(at: vec2<f32>) -> f32 {
    return 1.;
}
#endif

#ifdef POST_AMBIENT_MATH
// Three GTAONode/DenoiseNode inputs. Every module that includes this section
// declares `scene_depth` (the scene's stored depth) and `ambient`.
struct Ambient {
    proj: mat4x4<f32>,
    back: mat4x4<f32>,
    // GTAO target width, height, 1/width, 1/height (DenoiseNode _resolution)
    ao_size: vec4<f32>,
    // scene depth width, height, 1/width, 1/height
    depth_size: vec4<f32>,
    // radius, thickness, scale (GTAO exponent), Source AO_POWER[level]
    gtao: vec4<f32>,
    // DenoiseNode lumaPhi, depthPhi, normalPhi, radius
    denoise: vec4<f32>,
    // temporal direction, temporal offset (Three: 0 and 1 without temporal filtering)
    temporal: vec4<f32>,
    // GTAONode magic-square noise texels as sampled (rgb in 0..1)
    magic: array<vec4<f32>, 25>,
    // DenoiseNode sample vectors (cos, sin, radius)
    kernel: array<vec4<f32>, 16>,
};
const AO_PI: f32 = 3.141592653589793;

// Three depthNode.sample(uv) on a nearest-filtered, edge-clamped depth texture;
// a multisampled depth reads sample 0 (as Three's textureLoad of one).
fn ao_load(p: vec2<i32>) -> f32 {
    let dims = vec2<i32>(textureDimensions(scene_depth));
    return textureLoad(scene_depth, clamp(p, vec2<i32>(0), dims - vec2<i32>(1)), 0);
}
fn ao_depth(uv: vec2<f32>) -> f32 {
    return ao_load(vec2<i32>(floor(uv * ambient.depth_size.xy)));
}
// Three getViewPosition (WebGPU coordinate system).
fn ao_view(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let v = ambient.back * vec4(vec2(uv.x, 1. - uv.y) * 2. - 1., depth, 1.);
    return v.xyz / v.w;
}
// Three getNormalFromDepth: the steadier of the two one-sided differences per axis.
fn ao_normal(uv: vec2<f32>) -> vec3<f32> {
    let p = vec2<i32>(uv * ambient.depth_size.xy);
    let c0 = ao_load(p);
    let l2 = ao_load(p - vec2(2, 0));
    let l1 = ao_load(p - vec2(1, 0));
    let r1 = ao_load(p + vec2(1, 0));
    let r2 = ao_load(p + vec2(2, 0));
    let b2 = ao_load(p + vec2(0, 2));
    let b1 = ao_load(p + vec2(0, 1));
    let t1 = ao_load(p - vec2(0, 1));
    let t2 = ao_load(p - vec2(0, 2));
    let dl = abs((2. * l1 - l2) - c0);
    let dr = abs((2. * r1 - r2) - c0);
    let db = abs((2. * b1 - b2) - c0);
    let dt = abs((2. * t1 - t2) - c0);
    let ce = ao_view(uv, c0);
    let dx = vec2(ambient.depth_size.z, 0.);
    let dy = vec2(0., ambient.depth_size.w);
    let dpdx = select(ao_view(uv + dx, r1) - ce, ce - ao_view(uv - dx, l1), dl < dr);
    let dpdy = select(ao_view(uv - dy, t1) - ce, ce - ao_view(uv + dy, b1), db < dt);
    return normalize(cross(dpdx, dpdy));
}
#endif

#ifdef POST_AMBIENT_COLOUR
@group(0) @binding(6) var<uniform> ambient: Ambient;
@group(0) @binding(7) var ao_texture: texture_2d<f32>;
@group(0) @binding(8) var denoise_noise: texture_2d<f32>;

// The occlusion pass turns and shifts its samples in a 4x4 pattern, so a window four
// texels wide cancels the grain; it slides with the pixel (the outer texels count in
// part), or edges would climb in steps. Only texels on this pixel's own surface
// count: one plane per pixel decides that, from depth alone.
fn post_ambient(at: vec2<f32>) -> f32 {
    let depth = ao_depth(at);
    if (depth >= 1.) { return 1.; }
    let position = ao_view(at, depth);
    let normal = ao_normal(at);
    // Off the plane by a hand's breadth close up, more where a pixel covers more.
    let near = 1. / (0.05 - 0.006 * position.z);
    let res = ambient.ao_size.xy;
    let last = vec2<i32>(res) - vec2<i32>(1);
    let ratio = ambient.depth_size.xy * ambient.ao_size.zw;
    let middle_ = at * res;
    let from_ = vec2<i32>(floor(middle_ - 2.));
    var sum = 0.;
    var total = 0.;
    for (var i = 0; i < 25; i++) {
        let cell = from_ + vec2(i % 5, i / 5);
        let part = clamp(2.5 - abs(vec2<f32>(cell) + 0.5 - middle_), vec2(0.), vec2(1.));
        let texel = clamp(cell, vec2<i32>(0), last);
        let middle = (vec2<f32>(texel) + 0.5) * ambient.ao_size.zw;
        let there = ao_view(middle, ao_load(vec2<i32>((vec2<f32>(texel) + 0.5) * ratio)));
        let w = part.x * part.y * (max(1. - abs(dot(there - position, normal)) * near, 0.) + 1e-4);
        sum += textureLoad(ao_texture, texel, 0).r * w;
        total += w;
    }
    let clean = sum / total;
    // Too far away to see where things touch: leave the haze alone.
    let far = smoothstep(150., 400., -position.z);
    return pow(max(mix(clean, 1., far), 1e-4), ambient.gtao.w);
}
// The glow reads the picture at a quarter of its size and blurs it: no filter needed.
fn post_ambient_rough(at: vec2<f32>) -> f32 {
    return pow(max(textureSampleLevel(ao_texture, linear_clamp, at, 0.).r, 1e-4), ambient.gtao.w);
}
#endif

#ifdef POST_GTAO
// Three GTAONode at Source's settings (radius 1.5, thickness 1.5, scale 1.6,
// but 8 samples: 2 directions x 4 steps in a repeating 4x4 pattern), written to its single-channel target,
// cleared white so the sky (background depth, discarded) is unshaded.
@group(0) @binding(0) var scene_depth: POST_DEPTH_TYPE;
@group(0) @binding(1) var<uniform> ambient: Ambient;
const AO_DIRECTIONS: i32 = 2;
const AO_STEPS: i32 = 4;

// Three textureGather footprint at a resolution scale below 1: the nearest of
// the four depth texels round `uv` (sidesteps rounding for the centre).
fn ao_centre_depth(uv: vec2<f32>) -> f32 {
    let base = vec2<i32>(floor(uv * ambient.depth_size.xy - 0.5));
    return min(min(ao_load(base), ao_load(base + vec2(1, 0))),
        min(ao_load(base + vec2(0, 1)), ao_load(base + vec2(1, 1))));
}
// Three getScreenPositionFromClip.
fn ao_screen(clip: vec4<f32>) -> vec2<f32> {
    let s = clip.xy / clip.w * 0.5 + 0.5;
    return vec2(s.x, 1. - s.y);
}
fn ao_valid(uv: vec2<f32>, centre: vec2<f32>, size: vec2<f32>) -> bool {
    let texel = floor(uv * size);
    return uv.x > 0. && uv.x < 1. && uv.y > 0. && uv.y < 1.
        && (texel.x != centre.x || texel.y != centre.y);
}
// One horizon update (Activision GTAO, Three's squared sphere falloff).
fn ao_horizon(h: f32, uv: vec2<f32>, position: vec3<f32>, view_dir: vec3<f32>,
    centre: vec2<f32>) -> f32 {
    let delta = ao_view(uv, ao_depth(uv)) - position;
    let len = length(delta);
    let s = dot(view_dir, delta) / max(len, 0.0001);
    let fall = min(len / ambient.gtao.x, 1.);
    if (ao_valid(uv, centre, ambient.depth_size.xy) && abs(delta.z) < ambient.gtao.y) {
        return mix(max(h, s), h, fall * fall);
    }
    return h;
}

@fragment fn fs_gtao(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = p.xy * ambient.ao_size.zw;
    let depth = ao_centre_depth(uv);
    if (depth >= 1.) {
        discard;
    }
    let centre = floor(uv * ambient.depth_size.xy);
    let position = ao_view(uv, depth);
    let normal = ao_normal(uv);
    let radius = ambient.gtao.x;
    let view_dir = normalize(-position);
    let clip = ambient.proj * vec4(position, 1.);
    // Sixteen turns and four step offsets, each once in every 4x4 texels.
    let cell = vec2<i32>(p.xy) & vec2<i32>(3);
    let turn = (f32(((cell.x + cell.y) & 3) * 4 + cell.x) + 0.5) / 16.;
    let jitter = (f32((cell.y - cell.x) & 3) + 0.5) / 4.;
    var ao = 0.;
    for (var i = 0; i < AO_DIRECTIONS; i++) {
        let angle = (f32(i) + turn) / f32(AO_DIRECTIONS) * AO_PI;
        let sample_dir = vec3(cos(angle), sin(angle), 0.);
        let clip_dir = ambient.proj * vec4(sample_dir, 0.) * radius;
        let slice_bitangent = normalize(cross(sample_dir, view_dir));
        let slice_tangent = cross(slice_bitangent, view_dir);
        let raw = normal - slice_bitangent * dot(normal, slice_bitangent);
        let raw_len = length(raw);
        let proj_n = raw / max(raw_len, 0.0001);
        let n_sin = dot(proj_n, slice_tangent);
        let n_cos = clamp(dot(proj_n, view_dir), 0., 1.);
        let angle_n = select(-1., 1., n_sin >= 0.) * acos(n_cos);
        let cos_horizon = dot(view_dir, cross(proj_n, slice_bitangent));
        var horizons = vec2(cos_horizon, -cos_horizon);
        for (var j = 0; j < AO_STEPS; j++) {
            let t = (f32(j) + jitter) / f32(AO_STEPS);
            let offset = clip_dir * (t * t);
            horizons.x = ao_horizon(horizons.x, ao_screen(clip + offset), position, view_dir, centre);
            horizons.y = ao_horizon(horizons.y, ao_screen(clip - offset), position, view_dir, centre);
        }
        // (acos is only defined on -1..1: rounding just outside it is held at the edge.)
        let h_pos = acos(clamp(horizons.y, -1., 1.));
        let h_neg = -acos(clamp(horizons.x, -1., 1.));
        let term_pos = -cos(h_pos * 2. - angle_n) + n_cos + h_pos * 2. * n_sin;
        let term_neg = -cos(h_neg * 2. - angle_n) + n_cos + h_neg * 2. * n_sin;
        ao += raw_len * (term_pos + term_neg) * 0.25;
    }
    ao = pow(clamp(ao / f32(AO_DIRECTIONS), 0., 1.), ambient.gtao.z);
    return vec4(ao, 0., 0., 1.);
}
#endif

#ifdef POST_OUTPUT
@group(0) @binding(4) var glow: texture_2d<f32>;
struct Grade { control: vec4<f32>, shadow: vec4<f32>, light: vec4<f32> };
@group(0) @binding(5) var<uniform> grade: Grade;

@fragment fn fs_post(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let at = p.xy * post.extent.zw;
    var c = post_picture(at, p.xy);
    if (post.bloom.z > 0.5) {
        c += textureSampleLevel(glow, linear_clamp, at, 0.);
    }
    let lit = source_render_output(c, grade.control.x, grade.shadow.xyz, grade.light.xyz,
        grade.shadow.w, grade.light.w, grade.control.y > .5);
    let q = (at - 0.5) * vec2(1., 0.85);
    let shade = select(1., max(0., 1. - smoothstep(0.38, 0.82, length(q)) * post.view.w), post.bloom.w > 0.5);
    var graded = lit.rgb * shade;
    let grad = post.factors[1].yz;
    if (post.bloom.z > 0.5 && grad.x + grad.y > 0.) {
        let hard = (1. - smoothstep(0.38, 0.46, at.y)) * grad.x;
        let soft = (1. - smoothstep(0., 0.85, at.y)) * grad.y;
        graded *= (1. - hard * 0.9) * (1. - soft * 0.9);
    }
    return vec4(graded, 1.);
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
