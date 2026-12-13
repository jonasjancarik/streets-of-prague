// Test the admission decision against the real, continuously present
// controller and then against a cold Source owner on the identical approach.
use super::super::super::{driver::parking::reachable, owned::Controller};
use super::{Controls, fixture};
use sop_core::{
    city_identity::CityIds,
    driving::Car,
    network::DriveGraph,
    play::Ground,
    presentation::car_transform,
    support::Support,
    traffic::{ParkedCar, source_constructor_profile},
    vehicle::FourWheelClass,
};
struct Road;
impl Ground for Road {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}

fn approach(y: f64, heading: f64, preload: bool) -> (Option<u64>, Option<u64>) {
    let (mut backend, mut driver, mut car) = fixture();
    let graph = DriveGraph::default();
    let ids = CityIds::new_with_parked_pool(graph.budget(), 1, 1, 1).unwrap();
    let pool = ids.parked_pool().unwrap();
    let (p, paint) = source_constructor_profile(FourWheelClass::Hatch, &mut || 0.5).unwrap();
    let mut support = Support::default();
    support.track(&Road, 0., 0.);
    let parked = Car::from_profile(p, 14., y, heading).unwrap();
    let mut capacity = pool.reserve_capacity(1).unwrap();
    let mut cold = Some(
        ParkedCar::from_prepared(&pool, &mut capacity, parked, support.clone(), paint).unwrap(),
    );
    let mut active = None;
    let mut admitted = None;
    for tick in 0..240 {
        if let Some(p) = &cold {
            let needed = reachable(&car, &support, p.car(), p.support(), &Road);
            if preload || needed {
                let proof = p.prepare_activation(graph.budget()).unwrap();
                let v = cold
                    .take()
                    .unwrap()
                    .activate(proof)
                    .unwrap_or_else(|_| panic!("activate"));
                let matrix = car_transform(&v.car, &v.support, &Road)
                    .unwrap()
                    .render_matrix_f64()
                    .to_cols_array_2d();
                let mut controller =
                    Controller::insert_source_parked(&mut backend, &v, matrix, 7, tick).unwrap();
                controller.prepare_queries(&mut backend).unwrap();
                active = Some((controller, v));
                admitted = Some(tick);
            }
        }
        let ctl = Controls {
            throttle: 0.9,
            ..Default::default()
        };
        let tires = driver
            .source_tire_targets(&car, Default::default(), true)
            .unwrap();
        driver.update(&mut backend, Some(ctl), tires, &car).unwrap();
        if let Some((c, v)) = &mut active {
            let tires = c.tire_targets(&v.car, Default::default(), false).unwrap();
            c.update(&mut backend, None, tires, &v.car, &[]).unwrap();
        }
        backend.step();
        driver.publish(&backend, 7, &mut car).unwrap();
        if let Some((c, v)) = &mut active {
            c.publish(&backend, 7, &mut v.car).unwrap();
            if v.car.speed() > 0.05 {
                assert!(
                    backend
                        .world
                        .narrow_phase
                        .contact_pair(driver.collider(), c.collider())
                        .is_some()
                );
                return (admitted, Some(tick));
            }
        }
    }
    assert!(car.x > 18.);
    (admitted, None)
}

#[test]
fn powered_approach_admits_before_the_same_rapier_impact_and_clears_the_next_lane() {
    for h in [0., 0.6, std::f64::consts::FRAC_PI_2] {
        let (_, baseline) = approach(0., h, true);
        let (admit, hit) = approach(0., h, false);
        assert!(admit.unwrap() > 0 && admit.unwrap() < baseline.unwrap());
        assert_eq!(hit, baseline);
    }
    assert_eq!(approach(4., 0., true).1, None);
    assert_eq!(approach(4., 0., false), (None, None));
}
