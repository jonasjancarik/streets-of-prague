//! The stairs in the street: open at the front, closed on the other sides.
use sop_metro::{desc::{self, Look}, entrance::{aside, mouth}, layout::Station};

#[test]
fn walls_stop_walkers_and_the_open_end_lets_them_in() {
    for id in ["U476", "U1072"] {
        let s = Station::new(desc::by_id(id).unwrap());
        for e in s.exits.iter().filter(|e| e.opening.len() > 2) {
            let [top, size] = mouth(e);
            let (long, half) = (top.w, size.z);
            let at = |x: f32, y: f32| e.at.truncate() + e.dir * x + e.dir.perp() * y;
            for x in [1.5, 0.5, 0.1, -0.3] { assert_eq!(aside(e, at(x, 0.)), None, "{} is open at {x}", e.name); }
            // Small steps against each wall never get through.
            for (from, step) in [((-long * 0.5, half + 1.5), (0., -0.08)), ((-long * 0.5, -half - 1.5), (0., 0.08)), ((-long - 1.5, 0.), (0.08, 0.))] {
                let mut q = from;
                for _ in 0..120 {
                    q = (q.0 + step.0, q.1 + step.1);
                    if let Some(p) = aside(e, at(q.0, q.1)) {
                        let d = p - e.at.truncate();
                        q = (d.dot(e.dir), d.dot(e.dir.perp()));
                    }
                }
                assert!(q.0 < -long || q.1.abs() > half, "{}: through the wall to {q:?}", e.name);
            }
        }
    }
}
#[test]
fn every_open_entrance_of_the_two_stations_has_its_own_look() {
    for id in ["U476", "U1072"] {
        let s = Station::new(desc::by_id(id).unwrap());
        assert!(s.exits.iter().any(|e| e.opening.len() > 2));
        for e in s.exits.iter().filter(|e| e.opening.len() > 2) { assert_ne!(e.look, Look::Plain, "{id} {}", e.name); }
    }
}
