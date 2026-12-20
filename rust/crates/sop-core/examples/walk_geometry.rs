//! cargo run -p sop-core --example walk_geometry -- MAP rail21paths.json CACHE
//! Or MAP EDGES --bench with 1..=4096 unique survey rows (id, pts, width).
//! The benchmark uses memory only. It never writes to the survey or cache.
//! Use a dedicated scratch directory. Re-run to check warm reuse. Inputs are
//! trusted local survey fixtures. Cache reads are limited even on corrupt files.
use serde::Deserialize;
use sop_core::network::{Point, Polyline};
use sop_core::walk_geometry::{Grid, MAX_RECORD, Source, Tile, fingerprint};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct Index {
    origin: Point,
    tile: f64,
}

#[derive(Deserialize)]
struct Survey {
    walk: Vec<Edge>,
}

#[derive(Deserialize)]
struct Edge {
    id: String,
    pts: Vec<Point>,
    width: f64,
}

impl Edge {
    fn source(&self, grid: Grid) -> Source<'_> {
        Source { id: &self.id, pts: &self.pts, width: self.width, grid }
    }

    fn check(&self, other: &Self) {
        assert_eq!(self.width.to_bits(), other.width.to_bits(), "{}", self.id);
        assert!(self.pts.iter().flatten().map(|x| x.to_bits())
            .eq(other.pts.iter().flatten().map(|x| x.to_bits())), "{}", self.id);
    }
}

#[derive(Deserialize)]
struct Request {
    #[serde(flatten)]
    edge: Edge,
    length: f64,
    station: f64,
    point: Point,
    missing: Vec<String>,
}

