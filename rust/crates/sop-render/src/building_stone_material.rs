//! Inactive codes2..4 source material input/math boundary. No pipeline, GPU
//! readiness, coarse-wall replacement or native defaults are introduced here.
use super::sky_textures::NOISE_R8;
use anyhow::{Result, ensure};
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, Vec4};
pub const WGSL: &str = include_str!("../../../shaders/building_stone.wgsl");
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct StoneFrame {
    cut: [f32; 4],
    parameters: [f32; 4],
}
const _: () = assert!(std::mem::size_of::<StoneFrame>() == 32);
impl StoneFrame {
    /// Root supplies actual coherent source wet/dirt/cutaway; no Default.
    pub fn new(cut: [f32; 4], wet: f32, dirt: bool) -> Result<Self> {
        ensure!(
            cut.iter().all(|v| v.is_finite()) && wet.is_finite() && (0. ..=1.).contains(&wet),
            "invalid source stone frame"
        );
        Ok(Self {
            cut,
            parameters: [wet, if dirt { 1. } else { 0. }, 0., 0.],
        })
    }
    pub fn cut(&self) -> [f32; 4] {
        self.cut
    }
    pub(crate) fn with_cut(mut self,cut:[f32;4])->Self{self.cut=cut;self}
    pub fn wet(&self) -> f32 {
        self.parameters[0]
    }
    pub(crate) fn set_look(&mut self,look:bool){self.parameters[1]=f32::from(look);}
    pub fn dirt(&self) -> bool {
        self.parameters[1] > 0.5
    }
}
#[derive(Clone, Copy)]
pub struct StoneInput {
    /// Actual source facade/detail/sky streams, with derivatives taken BEFORE
    /// any varying branch. Base is source materialColor*vertexColor (white material).
    pub facade: [f32; 4],
    pub detail: [f32; 4],
    pub sky: f32,
    pub base: [f32; 3],
    pub dx: [f32; 4],
    pub dy: [f32; 4],
    pub normal_world: [f32; 3],
    pub world: [f32; 3],
    /// Explicit already-sampled raw linear plaster RGBA; filtering is a later GPU gate.
    pub plaster: [f32; 4],
}
#[derive(Clone, Copy, Default, Debug)]
pub struct NoiseRead {
    pub uv: [f32; 2],
    pub value: f32,
}
#[derive(Debug)]
pub struct StoneEvaluation {
    pub color: [f32; 4],
    pub normal_world: [f32; 3],
    pub sky_ao: f32,
    pub visible: bool,
    pub plaster_uv: [f32; 2],
    pub footprint: f32,
    pub noise: [NoiseRead; 8],
    pub noise_count: usize,
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a * (1. - t) + b * t
}
fn mix1(a: f32, b: f32, t: f32) -> f32 {
    a * (1. - t) + b * t
}
fn fade(width: f32, cell: f32) -> f32 {
    1. - smooth(cell * 0.2, cell * 0.7, width)
}
pub fn noise_uv(p: [f32; 2]) -> [f32; 2] {
    let p = Vec2::from_array(p);
    let i = p.floor();
    let f = p - i;
    let wrapped = i - ((i / 256.).floor() * 256.);
    ((wrapped + f * f * (f * (-2.) + Vec2::splat(3.)) + Vec2::splat(0.5)) / 256.).to_array()
}
fn read_noise(uv: [f32; 2]) -> f32 {
    let x = uv[0] * 256. - 0.5;
    let y = uv[1] * 256. - 0.5;
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - x.floor();
    let fy = y - y.floor();
    let at = |x: i32, y: i32| {
        f32::from(NOISE_R8[(y.rem_euclid(256) * 256 + x.rem_euclid(256)) as usize]) / 255.
    };
    (at(ix, iy) * (1. - fx) + at(ix + 1, iy) * fx) * (1. - fy)
        + (at(ix, iy + 1) * (1. - fx) + at(ix + 1, iy + 1) * fx) * fy
}
struct Noise {
    reads: [NoiseRead; 8],
    count: usize,
}
impl Noise {
    fn sample(&mut self, p: Vec2) -> f32 {
        let uv = noise_uv(p.to_array());
        let value = read_noise(uv);
        self.reads[self.count] = NoiseRead { uv, value };
        self.count += 1;
        value
    }
    fn fbm2(&mut self, p: Vec2) -> f32 {
        (self.sample(p) * 2. + self.sample(p * 2.03 + Vec2::splat(11.7))) / 3.
    }
}
fn grime(base: Vec3, f: Vec4, width: f32, noise: &mut Noise) -> Vec3 {
    let seed = (f.w - f.w.floor()) * 97.;
    let mut c = base * (noise.fbm2(Vec2::new(f.x * 0.1 + seed, f.y * 0.07)) * 0.34 + 0.76);
    let streak = noise.sample(Vec2::new(f.x * 3.4 + seed, f.y * 0.09));
    let spill = noise.sample(Vec2::new(f.x * 0.8 + seed, f.y * 0.32));
    c *= 1. - smooth(0.55, 0.8, streak) * smooth(0.35, 0.75, spill) * 0.3 * fade(width, 0.25);
    c *= mix1(0.66, 1., smooth(0., 1.4, f.y));
    if f.y < 0.75 {
        let edge = noise.fbm2(Vec2::new(f.x * 1.1 + seed, 3.7)) * 0.55 + 0.16;
        let splash = (1. - smooth(edge * 0.35, edge, f.y)) * fade(width, 0.5);
        c = mix(c, c * Vec3::new(0.74, 0.71, 0.66), splash * 0.75)
            * mix1(0.6, 1., smooth(0., 0.14, f.y));
    }
    if width < 0.085 {
        let mottle = (noise.sample(Vec2::new(f.x * 0.9, f.y * 1.2) + Vec2::splat(seed)) - 0.5)
            * 0.2
            * fade(width, 0.12);
        let grain = (noise.sample(Vec2::new(f.x, f.y) * 47.) - 0.5) * 0.09 * fade(width, 0.04);
        c *= 1. + mottle + grain;
    }
    c
}
pub fn evaluate(input: StoneInput, frame: &StoneFrame) -> Result<StoneEvaluation> {
    ensure!(
        input
            .facade
            .iter()
            .chain(&input.detail)
            .chain(&input.base)
            .chain(&input.dx)
            .chain(&input.dy)
            .chain(&input.normal_world)
            .chain(&input.world)
            .chain(&input.plaster)
            .all(|v| v.is_finite())
            && input.sky.is_finite(),
        "nonfinite stone input"
    );
    ensure!(
        input.facade[..2].iter().all(|v| v.abs() <= 1_000_000.)
            && input.plaster.iter().all(|v| (0. ..=1.).contains(v))
            && (0. ..=1.).contains(&input.sky),
        "stone sampled/coordinate domain"
    );
    let kind = (input.detail[2] + 0.5).floor();
    ensure!(
        (2. ..=4.).contains(&kind) && input.detail[2].fract() == 0.,
        "unsupported source stone kind"
    );
    let normal = Vec3::from_array(input.normal_world);
    ensure!(
        (normal.length_squared() - 1.).abs() < 1e-4,
        "stone needs source unit world geometry normal"
    );
    let raw = Vec4::from_array(input.facade);
    let f = Vec4::new(raw.x, raw.y, raw.z - (raw.z / 1024.).floor() * 1024., raw.w);
    let info = Vec4::from_array(input.detail);
    let base = Vec3::from_array(input.base);
    let footprint = (Vec2::new(input.dx[0], input.dx[1]).abs()
        + Vec2::new(input.dy[0], input.dy[1]).abs())
    .length();
    let mut stone = base * 0.79;
    let luma = stone.dot(Vec3::new(0.299, 0.587, 0.114));
    stone = mix(
        stone,
        Vec3::splat(luma),
        if kind == 4. { 0.30 } else { 0.10 },
    );
    let two = ((f.w - f.w.floor()) * 2048.).floor();
    let two = two - (two / 2.).floor() * 2.;
    let dressed = mix(stone, Vec3::new(0.67, 0.61, 0.50), two * 0.24);
    let mut wall = if kind == 3. {
        dressed * 1.10
    } else {
        stone * if kind == 4. { 0.76 } else { 1. }
    };
    let mut noise = Noise {
        reads: [NoiseRead::default(); 8],
        count: 0,
    };
    if frame.dirt() {
        wall = mix(
            wall,
            grime(wall, f, footprint, &mut noise),
            mix1(0.90, 0.40, smooth(0.2, 1.6, f.y)),
        );
    }
    wall *= (input.plaster[0] - 0.5) * 0.52 + 1.;
    let contact = if kind == 2. {
        (info.w * 1.25 + 1.).clamp(0.60, 1.)
    } else {
        1.
    };
    wall *= info.y * contact * mix1(1., 0.84, frame.wet());
    let slope = (Vec2::new(input.plaster[1], input.plaster[2]) - Vec2::splat(0.5)) * 0.41;
    let tangent = Vec3::new(normal.z, 0., -normal.x);
    let perturbed = (normal + tangent * slope.x + tangent.cross(normal) * slope.y).normalize();
    let cut = frame.cut();
    let visible = !(input.world[1] > cut[1]
        && Vec2::new(input.world[0] - cut[0], input.world[2] - cut[2]).length() < cut[3]);
    Ok(StoneEvaluation {
        color: [wall.x, wall.y, wall.z, 1.],
        normal_world: perturbed.to_array(),
        sky_ao: input.sky * 0.7 + 0.3,
        visible,
        plaster_uv: ((Vec2::new(f.x, f.y) + Vec2::new(0.71, 0.83) * info.w) * 0.5).to_array(),
        footprint,
        noise: noise.reads,
        noise_count: noise.count,
    })
}
