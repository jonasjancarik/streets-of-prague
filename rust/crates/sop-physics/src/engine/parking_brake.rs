// The west side of Slánská drops seven metres in a hundred. Cars from
// the parking row reached the tracks in reverse before the tram arrived.
use super::*;

fn hill(grade: f64, cross: f64) -> (Backend, Hatch, Car) {
    inclining_road(Car::new(0., 0., 0.), grade, cross)
}

fn inclining_road(c: Car, grade: f64, cross: f64) -> (Backend, Hatch, Car) {
    let mut b = Backend::new();
    let pitch = glam::DQuat::from_rotation_z(grade.atan());
    let roll = glam::DQuat::from_rotation_x(cross.atan());
    let q = pitch * roll;
    let centre = q * (glam::DVec3::NEG_Y * 0.1);
    let floor = b.insert_static(
        ColliderBuilder::cuboid(200., 0.1, 50.)
            .rotation(Vector::from_array(q.to_scaled_axis().to_array()))
            .translation(Vector::from_array(centre.to_array()))
            .build(),
    );
    let aabb = b.world.colliders[floor].compute_aabb();
    b.world
        .broad_phase
        .set_aabb(&b.world.integration_parameters, floor, aabb);
    let mut h =
        Hatch::insert_parked_snapshot(&mut b, &c, glam::DMat4::from_quat(q).to_cols_array_2d(), 0)
            .unwrap();
    h.prepare_queries(&mut b).unwrap();
    (b, h, c)
}

fn park(b: &mut Backend, h: &mut Hatch, c: &mut Car) {
    let tires = h.source_tire_targets(c, Default::default(), false).unwrap();
    h.update_parked(b, tires, c, &[]).unwrap();
    b.step();
    h.publish(b, 7, c).unwrap();
    assert!(!c.braking);
}

#[test]
fn slanska_rear_brake_holds_the_promoted_empty_car_on_both_grades() {
    for grade in [-0.07, 0.07] {
        let (mut b, mut h, mut c) = hill(grade, 0.013);
        // Keep the unoccupied, unbraked controller as a control. The
        // engine drag alone is insufficient on the recorded gradient.
        for _ in 0..600 {
            step(&mut b, &mut h, &mut c, None);
        }
        let coast = c.x.abs();
        assert!(coast > 5., "coast distance {coast}");
        let (mut b, mut h, mut c) = hill(grade, 0.013);
        let body = h.body();
        let mut worst = 0_f64;
        for _ in 0..1800 {
            park(&mut b, &mut h, &mut c);
            worst = worst.max(c.x.hypot(c.y));
        }
        let m = c.external_motion.unwrap();
        eprintln!(
            "Slanska grade {grade}: free at 10 s {coast:.2} m, parked max at 30 s {worst:.3} m, residual {:.4} m/s, sleep {}",
            c.speed(),
            m.sleeping
        );
        assert!(worst < 0.24 && c.speed() < 0.05);
        assert!(m.wheel_contact.iter().all(|v| *v));
        let axles = h.vehicle.snapshot_after_step(&b.world).unwrap().wheels;
        assert!(axles[2].brake > 8. * axles[0].brake && axles[3].brake > 8. * axles[1].brake);
        assert!(axles.iter().all(|w| w.engine_force == 0.));
        assert_eq!(h.body(), body);
    }
}

#[test]
fn parked_hatch_can_be_pushed_then_driven_away_on_the_same_wheels() {
    let (mut b, mut h, mut c) = hill(0.07, 0.013);
    let id = h.body();
    for _ in 0..300 {
        park(&mut b, &mut h, &mut c);
    }
    let x = c.x;
    b.world.bodies[id].apply_impulse(Vector::X * (h.mass * 3.), true);
    for _ in 0..40 {
        park(&mut b, &mut h, &mut c);
    }
    assert!(c.x > x + 0.15, "parked car anchored to pavement");
    for _ in 0..240 {
        park(&mut b, &mut h, &mut c);
    }
    let start = c.x;
    for _ in 0..120 {
        step(
            &mut b,
            &mut h,
            &mut c,
            Some(Controls {
                throttle: 0.72,
                ..Default::default()
            }),
        );
    }
    assert!(
        c.x > start + 1.5 && c.speed() > 1.5,
        "parking brake stuck after pickup"
    );
    assert_eq!(id, h.body());
}

