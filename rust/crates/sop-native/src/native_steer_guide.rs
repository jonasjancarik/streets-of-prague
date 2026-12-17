//! Source steerGuide.ts. The dashes are a visual forecast from a read-only
//! vehicle sample. There is no second Car, collision world or writeback.
use sop_core::{
    driving::{Car, Controls, VehicleKind},
    lane_assist::AimSteer,
    vehicle::{Drive, FourWheelClass as Class, RoadConditions},
};
use sop_render::navigation_indicators::steer_guide::Picture;
const STEPS: usize = 24;
const DT: f64 = 1.2 / STEPS as f64;

struct Spec {
    turn: f64,
    fade: f64,
    radius: f64,
    response: f64,
    grip: f64,
    drive: Drive,
    accel: f64,
    vmax: f64,
    brake: f64,
    drag: f64,
    reverse: f64,
    weather: f64,
    two: bool,
}
impl Spec {
    fn of(c: &Car) -> Self {
        // Source reads Car.spec directly, before driveTune.ts multiplies
        // radius and response. None of the authored variants override turn
        // or fade. The other fields come from the installed tuned vehicle.
        if let Some(b) = c.four_wheel() {
            let (turn, fade) = match b.class {
                Class::Hatch => (2.6, 0.45),
                Class::Sedan | Class::Taxi => (2.4, 0.45),
                Class::Coupe => (2.65, 0.45),
                Class::Estate => (2.3, 0.45),
                Class::Mini => (2.8, 0.45),
                Class::Classic => (2.5, 0.45),
                Class::Suv | Class::Mpv | Class::Smallvan => (2.2, 0.45),
                Class::Van | Class::Pickup => (1.9, 0.45),
                Class::Police => (2.5, 0.45),
                Class::Truck => (1.4, 0.3),
                Class::Artic => (1.1, 0.25),
                Class::Bus => (1.25, 0.3),
                Class::Minibus => (1.7, 0.3),
                Class::Fire | Class::Garbage => (1.3, 0.3),
                Class::Ambulance => (1.8, 0.45),
            };
            let s = b.physical_spec;
            Self {
                turn,
                fade,
                radius: s.radius / 1.65,
                response: s.response / 15.,
                grip: s.grip,
                drive: s.drive,
                accel: s.accel,
                vmax: s.vmax,
                brake: s.brake,
                drag: s.drag,
                reverse: s.reverse,
                weather: s.weather,
                two: false,
            }
        } else {
            use sop_core::two_wheel::{Kind, profile};
            let VehicleKind::TwoWheel(k) = c.kind() else {
                unreachable!()
            };
            let s = profile(k).spec();
            let (fade, grip, response) = match k {
                Kind::Bike => (0.45, 12., 9.),
                Kind::Moto => (0.35, 9.5, 12.),
            };
            Self {
                turn: s.turn,
                fade,
                radius: s.radius,
                response,
                grip,
                drive: Drive::Fwd,
                accel: s.accel,
                vmax: s.vmax,
                brake: s.brake,
                drag: s.drag,
                reverse: 0.3,
                weather: s.weather,
                two: true,
            }
        }
    }
}
#[derive(Clone, Copy)]
struct Held {
    h: f64,
    throttle: f64,
    hand: bool,
}
pub(super) struct State {
    held: Option<Held>,
    owner: Option<(u32, u64)>,
    turning: AimSteer,
    drawn: f64,
    positions: [[f32; 3]; 51],
}
impl Default for State {
    fn default() -> Self {
        Self {
            held: None,
            owner: None,
            turning: Default::default(),
            drawn: 0.,
            positions: [[0.; 3]; 51],
        }
    }
}
fn unit(v: f64) -> f64 {
    v.clamp(0., 1.)
}
impl State {
    pub(super) fn hold(&mut self, owner: (u32, u64), controls: Controls, manual: bool) {
        if self.owner != Some(owner) {
            self.drawn = 0.;
            self.turning = AimSteer::default();
            self.owner = Some(owner);
        }
        self.held = controls.aim.filter(|_| manual).map(|a| Held {
            h: a.h,
            throttle: controls.throttle,
            hand: controls.handbrake,
        });
    }
    fn predict(
        &mut self,
        c: &Car,
        held: Held,
        weather: RoadConditions,
        p: &mut [[f32; 2]; 25],
    ) -> Option<f64> {
        let s = Spec::of(c);
        let (mut h, mut w, mut x, mut y) = (c.h, c.w, c.x, c.y);
        let (mut vf, mut vl) = (
            c.vx * h.cos() + c.vy * h.sin(),
            c.vx * h.sin() - c.vy * h.cos(),
        );
        let road = weather
            .multiplier_for_weather(s.weather * if s.drive == Drive::Awd { 0.6 } else { 1. });
        let mut last = self.turning.clone();
        let mut length = 0.;
        let throttle = held.throttle;
        p[0] = [x as f32, y as f32];
        for (i, point) in p.iter_mut().enumerate().skip(1) {
            let fast = unit(vf.abs() / s.vmax);
            if throttle > 0. {
                if vf < -0.3 {
                    vf = (vf + s.brake * road * DT).min(0.);
                } else {
                    vf += s.accel * throttle * (1. - fast * fast) * (0.6 + 0.4 * road) * DT;
                }
            } else if throttle < 0. {
                if vf > 0.3 {
                    vf = (vf - s.brake * road * DT).max(0.);
                } else {
                    vf = (-s.vmax * s.reverse).max(vf - s.accel * 0.6 * DT);
                }
            } else {
                vf -= vf.signum() * vf.abs().min(s.drag * DT);
            }
            if held.hand {
                vf -= vf.signum() * vf.abs().min(5. * DT);
            }
            let steer = last.steer(h, vf, held.h, throttle).ok()?;
            if i == 1 {
                self.turning = last.clone();
            }
            let power = if s.two { 0. } else { unit(throttle) };
            let bend = power * steer.abs() * unit(vf.abs() / 10.);
            let sliding = unit((vl.abs() - 1.) / 5.);
            let rear = s.drive == Drive::Rwd;
            let grip = if held.hand {
                1.1
            } else {
                let traction = if rear {
                    1. - (0.3 + 0.5 * sliding) * bend
                } else {
                    1.
                };
                s.grip * (1. - s.fade * fast) * traction * (1. - 0.6 * sliding)
            } * road;
            vl *= (-grip * DT).exp();
            let loose = 1.8 * (1. - road) * unit((vf.abs() - 4.) / 10.);
            let follow = if held.hand {
                1. - 0.8 * unit((vf.abs() - 3.) / 5.)
            } else {
                (if rear { 1. - 0.6 * bend * sliding } else { 1. }) * (1. - loose)
            };
            let max_w = s.turn
                * (1. - 0.35 * fast)
                * if held.hand { 1.35 } else { 1. }
                * if s.drive == Drive::Fwd {
                    1. - 0.12 * bend
                } else {
                    1.
                };
            let swing = if held.hand { vf.hypot(vl) } else { vf.abs() };
            let want_w = steer * (swing / s.radius).min(max_w) * if vf >= 0. { 1. } else { -1. };
            w += (want_w - w) * (DT * s.response).min(1.);
            h += w * DT;
            let travel = h - w * DT * (1. - follow);
            let (ny, nx) = travel.sin_cos();
            let dx = (nx * vf + ny * vl) * DT;
            let dy = (ny * vf - nx * vl) * DT;
            x += dx;
            y += dy;
            length += dx.hypot(dy);
            *point = [x as f32, y as f32];
        }
        Some(length)
    }
    fn lay(
        &mut self,
        c: &Car,
        p: [[f32; 2]; 25],
        size: f64,
        height: impl Fn(f64, f64) -> Option<f64>,
    ) -> Option<()> {
        let half = 0.4 * size;
        let clear = c.dimensions().length / 2. + 0.6;
        let mut dir = [c.h.cos(), c.h.sin()];
        let mut points = [[0.; 3]; 51];
        let put = |x: f64, y: f64, z: f64| [x as f32, z as f32, -y as f32];
        for d in 0..11 {
            let [x, y] = p[2 * d].map(f64::from);
            let [a, b] = p[2 * d + 1].map(f64::from);
            let len = (a - x).hypot(b - y);
            if len < 0.05 || (a - c.x).hypot(b - c.y) < clear {
                continue;
            }
            dir = [(a - x) / len, (b - y) / len];
            let [u, v] = dir;
            let z = height((x + a) / 2., (y + b) / 2.)? + 0.08;
            points[4 * d..4 * d + 4].copy_from_slice(&[
                put(x - v * half, y + u * half, z),
                put(x + v * half, y - u * half, z),
                put(a - v * half, b + u * half, z),
                put(a + v * half, b - u * half, z),
            ]);
        }
        let [x, y] = p[24].map(f64::from);
        let [a, b] = p[22].map(f64::from);
        let len = (x - a).hypot(y - b);
        if len > 0.05 {
            dir = [(x - a) / len, (y - b) / len];
        }
        let [u, v] = dir;
        let z = height(x, y)? + 0.08;
        let (bx, by) = (x - u * half * 4.5, y - v * half * 4.5);
        points[48..].copy_from_slice(&[
            put(bx - v * half * 3., by + u * half * 3., z),
            put(bx + v * half * 3., by - u * half * 3., z),
            put(x, y, z),
        ]);
        self.positions = points;
        Some(())
    }
    fn update(
        &mut self,
        c: &Car,
        dt: f64,
        weather: RoadConditions,
        size: f64,
        height: impl Fn(f64, f64) -> Option<f64>,
    ) -> Option<Picture> {
        let mut want = 0.;
        if let Some(held) = self.held {
            let v = c.vx * c.h.cos() + c.vy * c.h.sin();
            let back = v < -0.3 || held.throttle < 0. && v < 0.5;
            let off = sop_core::network::turn_of(
                c.h + if back { std::f64::consts::PI } else { 0. },
                held.h,
            )
            .abs()
            .to_degrees();
            let mut p = [[0.; 2]; 25];
            let length = self.predict(c, held, weather, &mut p)?;
            let slide = unit(((c.vx * c.h.sin() - c.vy * c.h.cos()).abs() - 1.5) / 4.);
            want = unit((off - 8.) / 10.)
                * unit((length - c.dimensions().length) / 3.)
                * (1. - 0.85 * slide)
                * if held.hand { 0.4 } else { 1. };
            if self.lay(c, p, size, height).is_none() {
                self.drawn = 0.;
                return None;
            }
        }
        self.drawn += (want - self.drawn) * (dt * 10.).min(1.);
        if self.drawn <= 0.02 {
            return None;
        }
        Some(std::array::from_fn(|i| {
            let index = if i < 72 {
                4 * (i / 6) + [0, 1, 2, 2, 1, 3][i % 6]
            } else {
                i - 72 + 48
            };
            let [x, y, z] = self.positions[index];
            [x, y, z, (0.85 * self.drawn) as f32]
        }))
    }
}

