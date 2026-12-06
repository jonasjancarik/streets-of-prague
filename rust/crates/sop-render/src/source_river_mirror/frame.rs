//! CPU half of Source's river model mirror (src/mirror.ts renderRiverMirror and
//! drawPlane on RIVER_MODEL_LAYER, src/main.ts `riverLevel`, read by
//! src/webgpu/water.ts waterShine). Pure glam/bytemuck/anyhow: the gate, the
//! bank plane, the drawing-buffer-relative extent, the reuse cadence, the
//! water's uniform and the per-frame request. No wgpu, so native, the browser
//! adapter and CPU checks share it. The reflected camera and its oblique near
//! plane are the wet-street mirror's own (`MirrorFrame`), as Source shares
//! drawPlane between both.
use crate::source_mirror::{COLOR_BYTES, DEPTH_BYTES, MirrorFrame, ViewInput};
use anyhow::{Result, ensure};
use glam::{DMat3, DQuat, DVec3};

/// mirror.ts RIVER_MODEL_LAYER.
pub const RIVER_MODEL_LAYER: u32 = 6;
/// drawPlane `longest`: 320 px (High), 256 px (Medium).
pub const LONGEST_HIGH: f64 = 320.;
pub const LONGEST_MEDIUM: f64 = 256.;
/// main.ts: drawn only while `riverBanks.strength > .05`.
pub const STRENGTH: f64 = 0.05;
/// main.ts: the plane is the banks' station height less this (riverReflection.ts
/// adds it back to the stations: `height + .35`).
pub const BANK_DROP: f64 = 0.35;
/// renderRiverMirror: none while the camera is within this above the plane.
pub const ABOVE: f64 = 0.08;
/// renderRiverMirror cadence: never twice within 65 ms; reuse up to 140 ms
/// (High) / 180 ms (Medium) while the plane moved < .15 m, the eye < 1 m and
/// the view turned < .08 rad.
pub const MIN_MS: f64 = 65.;
pub const REUSE_HIGH_MS: f64 = 140.;
pub const REUSE_MEDIUM_MS: f64 = 180.;
pub const PLANE_MOVE: f64 = 0.15;
pub const EYE_MOVE2: f64 = 1.;
pub const TURN: f64 = 0.08;
/// The water's retained sink: one texture of the largest extent drawPlane
/// makes (longest side 320), drawn in its top-left `extent` corner.
pub const SINK: u32 = 320;
/// Linear HDR (Source HalfFloatType) resolved sink the water samples.
pub const SINK_BYTES: u64 = SINK as u64 * SINK as u64 * COLOR_BYTES;
/// The water's river uniform (WGSL `RiverMirror`): matrix + control.
pub const UNIFORM_BYTES: u64 = 80;
/// The river camera (CameraUniform: view_projection + eye), its own buffer.
pub const CAMERA_BYTES: u64 = crate::source_mirror::CAMERA_BYTES;

/// three MathUtils.lerp: `(1 - t) * x + t * y`.
fn lerp(x: f64, y: f64, t: f64) -> f64 {
    (1. - t) * x + t * y
}
/// JS Math.round (ties towards +infinity).
fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// main.ts `riverLevel`: `RIVER_MIRROR.waterDrawn && riverBanks.strength > .05 &&
/// tier !== 'low' && reflections !== 'none'` gives
/// `lerp(bankA.y, bankB.y, mix) - .35`, else null.
pub fn level(water_drawn: bool, strength: f64, tier_low: bool, reflections_none: bool, a_y: f64, b_y: f64, mix: f64) -> Option<f64> {
    (water_drawn && strength > STRENGTH && !tier_low && !reflections_none && [a_y, b_y, mix].iter().all(|v| v.is_finite()))
        .then(|| lerp(a_y, b_y, mix) - BANK_DROP)
}
/// renderRiverMirror: drawn (RIVER_MIRROR.active) only with a plane and the
/// camera at least `ABOVE` over it.
pub fn active(level: Option<f64>, eye_y: f64) -> bool {
    level.is_some_and(|g| eye_y >= g + ABOVE)
}
/// drawPlane's target size for a drawing buffer of `extent`:
/// `scale = min(.5, longest / max(1, w, h))`, `max(1, round(v * scale))`.
pub fn river_extent(extent: [u32; 2], medium: bool) -> [u32; 2] {
    let longest = if medium { LONGEST_MEDIUM } else { LONGEST_HIGH };
    let scale = (0.5f64).min(longest / f64::from(extent[0].max(extent[1]).max(1)));
    extent.map(|v| (js_round(f64::from(v) * scale) as u32).max(1))
}
/// Retained river owner textures for `samples`: with multisampling a colour
/// and a depth attachment of the sink's size (the sink is the resolve
/// target); single-sampled, only the depth (it draws straight into the sink).
pub fn owner_texture_bytes(samples: u32) -> Result<u64> {
    ensure!(matches!(samples, 1 | 4), "river mirror samples");
    let texels = u64::from(SINK) * u64::from(SINK);
    Ok(texels * if samples == 1 { DEPTH_BYTES } else { u64::from(samples) * (COLOR_BYTES + DEPTH_BYTES) })
}

