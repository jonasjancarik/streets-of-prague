//! CPU staging shared by the native and browser views. Overhead and portable
//! renderers use one quad per source, as in src/streaks.ts. Native street
//! cameras can stage a light list for the wet materials instead.
use anyhow::{Result, ensure};
use glam::{DMat4, DVec3, DVec4};

/// streaks.ts MAX.
pub const MAX: usize = 4096;
/// streaks.ts STREAK_GAIN: how bright a streak is against the light it mirrors.
pub const GAIN: f32 = 0.7;
/// update(): none while `WET < 0.03 || LAMP_ON < 0.03`.
pub const GATE: f64 = 0.03;
/// One streak record (WGSL `Streak`).
pub const STREAK_BYTES: u64 = 48;
/// The streak frame uniform (WGSL `StreakFrame`).
pub const FRAME_BYTES: u64 = 16;
/// The retained instance buffer, sized for MAX as Source's InstancedMesh is.
pub const BUFFER_BYTES: u64 = MAX as u64 * STREAK_BYTES;

/// graphics.ts apply(): `STREAKS_ON = look && reflections === 'lights'`.
pub const fn on(reflections: crate::source_mirror::Reflections, look: bool) -> bool {
    reflections.lights_on(look)
}
/// update()'s early return, inverted: streaks are made this frame.
pub fn gated(on: bool, wet: f64, lamp_on: f64) -> bool {
    on && wet >= GATE && lamp_on >= GATE
}

/// A light as drawn: an instanced glow or flare's position (three.js world,
/// y up, z = -north), its size (the instance scale; 0 is a slot not lit) and
/// its instanceColor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub at: [f64; 3],
    pub size: f64,
    pub colour: [f32; 3],
    /// Half its width, for a lit shop window; a lamp is a point.
    pub wide: f64,
}

/// The instance (WGSL `Streak`): the mirror point lifted 4 cm (xyz) and half the light's
/// width (w); the angle of the way towards the camera, the rise of the ground along it, and
/// how far the streak reaches ahead of the mirror point and behind it; the colour, and the
/// light's height over the ground.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Streak {
    pub at: [f32; 4],
    pub dir: [f32; 4],
    pub colour: [f32; 4],
}

/// The streak frame: WET, RAIN, STREAK_TIME and the gain. LAMP_ON is read in
/// the shader from the lamps' own frame uniform (the same as their glows').
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct StreakFrame {
    pub control: [f32; 4],
}
impl StreakFrame {
    pub fn new(wet: f64, rain: f64, time: f64) -> Result<Self> {
        ensure!(
            [wet, rain].iter().all(|v| v.is_finite() && (0. ..=1.).contains(v))
                && time.is_finite()
                && (time as f32).is_finite(),
            "streak weather/time"
        );
        Ok(Self { control: [wet as f32, rain as f32, time as f32, GAIN] })
    }
}

/// What one gather did with the lights it was offered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Gather {
    pub offered: usize,
    pub drawn: usize,
    /// Scale 0 (a slot not lit).
    pub unlit: usize,
    /// Further than the radius from the camera.
    pub far: usize,
    /// Lower than 0.2 m over its ground, or the camera under 1 m over it.
    pub low: usize,
    /// Natively, the ground under the light isn't ready yet.
    pub pending: usize,
    /// Past MAX.
    pub capped: usize,
}

