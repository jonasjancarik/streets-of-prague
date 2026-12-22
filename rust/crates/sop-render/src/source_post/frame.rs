//! CPU half of Source postprocessing (src/post.ts + src/webgpu/post.ts).
//! Pure glam/bytemuck/anyhow: settings, per-frame uniform, bloom geometry,
//! Gaussian kernels, resource accounting and shader assembly. No wgpu here,
//! so the same code serves native, the browser adapter and CPU checks.
use anyhow::{Context, Result, ensure};
use glam::{DMat3, DMat4, DVec3, DVec4};

/// Source bloom by day and at night: [strength, radius, threshold]; the
/// threshold is in the picture's light after exposure.
pub const DAY: [f64; 3] = [0.22, 0.55, 1.35];
pub const NIGHT: [f64; 3] = [0.4, 0.7, 0.55];
pub const VIGNETTE: f64 = 0.16;
/// The bloom's first copy, as a share of the picture's width and height.
pub const BLOOM_SCALE: f64 = 0.25;
pub const BLOOM_MIPS: usize = 5;
/// Three BloomNode kernel radii and mip factors.
pub const KERNELS: [usize; BLOOM_MIPS] = [6, 10, 14, 18, 22];
pub const BLOOM_FACTORS: [f64; BLOOM_MIPS] = [1.0, 0.8, 0.6, 0.4, 0.2];
pub const SMOOTH_WIDTH: f64 = 0.01;
/// Shutter (s) at full strength, longest smear (share of height), taps.
pub const SHUTTER: f64 = 0.016;
pub const REACH: f64 = 0.045;
pub const TAPS: usize = 8;
pub const LIFT: f64 = 0.25;
/// Nearest other vehicles under way that are smeared by their own motion.
pub const OTHERS: usize = 4;
/// Source main.ts BLUR_NEAR (m) and the "under way" speed² (m²/s²).
pub const BLUR_NEAR: f64 = 60.;
pub const UNDER_WAY_SQ: f64 = 1.;
/// Ambient shading strength exponent per level (Source AO_POWER).
pub const AO_POWER: [f64; 4] = [0., 0.8, 2., 3.5];
/// Source webgpu/post.ts GTAONode settings: half resolution, radius 1.5 m,
/// scale (exponent) 1.6, thickness 1.5 m. Eight samples (2 directions x 4 steps)
/// instead of its 12: they turn in a 4x4 pattern that the filter cancels exactly.
pub const AO_RESOLUTION_SCALE: f64 = 0.5;
pub const AO_RADIUS: f64 = 1.5;
pub const AO_EXPONENT: f64 = 1.6;
pub const AO_THICKNESS: f64 = 1.5;
pub const AO_SAMPLES: usize = 8;
pub const AO_DIRECTIONS: usize = 2;
pub const AO_STEPS: usize = AO_SAMPLES.div_ceil(AO_DIRECTIONS);
/// Three DenoiseNode defaults: lumaPhi, depthPhi, normalPhi, radius; its
/// sample kernel (16 samples on 2 rings, radius exponent 1) and noise size.
pub const DENOISE: [f64; 4] = [5., 5., 5., 5.];
pub const DENOISE_SAMPLES: usize = 16;
pub const DENOISE_RINGS: f64 = 2.;
pub const DENOISE_NOISE: u32 = 64;
/// GTAONode generateMagicSquareNoise(5).
pub const MAGIC: usize = 5;
/// Three RedFormat/UnsignedByte GTAO target: R8Unorm.
pub const AO_TEXEL_BYTES: u64 = 1;
/// Retained single-channel denoise noise (only its red channel is ever read).
pub const DENOISE_NOISE_BYTES: u64 = (DENOISE_NOISE * DENOISE_NOISE) as u64;
pub const AMBIENT_BYTES: u64 = std::mem::size_of::<AmbientUniform>() as u64;
/// The per-frame head of AmbientUniform (matrices, sizes, controls); the
/// noise and kernel tail is written once when the owner is prepared.
pub const AMBIENT_FRAME_BYTES: u64 = 208;
/// Rgba16Float bytes per texel.
pub const HDR_TEXEL_BYTES: u64 = 8;
/// Post-owned bloom targets: an explicit cap separate from the scene target's.
pub const MAX_POST_TARGET_BYTES: u64 = 32 * 1024 * 1024;
pub const UNIFORM_BYTES: u64 = std::mem::size_of::<PostUniform>() as u64;
/// One 256-aligned slot per blur pass (two directions per mip).
pub const BLUR_SLOT: u64 = 256;
pub const BLUR_PASSES: usize = 2 * BLOOM_MIPS;
pub const BLUR_BUFFER_BYTES: u64 = BLUR_SLOT * BLUR_PASSES as u64;

