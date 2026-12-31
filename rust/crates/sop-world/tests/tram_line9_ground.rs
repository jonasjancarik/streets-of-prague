//! Line 9 track, streaming and scenery regressions.
//! Uses the same streamed worlds, cooked ground triangles and route as native.
use sop_world::{
    AssetSource, MapIndex,
    physics_source::Kind,
    streaming::TileId,
    tile_job::{PreparedTile, TileBytes},
};
use std::{
    future::Future,
    path::PathBuf,
    sync::Arc,
    task::{Context, Poll, Waker},
};

#[cfg(feature = "landmark-assets")]
#[path = "tram_line9_ground/spojovaci.rs"]
mod spojovaci;

#[path = "tram_line9_ground/walkers.rs"]
mod walkers;

struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(p)) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    match std::pin::pin!(f)
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("file read deferred"),
    }
}

fn along(points: &[[f64; 2]], mut distance: f64, lateral: f64) -> [f64; 2] {
    for pair in points.windows(2) {
        let ([x, y], [u, v]) = (pair[0], pair[1]);
        let dx = u - x;
        let dy = v - y;
        let len = dx.hypot(dy);
        if len > 0. && distance <= len {
            return [
                x + (distance * dx - lateral * dy) / len,
                y + (distance * dy + lateral * dx) / len,
            ];
        }
        distance -= len;
    }
    panic!("station lies outside route")
}

// The static render overlay is independent of the vehicle. Check both pairs
// of rail heads along each surveyed strip, including the seam inside the bore.
fn check_grooves(tile: &PreparedTile) {
    use sop_world::static_tram::Kind as Draw;
    let overlay = tile.static_tram.as_ref().unwrap().as_ref().unwrap();
    let w = &tile.world;
    let levels = w.tiles[0].metadata.deck_rails.as_ref().unwrap();
    let rails = levels.iter().filter(|r| r.level == -1).collect::<Vec<_>>();
    assert_eq!(
        rails.len(),
        2,
        "a tunnel needs a centreline for each direction"
    );
    let points = overlay
        .parts
        .iter()
        .filter(|p| p.level == -1 && p.kind == Draw::Rail)
        .flat_map(|p| &p.vertices)
        .map(|v| {
            [
                f64::from(v.position[0]),
                -f64::from(v.position[2]),
                f64::from(v.position[1]),
            ]
        })
        .collect::<Vec<_>>();
    assert!(!points.is_empty(), "no tram grooves on the tunnel floor");
    let mut matched = 0;
    let mut error = 0f64;
    let mut per_side = [[0; 2]; 2];
    for [x, y, z] in points {
        let h = w.raw_level_height(x, y, -1);
        if !h.is_finite() {
            continue;
        }
        let mut closest = (f64::INFINITY, 0, 0.);
        for (i, rail) in rails.iter().enumerate() {
            for s in rail.pts.windows(2) {
                let [a, b] = s[0];
                let [u, v] = s[1];
                let dx = u - a;
                let dy = v - b;
                let len = dx.hypot(dy);
                let d = ((x - a) * dx + (y - b) * dy) / len;
                let side = ((y - b) * dx - (x - a) * dy) / len;
                let distance = (d - d.clamp(0., len)).hypot(side);
                if distance < closest.0 {
                    closest = (distance, i, side);
                }
            }
        }
        if (0.25..1.35).contains(&closest.0) {
            per_side[closest.1][usize::from(closest.2 > 0.)] += 1;
        }
        error = error.max((z - h - 0.05).abs());
        matched += 1;
    }
    eprintln!(
        "Wilsonova rail overlay {:?} matched {matched} gap {error:.5} both tracks {per_side:?}",
        overlay.tile
    );
    assert!(per_side.iter().flatten().all(|n| *n > 1));
    assert!(error < 0.005, "rails separated from the tunnel floor");
}

