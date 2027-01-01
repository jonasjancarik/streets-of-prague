//! Stream the same surveyed line used by the cab. The driving centre,
//! bogies, posts and visible steel are four independent producers.
use super::{AssetSource, Files, MapIndex, PreparedTile, TileBytes, TileId, home, ready};
use sop_core::{
    network::{Polyline, project},
    play::Ground,
    support::Support,
    trams::SECTION,
};
use sop_world::{
    facade_shade::{self, Ground as ReceiverGround, Limits, Source},
    native_bins::Catalogue,
    render_roles::Role,
    static_tram::{Kind, Request},
    streaming::Ticket,
    tile_job::physics_budget::WorkerBudget,
    tile_sources::TileSources,
};
use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    path::PathBuf,
    sync::Arc,
};

type Point = [f64; 2];
type Triangle = [[f32; 3]; 3];
type Cell = (i32, i32);
#[derive(Default)]
struct Rails {
    steel: BTreeMap<Cell, Vec<(Triangle, bool)>>,
    surface: BTreeMap<Cell, Vec<Triangle>>,
}

fn bin(x: f64) -> i32 {
    (x / 4.).floor() as i32
}

fn cells(t: &Triangle, margin: f64, mut add: impl FnMut(Cell)) {
    let range = |k: usize, sign: f64| {
        let v = t.map(|p| f64::from(p[k]) * sign);
        let a = v.into_iter().reduce(f64::min).unwrap();
        let b = v.into_iter().reduce(f64::max).unwrap();
        bin(a - margin)..=bin(b + margin)
    };
    for i in range(0, 1.) {
        for j in range(2, -1.) {
            add((i, j));
        }
    }
}

// A transverse section can intersect steel owned by the adjoining
// tile. Keep a shoulder on the index to include those triangles.
fn index_rails(tile: &PreparedTile) -> Rails {
    let mut rails = Rails::default();
    let overlay = tile.static_tram.as_ref().unwrap().as_ref().unwrap();
    for part in &overlay.parts {
        if !matches!(part.kind, Kind::Rail | Kind::RailHead | Kind::SurveyRail) {
            continue;
        }
        for face in part.indices.as_chunks::<3>().0 {
            let t = face.map(|i| part.vertices[i as usize].position);
            let projected = part.kind == Kind::Rail && part.level == 0;
            cells(&t, 1.25, |cell| {
                rails.steel.entry(cell).or_default().push((t, projected))
            });
        }
    }
    for part in tile.chunks.iter() {
        if !matches!(
            part.role,
            Role::GroundBase | Role::GroundOverlay | Role::GroundTread
        ) {
            continue;
        }
        for face in part.indices.as_chunks::<3>().0 {
            let t = face.map(|i| part.vertices[i as usize].position);
            cells(&t, 0., |cell| {
                rails.surface.entry(cell).or_default().push(t)
            });
        }
    }
    rails
}

// Level-zero grooves are projected onto the finished road. Their
// source vertices can use a coarse off-tile sample at a seam. The
// receiver triangle supplies the actual height in the native shader.
fn receiver(rails: &Rails, x: f64, y: f64, h: f64) -> bool {
    rails
        .surface
        .get(&(bin(x), bin(y)))
        .into_iter()
        .flatten()
        .any(|tri| {
            let [[a, z, b], [c, v, d], [e, w, f]] = tri.map(|p| p.map(f64::from));
            let (dx, dy) = (x - a, -y - b);
            let det = (c - a) * (f - b) - (e - a) * (d - b);
            if det.abs() < 1e-10 {
                return false;
            }
            let l = (dx * (f - b) - dy * (e - a)) / det;
            let r = (dy * (c - a) - dx * (d - b)) / det;
            l >= -1e-5
                && r >= -1e-5
                && l + r <= 1.00001
                && (z + l * (v - z) + r * (w - z) - h).abs() < 0.45
        })
}