/// One frame's streaks, built into a list retained at MAX (no per-frame
/// allocation), exactly as update() fills its instance arrays.
pub struct Builder {
    list: Vec<Streak>,
    pub(super) surface: Option<super::Street>,
    on_surface: bool,
    eye: [f64; 3],
    radius: f64,
    gather: Gather,
}
impl Builder {
    pub fn new() -> Result<Self> {
        let mut list = Vec::new();
        list.try_reserve_exact(MAX)?;
        Ok(Self { list, surface: None, on_surface: false, eye: [0.; 3], radius: 0., gather: Gather::default() })
    }
    /// `eye`: camera.getWorldPosition; `radius`: viewRadius() + 10.
    pub fn begin(&mut self, eye: [f64; 3], radius: f64) -> Result<()> {
        ensure!(
            eye.iter().all(|v| v.is_finite()) && radius.is_finite() && radius >= 0.,
            "streak camera/radius"
        );
        self.clear();
        self.eye = eye;
        self.radius = radius;
        Ok(())
    }
    pub fn street(&mut self, frame: StreakFrame) -> Option<&mut super::Street> {
        let surface = self.surface.as_mut()?;
        self.on_surface = true;
        surface.begin(self.eye, self.radius, frame);
        Some(surface)
    }
    pub(super) fn active_surface(&self) -> Option<&super::Street> {
        self.surface.as_ref().filter(|_| self.on_surface)
    }
    /// Stop with nothing drawn (update()'s gate).
    pub fn clear(&mut self) {
        self.on_surface = false;
        self.list.clear();
        self.gather = Gather::default();
    }
    /// One light, in the order Source walks them. `ground(x, y)` is
    /// world.heightAt at the light's map point (x, y = -z); None natively
    /// while that ground isn't ready.
    pub fn offer(&mut self, light: Light, ground: impl Fn(f64, f64) -> Option<f64>) {
        self.gather.offered += 1;
        if self.list.len() >= MAX {
            self.gather.capped += 1;
            return;
        }
        // (A NaN size is no light either.)
        if light.size.is_nan() || light.size < 1e-3 || !light.at.iter().all(|v| v.is_finite()) {
            self.gather.unlit += 1;
            return;
        }
        let [x, y, z] = light.at;
        let [cx, cy, cz] = self.eye;
        let (fx, fz) = (cx - x, cz - z);
        let far = fx.hypot(fz);
        if far > self.radius {
            self.gather.far += 1;
            return;
        }
        let Some(floor) = ground(x, -z).filter(|g| g.is_finite()) else {
            self.gather.pending += 1;
            return;
        };
        let (up, high) = (y - floor, cy - floor);
        if up < 0.2 || high < 1. {
            self.gather.low += 1;
            return;
        }
        // The mirror point, and the way towards the camera.
        let k = up / (high + up);
        let (dx, dz) = if far > 0.01 { (fx / far, fz / far) } else { (0., 1.) };
        let mirror = far * (1. - k);
        let [ahead, back] = reach(up, high, mirror, far);
        // The street may climb: the streak lies along it.
        let at = |d: f64| ground(x + fx * k + dx * d, -(z + fz * k + dz * d)).filter(|g| g.is_finite());
        let level = at(0.).unwrap_or(floor);
        let rise = match (at(ahead), at(-back)) {
            (Some(a), Some(b)) => ((a - b) / (ahead + back)).clamp(-0.25, 0.25),
            _ => 0.,
        };
        self.list.push(Streak {
            at: [(x + fx * k) as f32, (level + 0.04) as f32, (z + fz * k) as f32, light.wide as f32],
            dir: [dx.atan2(dz) as f32, rise as f32, ahead as f32, back as f32],
            colour: [light.colour[0], light.colour[1], light.colour[2], up as f32],
        });
        self.gather.drawn += 1;
    }
    pub fn streaks(&self) -> &[Streak] {
        &self.list
    }
    pub fn gather(&self) -> Gather {
        if let Some(s) = self.active_surface() {
            let c = s.census;
            return Gather { offered: c.offered, drawn: c.lit, far: c.distant, capped: c.capped, ..Gather::default() };
        }
        self.gather
    }
    pub const fn eye(&self) -> [f64; 3] {
        self.eye
    }
    pub fn retained_bytes(&self) -> usize {
        self.list.capacity() * std::mem::size_of::<Streak>() + self.surface.as_ref().map_or(0, super::Street::cpu_bytes)
    }
}

/// How far a streak reaches from the mirror point, towards the camera and away from it. Wet
/// stones tilt a little every way, and at a low angle that draws a light out a long way.
/// `up` is the light's height, `high` the camera's, `mirror` its distance to the mirror point.
fn reach(up: f64, high: f64, mirror: f64, far: f64) -> [f64; 2] {
    let angle = high.atan2(mirror);
    let most = 1.5 * up + 1. + 0.4 * mirror;
    let ahead = mirror - high / (angle * 1.75).min(1.5).tan();
    let back = (high / (angle * 0.42).tan()).min(far + 0.2) - mirror;
    [ahead.clamp(0.3, most), back.clamp(0.3, most)]
}

