//! Source looseFurniture.kick. The walker requests an impulse on the
//! existing mapped cuboid. Only Rapier integrates the detached body.
use super::{Error, Scene, bins, prop_impacts};
use rapier3d_f64::math::Vector;
use sop_core::player::Walker;

const REACH: f64 = 0.35;
const PAD: f64 = 0.45;
const BIN: f64 = 0.32;
pub const PERSON: f64 = 80.;

pub struct Kick {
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
fn touch(delta: [f64; 2], c: f64, s: f64) -> Option<[f64; 2]> {
    let [x, y] = delta;
    let (a, b) = (x * c + y * s, -x * s + y * c);
    if a.abs().max(b.abs()) > REACH + (BIN + PAD) {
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
    pub fn kick_bins(
        &mut self,
        epoch: u64,
        w: &Walker,
        gz: Option<f64>,
        random: &mut dyn FnMut() -> f64,
        mut emit: impl FnMut(Kick, &mut dyn FnMut() -> f64),
    ) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        if w.down > 0. || w.flight.is_some() || w.z >= 0.5 || w.vx.hypot(w.vy) <= bins::KICK {
            return Ok(());
        }
        if ![w.x, w.y, w.vx, w.vy]
            .into_iter()
            .chain(gz)
            .all(f64::is_finite)
        {
            return Err(Error::Invalid);
        }
        let half = self.assets.half();
        let mut changed = false;
        for prop in &mut self.props {
            if prop.detached || prop.bin().is_none() {
                continue;
            }
            let (centre, q) = self.backend.pose(prop.body);
            if (centre[0] - w.x).abs() > 2. + half[0] || (-centre[2] - w.y).abs() > 2. + half[2] {
                continue;
            }
            let model = self
                .assets
                .model_pose(centre, q)
                .map_err(|_| Error::Backend)?;
            let [x, base, z, _] = model[3];
            let y = -z;
            // furnitureMatrices places the model foot 4 cm below spot.z.
            let ground = base + 0.04;
            if gz.is_some_and(|g| (g - ground).abs() > 1.5) {
                continue;
            }
            let Some([nx, ny]) = touch([x - w.x, y - w.y], model[0][0], -model[0][2]) else {
                continue;
            };
            let speed = w.vx * nx + w.vy * ny;
            if speed <= bins::KICK {
                continue;
            }
            let row = prop.row.ok_or(Error::ForeignSource)?;
            let j = 1.15 * speed / (1. / PERSON + 1. / bins::MASS);
            let drag = (-w.vx * ny + w.vy * nx) * 0.25 * bins::MASS;
            let impulse = Vector::new(nx * j - ny * drag, 0., -(ny * j + nx * drag));
            let at = Vector::new(
                centre[0] - nx * half[0] * 0.8,
                ground + 0.6,
                centre[2] + ny * half[2] * 0.8,
            );
            // One Source draw per loosen, before the corresponding debris draws.
            let spin = (random() - 0.5) * speed * 0.2;
            let inertia = bins::MASS * (half[0] * half[0] + half[2] * half[2]) / 3.;
            self.backend.detach(prop.body);
            let body = &mut self.backend.world.bodies[prop.body.body];
            body.apply_impulse_at_point(impulse, at, true);
            body.apply_torque_impulse(Vector::new(0., spin * inertia, 0.), true);
            prop.detached = true;
            changed = true;
            let velocity = self.backend.velocity(prop.body);
            emit(
                Kick {
                    row,
                    point: [x, y],
                    speed: speed * 0.3,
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
