//! Street-level highlights belong to the wet material. Bin nearby emitters by
//! azimuth around the eye, so bends, kerbs, paint and the tops of the setts
//! can all use their own positions without drawing another ground mesh.
use super::{Light, StreakFrame, signal_colour};
use crate::{
    lamp_shadows::{BLOCKS, Block},
    signal_heads,
    street_lamps::Pool,
};
use bytemuck::{Pod, Zeroable};
use glam::{DMat4, DVec3, Vec2, Vec3, Vec3Swizzles};
use sop_core::signals::Light as Phase;
use sop_world::building_close::Wall;
use std::f32::consts::TAU;

const SECTORS: usize = 128;
const LIGHTS: usize = 128;
const RANGE: f32 = 84.;
pub(super) const MAX_WALLS: usize = 1024;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Source {
    // The emitting point and half width. A negative width denotes a
    // street lamp whose axes.z is its ordinal in the current pool bank.
    at: [f32; 4],
    // Linear colour and minimum cosine of the azimuth footprint.
    colour: [f32; 4],
    // Unit eye-to-light bearing and horizontal emission axis (zero for a bulb).
    axes: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Packet {
    control: [f32; 4],
    sectors: [[u32; LIGHTS / 32]; SECTORS],
    lights: [Source; LIGHTS],
}
pub(crate) const BYTES: u64 = size_of::<Packet>() as u64;
pub(crate) const WGSL: &str = include_str!("street.wgsl");

#[derive(Default, Debug, Clone, Copy, serde::Serialize)]
pub struct Census {
    pub walls: usize,
    pub ray_queries: bool,
    pub blocks: usize,
    pub offered: usize,
    pub facing_away: usize,
    pub behind_wall: usize,
    pub distant: usize,
    pub capped: usize,
    pub lit: usize,
    pub signals: usize,
}

#[derive(Clone, Copy)]
pub(super) struct Facade {
    pub a: Vec2,
    pub b: Vec2,
    pub base: f32,
    pub top: f32,
}

impl Facade {
    fn new(wall: &Wall, eye: Vec3) -> Option<Self> {
        let [lo, hi] = wall.bounds.map(Vec3::from);
        if hi.y <= lo.y
            || eye.xz().distance_squared(eye.xz().clamp(lo.xz(), hi.xz())) > RANGE * RANGE
        {
            return None;
        }
        // The diagonal tangent to the normal spans the surveyed wall.
        let (a, b) = if wall.normal[0] * wall.normal[2] > 0. {
            (Vec2::new(lo.x, hi.z), Vec2::new(hi.x, lo.z))
        } else {
            (lo.xz(), hi.xz())
        };
        (a.distance_squared(b) > 0.01).then_some(Self {
            a,
            b,
            base: lo.y,
            top: hi.y,
        })
    }

    /// Project the surveyed segment onto the emitter. The small extra
    /// footprint at a corner softens the transition as the eye passes it.
    fn shadow(self, eye: Vec3, ray: Vec3, distance: f32, radius: f32) -> Option<[f32; 2]> {
        let axis = self.b - self.a;
        let delta = self.a - eye.xz();
        let det = ray.xz().perp_dot(axis);
        if det.abs() < 1e-5 {
            return None;
        }
        let t = delta.perp_dot(axis) / det;
        if t <= 0. || (1. - t) * distance < 0.08 {
            return None;
        }
        let height = eye.y + t * ray.y;
        if height < self.base || height > self.top {
            return None;
        }
        let a = delta.perp_dot(ray.xz());
        let b = a - det;
        let width = distance * (0.12 + radius * t);
        let lo = a.min(b);
        let hi = a.max(b);
        if lo >= width || hi <= -width {
            return None;
        }
        Some([smooth(-width, width, lo), smooth(-width, width, hi)])
    }
}

fn smooth(lo: f32, hi: f32, v: f32) -> f32 {
    let k = ((v - lo) / (hi - lo)).clamp(0., 1.);
    k * k * (3. - 2. * k)
}

pub struct Street {
    packet: Box<Packet>,
    eye: Vec3,
    range: f32,
    pub(super) walls: Vec<Facade>,
    shadows: Vec<[f32; 2]>,
    pub(super) blocks: Option<Vec<Block>>,
    pub(super) census: Census,
}
impl Street {
    pub(super) fn new(ray_queries: bool) -> anyhow::Result<Self> {
        let mut walls = Vec::new();
        walls.try_reserve_exact(MAX_WALLS)?;
        let mut shadows = Vec::new();
        shadows.try_reserve_exact(MAX_WALLS)?;
        let mut blocks = ray_queries.then(Vec::new);
        if let Some(b) = &mut blocks {
            b.try_reserve_exact(BLOCKS)?;
        }
        Ok(Self {
            packet: Box::new(Packet::zeroed()),
            eye: Vec3::ZERO,
            range: RANGE,
            walls,
            shadows,
            blocks,
            census: Census::default(),
        })
    }

    pub(super) fn begin(&mut self, eye: [f64; 3], radius: f64, frame: StreakFrame) {
        self.eye = DVec3::from(eye).as_vec3();
        self.range = RANGE.min(radius as f32);
        self.walls.clear();
        if let Some(b) = &mut self.blocks {
            b.clear();
        }
        self.census = Census {
            ray_queries: self.blocks.is_some(),
            ..Census::default()
        };
        self.packet.sectors.fill([0; 4]);
        self.packet.control = frame.control;
    }

    pub fn walls<'a>(&mut self, walls: impl Iterator<Item = &'a Wall>) {
        self.walls.extend(
            walls
                .filter_map(|w| Facade::new(w, self.eye))
                .take(MAX_WALLS - self.walls.len()),
        );
        self.census.walls = self.walls.len();
    }

    pub fn blockers(&mut self, blocks: &[Block]) {
        let Some(list) = &mut self.blocks else {
            return;
        };
        list.extend(
            blocks
                .iter()
                .copied()
                .filter(|b| {
                    let d = self.eye.xz() - Vec2::new(b.at[0], b.at[1]);
                    d.length_squared() < (self.range + b.shape[0].abs() + b.shape[1].abs()).powi(2)
                })
                .take(BLOCKS - list.len()),
        );
        self.census.blocks = list.len();
    }

    pub(super) fn bytes(&self) -> &[u8] {
        let end = size_of::<Packet>() - (LIGHTS - self.census.lit) * size_of::<Source>();
        &bytemuck::bytes_of(&*self.packet)[..end]
    }

    pub(super) fn cpu_bytes(&self) -> usize {
        self.walls.capacity() * size_of::<Facade>()
            + self.shadows.capacity() * size_of::<[f32; 2]>()
            + size_of::<Packet>()
            + self
                .blocks
                .as_ref()
                .map_or(0, |b| b.capacity() * size_of::<Block>())
    }

    /// The actual glass is on local +Z, inside the hood. Both lenses are
    /// illuminated in the red-and-amber phase. A knocked-down head is dark.
    pub fn signal(&mut self, s: &signal_heads::Instance) {
        if s.down {
            return;
        }
        let pose = DMat4::from_cols_array_2d(&s.root);
        let forward = pose.z_axis.truncate().as_vec3().xz().normalize_or_zero();
        let mut lens = |index: usize| {
            let (y, z) = if s.walk {
                (if index == 2 { 2.44 } else { 2.16 }, 0.219)
            } else {
                (2.25 + 0.30 * index as f64, 0.26)
            };
            let at = pose.transform_point3(DVec3::new(0., y, z)).as_vec3();
            let strength = if s.walk { 0.64 } else { 1. };
            // The housing hides a recessed lens well before its face turns
            // completely edge-on. Fade through that arc as the viewer turns.
            if self.directional(
                at,
                Vec3::from(signal_colour(index)) * strength,
                0.105,
                forward,
                [0.46, 0.94],
            ) {
                self.census.signals += 1;
            }
        };
        match (s.walk, s.phase) {
            (_, Phase::Green) => lens(0),
            (true, _) | (_, Phase::Red) => lens(2),
            (false, Phase::Amber) => lens(1),
            (false, Phase::Ready) => {
                lens(2);
                lens(1);
            }
        }
    }

    /// A lamp retains its specular lobe even when the shadow atlas chooses
    /// another row. Project from the same head as the shadow camera,
    /// including the offset of the arm or the suspended wire fixture.
    pub fn lamp(&mut self, ordinal: usize, p: &Pool) {
        let [r, g, b, height] = p.colour;
        if height < 3. {
            return;
        }
        let at = Vec3::new(p.at[0], p.at[2] + height, p.at[1]);
        let slot = self.census.lit;
        if self.offer(at, Vec3::new(r, g, b), 0.16, Vec2::ZERO) {
            let source = &mut self.packet.lights[slot];
            source.at[3] *= -1.;
            source.axes[2] = ordinal as f32;
        }
    }

    pub fn window(&mut self, light: Light, outward: [f32; 2]) {
        if light.size < 0.001 {
            return;
        }
        self.offer(
            DVec3::from(light.at).as_vec3(),
            Vec3::from(light.colour),
            light.wide as f32,
            Vec2::from(outward).normalize_or_zero(),
        );
    }

    /// Beam pools already describe the working optics, even when a fitted
    /// lens replaces the overhead glow. Exclude cabins and service beacons.
    pub fn beam(&mut self, p: &Pool, across: f32) {
        let at = Vec3::new(
            p.at[0],
            p.at[2] + if p.colour[3] > 0. { p.colour[3] } else { 0.9 },
            p.at[1],
        );
        let forward = Vec2::new(p.shape[0], p.shape[1]);
        let front = p.shape[2] > 6.;
        let colour =
            Vec3::new(p.colour[0], p.colour[1], p.colour[2]) * if front { 0.78 } else { 1.65 };
        if across > 0. {
            let side = Vec3::new(-forward.y, 0., forward.x) * across;
            for lens in [at - side, at + side] {
                self.offer(lens, colour * 0.5, 0.13, forward);
            }
        } else {
            self.offer(at, colour, if front { 0.13 } else { 0.10 }, forward);
        }
    }

    fn offer(&mut self, at: Vec3, colour: Vec3, radius: f32, forward: Vec2) -> bool {
        self.directional(at, colour, radius, forward, [0.08, 0.81])
    }

    /// Union the covered intervals. Two sections meeting at a corner must
    /// not leak half the light, nor count an overlapping facade twice.
    fn visibility(&mut self, ray: Vec3, distance: f32, radius: f32) -> f32 {
        self.shadows.clear();
        for wall in &self.walls {
            if let Some(span) = wall.shadow(self.eye, ray, distance, radius) {
                if span == [0., 1.] {
                    return 0.;
                }
                self.shadows.push(span);
            }
        }
        self.shadows.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
        let mut gap = 0.;
        let mut end = 0_f32;
        for &[lo, hi] in &self.shadows {
            gap += (lo - end).max(0.);
            end = end.max(hi);
        }
        gap + (1. - end)
    }

    fn directional(
        &mut self,
        at: Vec3,
        colour: Vec3,
        radius: f32,
        forward: Vec2,
        cone: [f32; 2],
    ) -> bool {
        self.census.offered += 1;
        let ray = at - self.eye;
        let d = ray.xz().length();
        if !(0.1..self.range).contains(&d)
            || !at.is_finite()
            || !colour.is_finite()
            || colour.max_element() <= 0.
        {
            self.census.distant += 1;
            return false;
        }
        let bearing = ray.xz() / d;
        let direct = if forward == Vec2::ZERO {
            1.
        } else {
            smooth(cone[0], cone[1], -bearing.dot(forward))
        };
        if direct <= 0. {
            self.census.facing_away += 1;
            return false;
        }
        let visibility = self.visibility(ray, d, radius);
        if visibility <= 0. {
            self.census.behind_wall += 1;
            return false;
        }
        let i = self.census.lit;
        if i >= LIGHTS {
            self.census.capped += 1;
            return false;
        }
        let falloff = smooth(0.1, 1.25, d) * (1. - smooth(self.range * 0.68, self.range, d));
        let power = colour * (visibility * direct * falloff);
        // A finite angular support allows conservative binning. The shader
        // fades to zero *inside* the support before a sector index changes.
        let half = ((radius + 0.55 * (ray.y.abs() + 3.5)) / d)
            .atan()
            .clamp(0.055, 0.9);
        let unit = SECTORS as f32 / TAU;
        let middle = bearing.y.atan2(bearing.x) * unit;
        let span = half * unit;
        for k in (middle - span).floor() as i32 - 1..=(middle + span).floor() as i32 + 1 {
            self.packet.sectors[k.rem_euclid(SECTORS as i32) as usize][i / 32] |= 1 << (i % 32);
        }
        self.packet.lights[i] = Source {
            at: at.extend(radius).to_array(),
            colour: power.extend(half.cos()).to_array(),
            axes: [bearing.x, bearing.y, forward.x, forward.y],
        };
        self.census.lit += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn street() -> Street {
        let mut street = Street::new(false).unwrap();
        street.begin([0., 1.75, 12.], 120., StreakFrame::new(1., 1., 0.).unwrap());
        street
    }

    #[test]
    fn lamps_follow_the_physical_pool_through_shadow_slot_changes() {
        let mut s = street();
        let mut p = Pool {
            at: [3., 1., 0.3, 0.],
            shape: [1., 0., 10., 14.],
            colour: [1., 0.45, 0.12, 7.5],
        };
        s.lamp(0, &p);
        s.lamp(57, &p);
        let [a, b] = [s.packet.lights[0], s.packet.lights[1]];
        assert_eq!(a.at, [3., 7.8, 1., -0.16]);
        assert_eq!((a.at, a.colour), (b.at, b.colour));
        assert_eq!((a.axes[2], b.axes[2]), (0., 57.));
        p.colour[3] = 0.;
        s.lamp(59, &p);
        assert_eq!(s.census.lit, 2);
    }

    #[test]
    fn front_pair_and_single_brake_lamp_reflect_only_toward_the_observer() {
        let mut s = street();
        let mut p = Pool {
            at: [0., 1., 0., 1.],
            shape: [0., 1., 24., 5.],
            colour: [2., 2., 2., 0.75],
        };
        s.beam(&p, 0.7);
        assert_eq!(s.census.lit, 2);
        assert_eq!(s.packet.lights[0].at[0], 0.7);
        assert_eq!(s.packet.lights[1].at[0], -0.7);
        p.shape = [0., -1., 2., 0.6];
        p.colour = [0.6, 0., 0., 0.75];
        s.beam(&p, 0.);
        assert_eq!((s.census.lit, s.census.facing_away), (2, 1));
        p.shape[1] = 1.;
        s.beam(&p, 0.);
        assert_eq!(s.census.lit, 3);
    }

    #[test]
    fn only_operating_lenses_facing_the_street_contribute() {
        for walk in [true, false] {
            let mut s = street();
            let mut signal = signal_heads::Instance {
                root: DMat4::IDENTITY.to_cols_array_2d(),
                phase: Phase::Green,
                walk,
                down: true,
                key: 1,
            };
            s.signal(&signal);
            assert_eq!(s.census.offered, 0);
            signal.down = false;
            signal.root = DMat4::from_rotation_y(std::f64::consts::PI).to_cols_array_2d();
            s.signal(&signal);
            signal.root = DMat4::from_rotation_y(std::f64::consts::FRAC_PI_2).to_cols_array_2d();
            s.signal(&signal);
            signal.root = DMat4::from_rotation_y(70f64.to_radians()).to_cols_array_2d();
            s.signal(&signal);
            assert_eq!((s.census.facing_away, s.census.lit), (3, 0));
            signal.root = DMat4::IDENTITY.to_cols_array_2d();
            s.signal(&signal);
            assert_eq!(s.census.signals, 1);
            let green = s.packet.lights[0];
            assert_eq!(
                green.at[1..3],
                if walk { [2.16, 0.219] } else { [2.25, 0.26] }
            );
            assert!(green.colour[1] > green.colour[0]);
            signal.phase = Phase::Ready;
            s.signal(&signal);
            assert_eq!(s.census.signals, if walk { 2 } else { 3 });
            let red = s.packet.lights[1];
            assert!(red.colour[0] > red.colour[1] && red.at[1] > green.at[1]);
        }
    }

    #[test]
    fn corner_crossings_fade_and_do_not_shadow_the_wrong_side_or_floor() {
        let mut s = street();
        let wall = Facade {
            a: Vec2::new(-8., 6.),
            b: Vec2::new(8., 6.),
            base: 0.,
            top: 10.,
        };
        s.walls.push(wall);
        let mut signal = signal_heads::Instance {
            root: DMat4::IDENTITY.to_cols_array_2d(),
            phase: Phase::Red,
            walk: false,
            down: false,
            key: 1,
        };
        s.signal(&signal);
        assert_eq!((s.census.behind_wall, s.census.lit), (1, 0));
        signal.root = DMat4::from_translation(DVec3::Z * 8.).to_cols_array_2d();
        s.signal(&signal);
        assert_eq!(s.census.lit, 1);
        let ray = Vec3::new(0., 1., -12.);
        let mut visibility = |x| {
            s.eye.x = x;
            s.visibility(ray, 12., 0.1)
        };
        assert_eq!((visibility(7.), visibility(9.)), (0., 1.));
        assert!(
            visibility(7.95) > 0. && visibility(7.95) < visibility(8.05) && visibility(8.05) < 1.
        );
        s.eye = Vec3::new(0., 1.75, 12.);
        assert!(wall.shadow(s.eye + Vec3::Y * 12., ray, 12., 0.1).is_none());
        let reversed = Facade {
            a: wall.b,
            b: wall.a,
            ..wall
        };
        assert_eq!(reversed.shadow(s.eye, ray, 12., 0.1), Some([0., 1.]));
    }

    #[test]
    fn adjacent_facades_close_the_gap_without_double_counting() {
        let mut s = street();
        let wall = Facade {
            a: Vec2::new(-8., 6.),
            b: Vec2::new(0., 6.),
            base: 0.,
            top: 10.,
        };
        let ray = Vec3::new(0., 1., -12.);
        s.walls.extend([wall, wall]);
        assert_eq!(s.visibility(ray, 12., 0.1), 0.5);
        s.walls.push(Facade {
            a: Vec2::new(8., 6.),
            ..wall
        });
        assert_eq!(s.visibility(ray, 12., 0.1), 0.);
        s.walls[2].b.x = 0.06;
        assert!((0.1..0.5).contains(&s.visibility(ray, 12., 0.1)));
    }

    #[test]
    fn shopfronts_fade_across_the_viewing_angle_and_at_range() {
        let mut s = street();
        let glass = |distance: f64| Light {
            at: [0., 1.7, 12. - distance],
            colour: [1., 0.9, 0.8],
            size: 1.,
            wide: 1.1,
        };
        s.window(glass(12.), [0., -1.]);
        s.window(glass(12.), [1., 0.]);
        s.window(glass(12.), [0.866, 0.5]);
        s.window(glass(12.), [0., 1.]);
        s.window(glass(83.), [0., 1.]);
        s.window(glass(84.), [0., 1.]);
        assert_eq!(
            (s.census.lit, s.census.facing_away, s.census.distant),
            (3, 2, 1)
        );
        let [angled, face, far] = [0, 1, 2].map(|i| s.packet.lights[i].colour[0]);
        assert!(angled > 0. && angled < face && far > 0. && far < 0.01 * face);
    }

    #[test]
    fn street_to_overhead_switch_does_not_reuse_the_material_list() {
        let mut b = super::super::Builder::new().unwrap();
        b.surface = Some(Street::new(false).unwrap());
        let eye = [0., 1.75, 12.];
        let frame = StreakFrame::new(1., 1., 0.).unwrap();
        b.begin(eye, 90.).unwrap();
        b.street(frame)
            .unwrap()
            .offer(Vec3::Y, Vec3::ONE, 0.1, Vec2::ZERO);
        assert_eq!(b.gather().drawn, 1);
        assert!(b.streaks().is_empty());
        b.begin(eye, 90.).unwrap();
        assert!(b.active_surface().is_none());
        assert_eq!(b.gather().drawn, 0);
        b.offer(
            Light {
                at: [0., 1., 0.],
                size: 1.,
                colour: [1.; 3],
                wide: 0.,
            },
            |_, _| Some(0.),
        );
        assert_eq!(b.streaks().len(), 1);
        b.begin(eye, 90.).unwrap();
        let empty = b.street(frame).unwrap();
        assert_eq!(empty.census.lit, 0);
        assert!(empty.packet.control[3] > 0.);
        assert!(b.streaks().is_empty());
        b.clear();
        assert!(b.active_surface().is_none());
    }

    #[test]
    fn all_visible_lobes_are_binned_through_wraparound_and_clear_on_reuse() {
        let mut s = street();
        for i in 0..LIGHTS {
            let angle = i as f32 * TAU / LIGHTS as f32;
            let at = s.eye + Vec3::new(angle.cos() * 25., 4., angle.sin() * 25.);
            assert!(s.offer(at, Vec3::ONE, 0.14, Vec2::ZERO));
            for step in -30..=30 {
                let delta = step as f32 * 0.01;
                let sector =
                    (((angle + delta) / TAU).rem_euclid(1.) * SECTORS as f32) as usize % SECTORS;
                if delta.cos() > s.packet.lights[i].colour[3] {
                    assert_ne!(s.packet.sectors[sector][i / 32] & (1 << (i % 32)), 0);
                }
            }
        }
        assert_eq!(s.bytes().len() as u64, BYTES);
        assert!(!s.offer(Vec3::ZERO, Vec3::ONE, 0.14, Vec2::ZERO));
        assert_eq!(s.census.capped, 1);
        s.begin([0., 1.75, 12.], 120., StreakFrame::new(1., 0., 1.).unwrap());
        assert_eq!(s.census.lit, 0);
        assert_eq!(s.packet.sectors, [[0; 4]; SECTORS]);
        assert_eq!(s.bytes().len(), 16 + 16 * SECTORS);
    }
}