/// The typed settings contract shared with the UI/preferences owner. Every
/// field is an existing Source control; nothing here is an invented option.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct PostSettings {
    /// Tier glow (graphics.ts `post`: High/Ultra) after the `?post=on|off` override.
    pub glow: bool,
    /// Settings "Motion blur when driving" (localStorage motionBlur), and `?motionblur=off`.
    pub motion_blur: bool,
    /// `?motionblur=full`: full strength at any speed (timing aid).
    pub blur_full: bool,
    /// Developer panel BLUR_TUNE.strength, 0..4, ships 1.
    pub blur_strength: f64,
    /// Developer panel VIGNETTE_TUNE.strength, 0..6, ships 1.
    pub vignette_strength: f64,
    pub graduated:[f64;2],
    /// Custom ambient shading 0 off, 1 light, 2 medium, 3 strong (`?ao`).
    pub ao_level: u8,
}
impl Default for PostSettings {
    /// Source High (the native atmosphere profile's tier): glow on, blur on, no AO.
    fn default() -> Self {
        Self { glow: true, motion_blur: true, blur_full: false, blur_strength: 1., vignette_strength: 4., graduated:[0.;2], ao_level: 0 }
    }
}
impl PostSettings {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.blur_strength.is_finite() && (0. ..=4.).contains(&self.blur_strength),
            "motion blur strength outside Source dev range 0..4"
        );
        ensure!(
            self.vignette_strength.is_finite() && (0. ..=12.).contains(&self.vignette_strength),
            "vignette strength outside Source dev range 0..12"
        );
        ensure!(self.graduated.iter().all(|v|(0. ..=1.).contains(v)), "graduated filter outside Source 0..1");
        ensure!(self.ao_level <= 3, "ambient shading level outside Source 0..3");
        Ok(())
    }
    /// Source POST.on: the picture goes through post for the glow, the shading or both.
    pub const fn on(&self) -> bool {
        self.glow || self.ao_level > 0
    }
    /// Source main.ts: from about 20 km/h, full by about 60, only seen from the
    /// street in a vehicle (not a helicopter), and only where the player allows it.
    pub fn blur_share(&self, in_car: bool, street_view: bool, speed: f64) -> f64 {
        if !(in_car && street_view && self.motion_blur) {
            return 0.;
        }
        if self.blur_full { 1. } else { smoothstep(6., 17., speed.abs()) }
    }
}

/// Three MathUtils.smoothstep / GLSL smoothstep for edge0 < edge1.
pub fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// A vehicle as Source's post sees it, in scene coordinates (x, height, -y):
/// its middle, half length/width/height and heading.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize)]
pub struct PostBox {
    pub mid: [f64; 3],
    pub half: [f64; 3],
    pub heading: f64,
}
impl PostBox {
    /// From map position (x east, y north), ground height, Source spec L/W/H and heading.
    pub fn from_map(x: f64, y: f64, ground: f64, length: f64, width: f64, height: f64, heading: f64) -> Self {
        Self { mid: [x, ground + height / 2., -y], half: [length / 2., width / 2., height / 2.], heading }
    }
    fn along(&self) -> DVec3 {
        DVec3::new(self.heading.cos(), 0., -self.heading.sin())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize)]
pub struct PostOther {
    pub body: PostBox,
    /// Velocity (m/s) in scene coordinates: (vx, 0, -vy).
    pub going: [f64; 3],
}