fn read(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(io::Error::other("input exceeds limit"));
    }
    Ok(bytes)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [map, paths, cache] = args.as_slice() else {
        return Err("expected MAP PATHS CACHE".into());
    };
    let index: Index = serde_json::from_slice(&read(&map.join("index.json"), 64 << 20)?)?;
    let grid = Grid { origin: index.origin, tile: index.tile };
    if cache.as_os_str() == "--bench" {
        return benchmark(map, paths, grid);
    }
    let requests: Vec<Request> = serde_json::from_slice(&read(paths, 8 << 20)?)?;
    assert!((1..=4096).contains(&requests.len()));
    let mut groups = BTreeMap::<&str, Vec<&Request>>::new();
    let mut revisions = BTreeMap::<Tile, u64>::new();
    for req in &requests {
        let tiles = req.edge.source(grid).tiles().ok_or("unsupported path")?;
        for name in &req.missing {
            assert!(tiles.iter().any(|[x, y]| &format!("{x}_{y}") == name));
        }
        for tile in tiles {
            revisions.insert(tile, 0);
        }
        groups.entry(&req.edge.id).or_default().push(req);
    }

    // Read one tile at a time. Require actual survey ownership and agreement
    // of every observed copy before writing any records.
    let mut found = BTreeSet::new();
    for (&[x, y], revision) in &mut revisions {
        let bytes = read(&map.join(format!("tiles/{x}_{y}.json")), 64 << 20)?;
        *revision = fingerprint(&bytes);
        let survey: Survey = serde_json::from_slice(&bytes)?;
        for edge in survey.walk {
            if let Some(rows) = groups.get(edge.id.as_str()) {
                for req in rows {
                    edge.check(&req.edge);
                }
                if edge.source(grid).tiles().unwrap().contains(&[x, y]) {
                    found.insert(edge.id);
                }
            }
        }
    }
    assert_eq!(found.len(), groups.len(), "missing survey ownership");
    fs::create_dir_all(cache)?;
    let mut rebuilt = 0;
    let mut total = 0;
    for (id, rows) in &groups {
        let src = rows[0].edge.source(grid);
        let key = src.key(|t| revisions.get(&t).copied()).ok_or("missing dependency")?;
        let path = cache.join(format!("{:016x}.sopw", fingerprint(id.as_bytes())));
        let hit = read(&path, MAX_RECORD).ok()
            .and_then(|b| key.decode(&b).map(|samples| (samples, b.len())));
        let (samples, size) = if let Some(hit) = hit {
            hit
        } else {
            let bytes = key.build().ok_or("invalid geometry")?;
            let samples = key.decode(&bytes).ok_or("invalid record")?;
            fs::write(path, &bytes)?;
            rebuilt += 1;
            (samples, bytes.len())
        };
        total += size;
        // Independent verification on hits too. Exclude this work from any
        // future measurement of the decoder.
        let reference = Polyline::new(src.pts.to_vec())?;
        assert_eq!(samples.length.to_bits(), reference.length().to_bits());
        for (got, expected) in [(samples.cum.as_slice(), reference.cum()),
                                (samples.angs.as_slice(), reference.angs())] {
            assert!(got.iter().map(|x| x.to_bits()).eq(expected.iter().map(|x| x.to_bits())));
        }
        for req in rows {
            assert_eq!(req.length.to_bits(), samples.length.to_bits());
            let p = reference.at(req.station);
            assert_eq!([p.x, p.y].map(f64::to_bits), req.point.map(f64::to_bits));
        }
    }
    println!("requests={} edges={} tiles={} rebuilt={rebuilt} reused={} bytes={total}",
        requests.len(), groups.len(), revisions.len(), groups.len() - rebuilt);
    Ok(())
}
// Measure a preloaded bank with and without key construction. Keep survey
// reads, byte generation and exact checks outside the timed loops.
fn benchmark(map: &Path, cohort: &Path, grid: Grid) -> Result<(), Box<dyn std::error::Error>> {
    use std::{hint::black_box, time::Instant};

    let edges: Vec<Edge> = serde_json::from_slice(&read(cohort, 8 << 20)?)?;
    assert!((1..=4096).contains(&edges.len()));
    let mut revisions = BTreeMap::new();
    let mut by_id = BTreeMap::new();
    for edge in &edges {
        assert!(by_id.insert(edge.id.as_str(), edge).is_none());
        for tile in edge.source(grid).tiles().ok_or("unsupported path")? {
            revisions.insert(tile, 0);
        }
    }
    let mut found = BTreeSet::new();
    for (&[x, y], revision) in &mut revisions {
        let bytes = read(&map.join(format!("tiles/{x}_{y}.json")), 64 << 20)?;
        *revision = fingerprint(&bytes);
        let survey: Survey = serde_json::from_slice(&bytes)?;
        for actual in survey.walk {
            if let Some(edge) = by_id.get(actual.id.as_str()) {
                actual.check(edge);
                if actual.source(grid).tiles().unwrap().contains(&[x, y]) {
                    found.insert(actual.id);
                }
            }
        }
    }
    assert_eq!(found.len(), edges.len());
    let revision = |t| revisions.get(&t).copied();
    let mut records = Vec::new();
    let mut total = 0;
    let mut stations = 0;
    for edge in &edges {
        let key = edge.source(grid).key(revision).unwrap();
        let bytes = key.build().unwrap();
        let path = key.decode_path(&bytes).unwrap();
        let reference = Polyline::new(edge.pts.clone())?;
        assert_eq!(path.retained_bytes(), reference.retained_bytes());
        assert_eq!(path.length().to_bits(), reference.length().to_bits());
        let count = 2.max((path.length() / 3.).round() as usize + 1);
        for i in 0..count {
            let at = path.length() * i as f64 / (count - 1) as f64;
            let position = |p: &Polyline| {
                let v = p.at(at);
                [v.x, v.y, v.ang].map(f64::to_bits)
            };
            assert_eq!(position(&path), position(&reference));
        }
        stations += count;
        total += bytes.len();
        records.push((key, bytes));
    }
    println!("edges={} dependencies={} stations={stations} bytes={total}", edges.len(), revisions.len());
    for mode in ["build", "decode", "key+decode", "key+decode", "decode", "build"] {
        let start = Instant::now();
        for _ in 0..50 {
            for (edge, (key, bytes)) in edges.iter().zip(&records) {
                let p = match mode {
                    "build" => Polyline::new(black_box(&edge.pts).clone())?,
                    "decode" => key.decode_path(black_box(bytes)).unwrap(),
                    _ => edge.source(grid).key(revision).unwrap().decode_path(black_box(bytes)).unwrap(),
                };
                black_box(p);
            }
        }
        println!("{mode} ns/edge={:.1}", start.elapsed().as_nanos() as f64 / (50 * edges.len()) as f64);
    }
    Ok(())
}
