//! Which links of the description nobody can walk: `broken [U476 …]`.
use sop_metro::{desc, layout::*, route};
fn main() {
    let only: Vec<String> = std::env::args().skip(1).collect();
    for d in desc::network().stations.iter().filter(|d| only.is_empty() || only.contains(&d.id)) {
        let s = Station::new(d);
        let nav = route::Nav::new(&s);
        let all = |i: usize| s.exits.iter().position(|e| e.node == i).map_or(vec![s.places[i]], |e| s.doorway(e));
        let place = |i: usize| all(i)[0];
        for (a, ways) in s.ways.iter().enumerate() {
            for w in ways.iter() {
                let f = nav.field(all(w.to), true);
                let t = nav.seconds(&f, nav.best(&f, &all(a)));
                if t > w.cost * 2.5 + 25. {
                    println!("{} {} {}→{} {:?} {:.1} → {:.1}: {t:.0} s", d.id, d.name, d.nodes[a].id.trim_start_matches(&d.id), d.nodes[w.to].id.trim_start_matches(&d.id), w.kind, place(a), place(w.to));
                    // Where the straight way first fails.
                    let (p, q) = (place(a), place(w.to));
                    let (p, q) = match w.kind { WayKind::Slope(i, up) => { let i = &s.inclines[i]; println!("    slope {:.1} – {:.1} half {:.1}", i.a, i.b, i.half); if up { (i.a, i.b) } else { (i.b, i.a) } }, _ => (p, q) };
                    let n = (p.distance(q) / 0.3) as i32;
                    let mut said = 0;
                    for k in 0..=n {
                        let r = p.lerp(q, k as f32 / n.max(1) as f32);
                        let r = s.floor(r.truncate(), r.z).map_or(r, |z| r.truncate().extend(z));
                        if !s.fits(r, 0.) && said < 2 { said += 1; println!("    {r:.1}: {}", s.why(r)); }
                    }
                }
            }
        }
        for h in &s.halls {
            for &(node, q) in &h.mouths {
                for side in [-1i8, 1] {
                    if !h.island && h.side(q.y) != side { continue; }
                    let p = h.point(q.x.clamp(-h.length * 0.5 + 5., h.length * 0.5 - 5.), h.lane(side), h.floor(side));
                    let t = nav.seconds(&nav.field([p], true), s.places[node]);
                    if t > 60. { println!("{} {} mouth {} {:.1} → {}{side:+} {p:.1}: {t:.0} s", d.id, d.name, d.nodes[node].id.trim_start_matches(&d.id), s.places[node], h.desc.line); }
                }
            }
        }
    }
}
