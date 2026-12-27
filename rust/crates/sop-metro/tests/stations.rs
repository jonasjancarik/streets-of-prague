use glam::{Vec2, Vec3};
use sop_metro::{desc, layout::*, route, solid};

/// Walks the player's body along a path; where it got stuck, if it did.
fn follow(s: &Station, nav: &route::Nav, f: &route::Field, from: Vec3) -> Result<(), String> {
    let start = nav.near(from).map(|i| nav.cells[i as usize]).ok_or(format!("nobody can stand at {from:.1}"))?;
    let path = nav.path(s, f, start).ok_or(format!("no way from {start:.1}"))?;
    let mut p = start;
    let mut aside = 0;
    for (i, q) in path.iter().enumerate() {
        let (mut best, mut idle) = (f32::MAX, 0);
        loop {
            let d = q.truncate() - p.truncate();
            if d.length() < 0.01 {
                break;
            }
            s.walk(&mut p, d.clamp_length_max(0.1), &[], &[]);
            let left = q.truncate().distance(p.truncate());
            if left < best - 0.001 { (best, idle) = (left, 0) } else { idle += 1 }
            // The body's outline has eight corners; a step aside of a hand's width
            // round a corner is no obstacle.
            if idle > 20 && left < 0.5 && aside < 5 && s.stands(*q) {
                aside += 1;
                p = *q;
                break;
            }
            if idle > 20 {
                let next = s.settle(p + (d.normalize_or_zero() * 0.05).extend(0.));
                return Err(format!("stopped at {p:.2} on the way to {q:.2}, {i} of {}; {}", path.len(), s.why(next)));
            }
        }
    }
    Ok(())
}
#[test]
fn every_entrance_reaches_every_platform_and_back() {
    let work = |d: &desc::Desc| {
        let mut bad = Vec::new();
        let (mut trips, mut lifts_only) = (0, 0);
        let s = Station::new(d);
        let nav = route::Nav::new(&s);
        for (h, hall) in s.halls.iter().enumerate() {
            for side in [-1, 1] {
                let platform = hall.point(hall.length * 0.2, hall.lane(side), hall.floor(side));
                let (track, by_lift) = (nav.track(&s, h, side, false), nav.track(&s, h, side, true));
                for (e, exit) in s.exits.iter().enumerate() {
                    let who = format!("{} {} {} ↔ {}{side:+}", d.id, d.name, exit.name, hall.desc.line);
                    let at = nav.best(&track, &s.doorway(e));
                    // The description itself says whether a way without a lift exists.
                    if exit.lift.is_some() || s.towards(Goal::Track(h, side), false)[exit.node].0 == f32::MAX {
                        let says = s.towards(Goal::Track(h, side), true)[exit.node].0 < f32::MAX;
                        if says && nav.seconds(&by_lift, exit.threshold()).is_infinite() { bad.push(format!("{who}: not even by lift")) } else { lifts_only += 1 }
                        continue;
                    }
                    trips += 1;
                    if let Err(x) = follow(&s, &nav, &track, at) {
                        bad.push(format!("{who} in: {x}"));
                    }
                    // Some stairs to the street only lead in.
                    let mouths = hall.mouths.iter().filter(|m| hall.island || hall.side(m.1.y) == side);
                    let out = s.towards(Goal::Exit(e), false);
                    if mouths.into_iter().all(|m| out[m.0].0 == f32::MAX) {
                        continue;
                    }
                    if let Err(x) = follow(&s, &nav, &nav.exit(&s, e, false), platform) {
                        bad.push(format!("{who} out: {x}"));
                    }
                }
            }
        }
        (bad, trips, lifts_only, nav.cells.len())
    };
    let all = &desc::network().stations;
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|t| {
        for _ in 0..6 {
            t.spawn(|| while let Some(d) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let r = work(d);
                done.lock().unwrap().push(r);
            });
        }
    });
    let done = done.into_inner().unwrap();
    let mut bad: Vec<_> = done.iter().flat_map(|r| r.0.clone()).collect();
    bad.sort();
    println!("{} trips, {} by lift only, {} bad, up to {} cells", done.iter().map(|r| r.1).sum::<i32>(), done.iter().map(|r| r.2).sum::<i32>(), bad.len(), done.iter().map(|r| r.3).max().unwrap());
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}
#[test]
fn walkers_never_reach_the_tracks() {
    for d in &desc::network().stations {
        let s = Station::new(d);
        for h in &s.halls {
            for side in [-1i8, 1] {
                for u in [-0.3, 0.1, 0.4] {
                    let mut p = s.settle(h.point(u * h.length, h.lane(side), h.floor(side)));
                    let out = h.dir.perp() * h.out(side);
                    s.walk(&mut p, out * 9., &[], &[]);
                    let v = h.local(p.truncate()).y;
                    let edge = h.deck(side).0;
                    assert!((edge - v) * h.out(side) > 0., "{} {}: {v} beyond {edge}", d.name, h.desc.line);
                }
            }
        }
    }
}
#[test]
fn walls_are_closed() {
    // From where people stand, no ray leaves the station except where it should.
    for d in &desc::network().stations {
        let s = Station::new(d);
        for w in &s.walks {
            let mid = w.plan.iter().sum::<Vec2>() / w.plan.len() as f32;
            let o = mid.extend(w.at(mid) + 1.6);
            if !s.inside(o) {
                continue;
            }
            for i in 0..24 {
                let a = Vec2::from_angle(i as f32 * 0.26);
                let r = a.extend(((i * 7) % 5) as f32 * 0.2 - 0.4).normalize();
                let far = s.sight(o, r, 400.);
                assert!(far < 399., "{} open at {o} towards {r}", d.name);
            }
        }
        let faces: usize = s.solids.iter().enumerate().map(|(i, x)| x.faces.iter().map(|f| solid::exposed(&s.solids, i, f, |_| false).len()).sum::<usize>()).sum();
        assert!(faces > 50 && faces < 20_000, "{} {faces}", d.name);
    }
}
#[test]
fn signs_lead_where_they_say() {
    for d in &desc::network().stations {
        let s = Station::new(d);
        assert!(s.signs.iter().any(|x| x.leads.is_some()), "{} has no direction signs", d.name);
        for sign in &s.signs {
            for r in &sign.rows {
                assert!(!r.text.trim().is_empty(), "{}", d.name);
            }
            let Some((from, to)) = sign.leads else { continue };
            for (g, goal) in s.exits.iter().enumerate().map(|(i, e)| (e.name.clone(), Goal::Exit(i))) {
                if from != to && sign.rows.iter().any(|r| r.mark.as_ref().is_some_and(|m| m.0 == g)) && s.exits.iter().filter(|e| e.name == g).count() == 1 {
                    assert_eq!(s.towards(goal, false)[from].1, to, "{}: sign to {g}", d.name);
                }
            }
        }
    }
}