fn contact(tile: &PreparedTile, x: f64, y: f64, h: f64, level: i32) -> f64 {
    let mut best = f64::NAN;
    for layer in tile.physics.as_ref().unwrap().as_ref().unwrap().layers() {
        if layer.level() != level
            || !matches!(
                layer.kind(),
                Kind::Terrain | Kind::Road | Kind::Kerb | Kind::TunnelFloor | Kind::BridgeDeck
            )
        {
            continue;
        }
        let [ox, oy, oz] = layer.origin();
        let x = x - ox;
        let y = y - oy;
        for indices in layer.triangles() {
            let [[a, b, c], [d, e, f], [u, v, w]] = indices.map(|i| layer.positions()[i as usize]);
            if x < a.min(d).min(u) - 1e-6
                || x > a.max(d).max(u) + 1e-6
                || y < b.min(e).min(v) - 1e-6
                || y > b.max(e).max(v) + 1e-6
            {
                continue;
            }
            let det = (d - a) * (v - b) - (e - b) * (u - a);
            if det.abs() < 1e-10 {
                continue;
            }
            let m = ((x - a) * (v - b) - (y - b) * (u - a)) / det;
            let n = ((d - a) * (y - b) - (e - b) * (x - a)) / det;
            if m >= -1e-6 && n >= -1e-6 && m + n <= 1.000001 {
                let z = c + m * (f - c) + n * (w - c) + oz;
                if !best.is_finite() || (z - h).abs() < (best - h).abs() {
                    best = z
                }
            }
        }
    }
    best
}

fn mesh_height(tile: &PreparedTile, [x, y]: [f64; 2], z: f64, level: i32) -> f64 {
    let h = contact(tile, x, y, z, level);
    // The mask for level selection is rasterised, whereas the floor
    // polygon ends at the physical portal line. On their shared seam
    // the open approach and the tunnel have the same road height.
    if !h.is_finite() && level == -1 && (tile.world.level_height(x, y, 0) - z).abs() < 0.005 {
        return contact(tile, x, y, z, 0);
    }
    h
}

type Neighbourhood = std::collections::BTreeMap<(i32, i32), PreparedTile>;
fn home(index: &MapIndex, [x, y]: [f64; 2]) -> (i32, i32) {
    (
        ((x + index.origin[0]) / index.tile).floor() as i32,
        ((y + index.origin[1]) / index.tile).floor() as i32,
    )
}

fn check_end<'a>(tile_at: &impl Fn([f64; 2]) -> &'a PreparedTile, points: &[[f64; 2]], end: i32) {
    let mut error = 0f64;
    let mut peak = (0., 0., 0.);
    for d in [-0.72, 0., 0.72] {
        let mut support = sop_core::support::Support::default();
        for tick in -36..=36 {
            let s = f64::from(end) + f64::from(tick) * 0.1;
            let p @ [x, y] = along(points, s, d);
            let tile = tile_at(p);
            let w = tile.world.as_ref();
            let level = support.track_tram(w, x, y);
            let z = support.sample(w, x, y);
            let h = mesh_height(tile, p, z, level);
            let diff = (z - h).abs();
            if !diff.is_finite() || diff > error {
                error = diff;
                peak = (s, d, z);
            }
        }
    }
    eprintln!("Wilsonova portal {end} gap={error:.5} at {peak:.3?}");
    assert!(error < 0.03, "portal {end}: {error} m near {peak:?}");
}