/// Source main.ts candidate order: nearest first within BLUR_NEAR, under way,
/// not the player's own; ties keep the caller's order (stable JS sort). The
/// caller offers Source `allCars()` in its order: loose (incl. a parked
/// original), Traffic, police, fire engines, ambulances.
#[derive(Clone, Copy, Debug)]
pub struct NearestOthers<T = PostOther> {
    list: [Option<(f64, Option<u64>, T)>; OTHERS],
    offered: u32,
}
impl<T: Copy> Default for NearestOthers<T> {
    fn default() -> Self {
        Self { list: [None; OTHERS], offered: 0 }
    }
}
impl NearestOthers {
    /// `dx`,`dy`: map offset from the player's vehicle; `vx`,`vy`: map velocity.
    /// `other` is only evaluated (ground query etc.) for a kept candidate.
    pub fn offer(&mut self, dx: f64, dy: f64, vx: f64, vy: f64, other: impl FnOnce() -> PostOther) {
        self.offer_keyed(None, dx, dy, vx, vy, other);
    }
    /// As `offer`, for an identified body. Each body is one Source car, so a
    /// second offer of the same key (another owner's view of it) is refused
    /// rather than smearing it twice.
    pub fn offer_keyed(
        &mut self,
        key: Option<u64>,
        dx: f64,
        dy: f64,
        vx: f64,
        vy: f64,
        other: impl FnOnce() -> PostOther,
    ) {
        let result:std::result::Result<(),std::convert::Infallible>=self.try_offer_keyed(key,dx,dy,vx,vy,||Ok(other()));
        if let Err(never)=result{match never{}}
    }
    /// Same Source selection/order, with fallible authenticated support. A
    /// refused selected recipe never displaces a previously accepted row.
    pub fn try_offer_keyed<E>(&mut self,key:Option<u64>,dx:f64,dy:f64,vx:f64,vy:f64,other:impl FnOnce()->std::result::Result<PostOther,E>)->std::result::Result<(),E>{
        self.insert(key, [dx,dy], [vx,vy], |_| false, other)
    }
}
impl<T: Copy> NearestOthers<T> {
    /// Rank borrowed bodies before sampling the final four. When providers
    /// split a single Source array, compare its original order on exact ties.
    pub fn offer_ordered(&mut self, key: Option<u64>, delta: [f64;2], velocity: [f64;2],
        value: T, before: impl FnMut(T) -> bool) {
        let result: std::result::Result<(),std::convert::Infallible> =
            self.insert(key, delta, velocity, before, || Ok(value));
        if let Err(never) = result { match never {} }
    }
    fn insert<E>(&mut self, key: Option<u64>, [dx,dy]: [f64;2], [vx,vy]: [f64;2],
        mut before: impl FnMut(T) -> bool, other: impl FnOnce() -> std::result::Result<T,E>)
        -> std::result::Result<(),E> {
        self.offered = self.offered.saturating_add(1);
        let far = dx * dx + dy * dy;
        if !(vx * vx + vy * vy > UNDER_WAY_SQ && far < BLUR_NEAR * BLUR_NEAR) {
            return Ok(());
        }
        if key.is_some() && self.list.iter().flatten().any(|(_, k, _)| *k == key) {
            return Ok(());
        }
        // Stable insertion unless the incoming row was earlier in Source.
        let Some(at) = (0..OTHERS).find(|&i| self.list[i].is_none_or(|(d, _, row)| far < d || (far == d && before(row)))) else {
            return Ok(());
        };
        let selected=other()?;
        self.list.copy_within(at..OTHERS - 1, at + 1);
        self.list[at] = Some((far, key, selected));
        Ok(())
    }
    pub fn others(&self) -> [Option<T>; OTHERS] {
        self.list.map(|e| e.map(|(_, _, o)| o))
    }
    /// How many bodies were offered this frame (status/diagnostics only).
    pub const fn offered(&self) -> u32 {
        self.offered
    }
}

