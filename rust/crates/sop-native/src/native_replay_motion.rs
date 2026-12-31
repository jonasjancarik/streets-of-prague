//! Same-process-family diagnostics for paired scripted runs. Hash raw
//! numbers before JSON rounding and without querying or advancing an
//! owner a second time. No digest is used to make a driving decision.
use crate::App;
use sop_core::driving::Car;
use std::hash::{DefaultHasher, Hasher};

// Replay is between copies of one build. The standard library's hash
// is deliberately not a cross-version persistence format.
#[derive(Default)]
struct Sample(DefaultHasher);

impl Sample {
    fn number(&mut self, n: u64) {
        self.0.write_u64(n);
    }
    fn pose(&mut self, values: &[f64]) {
        for v in values {
            self.number(v.to_bits());
        }
    }
    fn car(&mut self, id: u64, c: &Car) {
        self.number(id);
        self.pose(&[c.x, c.y, c.h, c.vx, c.vy, c.w, c.damage]);
        self.number(u64::from(c.braking));
        self.number(u64::from(c.external_motion.is_some()));
        if let Some(body) = c.external_motion {
            self.pose(&body.linear_velocity);
            self.pose(&body.angular_velocity);
            self.pose(&body.suspension_length);
            self.pose(&body.wheel_rotation);
            self.pose(&body.wheel_steering);
            let mut mask = u64::from(body.sleeping);
            for down in body.wheel_contact {
                mask = (mask << 1) | u64::from(down);
            }
            self.number(mask);
        }
    }
    fn finish(self) -> String {
        format!("{:016x}", self.0.finish())
    }
}

impl App {
    pub(super) fn replay_motion(&self) -> [String; 5] {
        let mut scene = Sample::default();
        let sky = self.progress.weather.conditions();
        let w = &self.game.walker;
        scene.pose(&[
            self.progress.clock.t,
            w.x,
            w.y,
            w.vx,
            w.vy,
            sky.cloud,
            sky.rain,
            sky.storm,
            sky.snow,
            sky.mist,
            sky.wet,
            sky.cover,
            sky.cleared,
            sky.flash,
        ]);
        scene.number(sky.strikes);
        scene.number(u64::from(self.game.driving));
        scene.car(0, &self.game.car);

        let mut roads = Sample::default();
        if let Some(traffic) = self.city_traffic.as_ref() {
            roads.number(traffic.agents().len() as u64);
            for a in traffic.agents() {
                let v = a.vehicle();
                roads.car(v.id().encoded(), &v.car);
            }
        }
        if let Some((motion, _)) = self.city_motion.as_ref() {
            roads.number(motion.loose().len() as u64);
            for body in motion.loose() {
                let v = body.vehicle();
                roads.car(v.id().encoded(), &v.car);
            }
        }

        let mut people = Sample::default();
        if let Some(crowd) = self.city_crowd.as_ref() {
            for (id, p, held) in crowd.contact_people() {
                people.number(id.encoded());
                people.number(u64::from(held));
                people.number(p.state as u64);
                people.pose(&[
                    p.x, p.y, p.z, p.heading, p.vx, p.vy, p.speed, p.station, p.time, p.pause,
                ]);
            }
        }

        let mut rail = Sample::default();
        if let Some(fleet) = self.tram_service.owner.as_ref() {
            for a in fleet.service.actors() {
                rail.number(a.id.0);
                rail.number(a.halt as u64);
                rail.number(a.wait_for.map_or(0, |t| t.0));
                rail.pose(&[a.station, a.speed, a.dwell, a.ghost, a.late, a.held]);
                for p in &a.parts {
                    rail.pose(&[p.x, p.y, p.angle]);
                }
                if let Some(d) = a.manual.as_ref() {
                    rail.number(u64::from(d.doors));
                    if let Some(c) = d.t15.as_ref() {
                        rail.number(c.load.aboard() as u64);
                        rail.pose(&[c.handle, f64::from(c.effort), c.grade, c.wet]);
                    }
                }
            }
        }

        let mut parked = Sample::default();
        if let Some(registry) = self.parking.live.as_ref() {
            for v in registry.logical() {
                parked.car(v.id().encoded(), v.car());
            }
        }
        [
            scene.finish(),
            roads.finish(),
            people.finish(),
            rail.finish(),
            parked.finish(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn intermediate_motion_survives_even_if_the_end_pose_is_the_same() {
        let mut car = Car::new(0., 2., 0.);
        let at = |c: &Car| {
            let mut s = Sample::default();
            s.car(15, c);
            s.finish()
        };
        let before = at(&car);
        car.x = 0.000001;
        let between = at(&car);
        car.x = 0.;
        assert_eq!(before, at(&car));
        assert_ne!(before, between);
        car.braking = true;
        assert_ne!(before, at(&car));
    }
}
