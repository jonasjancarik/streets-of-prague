use super::*;
use crate::{
    city_identity::CityIds,
    network::{DriveBatch, RawStreetEdge},
    traffic::{
        ControllerInputs, ControllerLimits, ObstacleBuffer, SignalAhead, SignalProvider, SpawnKind,
        SpawnOutcome, SpawnSampler,
    },
};

fn graph(flag: &str) -> (DriveGraph, DriveBatch) {
    let mut g = DriveGraph::default();
    let mut edges:Vec<RawStreetEdge>=serde_json::from_value(serde_json::json!([
        {"id":"road","u":"a","v":"b","pts":[[0,0],[300,0]],"hw":"residential","width":6,"lanes":1,"oneway":true},
        {"id":"other","u":"i","v":"j","pts":[[0,5],[300,5]],"hw":"residential","width":6,"lanes":1,"oneway":true}
    ])).unwrap();
    edges[1].bridge = flag == "bridge";
    edges[1].tunnel = flag == "tunnel";
    let receipt = g.add_batch(edges).unwrap();
    (g, receipt)
}
fn taxi(g: &DriveGraph, edge: &str) -> Traffic {
    let mut traffic =
        Traffic::new(g, CityIds::new(g.budget(), 8).unwrap(), Default::default()).unwrap();
    traffic
        .prepare_controller(g, ControllerLimits::default())
        .unwrap();
    let sampler = SpawnSampler::new(
        g,
        vec![g.get(edge).unwrap().clone()],
        SpawnKind::Explicit("taxi".into()),
    )
    .unwrap();
    assert!(matches!(
        traffic
            .spawn(g, &sampler, &mut || 0.25, &mut |_, _, _| true, &mut |_| {
                true
            })
            .unwrap(),
        SpawnOutcome::Spawned(_)
    ));
    traffic
}
fn pickup(g: &DriveGraph, x: f64) -> Pickup<'_> {
    let stop = Stop::nearest(g, g.edges(), [x, 0.], 30., false)
        .unwrap()
        .unwrap();
    Pickup::new(g, stop, Default::default()).unwrap()
}

#[test]
fn same_level_stationary_taxi_across_lane_only() {
    for flag in ["ok", "bridge", "tunnel", "velocity", "speed", "height"] {
        let (mut g, receipt) = graph(flag);
        let mut t = taxi(&g, "other");
        let a = &mut t.agents[0];
        let x = a.vehicle.car.x;
        a.speed = if flag == "speed" { 0.5 } else { 0. };
        a.vehicle.car.vx = if flag == "velocity" { 0.5 } else { 0. };
        a.vehicle.car.vy = 0.;
        a.vehicle.support.height = Some(if flag == "height" { 3.01 } else { 3. });
        let booking = pickup(&g, x)
            .nearest_free(&t, Firm::Street, [x, 0.], Some(0.))
            .unwrap();
        assert_eq!(booking.is_some(), flag == "ok", "{flag}");
        if let Some(b) = booking {
            assert_eq!(b.pickup.edge().raw().id, "other");
            assert!(t.hire_taxi(&g, b, &mut || panic!("street refit")).unwrap());
        }
        drop(g.release(receipt).unwrap());
    }
}

#[test]
fn overturned_cab_is_unavailable_even_if_the_booking_predates_rollover() {
    let (mut g, batch) = graph("");
    let mut t = taxi(&g, "road");
    let p = pickup(&g, 125.);
    let b = p.nearest_free(&t, Firm::Street, [125.,0.], None).unwrap().unwrap();
    let id = b.id();
    // Staropramenná, R447. Reproduce the final roof contact as an input
    // to the eligibility test only. No path, position or controller edits.
    let roof = crate::driving::ExternalMotion {
        owner:1, sequence:4188, sleeping:false, up:-0.9944871851934671,
        wheel_count:4, wheel_contact:[false;4], suspension_length:[0.2;4],
        linear_velocity:[0.;3], angular_velocity:[0.;3],
        wheel_rotation:[1930.8810728379565,1948.7329358569204,1937.4484085299473,1934.652415432441],
        wheel_steering:[-0.004276594520561623,-0.004276594520561623,0.,0.],
    };
    t.agents[0].vehicle.car.external_motion=Some(roof);
    for firm in [Firm::Street,Firm::Zipp,Firm::Hopla] {
        assert!(p.nearest_free(&t,firm,[125.,0.],None).unwrap().is_none());
    }
    assert!(!t.hire_taxi(&g,b,&mut || panic!("rollover consumed route RNG")).unwrap());
    assert_eq!(t.agents()[0].vehicle.id(),id);
    assert_eq!(t.agents()[0].vehicle.car.external_motion,Some(roof));
    drop(p);
    drop(g.release(batch).unwrap());
}

