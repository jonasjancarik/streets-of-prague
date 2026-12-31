use super::*;
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
};
use sop_core::network::{self, ParkingOrientation, Polyline, RawStreetEdge, SurveyLane};
use sop_world::{TileMetadata, road_markings::offline::Markings, roads::clip_line};

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}
fn measure(
    mut e: RawStreetEdge,
    mask: &terrain::Regions,
    tracks: &[Vec<Point>],
) -> Option<SurveyLane> {
    if e.bridge
        || e.tunnel
        || e.level.unwrap_or(0) != 0
        || e.levels
            .as_ref()
            .is_some_and(|v| v.iter().any(|p| p.1 != 0))
    {
        return None;
    }
    let line = Polyline::new(e.pts.clone()).ok()?;
    if line.length() < SurveyLane::MIN_LENGTH {
        return None;
    }
    let mut samples = vec![e.pts[0]];
    for w in e.pts.windows(2) {
        let [x, y] = w[0];
        let dx = w[1][0] - x;
        let dy = w[1][1] - y;
        let n = (dx.hypot(dy) / 4.).ceil() as usize;
        for i in 1..=n {
            let u = i as f64 / n as f64;
            samples.push([x + u * dx, y + u * dy]);
        }
    }
    let mut hits = vec![];
    let mut total = 0;
    let mut s = 0.;
    for i in 1..samples.len() - 1 {
        let [x, y] = samples[i];
        s += (samples[i - 1][0] - x).hypot(samples[i - 1][1] - y);
        if s < 6. || line.length() - s < 6. {
            continue;
        }
        total += 1;
        let [u, v] = network::offset_point(&samples, i, 1.);
        let l = (u - x).hypot(v - y);
        if l < 0.01 {
            continue;
        }
        let at = |d: f64| mask.at([x + d * (u - x) / l, y + d * (v - y) / l]);
        // A mapped centreline can run along a reserved track. Search both sides for the drivable strip.
        let Some(start) = (0..=20)
            .flat_map(|k| [k as f64 / 4., -(k as f64) / 4.])
            .find(|&d| at(d) == 1)
        else {
            continue;
        };
        let extent = |side: usize| {
            let sign = if side == 0 { 1. } else { -1. };
            let mut d = sign * start;
            while d < 20. && at(sign * d) == 1 {
                d += 0.25
            }
            let parked = match e.park.and_then(|p| p[side]) {
                Some(ParkingOrientation::Parallel) => 2.,
                Some(ParkingOrientation::Diagonal | ParkingOrientation::Perpendicular) => 5.,
                Some(ParkingOrientation::No) | None => 0.,
            };
            d - 0.125 - if at(sign * d) == 3 { 0. } else { parked }
        };
        let r = extent(0);
        let l = extent(1);
        let width = r + l;
        let mid = (r - l) / 2.;
        if width >= 2.4 && width <= SurveyLane::width_limit(e.width) && mid.abs() <= 5. {
            hits.push((i, mid, width));
        }
    }
    if hits.is_empty() || hits.len() * 2 < total {
        return None;
    }
    let middle = median(hits.iter().map(|h| h.1).collect());
    let width = median(hits.iter().map(|h| h.2).collect());
    let window = |i: usize| i.saturating_sub(2)..(i + 3).min(hits.len());
    let smooth: Vec<_> = (0..hits.len())
        .map(|i| median(window(i).map(|k| hits[k].1).collect()))
        .collect();
    let means: Vec<_> = (0..hits.len())
        .map(|i| window(i).map(|k| smooth[k]).sum::<f64>() / window(i).len() as f64)
        .collect();
    let center: Vec<_> = (0..samples.len())
        .map(|i| {
            let b = hits.partition_point(|h| h.0 < i).min(hits.len() - 1);
            let a = b.saturating_sub(1);
            let u = if a == b {
                0.
            } else {
                ((i - hits[a].0) as f64 / (hits[b].0 - hits[a].0) as f64).min(1.)
            };
            network::offset_point(&samples, i, means[a] + u * (means[b] - means[a]))
        })
        .collect();
    e.width = width;
    e.kerb = None;
    let rel = network::offset_with_middle(&e, 0.);
    let offsets = trams::beside(&center, width, if e.oneway { &[] } else { tracks }, rel);
    let path: Vec<_> = (0..center.len())
        .map(|i| network::offset_point(&center, i, offsets[i]))
        .collect();
    let levels = network::lane_levels(&e, &Polyline::new(path.clone()).ok()?);
    let lane = SurveyLane {
        rel: Some(offsets),
        path,
        middle,
        offset: middle + rel,
        width: Some(width),
        kerbs: Some([width / 2. + middle, width / 2. - middle]),
        center: Some(center),
        stretches: None,
        speed: network::drive_speed(&e),
        levels,
    };
    lane.valid(100000).then_some(lane)
}

