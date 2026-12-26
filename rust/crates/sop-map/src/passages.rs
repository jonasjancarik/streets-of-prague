use super::*;
use sop_world::{
    MapIndex,
    osm_buildings::offline::{Ground, Opening},
    passages::{Prepared, RUST_PRODUCER},
    streaming::TileId,
};
use std::sync::Arc;
type Vertex = [f64; 3];

#[derive(Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Lining {
    position: Vec<f64>,
    color: Vec<f32>,
    uv: Vec<f32>,
    finish: Vec<u8>,
    portal_position: Vec<f64>,
    portal_color: Vec<f32>,
}
impl Lining {
    fn quad(&mut self, corners: [Vertex; 4], kind: u8, width: f32, length: f32) {
        let uv = [[0., 0.], [width, 0.], [width, length], [0., length]];
        for i in [0, 1, 2, 0, 2, 3] {
            let [x, y, z] = corners[i];
            self.position.extend([x, z, -y]);
            self.color.extend(if kind == 0 {
                [0.92, 0.72, 0.47]
            } else {
                [0.67, 0.58, 0.46]
            });
            self.uv.extend(uv[i]);
            self.finish.push(kind);
        }
    }
}
fn raw_triangle(bytes: &[u8], i: usize, b: Bounds) -> [Vertex; 3] {
    std::array::from_fn(|k| {
        let p = 8 + i * 18 + k * 6;
        let v = |d: usize| i16::from_le_bytes([bytes[p + d], bytes[p + d + 1]]) as f64 / 100.;
        [b[0] + v(0), b[1] + v(4), v(2)]
    })
}
fn prepare(
    dir: &Path,
    out: &Path,
    key: &str,
    index: &Arc<MapIndex>,
    map: &V,
    mut sources: V,
) -> Result<()> {
    let path = format!("tiles/{key}.json");
    let raw = fs::read(dir.join(&path))?;
    let meta: V = serde_json::from_slice(&raw)?;
    if items(&meta["passages"]).is_empty() {
        return Ok(());
    }
    sources[path] = json!(digest(&raw));
    let id = [parse(&meta["i"])?, parse(&meta["j"])?];
    let mut load = |ext: &str| -> Result<Vec<u8>> {
        let (name, b) = terrain::binary(dir, key, ext)?;
        sources[name] = json!(digest(&b));
        sop_world::unpack(&b)
    };
    let n = meta["ipr"]["triangles"].as_u64().unwrap_or(0) as usize;
    let ipr = if n > 0 {
        let b = load("ipr")?;
        ensure!(
            n <= 262144
                && b.len() >= 8 + 18 * n
                && u32::from_le_bytes(b[..4].try_into()?) as usize == n,
            "IPR count"
        );
        b
    } else {
        vec![]
    };
    let b: Bounds = parse(&meta["box"])?;
    let grid = sop_world::HeightGrid::decode(&load("height")?, &index.terrain, index.reference())?;
    let tin = if items(&map["tin"]["tiles"]).iter().any(|t| t == key) {
        Some(sop_world::tin::File::decode(&load("tin")?, b)?.build()?)
    } else {
        None
    };
    let levels = if items(&meta["structures"]).is_empty() {
        None
    } else {
        Some(load("levels")?)
    };
    let ground = Ground::new(index.clone(), &raw, id, grid, tin, levels.as_deref())?;
    let mut samples = vec![];
    let mut sections = vec![];
    let mut lining = Lining::default();
    let mut houses = vec![];
    for house in items(&meta["buildings"]) {
        if house["minh"].as_f64().unwrap_or(0.) < 3. && house["h"].as_f64().unwrap_or(0.) >= 3.25 {
            houses.push((1, parse(&house["rings"])?));
        }
    }
    let footprint = terrain::Regions::new(houses);
    for path in items(&meta["passages"]) {
        let width: f64 = parse(&path["w"])?;
        let drive = !matches!(
            path["hw"].as_str().unwrap_or(""),
            "" | "footway" | "pedestrian" | "path" | "steps"
        );
        if !(if drive { 2.4..=10. } else { 0.8..=6. }).contains(&width) {
            continue;
        }
        let half = width / 2. + 0.08;
        let rise = if drive { half.min(1.9) } else { 0. };
        let spring = if drive { 2.9 } else { 3.25 };
        for p in parse::<Vec<Point>>(&path["pts"])?.windows(2) {
            let [x, y] = p[0];
            let (dx, dy) = (p[1][0] - x, p[1][1] - y);
            let dist = dx.hypot(dy);
            if dist < 0.03 {
                continue;
            }
            let (dx, dy) = (dx / dist, dy / dist);
            let count = (dist / 6.).ceil() as usize;
            ensure!(count + sections.len() <= 16384, "passage sections");
            let len = dist / count as f64;
            for j in 0..count {
                let ax = x + dx * len * j as f64;
                let ay = y + dy * len * j as f64;
                let bx = ax + dx * len;
                let by = ay + dy * len;
                let h = ground.height(ax, ay);
                let z = ground.height(bx, by);
                let slope = (z - h) / len;
                ensure!(h.is_finite() && z.is_finite(), "passage ground");
                samples.extend([[ax, ay, h], [bx, by, z]]);
                let pad = half * 1.5;
                sections.push(
                    json!({"ax":ax,"ay":ay,"dx":dx,"dy":dy,"half":half,"length":len,
 "start":if j==0{-half}else{0.},"end":if j+1==count{len+half}else{len},
 "h":h,"slope":slope,"spring":spring,"rise":rise,"top":spring+rise,
 "minX":ax.min(bx)-pad,"minY":ay.min(by)-pad,"maxX":ax.max(bx)+pad,"maxY":ay.max(by)+pad}),
                );
                // Stop lining at the building envelope, including when a path continues outside.
                let at = |s: f64, u: f64, v: f64| {
                    [
                        ax + dx * s - dy * u,
                        ay + dy * s + dx * u,
                        h + slope * s + v,
                    ]
                };
                let steps = (len * 4.).ceil() as usize;
                let inside = |i: usize| {
                    let [x, y, _] = at((i as f64 + 0.5) * len / steps as f64, 0., 0.);
                    x >= b[0] && x <= b[2] && y >= b[1] && y <= b[3] && footprint.at([x, y]) != 0
                };
                let mut i = 0;
                while i < steps {
                    if !inside(i) {
                        i += 1;
                        continue;
                    }
                    let a = i as f64 * len / steps as f64;
                    while i < steps && inside(i) {
                        i += 1;
                    }
                    let end = i as f64 * len / steps as f64;
                    let w = half - 0.09;
                    for side in [-w, w] {
                        let (a, end) = if side > 0. { (a, end) } else { (end, a) };
                        lining.quad(
                            [
                                at(a, side, -0.25),
                                at(end, side, -0.25),
                                at(end, side, spring),
                                at(a, side, spring),
                            ],
                            0,
                            (end - a).abs() as f32,
                            spring as f32,
                        );
                    }
                    let segments = if drive { 12 } else { 1 };
                    let arch = |i: usize| {
                        let angle = i as f64 * std::f64::consts::PI / segments as f64;
                        (-w * angle.cos(), spring + rise * angle.sin() - 0.02)
                    };
                    for k in 0..segments {
                        let (u, v) = arch(k);
                        let (r, t) = arch(k + 1);
                        lining.quad(
                            [at(a, u, v), at(a, r, t), at(end, r, t), at(end, u, v)],
                            1,
                            (u - r).hypot(v - t) as f32,
                            (end - a) as f32,
                        );
                    }
                }
            }
        }
    }
    let openings: Vec<Opening> = sections.iter().map(parse).collect::<Result<_>>()?;
    let mut edits = vec![];
    if !openings.is_empty() {
        for i in 0..n {
            if let Some(vertices) = Opening::cut(&openings, raw_triangle(&ipr, i, b))? {
                edits.push(json!({"parent":i,"vertices":vertices}));
            }
        }
    }
    let doc = json!({"format":"source_passages_v5","source_digest":RUST_PRODUCER,"source_hashes":producer_sources(),"tile":id,"box":b,
 "index_sha256":sources["index.json"],"input_hashes":sources,"ipr_triangles":n,"raw_passages":meta["passages"],
 "sections":sections,"edits":edits,"ground_samples":samples,"lining":lining});
    let encoded = gzip(&serde_json::to_vec(&doc)?)?;
    Prepared::decode(&encoded, index, TileId(id[0], id[1]))?;
    write(&out.join(format!("tiles/{key}.passages.json.gz")), &encoded)
}
pub fn run(dir: &Path, args: &[String]) -> Result<()> {
    let (out, keys) = match args {
        [flag, path, rest @ ..] if flag == "--out" => (Path::new(path), rest),
        _ => (dir, args),
    };
    let mut selected: HashSet<_> = keys.iter().map(String::as_str).collect();
    fs::create_dir_all(out.join("tiles"))?;
    let raw = fs::read(dir.join("index.json"))?;
    let index = Arc::new(MapIndex::decode(&raw)?);
    let map: V = serde_json::from_slice(&raw)?;
    let sources = json!({"index.json":digest(&raw),"landmarks.json":digest(&fs::read(dir.join("landmarks.json"))?)});
    let mut found = false;
    for row in items(&map["tiles"]) {
        let k = format!("{}_{}", row[0], row[1]);
        if !keys.is_empty() && !selected.remove(k.as_str()) {
            continue;
        }
        found = true;
        prepare(dir, out, &k, &index, &map, sources.clone())
            .with_context(|| format!("passage tile {k}"))?;
    }
    ensure!(
        found && selected.is_empty(),
        "no matching passage tiles for {selected:?}"
    );
    Ok(())
}

// Pin the same normalized source manifest as the stand-alone staging verifier.
fn producer_sources() -> std::collections::BTreeMap<&'static str, String> {
    [
        (
            "rust/crates/sop-map/src/passages.rs",
            include_str!("passages.rs"),
        ),
        (
            "rust/crates/sop-world/src/osm_buildings/offline.rs",
            include_str!("../../sop-world/src/osm_buildings/offline.rs"),
        ),
        (
            "rust/crates/sop-world/src/osm_buildings/passages.rs",
            include_str!("../../sop-world/src/osm_buildings/passages.rs"),
        ),
    ]
    .into_iter()
    .map(|(path, s)| (path, digest(s.replace("\r\n", "\n").as_bytes())))
    .collect()
}
#[test]
fn passage_producer_matches_runtime() -> Result<()> {
    let rows = producer_sources().into_iter().collect::<Vec<_>>();
    assert_eq!(digest(&serde_json::to_vec(&rows)?), RUST_PRODUCER);
    Ok(())
}