// Intersect the actual triangle edges with a vertical plane across
// the line. Allow for the surveyed vehicle path cutting inside bends.
fn check_rails(
    tiles: &BTreeMap<Cell, (PreparedTile, Rails)>,
    [x, y]: Point,
    [u, v]: Point,
    h: f64,
    station: f64,
) {
    let mut sides = [false; 2];
    let cell = (bin(x), bin(y));
    for (_, rails) in tiles.values() {
        for (t, projected) in rails.steel.get(&cell).into_iter().flatten() {
            let p = t.map(|[a, z, b]| {
                let (dx, dy) = (f64::from(a) - x, -f64::from(b) - y);
                [u * dx + v * dy, v * dx - u * dy, f64::from(z) - h]
            });
            for [i, j] in [[0, 1], [1, 2], [2, 0]] {
                let ([a, l, z], [b, r, w]) = (p[i], p[j]);
                if a.min(b) > 0.0005 || a.max(b) < -0.0005 || a == b {
                    continue;
                }
                let f = (a / (a - b)).clamp(0., 1.);
                let d = l + (r - l) * f;
                if !(0.25..1.25).contains(&d.abs()) || sides[usize::from(d > 0.)] {
                    continue;
                }
                let present = if *projected {
                    tiles
                        .values()
                        .any(|(_, t)| receiver(t, x + v * d, y - u * d, h))
                } else {
                    (z + (w - z) * f).abs() < 0.45
                };
                if present {
                    sides[usize::from(d > 0.)] = true;
                    if sides == [true, true] {
                        return;
                    }
                }
            }
        }
    }
    panic!("missing rail at {station} m ({x},{y}), left/right present {sides:?}");
}

struct City {
    files: Files,
    index: Arc<MapIndex>,
    sources: Arc<TileSources>,
    bins: Arc<Catalogue>,
}

impl City {
    fn open() -> anyhow::Result<Self> {
        let files = Files(PathBuf::from(std::env::var_os("SOP_PRAGUE_DATA").unwrap()));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
        let sources = Arc::new(ready(TileSources::fetch(&files))?);
        let bins = Arc::new(Catalogue::decode(
            index.clone(),
            &ready(files.read("street-furniture.json"))?,
            &ready(files.read("lamps.bin.gz"))?,
        )?);
        Ok(Self {
            files,
            index,
            sources,
            bins,
        })
    }

    fn tile(&self, id: TileId) -> anyhow::Result<PreparedTile> {
        let Self {
            files,
            index,
            sources,
            bins,
        } = self;
        let mut bytes = ready(TileBytes::fetch(files, index, id))?
            .with_source_ground()
            .with_ground_spacing(Default::default())?
            .with_worker_budget(WorkerBudget::Generated)
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
            .with_roof_clutter(false)
            .with_static_tram_request(Request::Requested);
        ready(bytes.fetch_shell(files, index, sop_world::building_shell::Request::Requested));
        ready(bytes.fetch_traffic_signs(files, index, sources, Default::default(), &|| false))?;
        bytes.build_r1(
            index.clone(),
            Some(sources.clone()),
            Some(bins.clone()),
            || false,
        )
    }

    fn line9(&self) -> anyhow::Result<(Polyline, f64, f64)> {
        let routes: serde_json::Value =
            serde_json::from_slice(&ready(self.files.read("lines.json"))?)?;
        let line = routes["lines"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["ref"] == "9")
            .unwrap();
        let path = Polyline::new(serde_json::from_value(line["pts"].clone())?).unwrap();
        let stops = line["stops"].as_array().unwrap();
        let departure = stops[38][0].as_f64().unwrap();
        assert_eq!(stops[38][1], "Spojovací");
        let end = stops.last().unwrap()[0].as_f64().unwrap();
        Ok((path, departure, end))
    }

