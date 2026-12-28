//! A pedestrian waiting at a crossing can already be on the tracks. The
//! ordinary crossing check would then wait forever for the stopped tram to
//! pass. Move off the line at walking pace, keeping the route and the signal.
//! No changes to the tram's obstacle tests, collisions or departure rules.
use super::{Error, Person, Queries};
use crate::{traffic::Obstacle, trams::MAX_TRAMS};

#[derive(Clone, Copy, Default)]
struct Approach {
    nose: [f64; 2],
    heading: [f64; 2],
    reach: f64,
    level: i32,
}
impl Approach {
    fn from_circles(q: &Queries<'_>, body: &[Obstacle; 21]) -> Option<Self> {
        // The last seven circles are on the front section. The middle of
        // these is its pivot, the last still lies one radius inside the end.
        let (pivot, tip) = (body[17], body[20]);
        let dx = tip.x - pivot.x;
        let dy = tip.y - pivot.y;
        let length = dx.hypot(dy);
        if length < 0.1 {
            return None;
        }
        let (x, y) = (dx / length, dy / length);
        let nose = [tip.x + x * tip.r, tip.y + y * tip.r];
        let level = q
            .get(None, || Ok(q.env.rail_level(nose[0], nose[1])))
            .unwrap_or(0);
        Some(Self {
            nose,
            heading: [x, y],
            reach: 4.6 + (tip.vx * x + tip.vy * y).clamp(0., 13.) * 1.35,
            level,
        })
    }

    fn crossing(&self, x: f64, y: f64, level: i32) -> Option<(f64, f64)> {
        let dx = x - self.nose[0];
        let dy = y - self.nose[1];
        if level != self.level || dx.abs() > self.reach + 3. || dy.abs() > self.reach + 3. {
            return None;
        }
        let [fx, fy] = self.heading;
        let d = dx * fx + dy * fy;
        let side = dx * fy - dy * fx;
        ((-0.8..self.reach).contains(&d) && side.abs() < 2.65).then_some((d, side))
    }
}

