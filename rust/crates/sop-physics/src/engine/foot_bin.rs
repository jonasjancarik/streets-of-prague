//! Source looseFurniture.kick. The walker requests an impulse on the
//! existing mapped cuboid. Only Rapier integrates the detached body.
use super::{Error, Scene, bins, prop_impacts};
use rapier3d_f64::math::Vector;
use sop_core::player::Walker;

mod sweep;
pub use sweep::{Material,Strike};
pub(super) use sweep::Sweep;
const REACH: f64 = 0.35;
const PAD: f64 = 0.45;
pub const CASTOR_KICK: f64 = 3.;
pub const PERSON: f64 = 80.;

pub struct Kick {
    pub container: bool,
    pub row: u32,
    pub point: [f64; 2],
    pub speed: f64,
    pub centre: [f64; 2],
    pub velocity: [f64; 2],
    pub spill: u8,
}

// touchBox uses the piece's heading for both boxes on foot. Their axes
// coincide, so two projections suffice. The normal comes from the nearest
// point of the walker's box, including Source's tie break at its centre.
fn touch_box([hx, hy]: [f64; 2], delta: [f64; 2], c: f64, s: f64) -> Option<[f64; 2]> {
    let [x, y] = delta;
    let (a, b) = (x * c + y * s, -x * s + y * c);
    if a.abs() > REACH + (hx + PAD) || b.abs() > REACH + (hy + PAD) {
        return None;
    }
    let (u, v) = (a - a.clamp(-REACH, REACH), b - b.clamp(-REACH, REACH));
    let d = u.hypot(v);
    let (u, v) = if d > 1e-6 {
        (u / d, v / d)
    } else if a.abs() > b.abs() {
        (if a < 0. { -1. } else { 1. }, 0.)
    } else {
        (0., if b < 0. { -1. } else { 1. })
    };
    Some([u * c - v * s, u * s + v * c])
}

