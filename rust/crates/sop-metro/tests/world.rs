use glam::{Vec2, Vec3, vec3};
use sop_metro::{desc, layout::EDGE, text::Atlas, things, world::*};
use std::sync::Arc;

fn line() -> Vec<Line> {
    // Seconds as the timetable has them, near enough.
    vec![Line { letter: "A".into(), stops: ["Muzeum", "Náměstí Míru", "Jiřího z Poděbrad"].iter().enumerate().map(|(i, n)| (n.to_string(), i as f64 * 100.)).collect(), per_hour: 24. }]
}
fn world(id: &str) -> World {
    let atlas = Arc::new(Atlas::new());
    let place = Arc::new(Place::load(desc::by_id(id).unwrap(), &atlas, &|_, _| None));
    World::new(place, line(), atlas, 28_800.)
}
fn wait(w: &mut World, i: usize, f: impl Fn(&Train) -> bool) {
    for _ in 0..60 * 600 {
        if f(&w.trains[i]) { return }
        w.tick(1. / 60., Vec2::ZERO);
    }
    panic!("the train never came: {:?}", w.trains[i]);
}
/// Towards a place in the train's frame, for a while.
fn go(w: &mut World, i: usize, to: Vec3, seconds: f32) {
    for _ in 0..(seconds * 60.) as i32 {
        let Some(f) = w.frame(i) else { return };
        let d = (f.out(to) - w.p).truncate();
        if d.length() < 0.05 { return }
        w.tick(1. / 60., d.normalize() * d.length().mul_add(8., 0.).min(1.6));
    }
}
#[test]
fn from_platform_to_platform() {
    let mut w = world("U476");
    let i = w.trains.iter().position(|t| t.way.is_some_and(|w| w.forward)).unwrap();
    let door = things::Type::Rebuilt.doors()[1];
    // Wait beside a door that is still shut: nobody gets into a moving train.
    let h = w.place.s.halls[w.trains[i].hall].clone();
    let side = w.trains[i].side;
    w.p = h.point(0., h.lane(side), h.floor(side));
    wait(&mut w, i, |t| matches!(t.phase, Phase::Coming(d) if d < 30.));
    for _ in 0..90 {
        w.tick(1. / 60., h.dir.perp() * h.out(side) * 2.);
    }
    assert_eq!(w.aboard, None, "got into a moving train");
    wait(&mut w, i, |t| t.doors > 0.9);
    let y = w.frame(i).unwrap().own(w.p).y.signum();
    go(&mut w, i, vec3(door, y * 2.2, 0.), 8.);
    go(&mut w, i, vec3(door, 0., 0.), 6.);
    assert_eq!(w.aboard, Some(i), "at {:?}", w.frame(i).map(|f| f.own(w.p)));
    let seat = w.frame(i).unwrap().own(w.p);
    let (mut clock, start) = (0., w.time);
    let mut rode = false;
    for _ in 0..60 * 200 {
        // Loading runs in real time, this loop does not.
        while w.ride.as_ref().is_some_and(|r| r.t > r.total - 1.) && w.ahead().is_none() { std::thread::sleep(std::time::Duration::from_millis(5)) }
        clock += w.tick(1. / 60., Vec2::ZERO);
        if let Some(r) = &w.ride {
            rode = true;
            assert!((w.p - seat).truncate().length() < 0.02, "slid to {}", w.p);
            assert_eq!(r.to, 2);
        }
        if rode && w.ride.is_none() { break }
    }
    assert!(rode && w.ride.is_none());
    assert_eq!(w.place.s.desc.name, "Jiřího z Poděbrad");
    let i = w.aboard.expect("still aboard");
    assert!((w.frame(i).unwrap().own(w.p) - seat).length() < 0.05);
    wait(&mut w, i, |t| t.doors > 0.9);
    let spent = w.time - start + clock;
    assert!((85. ..150.).contains(&spent), "the timetable says 100 s, it took {spent}");
    // Out through the doors that opened.
    let l = w.frame(i).unwrap().own(w.p);
    let h = &w.place.s.halls[w.trains[i].hall];
    let out = w.frame(i).unwrap().own(h.point(h.local(w.p.truncate()).x, h.lane(w.trains[i].side), h.floor(w.trains[i].side))).y;
    go(&mut w, i, vec3(l.x, out, 0.), 8.);
    assert_eq!(w.aboard, None);
    assert!(w.place.s.stands(w.p), "stands beside the train at {}", w.p);
}
#[test]
fn the_same_seconds_when_skipped() {
    for skip in [false, true] {
        let mut w = world("U476");
        w.restore(&Saved { station: "U476".into(), p: [0.; 3], yaw: 0., seat: [1., 0.], ride: Some(Ride { way: Way { line: 0, forward: true }, from: 1, to: 2, t: 0., total: 30., gone: 0. }) });
        let start = w.time;
        let mut sum = 0.;
        // Loading must not count.
        while w.ahead().is_none() { std::thread::sleep(std::time::Duration::from_millis(5)) }
        if skip { sum += w.skip() }
        while w.ride.is_some() { sum += w.tick(1. / 60., Vec2::ZERO) }
        let all = sum + w.time - start;
        assert!((all - (100. - 47.)).abs() < 14., "skip {skip}: {all}");
    }
}
#[test]
fn people_come_wait_and_go() {
    let mut w = world("U476");
    assert!(w.guests() > 10);
    let (mut most, mut least) = (0, usize::MAX);
    let start = std::time::Instant::now();
    for _ in 0..60 * 240 {
        w.tick(1. / 60., Vec2::ZERO);
        most = most.max(w.guests());
        least = least.min(w.guests());
    }
    println!("{least}..{most} people, {:.3} ms a step", start.elapsed().as_secs_f32() * 1000. / (60. * 240.));
    assert!(least > 3 && most <= sop_metro::draw::PEOPLE);
}
#[test]
fn lifts_carry_from_floor_to_floor() {
    let mut n = 0;
    for id in ["U78", "U190", "U209", "U476", "U1040"] {
        let mut w = world(id);
        for k in 0..w.place.s.lifts.len() {
            let l = w.place.s.lifts[k].clone();
            for from in [0, 1] {
                let front = (l.at + l.door(from) * 1.75).extend(l.z[from]);
                w.p = w.place.s.settle(front);
                if w.p.distance(front) > 0.8 { continue }
                let toward = |w: &World, q: Vec2| (q - w.p.truncate()).clamp_length_max(0.3) * 4.;
                println!("{id} lift {k} from {from}: at {:?} z {:?} faces {:?}, start {}", l.at, l.z, l.face, w.p);
                for step in 0..60 * 90 {
                    if step % 240 == 0 && step < 2400 { println!("  {:.1} s {}", step as f32 / 60., w.p) }
                    let v = toward(&w, l.at);
                    w.tick(1. / 60., v);
                    if (w.p.z - l.z[1 - from]).abs() < 0.02 { break }
                }
                assert!((w.p.z - l.z[1 - from]).abs() < 0.05, "{id} lift {k} from {from}: {}", w.p);
                let out = l.at + l.door(1 - from) * 1.9;
                for _ in 0..60 * 8 {
                    let v = toward(&w, out);
                    w.tick(1. / 60., v);
                }
                assert!(w.p.truncate().distance(out) < 0.5, "{id} lift {k} from {from}, left in the cabin at {} for {out}", w.p);
                n += 1;
            }
        }
    }
    assert!(n >= 6, "{n} rides");
}
#[test]
fn a_saved_place_survives() {
    let mut w = world("U476");
    w.enter(0);
    let s: Saved = serde_json::from_str(&serde_json::to_string(&w.save()).unwrap()).unwrap();
    let p = w.p;
    w.restore(&s);
    assert!(w.p.distance(p) < 0.05);
    w.restore(&Saved { p: [1e4, f32::NAN, 3.], ..s });
    assert!(w.place.s.stands(w.p));
    assert!(EDGE > 0.);
}

#[test]
fn feet_stand_on_the_steps() {
    use sop_metro::layout::LaneKind;
    let w = world("U476");
    let s = &w.place.s;
    for i in &s.inclines {
        for lane in &i.lanes {
            for j in 1..200 {
                let x = i.run() * j as f32 / 200.;
                let p = i.point(x, lane.v);
                let over = s.tread(p, 12.3).expect("a step") - p.z;
                let rise = (i.b.z - i.a.z) / i.steps as f32;
                match lane.kind {
                    LaneKind::Stairs => {
                        assert!((-0.001..=rise + 0.001).contains(&over), "{over} at {x}");
                        assert!((over - s.lift(p, 12.3)).abs() < rise + 0.001);
                    }
                    LaneKind::Moving(_) => assert!(over.abs() < 0.45 && over == s.lift(p, 12.3), "{over} at {x}"),
                }
            }
        }
    }
}