#[test]
fn distant_replan_cannot_charge_at_the_obsolete_temporary_stop() {
    let (mut g, batch) = graph("");
    let mut t = taxi(&g, "road");
    let booking = pickup(&g, 125.).nearest_free(&t, Firm::Zipp, [125.,0.], None)
        .unwrap().unwrap();
    let id = booking.id();
    assert!(t.hire_taxi(&g, booking, &mut || 0.95).unwrap());
    let goal = [1000.,0.];
    assert!(t.route_taxi(&g, id, None, goal, &mut || 0.25).unwrap());
    let mut signals = |_: &crate::routing::Route, _, _, _|
        Ok(SignalAhead{distance:f64::INFINITY,held:false});
    let mut near = |_, _, _: &mut ObstacleBuffer| Ok(());
    let mut input = ControllerInputs {
        near:&mut near, parked_cars:None, external_cars:&[], emergencies:&[],
        signals:SignalProvider::Driver(&mut signals),
    };
    for _ in 0..2400 {
        assert!(t.update(&g,1./60.,&mut input,&mut ||0.25).unwrap().is_empty());
    }
    let a=&t.agents()[0];
    let (old,arrived)=a.taxi_approach().unwrap();
    assert!(old<2. && a.vehicle.car.speed()<0.5 && !arrived);
    let extension = g.add_batch(serde_json::from_value(serde_json::json!([
        {"id":"next","u":"b","v":"c","pts":[[300,0],[1030,0]],"hw":"residential","width":6,"lanes":1,"oneway":true}
    ])).unwrap()).unwrap();
    let stop=Stop::nearest(&g,g.edges(),goal,30.,false).unwrap().unwrap();
    assert!(t.route_taxi(&g,id,Some(stop),goal,&mut ||0.25).unwrap());
    let a=&t.agents()[0];
    assert_eq!(a.vehicle.id(),id);
    assert!(a.taxi_order().unwrap().final_stop);
    let (left,arrived)=a.taxi_approach().unwrap();
    assert!(left>690. && !arrived);
    drop(t);
    drop(g.release(extension).unwrap());
    drop(g.release(batch).unwrap());
}

#[test]
fn booking_brakes_at_pickup_routes_and_releases_same_traffic_car() {
    let (mut g, batch) = graph("");
    for firm in [Firm::Street, Firm::Zipp, Firm::Hopla] {
        let mut t = taxi(&g, "road");
        let x = 125.;
        let p = pickup(&g, x);
        let book = || p.nearest_free(&t, firm, [x, 0.], None).unwrap().unwrap();
        let mut foreign = taxi(&g, "road");
        assert!(foreign.hire_taxi(&g, book(), &mut || panic!()).is_err());
        let b = book();
        let id = b.id();
        let mut rolls = 0;
        assert!(
            t.hire_taxi(&g, b, &mut || {
                rolls += 1;
                0.95
            })
            .unwrap()
        );
        assert_eq!(rolls, usize::from(firm.app()));
        assert!(t.agents()[0].hired());
        assert!(p.nearest_free(&t, firm, [x, 0.], None).unwrap().is_none());
        let mut queries = 0;
        let mut signals = |_: &crate::routing::Route, _, _, app| {
            assert_eq!(app, firm.app());
            queries += 1;
            Ok(SignalAhead {
                distance: f64::INFINITY,
                held: false,
            })
        };
        let mut near = |_, _, _: &mut ObstacleBuffer| Ok(());
        let mut input = ControllerInputs {
            near: &mut near,
            parked_cars: None,
            external_cars: &[],
            emergencies: &[],
            signals: SignalProvider::Driver(&mut signals),
        };
        for _ in 0..900 {
            assert!(
                t.update(&g, 1. / 60., &mut input, &mut || 0.25)
                    .unwrap()
                    .is_empty()
            );
        }
        assert_eq!(queries, 900);
        let a = &t.agents()[0];
        assert_eq!(a.vehicle.id(), id);
        assert!(a.vehicle.car.braking && a.speed < 0.5);
        assert!((a.vehicle.car.x - x).abs() < 2.);
        assert!(
            t.route_taxi(&g, id, None, [1000., 0.], &mut || panic!())
                .unwrap()
        );
        let order = t.agents()[0].taxi_order().unwrap();
        assert!(!order.final_stop);
        assert_eq!(order.stop.station(), 298.);
        t.cancel_taxi(&g, id, &mut || 0.25).unwrap();
        assert!(t.agents()[0].route().plan().is_none());
        assert!(!t.agents()[0].hired() && t.agents()[0].taxi_order().is_none());
        assert!(t.cancel_taxi(&g, id, &mut || panic!()).is_err());
    }
    drop(g.release(batch).unwrap());
}

#[test]
fn firm_ranges_weighted_refit_and_fares() {
    let (mut g, batch) = graph("");
    let t = taxi(&g, "road");
    let p = pickup(&g, 200.);
    assert!(
        p.nearest_free(&t, Firm::Street, [200., 0.], None)
            .unwrap()
            .is_none()
    );
    assert!(
        p.nearest_free(&t, Firm::Zipp, [200., 0.], None)
            .unwrap()
            .is_some()
    );
    let id = t.agents()[0].vehicle().id();
    let booked = p.spawned(&t, Firm::Hopla, id, [200., 0.], None).unwrap().unwrap();
    assert_eq!(booked.id(), id);
    assert_eq!(booked.firm(), Firm::Hopla);
    assert!(p.spawned(&t, Firm::Street, id, [200., 0.], None).is_err());
    for i in 0..1100 {
        assert!(app_profile(&mut || f64::from(i) / 1100.).unwrap().valid());
    }
    assert_eq!(Firm::Street.fare(0.).unwrap(), 60);
    assert_eq!(Firm::Street.fare(625.).unwrap(), 85);
    assert_eq!(Firm::Zipp.fare(1000.).unwrap(), 70);
    assert_eq!(Firm::Hopla.fare(1000.).unwrap(), 65);
    assert!(Firm::Hopla.fare(f64::NAN).is_err());
    drop(p);
    drop(g.release(batch).unwrap());
}