impl Scene {
    /// looseFurniture.each uses the centre of the released box, even when it
    /// rolls. Its resting half extents, not a tilted world AABB, set the radius.
    pub fn loose_pieces(
        &self,
        epoch: u64,
    ) -> Result<impl Iterator<Item = Result<sop_core::traffic::Obstacle, Error>> + '_, Error> {
        self.check_epoch(epoch)?;
        Ok(self.props.iter().filter(|p| p.detached).map(|p| {
            let world = &self.backend.world;
            let body = &world.bodies[p.body.body];
            let collider = &world.colliders[p.body.collider];
            let half = collider
                .shape()
                .as_cuboid()
                .ok_or(Error::Backend)?
                .half_extents;
            let key = u64::try_from(body.user_data).map_err(|_| Error::Backend)?;
            if key == 0 || !body.is_dynamic() || collider.parent() != Some(p.body.body) {
                return Err(Error::Backend);
            }
            let a = body.translation();
            let v = body.linvel();
            if !a.is_finite() || !v.is_finite() || !half.is_finite() {
                return Err(Error::Backend);
            }
            Ok(sop_core::traffic::Obstacle {
                x: a.x,
                y: -a.z,
                z: Some(a.y),
                r: (half.x.min(half.z) * 0.6 + half.x.max(half.z) * 0.4).max(0.3) + 0.25,
                vx: v.x,
                vy: -v.z,
                kind: sop_core::traffic::ObstacleKind::Piece,
                car_key: None,
                piece_key: Some(key),
            })
        }))
    }
    /// Keep the authored spin stream separate from the host's seeded
    /// particles. The tests below can inject a draw to check event order.
    pub fn kick_bins_live(&mut self,epoch:u64,w:&Walker,support:(Option<f64>,i32),mut emit:impl FnMut(Kick))->Result<(),Error>{
        let mut seed=self.backend.spin_seed;
        let result=self.kick_bins(epoch,w,support,&mut ||super::Backend::spin_draw(&mut seed),|hit,_|emit(hit));
        self.backend.spin_seed=seed;
        result
    }
    pub fn kick_boards_live(&mut self,epoch:u64,w:&Walker,level:i32,active:bool)->Result<(),Error>{
        let mut seed=self.backend.spin_seed;
        let result=self.kick_boards(epoch,w,level,active,&mut ||super::Backend::spin_draw(&mut seed));
        self.backend.spin_seed=seed;
        result
    }
    pub fn kick_bins(
        &mut self,
        epoch: u64,
        w: &Walker,
        (gz, level): (Option<f64>, i32),
        random: &mut dyn FnMut() -> f64,
        mut emit: impl FnMut(Kick, &mut dyn FnMut() -> f64),
    ) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        if w.down > 0. || w.flight.is_some() || w.z >= 0.5 || w.vx.hypot(w.vy) <= CASTOR_KICK {
            return Ok(());
        }
        if ![w.x, w.y, w.vx, w.vy]
            .into_iter()
            .chain(gz)
            .all(f64::is_finite)
        {
            return Err(Error::Invalid);
        }
        let mut changed = false;
        for prop in &mut self.props {
            if prop.detached {
                continue;
            }
            let container = prop.furniture_family().is_some_and(|f| f.castors());
            if !container && prop.bin().is_none() {
                continue;
            }
            let (centre, q) = self.backend.pose(prop.body);
            if (centre[0] - w.x).abs() > 4. || (-centre[2] - w.y).abs() > 4. {
                continue;
            }
            let (x, y, ground, c, s, half, size, threshold) = if container {
                let b = super::benches::of(prop).ok_or(Error::ForeignSource)?;
                let [x, y, z, angle] = b.spot();
                (
                    x,
                    y,
                    z,
                    angle.cos(),
                    angle.sin(),
                    b.half(),
                    b.family().kind().size(),
                    CASTOR_KICK,
                )
            } else {
                let model = self
                    .assets
                    .model_pose(centre, q)
                    .map_err(|_| Error::Backend)?;
                let [x, base, z, _] = model[3];
                (
                    x,
                    -z,
                    base + 0.04,
                    model[0][0],
                    -model[0][2],
                    self.assets.half(),
                    sop_world::furniture_placement::Kind::Bin.size(),
                    bins::KICK,
                )
            };
            if gz.is_some_and(|g| (g - ground).abs() > 1.5) {
                continue;
            }
            let Some([nx, ny]) = touch_box(size, [x - w.x, y - w.y], c, s) else {
                continue;
            };
            let speed = w.vx * nx + w.vy * ny;
            if speed <= threshold {
                continue;
            }
            let row = prop.row.ok_or(Error::ForeignSource)?;
            let mass = prop.mass();
            let j = 1.15 * speed / (1. / PERSON + 1. / mass);
            let drag = (-w.vx * ny + w.vy * nx) * 0.25 * mass;
            let impulse = Vector::new(nx * j - ny * drag, 0., -(ny * j + nx * drag));
            let at = Vector::new(
                centre[0] - nx * half[0] * 0.8,
                ground + 0.6,
                centre[2] + ny * half[2] * 0.8,
            );
            // One Source draw per loosen, before the corresponding debris draws.
            let spin = (random() - 0.5) * speed * 0.2;
            let inertia = mass * (half[0] * half[0] + half[2] * half[2]) / 3.;
            self.backend.detach(prop.body);
            let body = &mut self.backend.world.bodies[prop.body.body];
            body.apply_impulse_at_point(impulse, at, true);
            body.apply_torque_impulse(Vector::new(0., spin * inertia, 0.), true);
            prop.detached = true;
            prop.spill_level = Some(level);
            prop.heard_step = Some(self.steps);
            changed = true;
            let velocity = self.backend.velocity(prop.body);
            emit(
                Kick {
                    container,
                    row,
                    point: [x, y],
                    speed: speed * (mass / 300.).sqrt().clamp(0.3, 1.),
                    centre: [centre[0], -centre[2]],
                    velocity: [velocity[0], -velocity[2]],
                    spill: prop_impacts::bin_spill(prop, speed, false),
                },
                random,
            );
        }
        if changed {
            self.refresh_poses()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn touch_box_follows_rotated_bin_and_walkers_nearest_face() {
        let touch = |d, c, s| touch_box(sop_world::furniture_placement::Kind::Bin.size(), d, c, s);
        let size = sop_world::furniture_placement::Kind::Paper.size();
        assert_eq!(touch_box(size, [0., 1.49], 0., 1.), Some([0., 1.]));
        assert_eq!(touch_box(size, [1.37, 0.], 0., 1.), None);
        assert_eq!(touch([0., 0.], 1., 0.), Some([0., 1.]));
        assert_eq!(touch([-0.2, 0.1], 1., 0.), Some([-1., 0.]));
        assert_eq!(touch([0., -1.12], 0., 1.), Some([0., -1.]));
        assert_eq!(touch([1.121, 0.], 1., 0.), None);
        let t = 0.73_f64;
        let (s, c) = t.sin_cos();
        let [x, y] = touch([c, s], c, s).unwrap();
        assert!((x - c).hypot(y - s) < 1e-12);
        let [x, y] = touch([0.75, 0.65], 1., 0.).unwrap();
        assert!((x - 0.8).hypot(y - 0.6) < 1e-12);
    }
}
