//! Source debris.ts hit(), emitted synchronously in the physical contact
//! callback. The gameplay stream selects each fragment. Sprites.add owns
//! its separate cosmetic rotation and seed, even when a ring is full.
use super::{Particles, Puff};
use sop_core::{driving::Car, fire::Key, play::Ground};
use std::f64::consts::TAU;

#[derive(Clone, Copy, PartialEq)]
enum Spill { Paper, Bottles, Pane }

pub(crate) struct Hit<'a> {
    pub key: Key,
    pub car: Option<&'a Car>,
    pub paint: Option<&'a str>,
    pub other_velocity: Option<[f64; 2]>,
    pub point: [f64; 2],
    pub speed: f64,
    pub metal: bool,
    pub level: i32,
}
impl Hit<'_> {
    pub fn rail(point: [f64; 2], speed: f64) -> Self {
        Self {
            key: Key::Original,
            car: None,
            paint: None,
            other_velocity: None,
            point,
            speed,
            metal: true,
            level: 0,
        }
    }
}
fn paint(s: Option<&str>) -> [f64; 3] {
    let Some(s) = s.filter(|s| !s.is_empty()) else {
        return [0.5; 3];
    };
    let n = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0x888888);
    let n = if n == 0 { 0x888888 } else { n };
    [16, 8, 0].map(|shift| f64::from((n >> shift) & 255u32) / 255.)
}
impl Particles {
    #[cfg(feature="rapier-physics")]
    pub(crate) fn loose_hit(&mut self,hit:crate::native_physics::foot_bin::Strike,eye:[f64;2],world:&impl Ground,r:&mut dyn FnMut()->f64){
        let mut impact=Hit::rail(hit.point,hit.speed);
        impact.metal=crate::native_audio::sweep_metal(hit.material);
        self.hit(impact,eye,world,r);
    }
    pub(crate) fn hit(
        &mut self,
        hit: Hit<'_>,
        eye: [f64; 2],
        world: &impl Ground,
        r: &mut dyn FnMut() -> f64,
    ) {
        let s = hit.speed;
        let [mut x, mut y] = hit.point;
        if s < 1.2 || (x - eye[0]).hypot(y - eye[1]) >= 160. {
            return;
        }
        let key = hit.car.map(|_| hit.key);
        let under = |x, y| {
            if hit.car.is_some() {
                sop_core::support::surface(world, x, y, hit.level)
            } else {
                sop_core::support::guess(world, x, y).1
            }
        };
        let z = under(x, y)
            + hit
                .car
                .map_or(0.6, |a| (a.dimensions().height * 0.38).min(0.9));
        let [bx, by] = match (hit.car, hit.other_velocity) {
            (Some(a), None) => {
                let (fy, fx) = a.h.sin_cos();
                x = a.x + fx * a.dimensions().length * 0.48;
                y = a.y + fy * a.dimensions().length * 0.48;
                [-fx * 0.6 + a.vx * 0.08, -fy * 0.6 + a.vy * 0.08]
            }
            (Some(a), Some([vx, vy])) => [(a.vx + vx) * 0.05, (a.vy + vy) * 0.05],
            _ => [0.; 2],
        };
        self.burst(
            [x, y, z],
            [bx, by],
            under(x, y),
            key,
            s,
            hit.metal,
            hit.paint,
            r,
        );
    }