fn passage(
    index: &MapIndex,
    data: &Neighbourhood,
    points: &[[f64; 2]],
    from: i32,
    to: i32,
    ends: [i32; 2],
) {
    let tile_at = |p| &data[&home(index, p)];
    let at = |p| tile_at(p).world.as_ref();
    let mut peak = [(0., 0); 5];
    let mut previous = [f64::NAN; 5];
    let mut support = std::array::from_fn::<_, 5, _>(|_| sop_core::support::Support::default());
    let mut error = 0f64;
    for s in from..=to {
        for (i, d) in [-1., -0.5, 0., 0.5, 1.].into_iter().enumerate() {
            let p @ [x, y] = along(points, f64::from(s), d);
            let w = at(p);
            let level = support[i].track_tram(w, x, y);
            let z = support[i].sample(w, x, y);
            assert!(
                z.is_finite() && (-1..=0).contains(&level),
                "station {s} on {level} at {z}"
            );
            if (previous[i] - z).abs() > peak[i].0 {
                peak[i] = ((previous[i] - z).abs(), s)
            }
            previous[i] = z;
            if i == 2 {
                let h = mesh_height(tile_at(p), p, z, level);
                assert!(h.is_finite(), "missing contact face at {s}");
                error = error.max((z - h).abs());
                if (ends[0] - 10..=ends[1] + 10).contains(&s) {
                    for eye in [1.88, 2.26] {
                        assert!(w.sees_tram_portal([x, z + eye, -y]), "blocked view at {s}");
                    }
                    assert!(!w.sees_tram_portal([x, z + 6., -y]));
                    assert!(!w.sees_tram_portal([x, z + 140., -y]));
                }
                if (ends[0] + 4..=ends[1] - 4).contains(&s) {
                    assert_eq!(level, -1, "lost tunnel at {s}");
                    let mut cold = sop_core::support::Support::default();
                    assert_eq!(cold.track_tram(w, x, y), level, "fresh support at {s}");
                }
            }
        }
    }
    // Sample one level at the middle of a 7 m wheelbase, then project
    // both bogies onto it, exactly as the section is pitched in the game.
    let mut section = sop_core::support::Support::default();
    let mut worst = (0., 0.);
    for tick in (from + 4) * 5..=(to - 4) * 5 {
        let s = f64::from(tick) * 0.2;
        let [a, b] = along(&points, s - 3.5, 0.);
        let [c, d] = along(&points, s + 3.5, 0.);
        let x = (a + c) * 0.5;
        let y = (b + d) * 0.5;
        section.track_tram(at([x, y]), x, y);
        let slope =
            (section.sample_bogie(at([c, d]), c, d) - section.sample_bogie(at([a, b]), a, b)).abs()
                / 7.;
        assert!(slope.is_finite());
        if slope > worst.0 {
            worst = (slope, s);
        }
    }

    eprintln!("Wilsonova {from} bogie {worst:.4?} max_1m {peak:.3?} mesh {error:.4}");
    assert!(worst.0 < 0.081, "section at {worst:?}");
    assert!(
        peak[2].0 < 0.12 && peak.iter().all(|p| p.0 < 0.16),
        "steps {peak:?}"
    );
    assert!(error < 0.03, "ground mismatch of {error} m");
    for end in ends {
        check_end(&tile_at, points, end);
    }
}