/// three `camera.quaternion`: the camera's rotation (columns right, up, back).
pub fn aim(view: &ViewInput) -> Result<DQuat> {
    let f = (DVec3::from(view.target) - DVec3::from(view.eye)).normalize();
    let s = f.cross(DVec3::from(view.up)).normalize();
    ensure!(f.is_finite() && s.is_finite(), "river camera axes");
    let u = s.cross(f);
    let q = DQuat::from_mat3(&DMat3::from_cols(s, u, -f)).normalize();
    ensure!(q.is_finite(), "river camera rotation");
    Ok(q)
}
/// three Quaternion.angleTo: `2 * acos(|clamp(dot, -1, 1)|)`.
pub fn angle_to(a: DQuat, b: DQuat) -> f64 {
    2. * a.dot(b).clamp(-1., 1.).abs().acos()
}

/// What renderRiverMirror remembers of its last draw (lastRiver, riverPlane,
/// riverEye, riverAim) and the frame it drew (RIVER_MIRROR.matrix).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub at_ms: f64,
    pub plane: f64,
    pub eye: [f64; 3],
    pub aim: DQuat,
    pub frame: RiverFrame,
    pub serial: u64,
}
/// renderRiverMirror with RIVER_MIRROR.active: true when the last drawn
/// picture stands (no draw this frame).
pub fn reuse(last: Option<&Drawn>, now_ms: f64, plane: f64, eye: [f64; 3], aim: DQuat, medium: bool) -> bool {
    let Some(l) = last else { return false };
    let dt = now_ms - l.at_ms;
    if dt < MIN_MS {
        return true;
    }
    let moved: f64 = (0..3).map(|i| (eye[i] - l.eye[i]).powi(2)).sum();
    dt < if medium { REUSE_MEDIUM_MS } else { REUSE_HIGH_MS }
        && (plane - l.plane).abs() < PLANE_MOVE
        && moved < EYE_MOVE2
        && angle_to(aim, l.aim) < TURN
}

/// One river mirror picture: the camera reflected in the river plane (the
/// wet-street mirror's drawPlane), at the river extent of this drawing buffer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverFrame {
    pub mirror: MirrorFrame,
    pub extent: [u32; 2],
}
impl RiverFrame {
    /// `drawing`: the scene target's extent (Source getDrawingBufferSize).
    pub fn new(view: ViewInput, drawing: [u32; 2], plane: f64, medium: bool) -> Result<Self> {
        Self::new_for_aspect(view,drawing,plane,medium,drawing[0]as f32/drawing[1]as f32)
    }
    pub fn new_for_aspect(view:ViewInput,drawing:[u32;2],plane:f64,medium:bool,aspect:f32)->Result<Self>{
        let mut mirror = MirrorFrame::new_for_aspect(view, drawing, plane,aspect)?;
        let extent = river_extent(drawing, medium);
        ensure!(extent[0] <= SINK && extent[1] <= SINK, "river extent exceeds its sink");
        mirror.extent = extent;
        Ok(Self { mirror, extent })
    }
    /// The water's uniform for this picture: RIVER_MIRROR.matrix, active, and
    /// the part of the sink it covers.
    pub fn uniform(&self) -> RiverUniform {
        let s = SINK as f32;
        RiverUniform {
            matrix: self.mirror.texture,
            control: [1., self.extent[0] as f32 / s, self.extent[1] as f32 / s, 1. / s],
        }
    }
}

/// The water's river uniform (WGSL `RiverMirror`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct RiverUniform {
    pub matrix: [[f32; 4]; 4],
    /// x active (RIVER_MIRROR.active), yz the drawn extent / SINK, w 1 / SINK.
    pub control: [f32; 4],
}
const _: [(); UNIFORM_BYTES as usize] = [(); std::mem::size_of::<RiverUniform>()];
impl RiverUniform {
    /// RIVER_MIRROR.active = 0: the water shows its sky and banks only.
    pub const OFF: Self = Self { matrix: [[0.; 4]; 4], control: [0., 1., 1., 1. / SINK as f32] };
}

/// This frame's river picture: draw it (`redraw`), or let the last one with
/// the same `serial` stand. The renderer draws anyway when the sink holds
/// another picture (a capture drew in between, or a fresh sink after
/// recovery), with this request's own retained frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverRequest {
    pub frame: RiverFrame,
    pub serial: u64,
    pub redraw: bool,
}
impl RiverRequest {
    pub fn new(frame: RiverFrame, serial: u64, redraw: bool) -> Result<Self> {
        ensure!(serial > 0, "river picture serial 0 is the never-drawn sink");
        Ok(Self { frame, serial, redraw })
    }
}