    #[cfg(feature = "rapier-physics")]
    pub(crate) fn panel(
        &mut self,
        hit: &crate::native_physics::shelters::Shatter,
        ground: f64,
        paint: Option<&str>,
        r: &mut dyn FnMut() -> f64,
    ) {
        // A glass panel is the second body in crash(car,panel,...).
        // It has zero velocity. Use the actual impulse readback at shatter,
        // even if the car has already changed owner when the batch drains.
        self.burst(
            [hit.point[0], -hit.point[2], ground + hit.height],
            hit.velocity.map(|v| v * 0.05),
            ground,
            Some(hit.by.map_or(Key::Original, Key::City)),
            hit.speed,
            true,
            paint,
            r,
        );
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "borrowed Source debris.hit emitter after contact-specific point and velocity selection"
    )]
    fn burst(
        &mut self,
        [x, y, z]: [f64; 3],
        [bx, by]: [f64; 2],
        ground: f64,
        key: Option<Key>,
        s: f64,
        metal: bool,
        colour: Option<&str>,
        r: &mut dyn FnMut() -> f64,
    ) {
        let hard = ((s - 3.) / 14.).clamp(0., 1.);
        if metal {
            let count = (2. + s * 1.6 + hard * 30.).round().min(70.) as usize;
            for _ in 0..count {
                let t = r() * TAU;
                let v = 2. + r() * (3. + s * 0.45);
                let point = [
                    x + (r() - 0.5) * 0.4,
                    y + (r() - 0.5) * 0.4,
                    z + (r() - 0.5) * 0.3,
                ];
                let velocity = [
                    t.cos() * v + bx * v,
                    t.sin() * v + by * v,
                    0.5 + r() * (2. + s * 0.2),
                ];
                let mut p = Puff::new(
                    None,
                    point,
                    0.012 + r() * 0.012,
                    0.25 + r() * 0.55,
                    [1.7, 1.25, 0.75],
                    1.,
                );
                p.velocity = velocity;
                p.fall = 9.8;
                p.drag = 0.6;
                p.floor = Some(ground);
                p.bounce = 0.35;
                self.add(2, p);
            }
            if s > 7. {
                let mut p = Puff::new(
                    None,
                    [x, y, z],
                    0.3,
                    0.09,
                    [1.5, 1.2, 0.8],
                    0.6 + 0.4 * hard,
                );
                p.r1 = 0.6 + hard * 0.8;
                self.add(1, p);
            }
        }
        if s < 5. {
            return;
        }
        let glass = if metal {
            (hard * 110.).round() as usize
        } else {
            0
        };
        let bits = (2. + hard * 14.).round() as usize;
        let paint = paint(colour);
        for i in 0..glass + bits {
            let shard = i < glass;
            let t = r() * TAU;
            let v = if shard {
                0.4 + r() * (0.8 + s * 0.1)
            } else {
                1. + r() * (2. + s * 0.25)
            };
            let tone = 0.8 + r() * 0.4;
            let big = r();
            let rgb = if !metal {
                [0.2, 0.32, 0.12]
            } else if shard {
                [0.78, 0.86, 0.9]
            } else if r() < 0.55 {
                paint
            } else {
                [0.13, 0.13, 0.14]
            };
            let lift = 0.004 + r() * 0.008;
            let point = [x + (r() - 0.5) * 0.8, y + (r() - 0.5) * 0.8, z + r() * 0.4];
            let velocity = [
                t.cos() * v + bx * v,
                t.sin() * v + by * v,
                if shard {
                    0.3 + r() * (0.6 + s * 0.06)
                } else {
                    0.5 + r() * (1. + s * 0.12)
                },
            ];
            let radius = if !metal {
                0.02 + r() * 0.02
            } else if shard {
                0.005 + r() * 0.009
            } else {
                0.012 + big * big * 0.05
            };
            let mut p = Puff::new(
                key,
                point,
                radius,
                14. + r() * 10.,
                rgb.map(|c| c * tone),
                1.,
            );
            p.velocity = velocity;
            p.spin = (r() - 0.5) * 30.;
            p.fall = 9.8;
            p.drag = if metal { 0.1 } else { 2. };
            p.lift = lift;
            p.floor = Some(ground + lift);
            p.bounce = if shard { 0.25 } else { 0.3 };
            p.glass = shard;
            self.add(3, p);
        }
        let grey = if metal { 0.42 } else { 0.35 };
        for _ in 0..(1. + hard * 5.).round() as usize {
            let point = [
                x + (r() - 0.5) * 1.2,
                y + (r() - 0.5) * 1.2,
                z - 0.1 + r() * 0.4,
            ];
            let velocity = [
                (r() - 0.5) * 2. + bx * 3.,
                (r() - 0.5) * 2. + by * 3.,
                0.4 + r() * 0.8,
            ];
            let radius = 1.4 + hard * 1.6 + r();
            let mut p = Puff::new(
                None,
                point,
                0.4,
                1.2 + r() * 1.2,
                [grey, grey * 0.96, grey * 0.9],
                0.22 + hard * 0.25,
            );
            p.velocity = velocity;
            p.r1 = radius;
            p.spin = (r() - 0.5) * 0.8;
            p.drag = 1.5;
            self.add(0, p);
        }
    }
}