    fn cached<'a>(
        &self,
        tiles: &'a mut BTreeMap<TileId, PreparedTile>,
        id: TileId,
    ) -> anyhow::Result<&'a PreparedTile> {
        Ok(match tiles.entry(id) {
            Entry::Occupied(slot) => slot.into_mut(),
            Entry::Vacant(slot) => slot.insert(self.tile(id)?),
        })
    }
}

// Preparing steel for the cab also projects the other tracks owned by
// that tile. At Motol this includes all of the depot turnouts.
#[test]
#[ignore = "uses the installed native Praha bank"]
fn line9_projects_rails_and_beds_inside_the_native_budget() -> anyhow::Result<()> {
    let city = City::open()?;
    let (path, _, end) = city.line9()?;
    let ticket = |tile| Ticket {
        tile,
        generation: 1,
    };
    let mut visited = BTreeSet::new();
    let mut tiles = BTreeMap::<TileId, PreparedTile>::new();
    let mut projected = [0; 2];
    let mut peak = 0;
    for k in 0..=(end * 4.) as usize {
        let p = path.at(k as f64 / 4.);
        let (i, j) = home(&city.index, [p.x, p.y]);
        let id = TileId(i, j);
        if !visited.insert(id) {
            continue;
        }
        tiles.retain(|t, _| (t.0 - i).abs() <= 1 && (t.1 - j).abs() <= 1);
        for (kind, count) in [Kind::Rail, Kind::Trambed].into_iter().zip(&mut projected) {
            let tile = city.cached(&mut tiles, id)?;
            // Only legacy maps project a separate Trambed. Classified
            // bed_gravel is already part of the finished road surface.
            let bank = tile.static_tram.as_ref().unwrap().as_ref().unwrap();
            let expected: usize = bank
                .parts
                .iter()
                .filter(|p| p.level == 0 && p.kind == kind)
                .map(|p| p.indices.len() / 3)
                .sum();
            if expected == 0 {
                continue;
            }
            let source = Source::from_tram(ticket(id), tile, kind, Limits::default(), &|| false)?;
            let owners = source
                .needed_tiles()
                .iter()
                .map(|&owner| -> anyhow::Result<_> {
                    Ok(ReceiverGround::from_tile_with_source_proof(
                        ticket(owner),
                        city.cached(&mut tiles, owner)?,
                    )?)
                })
                .collect::<anyhow::Result<Vec<_>>>()?;
            let cap = facade_shade::PROJECTION_BYTES - 2 * size_of::<usize>();
            let layer =
                facade_shade::prepare_tram_sliced(&source, &owners, cap, &|| false, &|_| {})
                    .unwrap_or_else(|e| panic!("{kind:?} {id:?} failed to project: {e}"));
            let metrics = layer.metrics();
            assert_eq!(metrics.source_triangles, expected);
            assert_eq!(layer.sources().len(), expected);
            assert!(metrics.preparation_bytes <= facade_shade::PROJECTION_BYTES);
            assert!(layer.retained_bytes() <= cap);
            peak = peak.max(metrics.preparation_bytes);
            *count += 1;
        }
    }
    assert!(projected[0] > 0);
    eprintln!(
        "Line 9 for {} tiles, {} rail and {} bed projections, peak {peak} bytes",
        visited.len(),
        projected[0],
        projected[1]
    );
    Ok(())
}