impl State {
    pub(super) fn picture(
        &mut self,
        game: &sop_core::play::Game,
        world: &impl sop_core::play::Ground,
        owner: Option<(u32, u64)>,
        dt: f64,
        zoom: f64,
        weather: RoadConditions,
    ) -> Option<Picture> {
        use sop_core::play::Ground;
        if self.owner != owner || owner.is_none() || !game.driving || game.boarding.active() {
            self.held = None;
        }
        if self.held.is_none() && self.drawn <= 0.02 {
            return None;
        }
        let ground = game.active_ground(world);
        self.update(
            &game.car,
            dt,
            weather,
            (zoom / 120.).clamp(1., 3.),
            |x, y| {
                world
                    .ready(x, y)
                    .then(|| ground.height(x, y))
                    .filter(|h| h.is_finite())
            },
        )
    }
}
impl crate::App {
    pub(super) fn publish_steer_guide(&mut self, funded: bool, dt: f64) {
        let picture = if funded
            && !self.menu_loading
            && !self.held_start_preview()
            && (self.steer_guide.held.is_some() || self.steer_guide.drawn > 0.02)
            && let Some(mvp) = &self.mvp
        {
            let world = crate::GroundView::new(&mvp.world, self.streaming.as_ref());
            let owner = (!self.pad.using_pad()).then(|| (self.scene_epoch, self.car_key()));
            let weather = self.play_options().road_conditions;
            self.steer_guide.picture(
                &self.game,
                &world,
                owner,
                dt,
                self.overhead_zoom.height(),
                weather,
            )
        } else {
            None
        };
        if let Some(gpu) = &mut self.gpu {
            gpu.renderer.stage_steer_guide(picture);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{driving::Aim, two_wheel::Kind, vehicle::profile};
    #[test]
    fn actual_source_ground_arcs_forward_reverse_awd_rear_slide_and_two_wheels() {
        // src/steerGuide.ts with actual TYPES and variant tune, dt=1/60,
        // ground .03x-.08y. Weighted sum covers all 153 Float32 coordinates.
        let mut count = 0;
        for (
            kind,
            variant,
            vx,
            vy,
            h,
            w,
            aim,
            throttle,
            hand,
            wet,
            snow,
            street,
            size,
            opacity,
            sum,
        ) in [
            (
                "hatch",
                None,
                12.,
                -2.,
                0.2,
                -0.18,
                0.88,
                1.,
                false,
                0.,
                0.,
                1.,
                1.,
                0.05604544570942604,
                20091.46165414527,
            ),
            (
                "sedan",
                None,
                -6.,
                0.4,
                0.,
                0.2,
                3.8,
                -1.,
                false,
                1.,
                0.,
                0.,
                2.,
                0.14166666666666666,
                4035.9828982949257,
            ),
            (
                "hatch",
                Some("Schade|Vima|1.2"),
                13.,
                5.,
                0.,
                0.4,
                -1.,
                0.,
                true,
                0.2,
                1.,
                0.65,
                1.15,
                0.014520833333333332,
                48144.59347230196,
            ),
            (
                "moto",
                None,
                16.,
                2.,
                0.1,
                0.6,
                3.,
                1.,
                false,
                0.8,
                0.,
                1.,
                1.,
                0.14166666666666666,
                -10084.510109692812,
            ),
            (
                "bike",
                None,
                8.,
                -0.4,
                0.,
                0.12,
                -0.7,
                1.,
                false,
                0.,
                0.8,
                1.,
                1.,
                0.14166666666666666,
                43014.0097669363,
            ),
            (
                "coupe",
                None,
                17.,
                6.,
                -0.1,
                0.22,
                -1.7,
                1.,
                false,
                0.,
                0.,
                1.,
                1.,
                0.02125,
                85537.19487893581,
            ),
            (
                "fire",
                None,
                16.,
                0.6,
                0.,
                0.08,
                1.45,
                -1.,
                false,
                1.,
                0.,
                1.,
                1.,
                0.14166666666666666,
                35424.020719695836,
            ),
            (
                "suv",
                Some("Voltar|Axion X|Elektro"),
                17.,
                3.,
                -0.05,
                -0.3,
                1.1,
                0.7,
                false,
                0.,
                1.,
                1.,
                1.,
                0.0710454026677835,
                23268.03320916742,
            ),
        ] {
            let mut c = match kind {
                "bike" => Car::from_two_wheel(Kind::Bike, 1.75, -2.25, h),
                "moto" => Car::from_two_wheel(Kind::Moto, 1.75, -2.25, h),
                _ => {
                    let class: Class = serde_json::from_value(kind.into()).unwrap();
                    Car::from_profile(profile(class, variant).unwrap(), 1.75, -2.25, h)
                }
            }
            .unwrap();
            c.vx = vx;
            c.vy = vy;
            c.w = w;
            let mut state = State::default();
            let input = Controls {
                aim: Some(Aim { h: aim, mag: 1. }),
                throttle,
                handbrake: hand,
                ..Default::default()
            };
            state.hold((1, 5), input, true);
            let road = RoadConditions {
                wet,
                snow,
                street_snow: street,
                driven: true,
            };
            let pic = state.update(&c, 1. / 60., road, size, |x, y| Some(x * 0.03 - y * 0.08));
            let got = state
                .positions
                .iter()
                .flatten()
                .enumerate()
                .map(|(i, f)| (i + 1) as f64 * f64::from(*f))
                .sum::<f64>();
            assert!(
                (got - sum).abs() < 0.001,
                "{kind} {variant:?}: {got} expected {sum}"
            );
            assert!((state.drawn * 0.85 - opacity).abs() < 1e-10, "{kind}");
            assert_eq!(pic.is_some(), opacity > 0.85 * 0.02);
            state.hold((1, 5), input, false);
            assert!(
                state
                    .update(&c, 0.1, road, size, |_, _| panic!(
                        "assist must not forecast"
                    ))
                    .is_none()
            );
            state.hold((1, 5), input, true);
            assert!(state.update(&c, 0.1, road, size, |_, _| None).is_none());
            assert_eq!(state.drawn, 0.);
            count += 1;
        }
        assert_eq!(count, 8);
    }
}
