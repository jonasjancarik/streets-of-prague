//! cargo run --release -p sop-core --example junction_audit -- MAP [--offsets]
//! With --offsets, write to stdout one JSON row per connector for which even the
//! straight segment would start or end pointing back along a lane. Counts then go to stderr.
//! Read-only check of the lane connections in a tiled survey. These are
//! geometrically possible neighbours, before route preferences and bans.
use serde::Deserialize;
use sop_core::network::{
    DriveGraph, GraphBudget, GraphLimits, PathPoint, RawStreetEdge,
    junction_curve, junction_extent, junction_stations, junction_trim, turn_of,
};
use std::io::{self, Write};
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

#[derive(Default, Debug)]
struct Count {
    sampled: usize,
    sharp: usize,
    shifted: usize,
    split: usize,
    offset: usize,
    forward: usize,
    reversed_entry: usize,
    reversed_exit: usize,
    gentle: usize,
    gentle_reversed: usize,
    largest_step_deg: f64,
}

impl Count {
    fn check(&mut self, a: PathPoint, b: PathPoint, from: &str, to: &str, offsets: Option<f64>) {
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
            if let Some(cap) = offsets {
                let row = serde_json::json!({
                    "cap":cap, "from":from, "to":to,
                    "entry":[a.x, a.y, a.ang], "exit":[b.x, b.y, b.ang],
                });
                println!("{row}");
            }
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
                    eprintln!("{from} -> {to} turn {:.2}°, discontinuity {:.2}°", turn.to_degrees(), worst.to_degrees());
                }
                self.gentle_reversed += 1;
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let dir = PathBuf::from(args.next().ok_or("map directory")?);
    let offsets = match (args.next(), args.next()) {
        (None, None) => false,
        (Some(flag), None) if flag == "--offsets" => true,
        _ => return Err("usage: junction_audit MAP [--offsets]".into()),
    };
    let index: Index = serde_json::from_slice(&fs::read(dir.join("index.json"))?)?;
    // The live graph holds a neighbourhood. This offline survey retains
    // the whole city so a reverse lane in another tile can be matched.
    let mut graph = DriveGraph::with_budget(GraphBudget::new(GraphLimits {
        points: 16_000_000, bytes: 1024 * 1024 * 1024, ..Default::default()
    }));
    for [x, y, _, _] in &index.tiles {
        let path = dir.join(format!("tiles/{x}_{y}.json"));
        let tile: Tile = serde_json::from_slice(&fs::read(&path)?)
            .unwrap_or_else(|e| panic!("{} {e}", path.display()));
        if tile.drive.is_empty() {
            continue;
        }
        let _owned = graph.add_batch(tile.drive)
            .unwrap_or_else(|e| panic!("{} {e:?}", path.display()));
    }
    let mut counts = [Count::default(), Count::default()];
    for e in graph.edges() {
        for f in graph.outgoing(&e.raw().v) {
            if f.raw().v == e.raw().u {
                continue;
            }
            for (main, count) in [false, true].into_iter().zip(&mut counts) {
                let trim = junction_trim(e, f, main);
                let (end, start) = junction_stations(e, f, main, 0.);
                if start > trim || end < e.path().length() - trim {
                    let (a, b) = junction_extent(e.path(), f.path(), trim, 0.);
                    count.split += usize::from(end < a || start > b);
                }
                count.shifted += usize::from(end < e.path().length() - trim || start > trim);
                count.check(e.path().at(end), f.path().at(start), &e.raw().id, &f.raw().id,
                    offsets.then_some(if main { 11. } else { 7. }));
            }
        }
    }
    let mut report: Box<dyn Write> = if offsets {
        Box::new(io::stderr())
    } else {
        Box::new(io::stdout())
    };
    writeln!(report, "{} tiles, {} distinct lanes", index.tiles.len(), graph.edges().len())?;
    for (label, count) in ["regular", "main"].into_iter().zip(&counts) {
        writeln!(report, "{label} {count:?}")?;
    }
    Ok(())
}