#[test]
#[ignore = "uses the installed native Praha bank"]
fn line9_wilsonova_both_directions() {
    let files = Files(PathBuf::from(std::env::var_os("SOP_PRAGUE_DATA").unwrap()));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let routes: serde_json::Value =
        serde_json::from_slice(&ready(files.read("lines.json")).unwrap()).unwrap();
    let line = routes["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["ref"] == "9")
        .unwrap();
    let points: Vec<[f64; 2]> = serde_json::from_value(line["pts"].clone()).unwrap();
    use sop_world::ground_quality::Spacing;
    for spacing in [
        None,
        Some(Spacing::default()),
        Some(Spacing { fine: 4., flat: 8. }),
    ] {
        eprintln!("Wilsonova spacing {spacing:?}");

        let mut data = Neighbourhood::new();
        for (from, to, ends) in [
            (11776, 11950, [11800, 11867]),
            (22920, 23096, [23006, 23069]),
        ] {
            for s in from..=to {
                for d in [-1., 0., 1.] {
                    let (i, j) = home(&index, along(&points, f64::from(s), d));
                    data.entry((i, j)).or_insert_with(|| {
                        let home = TileId(i, j);
                        let bytes = ready(TileBytes::fetch(&files, &index, home)).unwrap();
                        let bytes = if let Some(spacing) = spacing {
                            bytes.with_ground_spacing(spacing).unwrap()
                        } else {
                            bytes.with_source_ground()
                        };
                        let tile = bytes
                            .with_static_tram_request(sop_world::static_tram::Request::Requested)
                            .with_ground_work(
                                sop_world::ground_work::Profile::NativeFullCityCache49,
                            )
                            .build_r1(index.clone(), Some(sources.clone()), None, || false)
                            .unwrap();
                        if home.1 == 63 && matches!(home.0, 60 | 61) {
                            check_grooves(&tile);
                        }

                        tile
                    });
                }
            }
            passage(&index, &data, &points, from, to, ends);
        }
    }
}

#[cfg(feature = "landmark-assets")]
fn zizkov_tile(
    files: &Files,
    index: &Arc<MapIndex>,
    sources: &Arc<sop_world::tile_sources::TileSources>,
    catalogue: &Arc<sop_world::native_bins::Catalogue>,
    id: TileId,
    capture: bool,
) -> sop_world::tile_job::PreparedTile {
    use sop_world::tile_job::physics_budget::WorkerBudget;
    let mut bytes = ready(TileBytes::fetch(files, index, id))
        .unwrap()
        .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
        .with_worker_budget(WorkerBudget::Generated)
        .with_roof_clutter(false)
        .with_standing_request(sop_world::standing_trees::Request::Requested)
        .with_static_tram_request(sop_world::static_tram::Request::Requested)
        .with_land_use_request(sop_world::land_use::Request::Requested)
        .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested)
        .with_ground_relief_request(sop_world::ground_relief::Request::Requested);
    if capture {
        bytes = bytes
            .with_ground_spacing(sop_world::ground_quality::Spacing { fine: 4., flat: 8. })
            .unwrap();
        ready(bytes.fetch_landmarks(
            &Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public")),
            index,
            sources,
            &[],
        ))
        .unwrap();
    }
    ready(bytes.fetch_shell(files, index, sop_world::building_shell::Request::Requested));
    ready(bytes.fetch_ground_relief(files, index));
    ready(bytes.fetch_traffic_signs(files, index, sources, Default::default(), &|| false)).unwrap();
    if capture {
        bytes
            .build_r1(
                index.clone(),
                Some(sources.clone()),
                Some(catalogue.clone()),
                || false,
            )
            .unwrap()
    } else {
        bytes
            .build_with_sources_and_coverage_and_bins(
                index.clone(),
                Some(sources.clone()),
                &[],
                Some(catalogue.clone()),
                || false,
            )
            .unwrap()
    }
}

#[cfg(feature = "landmark-assets")]
#[test]
#[ignore = "uses the installed native Praha bank and the public Ambrožova model"]
fn line9_biskupcova_keeps_tree_identity_across_an_upgrade() {
    let files = Files(PathBuf::from(std::env::var_os("SOP_PRAGUE_DATA").unwrap()));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let catalogue = Arc::new(
        sop_world::native_bins::Catalogue::decode(
            index.clone(),
            &ready(files.read("street-furniture.json")).unwrap(),
            &ready(files.read("lamps.bin.gz")).unwrap(),
        )
        .unwrap(),
    );
    let id = TileId(71, 65);
    let visual = zizkov_tile(&files, &index, &sources, &catalogue, id, false);
    let capture = zizkov_tile(&files, &index, &sources, &catalogue, id, true);
    let models = &capture.world.landmarks;
    assert!(visual.world.landmarks.sites().next().is_none());
    assert!(models.errors.is_empty(), "{:?}", models.errors);
    assert!(models.sites().any(|m| m.model.name.as_ref() == "ambrozova"));

    let before = visual.world.standing.as_ref().unwrap();
    let after = capture.world.standing.as_ref().unwrap();
    // In the old visual-only build the plant in slot 24 became a different
    // tree 86 m away. Exercise an actual fallen state across that boundary.
    let slot = (24..before.instances.count())
        .find(|&i| before.breakable(i).is_some())
        .unwrap();
    assert!(before.snap(slot, 0.4));
    assert!(before.set_fall_angle(slot, 0.7));
    assert!(!after.down(slot));
    after.inherit_runtime(before).unwrap();
    assert!(after.down(slot));
    assert_eq!(after.ground(slot), before.ground(slot));
    assert_eq!(after.matrix(slot), before.matrix(slot));
    assert_eq!(before.occupancy_revision(), after.occupancy_revision());
    assert!((0..after.instances.count()).all(|i| after.down(i) == (i == slot)));
}
