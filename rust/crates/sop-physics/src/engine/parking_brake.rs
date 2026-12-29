// The west side of Slánská drops seven metres in a hundred. Cars from
// the parking row reached the tracks in reverse before the tram arrived.
use super::*;

fn hill(grade: f64, cross: f64) -> (Backend, Hatch, Car) {
    let mut b = Backend::new();
    let c = Car::new(0., 0., 0.);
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