fn court(tile: &TileMetadata, site: &V, key: &str) -> Result<Option<V>> {
    if !items(&site["tiles"]).iter().any(|v| v == key) {
        return Ok(None);
    }
    let Some(hole) = items(&site["polygons"]).iter().find_map(|p| p.get(1)) else {
        return Ok(None);
    };
    let court = vec![parse(hole)?];
    let beds: Vec<_> = tile
        .areas
        .get("dtm_green")
        .into_iter()
        .flatten()
        .filter(|p| {
            p.first()
                .is_some_and(|r| r.iter().all(|&[x, y]| in_polygon(&court, x, y)))
        })
        .collect();
    if beds.is_empty() {
        return Ok(None);
    }
    let mut roads = tile.roads.get("road").cloned().unwrap_or_default();
    for bed in beds {
        roads = roads
            .into_iter()
            .flat_map(|r| r.overlay(bed, OverlayRule::Difference, FillRule::EvenOdd))
            .collect();
    }
    Ok(Some(json!(roads)))
}

fn detail(dir: &Path, key: &str, t: &V) -> Result<V> {
    let [x, y, u, v] = parse::<Bounds>(&t["box"])?;
    let tin = sop_world::tin::File::decode(
        &sop_world::unpack(&terrain::binary(dir, key, "tin")?.1)?,
        [x, y, u, v],
    )?
    .build()?;
    let cols = ((u - x) / 2.).ceil() as usize;
    let rows = ((v - y) / 2.).ceil() as usize;
    ensure!(
        (1..=2048).contains(&cols) && (1..=2048).contains(&rows),
        "invalid terrain dimensions"
    );
    let mut steep = vec![false; cols * rows];
    for (tri, &label) in tin.triangles.iter().zip(&tin.labels) {
        let [[a, b], [c, d], [e, f]] = tri.map(|i| tin.file.xy[i as usize]);
        let [h, j, k] = tri.map(|i| {
            let hs = &tin.file.h[i as usize];
            hs.iter().find(|p| p.0 == label).unwrap_or(&hs[0]).1
        });
        if h.max(j).max(k) - h.min(j).min(k) < 0.5 {
            continue;
        }
        let dx = (j - h) * (f - b) - (k - h) * (d - b);
        let dy = (k - h) * (c - a) - (j - h) * (e - a);
        if dx.hypot(dy) < 0.75 * ((c - a) * (f - b) - (d - b) * (e - a)).abs() {
            continue;
        }
        for row in (b.min(d).min(f) / 2.) as usize..=((b.max(d).max(f) / 2.) as usize).min(rows - 1)
        {
            for col in
                (a.min(c).min(e) / 2.) as usize..=((a.max(c).max(e) / 2.) as usize).min(cols - 1)
            {
                steep[row * cols + col] = true;
            }
        }
    }
    let mut runs = vec![];
    let mut i = 0;
    while i < steep.len() {
        if !steep[i] {
            i += 1;
            continue;
        }
        let start = i;
        while i < steep.len() && steep[i] {
            i += 1
        }
        runs.push([start, i, 1]);
    }
    let (flights, stairs, points) = stairs::fit(t, &tin)?;
    let mut boxes = vec![];
    for edge in items(&t["drive"]) {
        let pts = items(&edge["pts"]);
        if pts.is_empty() {
            continue;
        }
        if edge["bridge"] == true || edge["tunnel"] == true {
            let w = edge["width"].as_f64().unwrap_or(6.) / 2. + 5.;
            for p in [&pts[0], pts.last().unwrap()] {
                let [a, b] = parse::<Point>(p)?;
                boxes.push([a - w, b - w, a + w, b + w]);
            }
        }
    }
    Ok(json!({
        "repairs": [], "grids": [], "decks": [], "roads": [], "trees": [],
        "flights": flights, "footprint": [],
        "fit": {
            "stairs": stairs, "box": t["box"], "runs": runs, "points": points,
            "abutments": boxes, "roadGrades": t["roadGrades"]
        }
    }))
}
struct Halo {
    crossings: Vec<Vec<Point>>,
    polys: Vec<(u8, Polygon)>,
    trams: Vec<Vec<Point>>,
}
impl Halo {
    fn new(t: &V) -> Result<Self> {
        let mut polys = vec![];
        for s in items(&t["sections"]) {
            for p in items(&s["bays"]) {
                polys.push((3, parse(p)?));
            }
        }
        for (m, id) in [("trambed", 2), ("road", 1), ("sett", 1)] {
            for p in items(&t["roads"][m]) {
                polys.push((id, parse(p)?));
            }
        }
        let trams = items(&t["rails"])
            .iter()
            .filter(|r| r["kind"] == "tram")
            .map(|r| parse(&r["pts"]))
            .collect::<Result<_>>()?;
        Ok(Self {
            polys,
            trams,
            crossings: parse(&json!(items(&t["crossings"])))?,
        })
    }
}
pub fn run(dir: &Path) -> Result<()> {
    let index = optional(dir, "index.json")?;
    let mesh = items(&index["tin"]["tiles"])
        .iter()
        .filter_map(V::as_str)
        .collect::<HashSet<_>>();
    let catalogue: V =
        serde_json::from_str(include_str!("../../../assets/landmark-sites-e0af0444.json"))?;
    let site = items(&catalogue["placed"])
        .iter()
        .find(|s| {
            s["name"] == "invalidovna"
                && catalogue["tile"] == index["tile"]
                && catalogue["origin"] == index["origin"]
                && catalogue["bbox"] == index["bbox_wgs84"]
        })
        .unwrap_or(&V::Null);
    let tags = optional(dir, "traffic-signs.json")?;
    let print = Markings::new(
        if tags.is_null() {
            None
        } else {
            Some(serde_json::to_vec(&tags)?)
        }
        .as_deref(),
    )?;
    let halts = trams::halts(optional(dir, "lines.json")?)?;
    let crossings = optional(dir, "crossings.json")?;
    let mut ways = HashMap::<u64, Vec<&V>>::new();
    for p in items(&tags["paint"]) {
        for n in items(&p[0]).iter().filter_map(V::as_u64) {
            ways.entry(n).or_default().push(p);
        }
    }
    let split_at = |raw: &V| -> Option<[f64; 2]> {
        let u = raw["u"].as_str()?.parse::<u64>().ok()?;
        let v = raw["v"].as_str()?.parse::<u64>().ok()?;
        if u == v {
            return None;
        }
        let mut hits = ways.get(&u)?.iter().filter_map(|p| {
            let nodes = items(&p[0]);
            let pos = |n| nodes.iter().position(|k| k.as_u64() == Some(n));
            Some((p, pos(u)? < pos(v)?))
        });
        let (p, forward) = hits.next()?;
        if hits.next().is_some() {
            return None;
        }
        let [a, b] = parse::<[f64; 2]>(&p[4]).ok()?;
        if a < 0. || b < 0. || a + b < 1. {
            return None;
        }
        Some(if forward { [a, b] } else { [b, a] })
    };
    let mut cache = std::collections::VecDeque::<(String, Halo)>::new();
    worker(|req| {
        let i: i32 = parse(&req["i"])?;
        let j: i32 = parse(&req["j"])?;
        let key = format!("{i}_{j}");
        let mut t: V = read(dir.join(format!("tiles/{key}.json")))?;
        t["drive"] = req["drive"].clone();
        t["nativePaint"] = V::Null;
        let mut tile: TileMetadata = parse(&t)?;
        let [a, b, c, d] = tile.r#box;
        let bounds = [a - 10., b - 10., c + 10., d + 10.];
        let own = Halo::new(&t)?;
        let mut nearby = vec![];
        let mut tracks = own.trams.clone();
        let mut zebras = own.crossings;
        let mut polys = own.polys;
        for x in i - 1..=i + 1 {
            for y in j - 1..=j + 1 {
                if (x, y) == (i, j) {
                    continue;
                }
                let k = format!("{x}_{y}");
                let halo = if let Some(pos) = cache.iter().position(|p| p.0 == k) {
                    &cache[pos].1
                } else {
                    let h = Halo::new(&optional(dir, &format!("tiles/{k}.json"))?)?;
                    if cache.len() >= 24 {
                        cache.pop_front();
                    }
                    cache.push_back((k, h));
                    &cache.back().unwrap().1
                };
                polys.extend_from_slice(&halo.polys);
                tracks.extend_from_slice(&halo.trams);
                zebras.extend_from_slice(&halo.crossings);
                if !own.trams.is_empty() {
                    for line in &halo.trams {
                        nearby.extend(clip_line(line, bounds));
                    }
                }
            }
        }
        polys.sort_by_key(|p| std::cmp::Reverse(p.0));
        let mask = terrain::Regions::new(polys);
        let mut rows = vec![];
        for (edge, raw) in tile.drive.iter_mut().zip(items(&req["drive"])) {
            if let Some(split) = split_at(raw) {
                if !edge.oneway && edge.split.is_none() {
                    edge.split = Some(split)
                } else if edge.oneway && edge.lanes.is_none() && split[0] > 0. {
                    edge.lanes = Some(split[0]);
                }
            }
            let mut row = json!({"split":edge.split,"lanes":edge.lanes});
            if let Some(lane) = edge
                .graph_edge()
                .ok()
                .and_then(|e| measure(e, &mask, &tracks))
            {
                row["sourceLane"] = json!(&lane);
                edge.source_lane = Some(Box::new(lane));
            }
            rows.push(row);
        }
        let mut result =
            json!({"rows":rows,"nativePaint":print.tile(&tile)?,"nativeNearbyTrams":nearby});
        for end in result["nativePaint"]["tactile"].as_array_mut().unwrap() {
            let [x, y] = parse::<Point>(&end["at"])?;
            let mut best = 3.;
            for p in items(&crossings["ends"]) {
                if let Some((u, v)) = p[0].as_f64().zip(p[1].as_f64()) {
                    let d = (x - u).hypot(y - v);
                    if d < best {
                        best = d;
                        end["skip"] = json!(p[2] == 0);
                    }
                }
            }
        }
        trams::stops(
            &halts,
            &mask,
            &zebras,
            tile.r#box,
            &mut result["nativePaint"],
        );
        if mesh.contains(key.as_str()) {
            result["nativeTerrain"] = detail(dir, &key, &t)?;
        }
        if let Some(roads) = court(&tile, site, &key)? {
            result["nativeCourt"] = roads;
        }
        Ok(result)
    })
}

#[test]
fn offset_follows_measured_road() -> Result<()> {
    let road = terrain::Regions::new(vec![(
        1,
        vec![vec![[0., -5.], [40., -5.], [40., 3.], [0., 3.]]],
    )]);
    let street: sop_world::roads::Street = parse(
        &json!({"u":"1","v":"2","id":"a","hw":"residential","width":7,"pts":[[0,0],[40,0]]}),
    )?;
    let mut e = street.graph_edge()?;
    let lane = measure(e.clone(), &road, &[]).unwrap();
    assert!((lane.middle - 1.).abs() < 0.2);
    assert!(lane.path[2][1] < -1.);
    e.park = Some([Some(ParkingOrientation::No); 2]);
    assert_eq!(measure(e.clone(), &road, &[]).unwrap(), lane);
    e.bridge = true;
    assert!(measure(e, &road, &[]).is_none());
    Ok(())
}