// At Spálená a released SUV was rolling uphill at 0.27 m/s at the
// end of a minor contact. Its seated driver stayed in place while the
// transmission alone allowed it to run backwards towards the crossing.
#[test]
fn spalena_seated_driver_holds_the_pedal_without_selecting_reverse() {
    fn released(grade: f64, with_driver: bool) -> f64 {
        let suv = sop_core::vehicle::profile(FourWheelClass::Suv, None).unwrap();
        let car = Car::from_profile(suv, 0., 0., 0.).unwrap();
        let (mut b, mut h, mut c) = inclining_road(car, grade, -0.01407);
        let id = h.body();
        for _ in 0..180 {
            park(&mut b, &mut h, &mut c);
        }
        let x = c.x;
        b.world.bodies[id].apply_impulse(Vector::X * (h.mass * 0.27), true);
        let mut worst = 0_f64;
        // Keep the unbraked comparison on the same 400 m test plane.
        let seconds = if grade >= 0.07 { 10 } else { 150 };
        for _ in 0..(60 * seconds) {
            if with_driver {
                let tires = h
                    .source_tire_targets(&c, Default::default(), false)
                    .unwrap();
                h.update_after_contact(&mut b, tires, &c, &[]).unwrap();
                b.step();
                h.publish(&b, 7, &mut c).unwrap();
            } else {
                step(&mut b, &mut h, &mut c, None);
            }
            worst = worst.max((c.x - x).abs());
        }
        eprintln!(
            "Spalena grade {grade} at {seconds} s, seated={with_driver}: travel {worst:.3} m, final {:.3} m, speed {:.4} m/s",
            c.x - x,
            c.speed()
        );
        assert!(c.external_motion.unwrap().wheel_contact.iter().all(|v| *v));
        if with_driver {
            assert!(c.braking && c.speed() < 0.04);
            let wheels = h.vehicle.snapshot_after_step(&b.world).unwrap().wheels;
            assert!(wheels[0].brake > 0.);
            assert!(
                wheels
                    .iter()
                    .all(|w| w.engine_force == 0. && w.brake == wheels[0].brake)
            );
            assert_eq!(h.body(), id);
            // Returning control releases the service brake on this very body.
            step(&mut b, &mut h, &mut c, None);
            assert!(!c.braking);
            let start = c.x;
            for _ in 0..90 {
                step(
                    &mut b,
                    &mut h,
                    &mut c,
                    Some(Controls {
                        throttle: 0.72,
                        ..Default::default()
                    }),
                );
            }
            assert!(c.x > start + 0.25);
        }
        worst
    }
    // Measured chassis angles at the end of the contact on Spálená.
    // The test plane isolates wheel braking from changing road camber,
    // curbs, other cars and suspended body motion on the actual street.
    let free = released(0.00914, false);
    let held = released(0.00914, true);
    assert!(held < 0.12 && held < free * 0.5);
    // On the steeper street in Řepy, rolling will not stop by itself.
    let free = released(0.07, false);
    let held = released(0.07, true);
    assert!(free > 2. && held < 0.12);
}

#[test]
fn contact_does_not_brake_a_car_still_in_an_impact_or_burnt() {
    for burnt in [false, true] {
        let (mut b, mut h, mut c) = hill(0.00914, -0.01407);
        for _ in 0..180 {
            park(&mut b, &mut h, &mut c);
        }
        if burnt {
            c.burnt = Some(true);
        }
        let speed = if burnt { 0.27 } else { 4. };
        let id = h.body();
        b.world.bodies[id].apply_impulse(Vector::X * (h.mass * speed), true);
        let tires = h
            .source_tire_targets(&c, Default::default(), false)
            .unwrap();
        h.update_after_contact(&mut b, tires, &c, &[]).unwrap();
        b.step();
        h.publish(&b, 7, &mut c).unwrap();
        assert!(!c.braking && c.speed() > speed * 0.8);
    }
}

#[test]
fn narodni_driver_clears_two_tracks_via_real_pedals_and_brakes_again() {
    use super::super::super::{driver::Intent, ridden::controls};
    use sop_core::traffic::rail_crossing::{CRAWL, Corridor};
    let spec = sop_core::vehicle::profile(FourWheelClass::Garbage, None).unwrap();
    let truck = Car::from_profile(spec, 0., 0., 0.).unwrap();
    // In the vehicle's longitudinal and lateral coordinates at Národní.
    let (mut b, mut h, mut c) = inclining_road(truck, -0.038, -0.016);
    let id = h.body();
    let brake = |b: &mut Backend, h: &mut Hatch, c: &mut Car| {
        let tires = h.source_tire_targets(c, Default::default(), false).unwrap();
        h.update_after_contact(b, tires, c, &[]).unwrap();
        b.step();
        h.publish(b, 7, c).unwrap();
    };
    for _ in 0..240 {
        brake(&mut b, &mut h, &mut c);
    }
    let start = Corridor::new(&c);
    let rails = [
        [c.x + 4., c.y - 4.],
        [c.x + 4., c.y + 5.],
        [c.x + 8.5, c.y + 5.],
        [c.x + 8.5, c.y - 4.],
    ];
    let path = start.crossing([rails.as_slice()]).unwrap();
    let mut peak = 0_f64;
    let mut n = 0;
    for _ in 0..60 * 32 {
        let Some(pedal) = path.pedal(c.x, c.y, c.h) else {
            break;
        };
        let ctl = controls(&c, Some(Intent::Traffic(pedal))).unwrap();
        step(&mut b, &mut h, &mut c, ctl);
        peak = peak.max(c.speed());
        n += 1;
    }
    for _ in 0..180 {
        brake(&mut b, &mut h, &mut c);
    }
    let [run, side] = path.local(c.x, c.y);
    let end = path.distance();
    eprintln!(
        "Narodni rear exit {end:.3} m after {n} steps, actual {run:.3} m, drift {side:.3} m, peak {peak:.3} m/s, residual {:.4} m/s",
        c.speed()
    );
    assert_eq!(h.body(), id);
    assert!((14.9..15.1).contains(&end));
    assert!(run >= end && run < end + 0.35);
    assert!(peak < CRAWL + 0.2 && side.abs() < 0.2);
    assert!(c.braking && c.speed() < 0.04);
    assert!(c.external_motion.unwrap().wheel_contact.iter().all(|v| *v));
}