/// Owned per-frame scene inputs from the simulation/presentation boundary.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize)]
pub struct PostScene {
    /// Sky.dark: at night far more of the picture glows.
    pub night: f64,
    /// weather.now.wet: wet ground glints more at night.
    pub wet: f64,
    /// PostSettings::blur_share for this frame.
    pub blur: f64,
    /// The player's vehicle velocity (scene coordinates): the camera goes with it.
    pub going: [f64; 3],
    /// The player's vehicle, kept sharp.
    pub player: Option<PostBox>,
    pub others: [Option<PostOther>; OTHERS],
}
impl PostScene {
    /// Source main.ts: `going` follows the heading at the (unsigned) speed.
    pub fn driving(night: f64, wet: f64, blur: f64, player: PostBox, speed: f64, others: [Option<PostOther>; OTHERS]) -> Self {
        let a = player.along();
        Self {
            night,
            wet,
            blur,
            going: [a.x * speed, 0., a.z * speed],
            player: Some(player),
            others: if blur > 0.001 { others } else { [None; OTHERS] },
        }
    }
    pub fn still(night: f64, wet: f64) -> Self {
        Self { night, wet, ..Default::default() }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PostUniform {
    pub proj: [[f32; 4]; 4],
    pub back: [[f32; 4]; 4],
    pub travel: [f32; 4],
    pub player_mid: [f32; 4],
    pub player_along: [f32; 4],
    pub upright: [f32; 4],
    pub player_half: [f32; 4],
    pub others_mid: [[f32; 4]; OTHERS],
    pub others_along: [[f32; 4]; OTHERS],
    pub others_half: [[f32; 4]; OTHERS],
    pub others_travel: [[f32; 4]; OTHERS],
    /// aspect, minSmear, reach, vignette
    pub view: [f32; 4],
    /// threshold, smoothWidth, glow on, vignette on
    pub bloom: [f32; 4],
    pub extent: [f32; 4],
    pub bloom_size: [f32; 4],
    pub factors: [[f32; 4]; 2],
}
const _: () = assert!(std::mem::size_of::<PostUniform>() == 560);

fn v4(v: DVec3, w: f64) -> [f32; 4] {
    [v.x as f32, v.y as f32, v.z as f32, w as f32]
}
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
/// Three lerpBloomFactor: mix(factor, 1.2 - factor, radius).
pub fn bloom_factor(factor: f64, radius: f64) -> f64 {
    lerp(factor, 1.2 - factor, radius)
}

/// What the bloom pass uses this frame (Source makePost's setPost callback).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct BloomState {
    pub strength: f64,
    pub radius: f64,
    pub threshold: f64,
}
impl BloomState {
    /// `exposure`: the actual Source toneMappingExposure (negative: curve off).
    pub fn new(night: f64, wet: f64, exposure: f64) -> Result<Self> {
        ensure!(night.is_finite() && wet.is_finite() && exposure.is_finite(), "bloom inputs must be finite");
        let k = night;
        let mixed = |i: usize| DAY[i] + (NIGHT[i] - DAY[i]) * k;
        Ok(Self {
            strength: mixed(0) * (1. + 0.25 * wet * k),
            radius: mixed(1),
            threshold: mixed(2) / exposure.abs().max(0.01),
        })
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct AmbientUniform {
    pub proj: [[f32; 4]; 4],
    pub back: [[f32; 4]; 4],
    /// GTAO target width, height, 1/width, 1/height.
    pub ao_size: [f32; 4],
    /// Scene depth width, height, 1/width, 1/height.
    pub depth_size: [f32; 4],
    /// radius, thickness, scale (exponent), AO_POWER[level]
    pub gtao: [f32; 4],
    /// DenoiseNode lumaPhi, depthPhi, normalPhi, radius
    pub denoise: [f32; 4],
    /// Temporal direction 0 and offset 1: Source leaves temporal filtering off.
    pub temporal: [f32; 4],
    pub magic: [[f32; 4]; MAGIC * MAGIC],
    pub kernel: [[f32; 4]; DENOISE_SAMPLES],
}
const _: () = assert!(std::mem::size_of::<AmbientUniform>() == 864);
const _: () = assert!(std::mem::offset_of!(AmbientUniform, magic) as u64 == AMBIENT_FRAME_BYTES);
impl AmbientUniform {
    /// The constant tail (noise, kernel) with an empty frame head.
    pub fn constants() -> Self {
        Self {
            proj: [[0.; 4]; 4],
            back: [[0.; 4]; 4],
            ao_size: [0.; 4],
            depth_size: [0.; 4],
            gtao: [0.; 4],
            denoise: DENOISE.map(|v| v as f32),
            temporal: [0., 1., 0., 0.],
            magic: magic_noise(),
            kernel: denoise_kernel(),
        }
    }
    /// Source setPost: aoPower = AO_POWER[level]; Three GTAONode.setSize and
    /// DenoiseNode.updateBefore read the actual drawing-buffer and AO sizes.
    pub fn frame(level: u8, projection: DMat4, extent: [u32; 2]) -> Result<Self> {
        ensure!((1..=3).contains(&level), "ambient shading level outside Source 1..3");
        let [aw, ah] = ao_extent(extent);
        let mut u = Self::constants();
        u.proj = projection.as_mat4().to_cols_array_2d();
        u.back = projection.inverse().as_mat4().to_cols_array_2d();
        u.ao_size = [aw as f32, ah as f32, 1. / aw as f32, 1. / ah as f32];
        u.depth_size = [extent[0] as f32, extent[1] as f32, 1. / extent[0] as f32, 1. / extent[1] as f32];
        u.gtao = [AO_RADIUS as f32, AO_THICKNESS as f32, AO_EXPONENT as f32, AO_POWER[usize::from(level)] as f32];
        Ok(u)
    }
    pub fn frame_bytes(&self) -> &[u8] {
        &bytemuck::bytes_of(self)[..AMBIENT_FRAME_BYTES as usize]
    }
}

/// Three GTAONode.setSize: Math.round(resolutionScale * size), at least one texel.
pub fn ao_extent(extent: [u32; 2]) -> [u32; 2] {
    extent.map(|v| ((f64::from(v) * AO_RESOLUTION_SCALE).round() as u32).max(1))
}
pub fn ambient_target_bytes(extent: [u32; 2]) -> u64 {
    let [w, h] = ao_extent(extent);
    u64::from(w) * u64::from(h) * AO_TEXEL_BYTES
}
/// Every post-owned per-extent texture (bloom chain plus, when the ambient
/// capability is prepared, the GTAO target), under one explicit cap.
pub fn post_target_bytes(extent: [u32; 2], ambient: bool) -> Result<u64> {
    let bytes = target_bytes(extent)? + if ambient { ambient_target_bytes(extent) } else { 0 };
    ensure!(bytes <= MAX_POST_TARGET_BYTES, "post targets exceed 32MiB budget ({bytes} B)");
    Ok(bytes)
}

/// JS Uint8Array store (ToUint8): truncate, then modulo 256.
fn to_uint8(v: f64) -> u8 {
    if v.is_finite() { (v.trunc() as i64).rem_euclid(256) as u8 } else { 0 }
}
/// GTAONode generateMagicSquare (Siamese method, odd size).
pub fn magic_square(size: usize) -> Vec<usize> {
    let odd = if size.is_multiple_of(2) { size + 1 } else { size };
    let n=odd as i64;
    let mut square=vec![0usize;(n*n)as usize];
    fill_magic_square(odd,&mut square);
    square
}
fn fill_magic_square(odd:usize,square:&mut [usize]){
    let n=odd as i64;
    debug_assert_eq!(square.len(),odd*odd);
    let (mut i, mut j) = (n / 2, n - 1);
    let mut num = 1usize;
    while num as i64 <= n * n {
        if i == -1 && j == n {
            j = n - 2;
            i = 0;
        } else {
            if j == n {
                j = 0;
            }
            if i < 0 {
                i = n - 1;
            }
        }
        let at = (i * n + j) as usize;
        if square[at] != 0 {
            j -= 2;
            i += 1;
            continue;
        }
        square[at] = num;
        num += 1;
        j += 1;
        i -= 1;
    }
}
/// GTAONode generateMagicSquareNoise(5) texels as a shader samples them.
pub fn magic_noise() -> [[f32; 4]; MAGIC * MAGIC] {
    let mut square=[0usize;MAGIC*MAGIC];
    fill_magic_square(MAGIC,&mut square);
    std::array::from_fn(|inx| {
        let angle = 2. * std::f64::consts::PI * square[inx] as f64 / (MAGIC * MAGIC) as f64;
        let (s, c) = angle.sin_cos();
        let len = c.hypot(s);
        let byte = |v: f64| f32::from(to_uint8((v / len * 0.5 + 0.5) * 255.)) / 255.;
        [byte(c), byte(s), 127. / 255., 1.]
    })
}
/// DenoiseNode generateDenoiseSamples(16, 2, 1).
pub fn denoise_kernel() -> [[f32; 4]; DENOISE_SAMPLES] {
    std::array::from_fn(|i| {
        let angle = 2. * std::f64::consts::PI * DENOISE_RINGS * i as f64 / DENOISE_SAMPLES as f64;
        let radius = i as f64 / (DENOISE_SAMPLES - 1) as f64;
        [angle.cos() as f32, angle.sin() as f32, radius as f32, 0.]
    })
}
/// DenoiseNode generateDefaultNoise(64), red channel only (the only one its
/// rotation reads: `index` stays 0). Three's SimplexNoise draws its table from
/// Math.random each session; this realization draws it from a fixed seed, so
/// every run and capture has the same grain.
pub fn denoise_noise(seed: u64) -> Vec<u8> {
    let mut state = seed;
    let mut random = || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    };
    let p: Vec<usize> = (0..256).map(|_| (random() * 256.).floor() as usize).collect();
    let perm: Vec<usize> = (0..512).map(|i| p[i & 255]).collect();
    let n = DENOISE_NOISE as usize;
    let mut data = vec![0u8; n * n];
    for i in 0..n {
        for j in 0..n {
            data[i * n + j] = to_uint8((simplex2(&perm, i as f64, j as f64) * 0.5 + 0.5) * 255.);
        }
    }
    data
}
/// Three SimplexNoise.noise (2D).
fn simplex2(perm: &[usize], xin: f64, yin: f64) -> f64 {
    const GRAD: [[f64; 2]; 12] = [
        [1., 1.], [-1., 1.], [1., -1.], [-1., -1.], [1., 0.], [-1., 0.],
        [1., 0.], [-1., 0.], [0., 1.], [0., -1.], [0., 1.], [0., -1.],
    ];
    let f2 = 0.5 * (3f64.sqrt() - 1.);
    let s = (xin + yin) * f2;
    let i = (xin + s).floor();
    let j = (yin + s).floor();
    let g2 = (3. - 3f64.sqrt()) / 6.;
    let t = (i + j) * g2;
    let (x0, y0) = (xin - (i - t), yin - (j - t));
    let (i1, j1) = if x0 > y0 { (1, 0) } else { (0, 1) };
    let (x1, y1) = (x0 - i1 as f64 + g2, y0 - j1 as f64 + g2);
    let (x2, y2) = (x0 - 1. + 2. * g2, y0 - 1. + 2. * g2);
    let ii = (i as i64 & 255) as usize;
    let jj = (j as i64 & 255) as usize;
    let gi0 = perm[ii + perm[jj]] % 12;
    let gi1 = perm[ii + i1 + perm[jj + j1]] % 12;
    let gi2 = perm[ii + 1 + perm[jj + 1]] % 12;
    let corner = |g: usize, x: f64, y: f64| {
        let t = 0.5 - x * x - y * y;
        if t < 0. { 0. } else { t * t * t * t * (GRAD[g][0] * x + GRAD[g][1] * y) }
    };
    70. * (corner(gi0, x0, y0) + corner(gi1, x1, y1) + corner(gi2, x2, y2))
}
/// The fixed seed of the native denoise noise realization.
pub const DENOISE_SEED: u64 = 0x534f_5050_6f73_7441;

/// The exact per-frame inputs; the frame is complete or it is an error.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PostFrame {
    pub uniform: PostUniform,
    pub bloom: BloomState,
    pub blurring: bool,
    pub settings: PostSettings,
    /// Source GTAO + denoise for this frame (Custom level 1..3), else None.
    pub ambient: Option<AmbientUniform>,
}
impl PostFrame {
    /// `projection`/`view`: the actual renderer matrices (sop_core Camera::matrices)
    /// for this extent's aspect; `exposure`: the actual grade exposure.
    pub fn new(
        settings: PostSettings,
        scene: &PostScene,
        projection: DMat4,
        view: DMat4,
        extent: [u32; 2],
        exposure: f64,
    ) -> Result<Self> {
        Self::new_for_aspect(settings,scene,projection,view,extent,exposure,extent[0] as f64/extent[1] as f64)
    }
    pub fn new_for_aspect(settings:PostSettings,scene:&PostScene,projection:DMat4,view:DMat4,extent:[u32;2],exposure:f64,aspect:f64)->Result<Self>{
        settings.validate()?;
        ensure!(aspect.is_finite()&&aspect>0.,"post actual viewport aspect");
        ensure!(extent[0] > 0 && extent[1] > 0, "post extent must be nonzero");
        ensure!(
            scene.blur.is_finite() && (0. ..=1.).contains(&scene.blur),
            "motion blur share outside 0..1"
        );
        ensure!(settings.on(), "post frame requested while Source post is off");
        // Custom ambient shading: the renderer must own the GTAO pipelines and
        // this target's AO texture, or the draw refuses (checked there).
        let ambient = (settings.ao_level > 0)
            .then(|| AmbientUniform::frame(settings.ao_level, projection, extent))
            .transpose()?;
        let bloom = BloomState::new(scene.night, scene.wet, exposure)?;

        let [bw, bh] = bloom_extents(extent)[0];
        let mut u = PostUniform {
            proj: projection.as_mat4().to_cols_array_2d(),
            back: projection.inverse().as_mat4().to_cols_array_2d(),
            travel: [0.; 4],
            player_mid: [0., 0., 0., -1.],
            player_along: [1., 0., 0., 0.],
            upright: [0., 1., 0., 0.],
            player_half: [0.; 4],
            others_mid: [[0., 0., 0., -1.]; OTHERS],
            others_along: [[1., 0., 0., 0.]; OTHERS],
            others_half: [[0.; 4]; OTHERS],
            others_travel: [[0.; 4]; OTHERS],
            view: [
                aspect as f32,
                0.,
                REACH as f32,
                (VIGNETTE * settings.vignette_strength) as f32,
            ],
            bloom: [
                bloom.threshold as f32,
                SMOOTH_WIDTH as f32,
                f32::from(settings.glow),
                f32::from(settings.glow),
            ],
            extent: [extent[0] as f32, extent[1] as f32, 1. / extent[0] as f32, 1. / extent[1] as f32],
            bloom_size: [bw as f32, bh as f32, 1. / bw as f32, 1. / bh as f32],
            factors: [[0.; 4]; 2],
        };
        for (i, f) in BLOOM_FACTORS.iter().enumerate() {
            u.factors[i / 4][i % 4] = (bloom_factor(*f, bloom.radius) * bloom.strength) as f32;
        }
        // The five bloom gains occupy lanes 0..5 of the two vec4s.
        u.factors[1][1]=settings.graduated[0] as f32;
        u.factors[1][2]=settings.graduated[1] as f32;
        let blurring = scene.blur > 0.001;
        if blurring {
            let turn = DMat3::from_mat4(view);
            let going = DVec3::from_array(scene.going);
            let shutter = SHUTTER * scene.blur * settings.blur_strength;
            // (transformDirection normalises; scaled back by the speed.)
            let travel = turn * going.normalize_or_zero() * going.length() * shutter;
            u.travel = v4(travel, 0.);
            u.view[2] = (REACH * settings.blur_strength) as f32;
            u.view[1] = (0.35 / f64::from(extent[1].max(1))).powi(2) as f32;
            u.upright = v4((turn * DVec3::Y).normalize_or_zero(), 0.);
            if let Some(p) = scene.player {
                let mid = view * DVec4::new(p.mid[0], p.mid[1], p.mid[2], 1.);
                u.player_mid = v4(mid.truncate(), 1.);
                u.player_along = v4((turn * p.along()).normalize_or_zero(), 0.);
                u.player_half = v4(DVec3::from_array(p.half), 0.);
            }
            for (i, o) in scene.others.iter().enumerate() {
                let Some(o) = o else { continue };
                let mid = view * DVec4::new(o.body.mid[0], o.body.mid[1], o.body.mid[2], 1.);
                u.others_mid[i] = v4(mid.truncate(), 1.);
                u.others_along[i] = v4((turn * o.body.along()).normalize_or_zero(), 0.);
                u.others_half[i] = v4(DVec3::from_array(o.body.half), 0.);
                // (Rotated by hand: transformDirection would make it unit length.)
                u.others_travel[i] = v4(turn * DVec3::from_array(o.going) * shutter, 0.);
            }
        }
        ensure!(
            bytemuck::cast_slice::<_, f32>(std::slice::from_ref(&u)).iter().all(|x| x.is_finite()),
            "post uniform not finite"
        );
        ensure!(
            ambient.iter().flat_map(|a| bytemuck::cast_slice::<_, f32>(std::slice::from_ref(a))).all(|x| x.is_finite()),
            "ambient uniform not finite"
        );
        Ok(Self { uniform: u, bloom, blurring, settings, ambient })
    }
}

/// Three BloomNode setSize: floor(size * scale), then halved per mip. Wgpu needs
/// at least one texel; Three's own zero-size target only arises below 64 px.
pub fn bloom_extents(extent: [u32; 2]) -> [[u32; 2]; BLOOM_MIPS] {
    let mut x = (f64::from(extent[0]) * BLOOM_SCALE).floor() as u32;
    let mut y = (f64::from(extent[1]) * BLOOM_SCALE).floor() as u32;
    let mut out = [[1, 1]; BLOOM_MIPS];
    for o in &mut out {
        *o = [x.max(1), y.max(1)];
        x /= 2;
        y /= 2;
    }
    out
}
/// Bright + horizontal/vertical per mip, all Rgba16Float.
pub fn target_bytes(extent: [u32; 2]) -> Result<u64> {
    let mips = bloom_extents(extent);
    let texels = |e: [u32; 2]| u64::from(e[0]) * u64::from(e[1]);
    let bytes = (texels(mips[0]) + 2 * mips.iter().map(|e| texels(*e)).sum::<u64>()) * HDR_TEXEL_BYTES;
    ensure!(bytes <= MAX_POST_TARGET_BYTES, "post bloom targets exceed 32MiB budget ({bytes} B)");
    Ok(bytes)
}
/// Uniform buffers: the frame uniform plus the ten fixed blur slots.
pub const fn buffer_bytes() -> u64 {
    UNIFORM_BYTES + BLUR_BUFFER_BYTES
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct BlurUniform {
    pub size: [f32; 4],
    pub control: [f32; 4],
    pub offsets: [[f32; 4]; 3],
    pub weights: [[f32; 4]; 3],
}
const _: () = assert!(std::mem::size_of::<BlurUniform>() == 128);
/// Three BloomNode _getSeparableBlurMaterial: linear-sampling Gaussian pairs.
pub fn gaussian(kernel_radius: usize) -> (f64, Vec<f64>, Vec<f64>) {
    let sigma = kernel_radius as f64 / 3.;
    let c: Vec<f64> = (0..kernel_radius)
        .map(|i| 0.39894 * (-0.5 * (i * i) as f64 / (sigma * sigma)).exp() / sigma)
        .collect();
    let (mut offsets, mut weights) = (Vec::new(), Vec::new());
    let mut i = 1;
    while i < kernel_radius {
        let wa = c[i];
        let wb = if i + 1 < kernel_radius { c[i + 1] } else { 0. };
        let w = wa + wb;
        offsets.push((i as f64 * wa + (i + 1) as f64 * wb) / w);
        weights.push(w);
        i += 2;
    }
    (c[0], offsets, weights)
}
/// Pass `2*mip` is horizontal, `2*mip+1` vertical, each sized to its own mip.
pub fn blur_uniforms(extent: [u32; 2]) -> [BlurUniform; BLUR_PASSES] {
    let mips = bloom_extents(extent);
    std::array::from_fn(|pass| {
        let mip = pass / 2;
        let (centre, offsets, weights) = gaussian(KERNELS[mip]);
        let [w, h] = mips[mip];
        let dir = if pass % 2 == 0 { [1., 0.] } else { [0., 1.] };
        let mut u = BlurUniform {
            size: [1. / w as f32, 1. / h as f32, dir[0], dir[1]],
            control: [centre as f32, offsets.len() as f32, 0., 0.],
            offsets: [[0.; 4]; 3],
            weights: [[0.; 4]; 3],
        };
        for (i, (o, wt)) in offsets.iter().zip(&weights).enumerate() {
            u.offsets[i / 4][i % 4] = *o as f32;
            u.weights[i / 4][i % 4] = *wt as f32;
        }
        u
    })
}

pub const SHADER: &str = include_str!("../../../../shaders/source_post.wgsl");
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Module {
    /// Genuine glow with no requested motion/depth or ambient dependency.
    HighGlow,
    OutputGlow,
    High,
    Output,
    Blur,
    Composite,
    /// The same colour read with Source's GTAO + denoise compiled in.
    HighAmbient,
    OutputAmbient,
    /// Three GTAONode's own pass into its half-size target.
    Gtao,
}
/// Assemble one module from the sectioned source. `samples` selects the depth
/// binding representation of the actual scene target (1 or 4). `grade` is
/// grade.wgsl, prepended to the Output modules only.
pub fn module_source(module: Module, samples: u32, grade: &str) -> Result<String> {
    ensure!(matches!(samples, 1 | 4), "post supports the scene's explicit 1x/4x targets");
    let keep: &[&str] = match module {
        Module::High | Module::HighGlow => &["POST_COLOUR", "POST_PLAIN"],
        Module::Output | Module::OutputGlow => &["POST_COLOUR", "POST_PLAIN", "POST_OUTPUT"],
        Module::Blur => &["POST_BLUR"],
        Module::Composite => &["POST_COMPOSITE"],
        Module::HighAmbient => &["POST_COLOUR", "POST_AMBIENT_MATH", "POST_AMBIENT_COLOUR"],
        Module::OutputAmbient => &["POST_COLOUR", "POST_AMBIENT_MATH", "POST_AMBIENT_COLOUR", "POST_OUTPUT"],
        Module::Gtao => &["POST_AMBIENT_MATH", "POST_GTAO"],
    };
    let mut out = String::with_capacity(SHADER.len() + grade.len());
    if matches!(module, Module::Output | Module::OutputGlow | Module::OutputAmbient) {
        out.push_str(grade);
        out.push('\n');
    }
    let mut section: Option<&str> = None;
    for line in SHADER.lines() {
        let t = line.trim();
        if let Some(name) = t.strip_prefix("#ifdef ") {
            ensure!(section.is_none(), "nested post shader section");
            section = Some(name.trim());
            continue;
        }
        if t == "#endif" {
            ensure!(section.take().is_some(), "unbalanced post shader section");
            continue;
        }
        if section.is_none_or(|s| keep.contains(&s)) {
            out.push_str(line);
            out.push('\n');
        }
    }
    ensure!(section.is_none(), "unterminated post shader section");
    let depth = if samples > 1 { "texture_depth_multisampled_2d" } else { "texture_depth_2d" };
    if matches!(module,Module::HighGlow|Module::OutputGlow) {
        // Installed dependency adapter over the unchanged frozen Source shader.
        // This is exactly post_colour with travel=0 and ambient=off, compiled
        // without unreachable depth reads (not supported by the GLES writer).
        let start=out.find("fn post_depth(").context("Source post depth section")?;
        let end=out[start..].find("// Three BloomNode luminosityHighPass").context("Source post high pass section")?+start;
        out.replace_range(start..end,"fn post_colour(at: vec2<f32>, coord: vec2<f32>) -> vec4<f32> {\n    return textureSampleLevel(scene, linear_clamp, at, 0.);\n}\nfn post_picture(at: vec2<f32>, coord: vec2<f32>) -> vec4<f32> {\n    return post_colour(at, coord);\n}\n\n");
        let declaration="@group(0) @binding(1) var scene_depth: POST_DEPTH_TYPE;\n";
        ensure!(out.matches(declaration).count()==1,"Source glow depth declaration");
        out=out.replace(declaration,"");
    }
    Ok(out.replace("POST_DEPTH_TYPE", depth))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn selected_ground_refusal_keeps_existing_source_order(){
        let row=|x|PostOther{body:PostBox::from_map(x,0.,0.,4.,2.,1.5,0.),going:[2.,0.,0.]};
        let mut near=NearestOthers::default();
        near.offer_keyed(Some(1),10.,0.,2.,0.,||row(10.));
        let accepted=near.others();
        assert_eq!(near.try_offer_keyed(Some(2),5.,0.,2.,0.,||Err::<PostOther,_>("unknown selected Source support")),Err("unknown selected Source support"));
        assert_eq!(near.others(),accepted);
        near.try_offer_keyed(Some(1),1.,0.,2.,0.,||->std::result::Result<PostOther,()>{panic!("same full ID must not requery")}).unwrap();
        near.offer_keyed(Some(2),10.,0.,2.,0.,||row(20.));
        assert_eq!(near.others()[0],accepted[0]);
        assert_eq!(near.others()[1],Some(row(20.)),"equal distance keeps original Source offer order");
    }
}
