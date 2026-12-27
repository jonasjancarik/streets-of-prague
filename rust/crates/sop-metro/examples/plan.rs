//! Plan and long section of stations as SVG: `plan <dir> [U476 …]`.
use sop_metro::{desc, layout::*};
use std::fmt::Write;
fn main() {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().unwrap_or("../docs/evidence/metro/plans".into()));
    std::fs::create_dir_all(&dir).unwrap();
    let only: Vec<String> = args.collect();
    for d in desc::network().stations.iter().filter(|d| only.is_empty() || only.contains(&d.id)) {
        let s = Station::new(d);
        let main = s.halls[0].dir;
        let mut out = String::new();
        let (mut lo, mut hi) = (glam::Vec2::splat(1e9), glam::Vec2::splat(-1e9));
        for w in s.walks.iter().flat_map(|w| &w.plan) {
            let q = glam::vec2(w.dot(main), -w.dot(main.perp()));
            lo = lo.min(q);
            hi = hi.max(q);
        }
        lo -= 8.;
        hi += 8.;
        let plan = |p: glam::Vec2| format!("{:.2},{:.2}", p.dot(main) - lo.x, -p.dot(main.perp()) - lo.y);
        let depth = s.places.iter().map(|p| p.z).fold(0., f32::min);
        let base = hi.y - lo.y + 12.;
        let mut walks: Vec<&Walk> = s.walks.iter().collect();
        walks.sort_by(|a, b| a.at(a.plan[0]).total_cmp(&b.at(b.plan[0])));
        for w in walks {
            let z = w.at(w.plan[0]);
            let hue = 220. - 180. * (z / depth.min(-1.)).clamp(0., 1.);
            let pts: Vec<_> = w.plan.iter().map(|p| plan(*p)).collect();
            let _ = write!(out, "<polygon points='{}' fill='hsl({hue},45%,{}%)' stroke='#333' stroke-width='.12' fill-opacity='.75'/>", pts.join(" "), if w.incline.is_some() { 45 } else { 72 });
            let pts: Vec<_> = w.plan.iter().map(|p| format!("{:.2},{:.2}", p.dot(main) - lo.x, base - w.at(*p))).collect();
            let _ = write!(out, "<polygon points='{}' fill='none' stroke='hsl({hue},60%,35%)' stroke-width='.35'/>", pts.join(" "));
        }
        for b in &s.barriers {
            let (a, b) = (plan(b.a.truncate()), plan(b.b.truncate()));
            let _ = write!(out, "<polyline points='{a} {b}' stroke='#c22' stroke-width='.12' fill='none'/>");
        }
        for (p, n) in s.places.iter().zip(&s.desc.nodes) {
            if n.kind != desc::Kind::Edge {
                let q = plan(p.truncate());
                let (x, y) = q.split_once(',').unwrap();
                let _ = write!(out, "<circle cx='{x}' cy='{y}' r='.5'/><text x='{x}' y='{y}' font-size='2.2'>{} {} {:.1}</text>", n.id.trim_start_matches(&d.id), n.name, p.z);
            }
        }
        for i in &s.inclines {
            for l in &i.lanes {
                let up = l.kind != LaneKind::Moving(-1);
                let (a, b) = (i.point(0.3, l.v), i.point(i.run() - 0.3, l.v));
                let (a, b) = if up { (a, b) } else { (b, a) };
                let _ = write!(out, "<line x1='{0}' y1='{1}' x2='{2}' y2='{3}' stroke='{4}' stroke-width='.25' marker-end='url(#m)'/>", plan(a.truncate()).split_once(',').unwrap().0, plan(a.truncate()).split_once(',').unwrap().1, plan(b.truncate()).split_once(',').unwrap().0, plan(b.truncate()).split_once(',').unwrap().1, if l.kind == LaneKind::Stairs { "#777" } else { "#06c" });
            }
        }
        let size = [hi.x - lo.x, base - depth + 6.];
        std::fs::write(dir.join(format!("{}.svg", d.id)), format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {} {}' width='1400' font-family='sans-serif'><defs><marker id='m' orient='auto' markerWidth='6' markerHeight='6' refX='5' refY='3'><path d='M0 0L6 3L0 6z' fill='#06c'/></marker></defs><rect width='100%' height='100%' fill='#fff'/><text x='2' y='5' font-size='4'>{} {}</text>{out}</svg>", size[0], size[1], d.id, d.name)).unwrap();
    }
}