impl Particles {
    pub(crate) fn spill(
        &mut self,
        point: [f64; 2],
        velocity: [f64; 2],
        (count, glass, level): (u8, bool, Option<i32>),
        eye: [f64; 2],
        world: &impl Ground,
        r: &mut dyn FnMut() -> f64,
    ) {
        let [x, y] = point;
        if (x - eye[0]).hypot(y - eye[1]) >= 160. {
            return;
        }
        let z = level.map_or_else(
            || sop_core::support::guess(world, x, y).1,
            |deck| sop_core::support::surface(world, x, y, deck),
        );
        let material = if glass { Spill::Bottles } else { Spill::Paper };
        self.spill_at([x, y, z], velocity, count.into(), material, r);
    }

    pub(crate) fn pane_count(&self) -> usize {
        self.lists[3].iter().filter(|p| p.pane).count()
    }

    #[cfg(feature = "rapier-physics")]
    pub(crate) fn spill_pane(
        &mut self, point: [f64; 3], velocity: [f64; 2], count: u16,
        r: &mut sop_core::random::SessionRandom,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            point.into_iter().chain(velocity).all(f64::is_finite) && count <= 160,
            "actual glass spill"
        );
        self.spill_at(point, velocity, count, Spill::Pane, &mut || r.draw());
        Ok(())
    }

    fn spill_at(
        &mut self, [x, y, z]: [f64; 3], velocity: [f64; 2], count: u16,
        material: Spill, r: &mut dyn FnMut() -> f64,
    ) {
        const PAPER: [[f64; 3]; 6] = [
            [0.86, 0.85, 0.8],
            [0.75, 0.72, 0.62],
            [0.6, 0.62, 0.64],
            [0.7, 0.18, 0.14],
            [0.2, 0.36, 0.62],
            [0.9, 0.8, 0.3],
        ];
        const PANE: [[f64; 3]; 3] = [
            [0.86, 0.92, 0.92], [0.74, 0.84, 0.84], [0.93, 0.96, 0.95],
        ];
        let glass = material != Spill::Paper;
        for _ in 0..count {
            let t = r() * TAU;
            let v = 0.3 + r() * if glass { 2.5 } else { 1.5 };
            let keep = if glass {
                0.2 + r() * 0.4
            } else {
                0.08 + r() * 0.25
            };
            const BOTTLES: [[f64; 3]; 4] = [
                [0.22, 0.42, 0.2],
                [0.3, 0.52, 0.26],
                [0.8, 0.86, 0.85],
                [0.45, 0.28, 0.12],
            ];
            let rgb = if material == Spill::Pane {
                PANE[(r() * 3.) as usize]
            } else if glass {
                BOTTLES[(r() * 4.) as usize]
            } else {
                PAPER[(r() * 6.) as usize]
            };
            let tone = 0.8 + r() * 0.35;
            let bag = !glass && r() < 0.05;
            let lift = 0.004 + r() * 0.01;
            let point = [
                x + (r() - 0.5) * 0.6,
                y + (r() - 0.5) * 0.6,
                z + 0.2 + r() * 0.6,
            ];
            let velocity = [
                velocity[0] * keep + t.cos() * v,
                velocity[1] * keep + t.sin() * v,
                0.5 + r() * 2.5,
            ];
            let radius = if bag {
                0.14 + r() * 0.06
            } else if glass {
                0.008 + r() * 0.02
            } else {
                0.02 + r() * 0.035
            };
            let colour = if bag {
                [0.07, 0.07, 0.08]
            } else {
                rgb.map(|c| c * tone)
            };
            let mut p = Puff::new(None, point, radius, 50. + r() * 30., colour, 1.);
            p.velocity = velocity;
            p.spin = (r() - 0.5) * 20.;
            p.fall = 9.8;
            p.drag = if glass { 0.15 } else { 1.2 };
            p.lift = lift;
            p.floor = Some(z + lift);
            p.bounce = if glass { 0.25 } else { 0.1 };
            p.glass = glass;
            p.pane = material == Spill::Pane;
            self.add(3, p);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::network::DriveGraph;
    #[cfg(feature = "rapier-physics")]
    #[test]
    fn panes_share_one_fifo_and_preserve_gameplay_random_order() {
        use sop_core::random::SessionRandom;
        let mut p = Particles::new(&DriveGraph::default(), 1).unwrap();
        let mut game = SessionRandom::default();
        let mut expected = game;
        let mut fallback = sop_world::stop_shelters::chips::Chips::new().unwrap();
        for index in 0..6 {
            let at = [f64::from(index), 0., 4.];
            let velocity = [1., -2.];
            p.spill_pane(at, velocity, 160, &mut game).unwrap();
            fallback.spill(at, velocity, 160, || expected.draw()).unwrap();
        }
        assert_eq!(game.draws(), 13 * 960);
        assert_eq!(game.draw(), expected.draw());
        assert_eq!(p.pane_count(), 900);
        assert!(p.lists[3].iter().all(|chip| chip.glass && chip.floor == Some(4. + chip.lift)));
        let before = game.draws();
        assert!(p.spill_pane([0.; 3], [0.; 2], 161, &mut game).is_err());
        assert!(p.spill_pane([f64::NAN; 3], [0.; 2], 1, &mut game).is_err());
        assert_eq!(game.draws(), before);
        p.spill_at([0.; 3], [0.; 2], 100, Spill::Paper, &mut || 0.5);
        p.spill_at([0.; 3], [0.; 2], 150, Spill::Bottles, &mut || 0.5);
        assert_eq!(p.lists[3].len(), 900);
        assert_eq!(p.pane_count(), 650);
        assert_eq!(p.lists[3].iter().filter(|chip| chip.glass).count(), 800);
        p.spill_at([0.; 3], [0.; 2], 1, Spill::Pane, &mut || 0.5);
        let last = p.lists[3].back().unwrap();
        assert_eq!(last.rgb, [0.74, 0.84, 0.84].map(|c| c * (0.8 + 0.5 * 0.35)));
        assert_eq!(p.pane_count(), 650);
        p.reset_debris();
        assert_eq!(p.pane_count(), 0);
    }

    struct Road;
    impl Ground for Road {
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
    }
    #[cfg(feature="rapier-physics")]
    #[test]
    fn loose_material_obeys_source_event_gate_and_seeded_draws(){
        use crate::native_physics::foot_bin::{Material,Strike};
        use sop_world::models::furniture_solids::Family;
        for (material,speed,expected) in [
            (Material::Post,1.199,0),
            (Material::Furniture(None),1.2,32),
            (Material::Furniture(Some(Family::Glass)),7.,90),
            (Material::Board,7.,90),
        ]{
            let mut effects=Particles::new(&DriveGraph::default(),1).unwrap();
            let hit=Strike{material,point:[0.,0.],speed};
            effects.loose_hit(hit,[160.,0.],&Road,&mut ||panic!("distant debris"));
            let mut draws=0;
            effects.loose_hit(hit,[0.;2],&Road,&mut ||{draws+=1;0.5});
            assert_eq!(draws,expected);
        }
    }
    #[test]
    fn loose_impacts_choose_a_low_deck_but_tracked_impacts_keep_the_street() {
        struct Deck;
        impl Ground for Deck {
            fn solid(&self, _: f64, _: f64) -> bool { false }
            fn height(&self, _: f64, _: f64) -> f64 { 2. }
            fn each_level(&self, _: f64, _: f64, visit: &mut dyn FnMut(i32, f64)) {
                visit(1, 2.2);
            }
        }
        let car = Car::new(0., 0., 0.);
        for (actor, floor) in [(None, 2.2), (Some(&car), 2.)] {
            let mut effects = Particles::new(&DriveGraph::default(), 1).unwrap();
            let mut hit = Hit::rail([0.; 2], 8.);
            hit.car = actor;
            effects.hit(hit, [0.; 2], &Deck, &mut || 0.5);
            let chip = effects.lists[3].front().unwrap();
            assert_eq!(chip.floor, Some(floor + chip.lift));
        }
    }

    #[test]
    fn spills_start_on_the_detaching_actor_surface_and_keep_the_same_draws() {
        struct Decks;
        impl Ground for Decks {
            fn solid(&self, _: f64, _: f64) -> bool { false }
            fn height(&self, _: f64, _: f64) -> f64 { 2. }
            fn level_height(&self, _: f64, _: f64, level: i32) -> f64 {
                match level { 0 => 2., 1 => 8., -1 => -5., _ => f64::NAN }
            }
        }
        let mut p = Particles::new(&DriveGraph::default(), 1).unwrap();
        for (level, z) in [(Some(1), 8.), (Some(-1), -5.), (Some(0), 2.), (Some(3), 2.), (None, 2.)] {
            let mut draws = 0;
            p.spill([1., 2.], [4., -3.], (1, true, level), [1., 2.], &Decks, &mut || {
                draws += 1;
                0.5
            });
            assert_eq!(draws, 13);
            let chip = p.lists[3].back().unwrap();
            assert!((chip.point[2] - z - 0.5).abs() < 1e-12);
            assert_eq!(chip.floor, Some(z + chip.lift));
        }
    }

    #[test]
    fn bottle_shards_skip_the_bag_draw_keep_more_speed_and_bounce() {
        let mut p = Particles::new(&DriveGraph::default(), 1).unwrap();
        let mut draws = 0;
        p.spill(
            [1., 2.],
            [4., -3.],
            (60, true, Some(0)),
            [1., 2.],
            &Road,
            &mut || {
                draws += 1;
                0.5
            },
        );
        assert_eq!((draws, p.lists[3].len()), (13 * 60, 60));
        for shard in &p.lists[3] {
            assert_eq!((shard.drag, shard.bounce), (0.15, 0.25));
            assert!(
                (shard.velocity[0] - 0.05).abs() < 1e-12 && (shard.velocity[1] + 1.2).abs() < 1e-12
            );
            assert!((shard.r0 - 0.018).abs() < 1e-12);
        }
    }
    #[test]
    fn loose_bin_spills_use_real_velocity_and_source_rng() {
        let graph = DriveGraph::default();
        for (n, total) in [
            (9, 639.0080393323916),
            (26, 1855.794575209986),
            (120, 8172.767624988304),
        ] {
            let mut p = Particles::new(&graph, 1).unwrap();
            let mut seed = 13u32;
            let mut draws = 0;
            p.spill(
                [1., 2.],
                [4., -3.],
                (n, false, Some(0)),
                [1., 2.],
                &Road,
                &mut || {
                    draws += 1;
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    f64::from(seed) / 4294967296.
                },
            );
            assert_eq!(draws, 14 * usize::from(n));
            let got = p.lists[3]
                .iter()
                .map(|p| {
                    p.velocity.iter().sum::<f64>() + p.r0 + p.life + p.rgb[1] + p.spin + p.lift
                })
                .sum::<f64>();
            assert!((got - total).abs() < 1e-8);
        }
    }
    #[test]
    fn source_hit_draws_match_metal_glass_soft_and_capped_smash() {
        // debris.ts hit(), LCG seed 13. Check the ordered draws including
        // paint versus glass branches and the whole live sprite population.
        let graph = DriveGraph::default();
        for (speed, metal, peer, expected, counts, total) in [
            (1.2, true, true, 32, [0, 0, 4, 0], 12.446544000355527),
            (8., true, true, 787, [3, 1, 26, 46], 1076.6559563737644),
            (17., true, false, 2038, [6, 1, 59, 126], 2982.3447144851457),
            (7., false, false, 90, [2, 0, 0, 6], 119.83057962425985),
            (30., true, true, 2126, [6, 1, 70, 126], 3211.0218135450345),
        ] {
            let mut effects = Particles::new(&graph, 1).unwrap();
            let mut car = Car::new(2., 3., 0.);
            car.vx = 8.;
            car.vy = -2.;
            let event = || Hit {
                key: Key::Original,
                car: Some(&car),
                paint: Some("#3468a1"),
                other_velocity: peer.then_some([2., 1.]),
                point: [3., 4.],
                speed,
                metal,
                level: 0,
            };
            effects.hit(event(), [163., 4.], &Road, &mut || {
                panic!("exactly at NEAR")
            });
            effects.hit(
                Hit {
                    speed: 1.199,
                    ..event()
                },
                [3., 4.],
                &Road,
                &mut || panic!("below CRASH_MIN"),
            );
            let mut draws = 0;
            let mut seed = 13u32;
            effects.hit(event(), [3., 4.], &Road, &mut || {
                draws += 1;
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                f64::from(seed) / 4294967296.
            });
            assert_eq!(draws, expected);
            assert_eq!(
                effects.lists[..4]
                    .iter()
                    .map(std::collections::VecDeque::len)
                    .collect::<Vec<_>>(),
                counts
            );
            let sum = effects
                .lists
                .iter()
                .flatten()
                .map(|p| p.life + p.r0 + p.velocity[2] + p.rgb[1])
                .sum::<f64>();
            assert!((sum - total).abs() < 1e-8, "{sum} vs {total}");
            for _ in 0..180 {
                effects.advance(1. / 60., |_, _| Some(0.)).unwrap();
            }
            assert!(effects.lists[2].is_empty());
            assert!(effects.lists[3].iter().all(|p| p.flat));
            assert!(
                effects
                    .packets([1.; 3], 1., 800)
                    .unwrap()
                    .iter()
                    .flatten()
                    .flatten()
                    .all(|v| v.is_finite())
            );
        }
    }
}