#[test]
#[ignore = "uses the installed native Praha bank"]
fn hartigova_corner_signs_stay_out_of_the_next_tiles_traffic() -> anyhow::Result<()> {
    let city = City::open()?;
    let west = city.tile(TileId(71, 66))?;
    let east = city.tile(TileId(72, 66))?;
    let worker = west.world.traffic_signs.get().unwrap().worker();
    let plates = &worker.traffic.as_ref().unwrap().posts;
    // The zone sign was knocked down in the westbound lane. A taxi
    // stopped for the fallen post and the queue reached the tram line.
    for (x, y, sign, old) in [
        (683.5_f32, 3565.1_f32, 96, [686.69029, 3564.47997]),
        (683.9_f32, 3567.0_f32, 81, [686.84491, 3566.42757]),
    ] {
        assert_eq!(west.world.road_at(old[0], old[1]), None);
        assert_eq!(east.world.road_at(old[0], old[1]), Some(true));
        let origin = f64::from(x) * 1e5 + f64::from(y);
        let (part, plate) = plates.iter().enumerate()
            .find(|(_, p)| p.from.contains(&origin)).expect("preserve the sign at Na Vápence");
        assert!(!plate.wall && plate.signs.contains(&sign));
        assert!((plate.angle - 349_f64.to_radians()).abs() < 1e-6);
        let pole = worker.posts.iter().find(|p| p.mesh == 0 && p.part == part as i32).unwrap();
        assert!((pole.x - f64::from(x)).hypot(pole.y - f64::from(y)) < 6.);
        for [dx, dy] in [[0., 0.], [0.35, 0.], [-0.35, 0.], [0., 0.35], [0., -0.35]] {
            assert_eq!(west.world.road_at(pole.x + dx, pole.y + dy), Some(false), "{pole:?}");
        }
        // The original nearest kerb position (685.545, 3567.759)
        // cleared both traffic masks but stood on the warning studs.
        // Leave the entire lowered 4 m crossing and the post radius
        // clear along its measured kerb, on the Na Vápence side.
        let dx = pole.x - 684.98332;
        let dy = pole.y - 3567.59510;
        let past_ramp = dx * 0.181877 + dy * 0.983321;
        assert!(past_ramp > 2.35, "{pole:?}");
    }
    Ok(())
}

#[test]
#[ignore = "uses the installed native Praha bank"]
fn grouped_crossing_and_one_way_signs_keep_the_verge_clearance() -> anyhow::Result<()> {
    let city = City::open()?;
    let tile = city.tile(TileId(51, 59))?;
    let worker = tile.world.traffic_signs.get().unwrap().worker();
    let posts = &worker.traffic.as_ref().unwrap().posts;
    // The sign for the one-way street is relocated from the map edge.
    // The nearby crossing already has a post, but one edge of its
    // base is too close to the traffic mask.
    let key = |x: f32, y: f32| f64::from(x) * 1e5 + f64::from(y);
    let post = posts.iter()
        .find(|p| p.from.contains(&key(-4399.3, 1925.7)))
        .expect("one-way sign by the crossing");
    assert!(post.from.contains(&key(-4404., 1926.3)));
    for (u, v) in [(0., 0.), (0.35, 0.), (-0.35, 0.), (0., 0.35), (0., -0.35)] {
        assert_eq!(tile.world.road_at(post.x + u, post.y + v), Some(false), "{post:?}");
    }
    Ok(())
}

#[test]
#[ignore = "uses the installed native Praha bank"]
fn lazarska_joins_asphalt_and_setts_at_road_height() -> anyhow::Result<()> {
    let tile = City::open()?.tile(TileId(56, 60))?;
    // The survey leaves a tapered strip of bare ground across
    // Magdalény Rettigové. It is just 5 mm wide in the wheel track.
    // Ask for the highest contact near the old 12 cm step so that
    // a second surface underneath cannot mask a protruding triangle.
    for (x, y) in [
        (-3250.12, 2178.0874),
        (-3249.85, 2178.0754),
        (-3249.64, 2178.0661),
        (-3249.40, 2178.0554),
        (-3249.10, 2178.0420),
    ] {
        for y in [y - 0.1, y, y + 0.1] {
            let z = tile.world.level_height(x, y, 0);
            let surface = super::contact(&tile, x, y, z + 0.12, 0);
            assert!(
                (surface - z).abs() < 0.01,
                "wheel at {x},{y} road={z} contact={surface}"
            );
        }
    }
    // The real pavement half a metre past the eastern kerb stays raised.
    let y = 2179.;
    let road = super::contact(&tile, -3248.35, y, tile.world.ground(-3248.35, y), 0);
    let walk = super::contact(&tile, -3247.35, y, tile.world.ground(-3247.35, y), 0);
    assert!(
        (0.10..0.15).contains(&(walk - road)),
        "kerb {road} to {walk}"
    );
    Ok(())
}