/// A bounded local list built once per update. No rail owner is cloned
/// and no path or nearest-station lookup is done in the walker loop.
pub(super) struct Approaches {
    rows: [Approach; MAX_TRAMS],
    count: usize,
}
impl Approaches {
    pub(super) fn new(q: &Queries<'_>) -> Result<Self, Error> {
        let bodies = q.env.rail_bodies();
        if bodies.len() > MAX_TRAMS {
            return Err(Error::Limit("crowd tram bodies"));
        }
        let mut out = Self {
            rows: [Approach::default(); MAX_TRAMS],
            count: 0,
        };
        for body in bodies {
            if let Some(row) = Approach::from_circles(q, body) {
                out.rows[out.count] = row;
                out.count += 1;
            }
        }
        Ok(out)
    }
    pub(super) fn make_way(&self, q: &Queries<'_>, p: &mut Person, dt: f64) -> bool {
        if self.count == 0 || !q.charge_many(self.count) {
            return false;
        }
        let step = self.displacement(
            q,
            [p.x, p.y],
            p.support.level.unwrap_or(0),
            p.support.height,
            p.serial,
            p.speed,
            dt,
        );
        let Some([dx, dy]) = step else {
            return false;
        };
        let moved = dx.hypot(dy);
        if moved > 0. {
            p.x += dx;
            p.y += dy;
            let angle = dy.atan2(dx) - p.heading;
            p.heading += angle.sin().atan2(angle.cos()).clamp(-8. * dt, 8. * dt);
        }
        p.pace = if dt > 0. { moved / dt } else { 0. };
        p.stuck = 0.;
        p.cap = f64::INFINITY;
        true
    }
    #[allow(clippy::too_many_arguments)]
    fn displacement(
        &self,
        q: &Queries<'_>,
        [x, y]: [f64; 2],
        level: i32,
        height: Option<f64>,
        serial: u64,
        speed: f64,
        dt: f64,
    ) -> Option<[f64; 2]> {
        let mut closest = None;
        let mut distance = f64::INFINITY;
        for row in &self.rows[..self.count] {
            if let Some((along, side)) = row.crossing(x, y, level)
                && along < distance
            {
                distance = along;
                closest = Some((row, side));
            }
        }
        let (row, side) = closest?;
        let [fx, fy] = row.heading;
        let spread = (serial.wrapping_mul(2654435761) % 997) as f64 / 997.;
        let reach = 1.99 + 0.52 * spread;
        // Hold the crossing gate just outside the dynamic envelope.
        // Clipping the stride keeps a slow frame from jumping a barrier.
        let travel = (reach - side.abs())
            .min(dt * (speed * 1.45).clamp(1.45, 2.4))
            .min(0.18);
        if travel <= 0. || dt <= 0. {
            return Some([0.; 2]);
        }
        let sign = if side.abs() < 0.03 {
            if spread > 0.5 { 1. } else { -1. }
        } else {
            side.signum()
        };
        let right = [fy * sign, -fx * sign];
        // Fan out slightly along the platform. Try the other shoulder of
        // the escape path if a fence, parked vehicle or adjacent tram blocks it.
        for along in [spread * 0.68 - 0.34, 0., 0.9, -0.9] {
            let stride = travel / (1. + along * along).sqrt();
            let dx = (right[0] + fx * along) * stride;
            let dy = (right[1] + fy * along) * stride;
            if clear_step(q, [x, y], [x + dx, y + dy], height) {
                return Some([dx, dy]);
            }
        }
        Some([0.; 2])
    }
}
fn clear_step(q: &Queries<'_>, [x, y]: [f64; 2], [nx, ny]: [f64; 2], height: Option<f64>) -> bool {
    if q.blocked(nx, ny, 0.) || !q.charge() {
        return false;
    }
    let mut free = true;
    if let Err(e) = q.env.obstacles(nx, ny, 3., &mut |o| {
        if !q.charge()
            || o.height
                .zip(height)
                .is_some_and(|(z, h)| (z - h).abs() > 3.)
        {
            return;
        }
        let d = (o.x - nx).hypot(o.y - ny);
        if d < o.radius + 0.42 && d < (o.x - x).hypot(o.y - y) {
            free = false;
        }
    }) {
        q.fault.set(Some(e));
        return false;
    }
    free
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        crowd::{Environment, Obstruction, ObstructionKind},
        traffic::ObstacleKind,
    };
    struct Street {
        body: [[Obstacle; 21]; 1],
        wall: bool,
        car: bool,
    }
    impl Default for Street {
        fn default() -> Self {
            let body = std::array::from_fn(|i| Obstacle {
                x: -1.25 + (i as f64 - 20.) * (3.85 / 3.),
                y: 0.,
                r: 1.25,
                kind: ObstacleKind::Tram,
                vx: 0.,
                vy: 0.,
                z: None,
                car_key: None,
                piece_key: None,
            });
            Self {
                body: [body],
                wall: false,
                car: false,
            }
        }
    }
    impl Environment for Street {
        fn rail_bodies(&self) -> &[[Obstacle; 21]] {
            &self.body
        }
        fn cell(&self, _: f64, _: f64) -> Result<u8, Error> {
            Ok(0)
        }
        fn road(&self, _: f64, _: f64) -> Result<Option<bool>, Error> {
            Ok(Some(true))
        }
        fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> {
            Ok(self.wall)
        }
        fn obstacles(
            &self,
            _: f64,
            _: f64,
            _: f64,
            visit: &mut dyn FnMut(Obstruction),
        ) -> Result<(), Error> {
            if self.car {
                visit(Obstruction {
                    x: 1.,
                    y: 1.,
                    vx: 0.,
                    vy: 0.,
                    height: None,
                    radius: 1.,
                    kind: ObstructionKind::Car,
                });
            }
            Ok(())
        }
    }
    #[test]
    fn stopped_nose_clears_a_blocked_crossing_at_walking_speed() {
        let street = Street::default();
        let q = Queries::new(&street, 10000);
        let rail = Approaches::new(&q).unwrap();
        for start in [-1.22, -0.23, 0., 0.12, 1.08] {
            let mut at = [1., start];
            for _ in 0..180 {
                let [x, y] = rail
                    .displacement(&q, at, 0, None, 234, 1.3, 1. / 60.)
                    .unwrap();
                assert!(x.hypot(y) < 0.04);
                at[0] += x;
                at[1] += y;
            }
            assert!(at[1].abs() > 1.9);
            assert!(start == 0. || at[1].signum() == start.signum());
            assert_eq!(
                rail.displacement(&q, at, 0, None, 234, 1.3, 1. / 60.),
                Some([0., 0.])
            );
        }
        for (at, level) in [([-1., 0.], 0), ([7., 0.], 0), ([1., 0.], 1), ([1., -3.], 0)] {
            assert_eq!(
                rail.displacement(&q, at, level, None, 1, 1.3, 1. / 60.),
                None
            );
        }
    }
    #[test]
    fn fence_and_adjacent_car_still_block_a_side_step() {
        for car in [false, true] {
            let street = Street {
                wall: !car,
                car,
                ..Street::default()
            };
            let q = Queries::new(&street, 1000);
            let rail = Approaches::new(&q).unwrap();
            assert_eq!(
                rail.displacement(&q, [1., 0.5], 0, None, 1, 1.4, 1. / 60.),
                Some([0., 0.])
            );
        }
    }
}