/// signals.ts HOOD and FLARE: a car light's flare leaves the head HOOD m
/// ahead of the pole, FLARE[0] m wide.
pub const HOOD: f64 = 0.5;
pub const FLARE: [f64; 2] = [1.2, 2.2];
/// signals.ts COLOURS (#22ff88, #ffae00, #ff2414), as THREE.Color holds them
/// (sRGB hex into the linear working space).
pub const SIGNAL_SRGB: [[u8; 3]; 3] = [[0x22, 0xff, 0x88], [0xff, 0xae, 0x00], [0xff, 0x24, 0x14]];
fn linear(c: u8) -> f32 {
    let c = f64::from(c) / 255.;
    (if c < 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }) as f32
}
pub fn signal_colour(i: usize) -> [f32; 3] {
    SIGNAL_SRGB[i].map(linear)
}
/// signals.ts update(), a car light: the flare of the lowest lamp lit
/// (`lowest`: 0 red, 1 amber, 2 green), `boxes` matrix (the pole's root,
/// facing the traffic) x scale(FLARE[0], up - .05, FLARE[1]) at (0, up, HOOD).
pub fn signal_flare(root: [[f64; 4]; 4], lowest: usize) -> Result<Light> {
    ensure!(lowest <= 2, "signal lamp");
    let m = DMat4::from_cols_array_2d(&root);
    ensure!(m.is_finite(), "signal root");
    let up = 2.85 - 0.3 * lowest as f64;
    let local = DMat4::from_cols(
        DVec4::new(FLARE[0], 0., 0., 0.),
        DVec4::new(0., up - 0.05, 0., 0.),
        DVec4::new(0., 0., FLARE[1], 0.),
        DVec4::new(0., up, HOOD, 1.),
    );
    let f = m * local;
    Ok(Light {
        at: f.w_axis.truncate().to_array(),
        size: f.x_axis.truncate().length(),
        colour: signal_colour(2 - lowest),
        wide: 0.,
    })
}
/// signals.ts update(), a crossing's light: the lit lamp (the green man 0.28 m
/// under the red one, 2.44 m up) and 0.2 m above it, at scale 0.8.
pub fn crossing_glow(root: [[f64; 4]; 4], go: bool) -> Result<Light> {
    let m = DMat4::from_cols_array_2d(&root);
    ensure!(m.is_finite(), "crossing root");
    let p = m.w_axis.truncate() + DVec3::new(0., if go { 2.44 - 0.28 } else { 2.44 } + 0.2, 0.);
    Ok(Light { at: p.to_array(), size: 0.8, colour: signal_colour(if go { 0 } else { 2 }), wide: 0. })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_streak_lies_between_the_camera_and_its_light() {
        let mut b = Builder::new().unwrap();
        // A lamp 40 m off on a street that climbs one metre in twenty towards it.
        b.begin([0., 3.7, 0.], 150.).unwrap();
        let lamp = Light { at: [40., 10., 0.], size: 1., colour: [1.; 3], wide: 0. };
        b.offer(lamp, |x, _| Some(x * 0.05));
        let s = b.streaks()[0];
        assert!(s.at[0] > 0. && s.at[0] < 40. && (s.at[1] - s.at[0] * 0.05 - 0.04).abs() < 1e-4);
        // The way to the camera is downhill.
        assert!((s.dir[0].sin() + 1.).abs() < 1e-5 && (s.dir[1] + 0.05).abs() < 1e-4);
        assert!(s.dir[2] > 0.3 && s.dir[2] < s.at[0] && s.dir[3] < 40. - s.at[0] + 0.3);
        assert_eq!(s.colour[3], 8.);
        // From high above it is a short patch under the lamp.
        b.begin([30., 90., 0.], 150.).unwrap();
        b.offer(lamp, |_, _| Some(0.));
        let s = b.streaks()[0];
        assert!(s.dir[2] + s.dir[3] < 40.);
    }
}