#[test]
#[ignore = "uses the installed native Praha bank"]
fn lazarska_drive_lanes_stay_inside_the_kerb_by_the_living_street_sign() -> anyhow::Result<()> {
    use sop_core::network::{DriveGraph, RawStreetEdge};
    let city = City::open()?;
    let tile = city.tile(TileId(56, 60))?;
    let worker = tile.world.traffic_signs.get().unwrap().worker();
    let origin = f64::from(-3247.4_f32) * 1e5 + f64::from(2174.6_f32);
    let (part, plate) = worker
        .traffic
        .as_ref()
        .unwrap()
        .posts
        .iter()
        .enumerate()
        .find(|(_, p)| p.from.contains(&origin))
        .expect("Magdalény Rettigové");
    assert!(!plate.wall && plate.signs.contains(&34));
    let pole = worker
        .posts
        .iter()
        .find(|p| p.mesh == 0 && p.part == part as i32)
        .unwrap();
    // Position used by the tyre-physics regression.
    assert!((pole.x + 3246.62476).hypot(pole.y - 2175.06016) < 0.02);
    let raw: serde_json::Value =
        serde_json::from_slice(&ready(city.files.read("tiles/56_60.json")).unwrap())?;
    let mut graph = DriveGraph::default();
    let _roads = graph
        .add_batch(serde_json::from_value::<Vec<RawStreetEdge>>(
            raw["drive"].clone(),
        )?)
        .unwrap();
    for id in ["25656665>27024738>0", "27024738>25656665>0"] {
        let path = graph
            .edges()
            .iter()
            .find(|r| r.raw().id == id)
            .unwrap()
            .path();
        assert!(project(path, pole.x, pole.y, 0., path.length()).d > 2.5);
        let steps = (path.length() * 4.).ceil() as usize;
        for i in 0..=steps {
            let at = path.at(i as f64 * path.length() / steps as f64);
            let (s, c) = at.ang.sin_cos();
            for side in [-1.3, 0., 1.3] {
                assert_eq!(
                    tile.world.road_at(at.x + s * side, at.y - c * side),
                    Some(true),
                    "{id} {i}/{steps} {side}"
                );
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "uses the installed native Praha bank"]
fn olsanska_crossing_sign_stays_clear_of_both_roads() -> anyhow::Result<()> {
    let city = City::open()?;
    let (path, _, end) = city.line9()?;
    let south = city.tile(TileId(69, 62))?;
    let north = city.tile(TileId(69, 63))?;
    let poles = south.world.traffic_signs.get().unwrap().worker();
    // The sign worker groups plates by the original float coordinates.
    // Keep the give-way sign, its orientation and its physical post.
    let origin = f64::from(91.9_f32) * 1e5 + f64::from(2676.6_f32);
    let (part, plate) = poles.traffic.as_ref().unwrap().posts.iter().enumerate()
        .find(|(_, p)| p.from.contains(&origin)).expect("give way at Olšanská");
    assert!(!plate.wall && plate.signs.contains(&4));
    assert!((plate.angle - 178_f64.to_radians()).abs() < 1e-6);
    let pole = poles.posts.iter().find(|p| p.mesh == 0 && p.part == part as i32).unwrap();
    assert!((pole.x - 89.11677).hypot(pole.y - 2675.69664) < 0.02);
    assert!(project(&path, pole.x, pole.y, 0., end).d > 2.2);
    // The old post was four metres into the next tile, on the sett
    // crossing. Its owner could not see that road.
    let old = [89.43087, 2684.69116];
    assert_eq!(south.world.road_at(old[0], old[1]), None);
    assert_eq!(north.world.road_at(old[0], old[1]), Some(true));
    for tile in [south, north] {
        for p in &tile.world.traffic_signs.get().unwrap().worker().posts {
            assert!((p.x - old[0]).hypot(p.y - old[1]) > 1., "{p:?}");
        }
    }
    Ok(())
}

#[test]
#[ignore = "uses the installed native Praha bank"]
fn both_line9_tracks_are_continuous_and_clear() -> anyhow::Result<()> {
    let city = City::open()?;
    let index = &city.index;
    let (path, departure, end) = city.line9()?;
    let position = |s| {
        let p = path.at(s);
        [p.x, p.y]
    };
    let load = |(i, j)| -> anyhow::Result<_> {
        let tile = city.tile(TileId(i, j))?;
        let w = &tile.world;
        let signs = w
            .traffic_signs
            .get()
            .unwrap_or_else(|| panic!("traffic signs {i}_{j}: {:?}", w.traffic_signs_error.get()));
        for post in &signs.worker().posts {
            let p = project(&path, post.x, post.y, 0., end);
            if p.d >= 1.8 {
                continue;
            }
            let [x, y] = position(p.s);
            let level = w.tram_level(x, y).unwrap_or(0);
            let h = w.raw_level_height(x, y, level);
            assert!(
                (h - post.z).abs() > 3.5,
                "post on track in {i}_{j} at {} m, offset {}",
                p.s,
                p.d
            );
        }
        let rails = index_rails(&tile);
        Ok((tile, rails))
    };
    let mut tiles = BTreeMap::new();
    let mut support = Support::default();
    let mut last: Option<(f64, f64)> = None;
    let pivot = SECTION / 2. - 1.6;
    let mut peaks = [[0_f64; 2]; 2];
    for k in 0..=(end * 4.) as usize {
        let s = k as f64 / 4.;
        let [x, y] = position(s);
        let (a, b) = (position(s + pivot), position(s - pivot));
        let c = [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.];
        let (dx, dy) = (a[0] - b[0], a[1] - b[1]);
        let len = dx.hypot(dy);
        let (u, v) = (dx / len, dy / len);
        let (i, j) = home(index, [x, y]);
        for p in [
            a,
            b,
            c,
            [x, y],
            [x + 1.25 * v, y - 1.25 * u],
            [x - 1.25 * v, y + 1.25 * u],
        ] {
            let id = home(index, p);
            if !tiles.contains_key(&id) {
                tiles.retain(|&(m, n): &Cell, _| (m - i).abs() <= 1 && (n - j).abs() <= 1);
                tiles.insert(id, load(id)?);
            }
        }
        let world = |p| tiles[&home(index, p)].0.world.as_ref();
        let level = support.track_tram(world(c), c[0], c[1]);
        let bogie = |p: Point| support.sample_bogie(world(p), p[0], p[1]);
        let pitch = (bogie(a) - bogie(b)).atan2(2. * pivot).to_degrees();
        let w = world([x, y]);
        let z = w.level_height(x, y, level);
        let h = if z.is_finite() { z } else { w.ground(x, y) };
        assert!(
            pitch.is_finite() && h.is_finite(),
            "missing support at {s} m"
        );
        if let Some((height, angle)) = last {
            let step = (h - height).abs();
            let kink = (pitch - angle).abs();
            assert!(
                step < 0.06 && kink < 0.5,
                "step {step} m or pitch change {kink}° at {s} m"
            );
            let peak = &mut peaks[usize::from(s >= departure)];
            *peak = [peak[0].max(step), peak[1].max(kink)];
        }
        last = Some((h, pitch));
        check_rails(&tiles, [x, y], [u, v], h, s);
    }
    for (name, length, peak) in [
        ("Řepy", departure, peaks[0]),
        ("Spojovací", end - departure, peaks[1]),
    ] {
        eprintln!(
            "Line 9 from {name} for {length:.1} m, max step {:.4} m per 25 cm, max pitch change {:.3}°",
            peak[0], peak[1]
        );
    }
    Ok(())
}
