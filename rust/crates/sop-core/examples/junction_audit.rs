//! cargo run --release -p sop-core --example junction_audit -- MAP
//! Read-only check of the lane connections in a tiled survey. These are
//! geometrically possible neighbours, before route preferences and bans.
use serde::Deserialize;
use sop_core::network::{DriveGraph, PathPoint, Polyline, RawStreetEdge, junction_curve, junction_extent, turn_of};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Deserialize)]
struct Index {
    tiles: Vec<[i32; 4]>,
}

#[derive(Deserialize)]
struct Tile {
    #[serde(default)]
    drive: Vec<RawStreetEdge>,
}

struct Lane {
    from: String,
    to: String,
    path: Polyline,
}

#[derive(Default, Debug)]
struct Count {
    sampled: usize,
    sharp: usize,
    shifted: usize,
    offset: usize,
    forward: usize,
    reversed_entry: usize,
    reversed_exit: usize,
    gentle: usize,
    gentle_reversed: usize,
    largest_step_deg: f64,
}

impl Count {
    fn check(&mut self, a: PathPoint, b: PathPoint, from: &str, to: &str) {
        self.sampled += 1;
        let turn = turn_of(a.ang, b.ang).abs();
        if turn > 2.4 {
            self.sharp += 1;
            return;
        }
        // Exclude offset links that would require driving backwards
        // even on the straight chord. Report those separately from a
        // curve folding on an otherwise forward connection.
        let (x, y) = (b.x - a.x, b.y - a.y);
        let forward = |h: f64| x * h.cos() + y * h.sin() > 0.;
        if !forward(a.ang) || !forward(b.ang) {
            self.offset += 1;
            return;
        }
        self.forward += 1;
        let curve = junction_curve(a, b).unwrap();
        let p = curve.pts();
        let heading = |i: usize| (p[i + 1][1] - p[i][1]).atan2(p[i + 1][0] - p[i][0]);
        let entry = turn_of(a.ang, heading(0)).abs();
        let exit = turn_of(heading(p.len() - 2), b.ang).abs();
        self.reversed_entry += usize::from(entry.cos() < 0.);
        self.reversed_exit += usize::from(exit.cos() < 0.);
        if turn < 0.6 {
            self.gentle += 1;
            let worst = entry.max(exit);
            self.largest_step_deg = self.largest_step_deg.max(worst.to_degrees());
            if worst.cos() < 0. {
                if self.gentle_reversed < 5 {
                    println!("{from} -> {to} turn {:.2}°, discontinuity {:.2}°", turn.to_degrees(), worst.to_degrees());
                }
                self.gentle_reversed += 1;
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = PathBuf::from(std::env::args_os().nth(1).expect("map directory"));
    let index: Index = serde_json::from_slice(&fs::read(dir.join("index.json"))?)?;
    let mut lanes = BTreeMap::new();
    for [x, y, _, _] in &index.tiles {
        let path = dir.join(format!("tiles/{x}_{y}.json"));
        let tile: Tile = serde_json::from_slice(&fs::read(&path)?)
            .unwrap_or_else(|e| panic!("{} {e}", path.display()));
        if tile.drive.is_empty() {
            continue;
        }
        let mut graph = DriveGraph::default();
        let _owned = graph.add_batch(tile.drive)
            .unwrap_or_else(|e| panic!("{} {e:?}", path.display()));
        for e in graph.edges() {
            let r = e.raw();
            lanes.entry(r.id.clone()).or_insert_with(|| Lane {
                from: r.u.clone(), to: r.v.clone(), path: e.path().clone(),
            });
        }
    }
    let mut outgoing = BTreeMap::<_, Vec<_>>::new();
    for (id, edge) in &lanes {
        outgoing.entry(&edge.from).or_default().push((id, edge));
    }
    println!("{} tiles, {} distinct lanes", index.tiles.len(), lanes.len());
    let mut counts = [Count::default(), Count::default()];
    for (id, e) in &lanes {
        let Some(next) = outgoing.get(&e.to) else { continue };
        for &(name, f) in next {
            if f.to == e.from {
                continue;
            }
            for (cap, count) in [7_f64, 11.].into_iter().zip(&mut counts) {
                let trim = cap.min(e.path.length() / 3.).min(f.path.length() / 3.);
                let (end, start) = junction_extent(&e.path, &f.path, trim, 0.);
                count.shifted += usize::from(end < e.path.length() - trim || start > trim);
                count.check(e.path.at(end), f.path.at(start), id, name);
            }
        }
    }
    for (label, count) in ["regular", "main"].into_iter().zip(&counts) {
        println!("{label} {count:?}");
    }
    Ok(())
}
