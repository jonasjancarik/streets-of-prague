//! Compare placement and mutable overlays with a prepared map and i_j tile IDs.
//! --landmarks PUBLIC --furniture --upgrade also rebuilds a full R1 packet
//! under cache pressure. It never publishes an actual Rapier scene or GPU page.
//! Insert --queries-only before --upgrade to exercise the private pedestrian
//! builder. Leave it out to check ordinary support preparation.
#[path = "placement_support/land_record.rs"]
mod land_record;
use anyhow::Result;
use sop_world::{AssetSource, streaming::TileId, tile_sources::TileSources};
use sop_world::{MapIndex, tile_job::TileBytes};
use std::sync::Arc;
use std::{
    future::Future,
    path::PathBuf,
    task::{Context as TaskContext, Poll, Waker},
};

pub struct Files(pub PathBuf);
impl AssetSource for Files {
    async fn read(&self, key: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(key))?)
    }
    async fn read_optional(&self, key: &str) -> Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(key)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
}
pub fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("immediate actual file fixture"),
    }
}

use sop_core::play::Ground;
use sop_world::bounded::World;
use std::time::Instant;

fn compare(a: &World, b: &World, x: f64, y: f64, hits: &mut [usize; 5]) {
    let z = a.ground(x, y);
    assert_eq!(z.to_bits(), b.ground(x, y).to_bits(), "ground at {x},{y}");
    assert_eq!(
        a.rooftop_owned(x, y).to_bits(),
        b.rooftop_owned(x, y).to_bits(),
        "roof at {x},{y}"
    );
    let road = a.road_at(x, y);
    assert_eq!(road, b.road_at(x, y), "road at {x},{y}");
    hits[0] += usize::from(road == Some(true));
    hits[1] += usize::from(a.rooftop_owned(x, y) > z + 1.);
    for value in [0, 255] {
        assert_eq!(
            a.placement_raw(x, y, value),
            b.placement_raw(x, y, value),
            "base at {x},{y}"
        );
        assert_eq!(
            a.crowd_grid_at(x, y, value),
            b.crowd_grid_at(x, y, value),
            "crowd at {x},{y}"
        );
    }
    hits[2] += usize::from(a.crowd_grid_at(x, y, 0) != 0);
    for level in [-1, 0, 1] {
        let h = a.level_height(x, y, level);
        assert_eq!(
            h.to_bits(),
            b.level_height(x, y, level).to_bits(),
            "level at {x},{y}"
        );
        assert_eq!(
            a.walker_cell_with_base(x, y, level, z, None),
            b.walker_cell_with_base(x, y, level, z, None),
            "step at {x},{y}"
        );
        if level != 0 && h.is_finite() && (h - z).abs() > 0.05 {
            hits[3] += 1;
        }
    }
    for up in [0., 1.] {
        let fence = a.crowd_fence(x, y, 0.2, up, &|_, _| true).unwrap();
        assert_eq!(
            fence,
            b.crowd_fence(x, y, 0.2, up, &|_, _| true).unwrap(),
            "fence at {x},{y}"
        );
        hits[4] += usize::from(fence);
    }
}

// Sample the full lateral search at the stations used by measure_sides.
// Include points beyond its first obstacle so this covers every early exit.
// This compares immutable tile-local answers, not the live furniture overlay.
#[derive(serde::Deserialize)]
struct Retry {
    id: String,
    pts: Vec<[f64; 2]>,
    width: f64,
    length: f64,
    station: f64,
    point: [f64; 2],
    missing: Vec<String>,
}

impl Retry {
    fn probes(&self, mut visit: impl FnMut(f64, f64)) -> Result<()> {
        let path = sop_core::network::Polyline::new(self.pts.clone())
            .map_err(|e| anyhow::anyhow!("invalid retry path {}: {e:?}", self.id))?;
        let p = path.at(self.station);
        anyhow::ensure!(
            (path.length() - self.length).abs() < 1e-5
                && (p.x - self.point[0]).hypot(p.y - self.point[1]) < 1e-5,
            "changed station on {}",
            self.id
        );
        let n = 2usize.max((path.length() / 3.).round() as usize + 1);
        anyhow::ensure!(
            n <= 65536 && self.width.is_finite() && self.width > 0.,
            "invalid survey dimensions"
        );
        let far = 14f64.min(self.width / 2. + 6.);
        for i in 0..=n {
            let at = if i == n {
                self.station
            } else {
                path.length() * i as f64 / (n - 1) as f64
            };
            let p = path.at(at);
            visit(p.x, p.y);
            for sign in [1., -1.] {
                let mut d = 0.25;
                while d <= far {
                    visit(p.x + sign * p.ang.sin() * d, p.y - sign * p.ang.cos() * d);
                    d += 0.25;
                }
            }
        }
        Ok(())
    }
}

#[derive(serde::Deserialize)]
struct LiveQuery {
    i: i32,
    j: i32,
    x: f64,
    y: f64,
    #[serde(flatten)]
    kind: LiveKind,
}
#[derive(serde::Deserialize)]
#[serde(tag = "message", rename_all = "lowercase")]
enum LiveKind {
    Cell {
        cell: u8,
        furniture: u8,
        market: bool,
        published: bool,
        models: usize,
    },
    Road {
        road: Option<bool>,
    },
    Fence {
        radius: f64,
        up: f64,
        hit: bool,
    },
}
impl LiveQuery {
    fn check(
        &self,
        world: &World,
        receipt: Option<&sop_world::native_benches::Receipt>,
        observed: bool,
    ) -> Result<()> {
        let (x, y) = (self.x, self.y);
        match self.kind {
            LiveKind::Road { road } => {
                anyhow::ensure!(world.road_at(x, y) == road, "live road mismatch at {x},{y}");
            }
            LiveKind::Cell {
                cell,
                furniture,
                market,
                published,
                models,
            } => {
                anyhow::ensure!(
                    !observed || models == world.landmarks.replacements.len(),
                    "live model count mismatch at {x},{y}"
                );
                // Never infer publication from a candidate receipt. Detect
                // stale or detached contributors before trusting this replay.
                let overlay = |r: &sop_world::native_benches::Receipt| {
                    if market {
                        255
                    } else if published {
                        r.standing_cell(0, x, y, 0, |_| false)
                    } else {
                        0
                    }
                };
                let receipt =
                    receipt.ok_or_else(|| anyhow::anyhow!("no live furniture receipt"))?;
                anyhow::ensure!(
                    overlay(receipt) == furniture,
                    "live furniture change or stale owner at {x},{y}"
                );
                anyhow::ensure!(
                    world.crowd_grid_at(x, y, furniture) == cell,
                    "live crowd cell mismatch at {x},{y}"
                );
            }
            LiveKind::Fence { radius, up, hit } => {
                let blocked = |w: &World| w.crowd_fence(x, y, radius, up, &|_, _| true).unwrap();
                anyhow::ensure!(
                    blocked(world) == hit,
                    "live fence mismatch or off-owner blocker at {x},{y}"
                );
            }
        }
        Ok(())
    }
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let files = Files(PathBuf::from(args.next().expect("prepared map directory")));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(TileSources::fetch(&files))?);
    // Optional full-build replay. Digesting output is outside the timer.
    let mut args = args.peekable();
    let land = args.next_if(|a| a == "--land").is_some();
    let record = land && args.next_if(|a| a == "--record").is_some();
    // --land --record [--write-bank DIR | --read-bank DIR] [--promote]
    let index_bank = record && args.next_if(|a| a == "--index-bank").is_some();
    let replay = if record {
        args.next_if(|a| a == "--replay-bank")
            .map(|_| PathBuf::from(args.next().expect("trusted replay directory")))
    } else {
        None
    };
    let bank_dir = if record {
        if let Some(flag) = args.next_if(|a| a == "--write-bank" || a == "--read-bank") {
            let path = PathBuf::from(args.next().expect("land record directory"));
            let write = flag == "--write-bank";
            if write {
                std::fs::create_dir(&path)?;
            } else {
                anyhow::ensure!(path.is_dir(), "missing land record directory");
            }
            Some((path, write))
        } else {
            None
        }
    } else {
        None
    };
    let promote = args.next_if(|a| a == "--promote").is_some();
    let cancel = args.next_if(|a| a == "--cancel").is_some();
    anyhow::ensure!(
        (!promote || land) && (!cancel || promote),
        "use --land --promote [--cancel]"
    );
    anyhow::ensure!(
        !index_bank || matches!(bank_dir, Some((_, false))),
        "index requires --read-bank"
    );
    anyhow::ensure!(
        replay.is_none() || (promote && !cancel && !index_bank && bank_dir.is_none()),
        "replay requires --promote and no other record modes"
    );
    let chunks = args.next_if(|a| a == "--chunks").is_some();
    anyhow::ensure!(!(land && chunks), "choose either land or chunk replay");
    let assets = args
        .next_if(|a| a == "--landmarks")
        .map(|_| Files(PathBuf::from(args.next().expect("public assets directory"))));
    let catalogue = if args.next_if(|a| a == "--furniture").is_some() {
        Some(Arc::new(sop_world::native_bins::Catalogue::from_map(
            index.clone(),
            ready(files.read("street-furniture.json"))?,
            &ready(files.read("lamps.bin.gz"))?,
        )?))
    } else {
        None
    };
    let queries_only = args.next_if(|a| a == "--queries-only").is_some();
    let upgrade = args.next_if(|a| a == "--upgrade").is_some();
    anyhow::ensure!(
        !upgrade || (!chunks && !land && catalogue.is_some() && assets.is_some()),
        "--upgrade needs --landmarks PUBLIC --furniture and both builders"
    );
    let live: Vec<LiveQuery> = if args.next_if(|a| a == "--live").is_some() {
        anyhow::ensure!(
            catalogue.is_some() && !land && !chunks,
            "live replay needs --furniture and both builders"
        );
        let bytes = std::fs::read(args.next().expect("live report"))?;
        let rows: Vec<LiveQuery> = serde_json::from_slice(&bytes)?;
        anyhow::ensure!(!rows.is_empty() && rows.len() <= 200000, "live report size");
        rows
    } else {
        Vec::new()
    };
    let mut live_checked = std::collections::BTreeSet::new();
    let mut occupied = 0usize;
    let mut movable = 0usize;
    let mut overlaps = 0usize;
    let mut removals = 0usize;
    let mut furniture_cleared = 0usize;
    let retries: Vec<Retry> = if args.next_if(|a| a == "--paths").is_some() {
        anyhow::ensure!(!chunks && !land, "choose paths or a mesh replay");
        let bytes = std::fs::read(args.next().expect("path report"))?;
        let paths: Vec<Retry> = serde_json::from_slice(&bytes)?;
        anyhow::ensure!(!paths.is_empty(), "empty path report");
        paths
    } else {
        Vec::new()
    };
    let mut checked = std::collections::BTreeSet::new();
    let mut touched = 0usize;
    let mut probes = 0usize;
    let mut fence_hits = 0usize;
    let mut released = 0usize;
    let mut sections = 0usize;
    let mut across = 0usize;
    let mut dropped = 0usize;
    let mut freed = 0usize;
    let mut passed = 0;
    let mut fallback = 0;
    let mut hits = [0; 5];
    for key in args {
        let (i, j) = key.split_once('_').expect("tile i_j");
        let id = TileId(i.parse()?, j.parse()?);
        // Cold placement jobs can precede the visual landmark upgrade.
        // Match the observed stage per tile. The per-query count check
        // still rejects a trace spanning incompatible generations.
        let cold = live
            .iter()
            .any(|q| TileId(q.i, q.j) == id && matches!(q.kind, LiveKind::Cell { models: 0, .. }));
        let prepare = |cold: bool| -> Result<TileBytes> {
            let mut input = ready(TileBytes::fetch(&files, &index, id))?
                .with_source_ground()
                .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
                .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested);
            ready(input.fetch_shell(
                &files,
                &index,
                sop_world::building_shell::Request::Requested,
            ));
            ready(input.fetch_traffic_signs(
                &files,
                &index,
                &sources,
                Default::default(),
                &|| false,
            ))?;
            if let Some(assets) = assets.as_ref().filter(|_| !cold) {
                ready(input.fetch_landmarks_with_neighbors(
                    assets,
                    &files,
                    &index,
                    &sources,
                    &[],
                    &[],
                ))?;
            }
            if assets.is_some() || !live.is_empty() {
                input = input.with_standing_request(sop_world::standing_trees::Request::Requested);
            }
            Ok(input)
        };
        let full = prepare(cold)?.with_land_use_request(sop_world::land_use::Request::Requested);
        let start = Instant::now();
        let full = if promote {
            full.defer_land_mesh()
        } else {
            full
        };
        let a = full.build_with_sources_and_coverage_and_bins(
            index.clone(),
            Some(sources.clone()),
            &[],
            catalogue.clone(),
            || false,
        )?;
        let full_time = start.elapsed();
        if land {
            if let Some(dir) = &replay {
                let read = Instant::now();
                if let Some(hit) = land_record::replay(dir, id, &a) {
                    let elapsed = start.elapsed();
                    let triangles: usize = hit.parts.iter().map(|p| p.indices.len() / 3).sum();
                    eprintln!(
                        "{key} hit_us={} parts_heap={}",
                        read.elapsed().as_micros(),
                        hit.heap
                    );
                    let digest = land_digest(&hit.parts, true)?;
                    eprintln!("{key} geometry={}", land_digest(&hit.parts, false)?);
                    // Offline result only. Report base plus decoded arrays,
                    // without creating a live Prepared receipt or GPU owner.
                    println!(
                        "{key} {} {} {} {} {} {} {digest}",
                        elapsed.as_micros(),
                        hit.authored,
                        triangles,
                        hit.parts.len(),
                        a.cpu_budget_bytes + hit.heap,
                        hit.work
                    );
                    passed += 1;
                    continue;
                }
                eprintln!("{key} miss");
            }
            use sop_world::streaming::{Budget, Cache, Demand, Readiness};
            let mut cache = Cache::new(Budget {
                tiles: 1,
                jobs: 1,
                cpu_bytes: 512 * 1024 * 1024,
                gpu_bytes: 1024,
            })?;
            let a = if promote {
                anyhow::ensure!(
                    a.deferred_land.is_some() && matches!(a.land_use, Ok(None)),
                    "missing recipe {key}"
                );
                let mut d = Demand {
                    tile: id,
                    priority: 0,
                    cpu_required: true,
                    gpu_requested: false,
                    required: false,
                };
                cache.reconcile([d])?;
                let t = cache.requests()[0];
                let base = a.cpu_budget_bytes;
                assert!(cache.finish(t, Ok((a, base))));
                assert!(cache.begin_land(t, 0).is_none());
                d.gpu_requested = true;
                cache.reconcile([d])?;
                assert!(cache.begin_land(t, 1).is_none());
                let loan = cache
                    .reserve_temporary_cpu(cache.cpu_headroom() - 1)
                    .expect("pressure");
                assert!(cache.begin_land(t, 0).is_none());
                drop(loan);
                let job = cache.begin_land(t, 0).expect("promotion");
                assert!(cache.begin_land(t, 0).is_none());
                assert_eq!(cache.counts().pending_jobs, 1);
                if cancel {
                    cache.reconcile([])?;
                    cache.reconcile([d])?;
                    assert!(cache.requests().is_empty());
                    assert!(!cache.finish_land(job.run()));
                    assert_eq!(cache.counts().cpu_bytes, 0);
                    assert_ne!(cache.requests()[0], t);
                    passed += 1;
                    println!("{key} stale cancelled");
                    continue;
                }
                let began = Instant::now();
                let result = job.run();
                assert!(cache.finish_land(result));
                let row = cache.resident(id).unwrap();
                assert_eq!(row.ticket, t);
                assert_eq!(row.readiness, Readiness::Collision);
                assert_eq!(cache.counts().pending_jobs, 0);
                assert_eq!(row.cpu_bytes, cache.counts().cpu_bytes);
                let p = row.payload.as_ref().unwrap();
                assert_eq!(p.cpu_budget_bytes, row.cpu_bytes);
                assert!(p.deferred_land.is_none());
                eprintln!(
                    "{key} promote_us={} retained={} extra={}",
                    began.elapsed().as_micros(),
                    base,
                    row.cpu_bytes - base
                );
                p
            } else {
                &a
            };

            let bank = a
                .land_use
                .as_ref()
                .map_err(|e| anyhow::anyhow!("{key} land: {e}"))?
                .as_ref()
                .expect("requested land");
            if record {
                land_record::check(bank, bank_dir.as_ref())?;
            }
            if index_bank {
                land_record::index(&bank_dir.as_ref().unwrap().0, a, bank)?;
            }
            let digest = land_digest(&bank.parts, true)?;
            if record {
                eprintln!("{key} geometry={}", land_digest(&bank.parts, false)?);
            }
            println!(
                "{key} {} {} {} {} {} {} {digest}",
                full_time.as_micros(),
                bank.stats.authored_polygons,
                bank.stats.triangles,
                bank.parts.len(),
                a.cpu_budget_bytes,
                bank.stats.work
            );
            passed += 1;
            continue;
        }
        if chunks {
            let mut manifest = String::new();
            use sop_world::asset_hash::sha256;
            use std::fmt::Write;
            let mut corners = 0;
            let mut vertices = 0;
            for c in a.chunks.iter() {
                corners += c.indices.len();
                vertices += c.vertices.len();
                writeln!(
                    manifest,
                    "{:?} {:?} {:?} {:?} {:?} {:?} {:?} {}",
                    c.visibility,
                    c.material,
                    c.role,
                    c.double_sided,
                    c.bounds.map(|row| row.map(f32::to_bits)),
                    sha256(bytemuck::cast_slice(&c.vertices)),
                    sha256(bytemuck::cast_slice(&c.indices)),
                    c.retained_bytes()
                )?;
            }
            let digest: String = sha256(manifest.as_bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            println!(
                "{key} {} {corners} {vertices} {} {} {digest}",
                full_time.as_micros(),
                a.chunks.len(),
                a.cpu_budget_bytes
            );
            passed += 1;
            continue;
        }
        let mut a = a;
        for q in live.iter().filter(|q| TileId(q.i, q.j) == id) {
            q.check(
                &a.world,
                a.benches.as_ref().ok().and_then(|r| r.as_deref()),
                true,
            )?;
        }
        let mut full_time = full_time;
        if cold && !a.world.source_roof_readiness().is_ready() && assets.is_some() {
            println!("{key} rebuilding cold baseline with landmark inputs");
            drop(a);
            let full =
                prepare(false)?.with_land_use_request(sop_world::land_use::Request::Requested);
            let start = Instant::now();
            a = full.build_with_sources_and_coverage_and_bins(
                index.clone(),
                Some(sources.clone()),
                &[],
                catalogue.clone(),
                || false,
            )?;
            full_time = start.elapsed();
        }
        // The reference build is outside the simulated cache. The placement
        // loan covers its own inputs and retained result, not the oracle.
        use sop_world::streaming::{Budget, Cache, Demand, Readiness};
        use sop_world::tile_job::physics_budget::WorkerBudget;
        let mut cache = Cache::new(Budget {
            tiles: 1,
            jobs: 1,
            cpu_bytes: 512 * 1024 * 1024,
            gpu_bytes: 1024,
        })?;
        let initial = cache.cpu_headroom();
        let private = upgrade.then(|| {
            let job = cache.claim_preparation(id, 0).unwrap();
            let loan = cache
                .reserve_temporary_cpu(WorkerBudget::SourceSupport.bytes())
                .unwrap();
            assert!(cache.claim_preparation(id, 0).is_none());
            (job, loan)
        });
        let small = prepare(false)?;
        let start = Instant::now();
        let support = if queries_only {
            small.build_placement_with_navigation(index.clone(), sources.clone(), catalogue.clone(), || false)
                .map(|pair| pair.0)
        } else {
            small.build_source_support_with_catalogue(index.clone(), sources.clone(), catalogue.clone(), || false)
        };
        let b = match support {
            Ok(w) => w,
            Err(e) => {
                fallback += 1;
                println!(
                    "{key} fallback {e:#} full_roof={:?} full_errors={:?}",
                    a.world.source_roof_readiness(),
                    a.world.landmarks.errors
                );
                continue;
            }
        };
        let small_time = start.elapsed();
        let held = if let Some((job, mut loan)) = private {
            assert!(cache.finish_preparation(&job));
            assert!(!cache.finish_preparation(&job));
            assert!(cache.resident(id).is_none());
            assert!(!cache.reserve_upload(job.ticket(), 1));
            loan.shrink_to(b.retained_bytes()? + std::mem::size_of_val(&b))?;
            Some((job.ticket(), loan))
        } else {
            None
        };
        assert_eq!(
            a.world.landmark_base_grid_digest(),
            b.world.landmark_base_grid_digest()
        );
        assert_eq!(
            a.world.source_roof_readiness(),
            b.world.source_roof_readiness(),
            "roof readiness {key}"
        );
        assert_eq!(a.world.level_grids_ready(), b.world.level_grids_ready());
        assert_eq!(a.source_digest, b.source_digest, "{key} source");
        if queries_only {
            assert_eq!(b.world.step_triangles, 0, "{key} private step geometry");
            assert!(b.world.mesh.vertices.is_empty(), "{key} private display mesh");
        }
        if let Some(catalogue) = &catalogue {
            let full = a.benches.as_ref().unwrap().as_ref().unwrap();
            let support = b.furniture.as_ref().unwrap();
            assert!(full.owns(&a.world, catalogue) && support.owns(&b.world, catalogue));
            assert!(!support.owns(&a.world, catalogue));
            assert_eq!(full.metadata_hash(), support.metadata_hash());
            assert_eq!(full.instances().len(), support.instances().len());
            for (p, q) in full.instances().iter().zip(support.instances()) {
                assert_eq!(
                    (p.row, p.family, p.matrix, p.spot),
                    (q.row, q.family, q.matrix, q.spot)
                );
            }
            // Use the live receipt API to enumerate all removable row IDs
            // and then test actual removal, including permanent overlaps.
            let cells = (index.tile * 2.).ceil() as i32;
            for i in 0..cells {
                for j in 0..cells {
                    let x = id.0 as f64 * index.tile - index.origin[0] + i as f64 * 0.5 + 0.25;
                    let y = id.1 as f64 * index.tile - index.origin[1] + j as f64 * 0.5 + 0.25;
                    let query = |receipt: &sop_world::native_benches::Receipt| {
                        let mut rows = Vec::new();
                        let fixed = receipt.standing_cell(0, x, y, 0, |row| {
                            rows.push(row);
                            true
                        });
                        (fixed, rows)
                    };
                    let (fixed, rows) = query(full);
                    let actual = query(support);
                    assert_eq!(fixed, actual.0, "{key} fixed {x},{y}");
                    assert_eq!(rows, actual.1, "{key} furniture {x},{y}");
                    if rows.is_empty() && fixed == 0 {
                        continue;
                    }
                    occupied += 1;
                    movable += usize::from(!rows.is_empty() && fixed == 0);
                    overlaps += usize::from(rows.len() + usize::from(fixed != 0) > 1);
                    for removed in std::iter::once(None).chain(rows.iter().copied().map(Some)) {
                        let value = |r: &sop_world::native_benches::Receipt| {
                            r.standing_cell(0, x, y, 0, |row| Some(row) == removed)
                        };
                        let expected = if fixed != 0 || rows.iter().any(|&r| Some(r) != removed) {
                            255
                        } else {
                            0
                        };
                        assert_eq!(value(full), expected);
                        assert_eq!(value(support), expected);
                        if removed.is_some() {
                            removals += 1;
                            furniture_cleared += usize::from(expected == 0);
                        }
                        assert_eq!(
                            a.world.placement_raw(x, y, value(full)),
                            b.world.placement_raw(x, y, value(support))
                        );
                        assert_eq!(support.standing_cell(255, x, y, 0, |_| true), 255);
                        assert_eq!(support.standing_cell(0, x, y, 1, |_| false), 0);
                        assert_eq!(
                            a.world.crowd_grid_at(x, y, value(full)),
                            b.world.crowd_grid_at(x, y, value(support))
                        );
                    }
                }
            }
        }
        for (ordinal, query) in live
            .iter()
            .enumerate()
            .filter(|(_, q)| TileId(q.i, q.j) == id)
        {
            query.check(
                &a.world,
                a.benches.as_ref().ok().and_then(|r| r.as_deref()),
                false,
            )?;
            query.check(&b.world, b.furniture.as_deref(), false)?;
            anyhow::ensure!(live_checked.insert(ordinal), "duplicate live query");
        }
        let models = &a.world.landmarks.replacements;
        assert_eq!(
            models.len(),
            b.world.landmarks.replacements.len(),
            "{key} models"
        );
        for (full, support) in models.iter().zip(&b.world.landmarks.replacements) {
            let (left, right) = (&full.model, &support.model);
            assert_eq!(left.digest, right.digest, "{key} model");
            assert_eq!(left.positions, right.positions, "{key} positions");
            assert_eq!(left.triangles, right.triangles, "{key} triangles");
            assert!(left.atlases_ready());
            assert_eq!(left.textures.len(), right.textures.len());
            for (a, b) in left.textures.iter().zip(&right.textures) {
                assert!(a.jpeg == b.jpeg, "{key} compressed atlas");
                if b.rgb8.is_none() {
                    released += a.rgb8.as_ref().unwrap().capacity();
                    assert!(!right.atlases_ready());
                }
            }
        }
        // Native Field indexes every resident bank, even outside the
        // point's owner. Compare its entire ordered input before probing
        // across tile edges and mutating either disposable World.
        let bank = a.mapped_fences.as_ref().unwrap().as_ref().unwrap();
        let support = b.world.fence_sections.get().unwrap();
        let full = a.world.fence_sections.get().unwrap();
        assert_eq!(bank.sections().len(), support.sections().len());
        assert_eq!(full.count(), 0);
        assert_eq!(support.count(), 0);
        for (ordinal, (left, right)) in bank.sections().iter().zip(support.sections()).enumerate() {
            assert_eq!(
                bytemuck::bytes_of(left),
                bytemuck::bytes_of(right),
                "{key} fence {ordinal}"
            );
        }
        sections += bank.sections().len();
        for (i, retry) in retries
            .iter()
            .enumerate()
            .filter(|(_, r)| r.missing.contains(&key))
        {
            let before = probes;
            retry.probes(|x, y| {
                let owner =
                    |axis: usize, v: f64| ((v + index.origin[axis]) / index.tile).floor() as i32;
                if TileId(owner(0, x), owner(1, y)) != id {
                    return;
                }
                compare(&a.world, &b.world, x, y, &mut [0; 5]);
                let fence = a.world.crowd_fence(x, y, 0.1, 0., &|_, _| true).unwrap();
                assert_eq!(
                    fence,
                    b.world.crowd_fence(x, y, 0.1, 0., &|_, _| true).unwrap(),
                    "{} fence at {x},{y}",
                    retry.id
                );
                fence_hits += usize::from(fence);
                probes += 1;
            })?;
            if checked.insert((i, key.clone())) {
                touched += usize::from(probes > before);
            }
        }
        for ix in 0..100 {
            for iy in 0..100 {
                let at = |axis: usize, i: i32, k: i32| {
                    (i as f64 + (k as f64 + 0.5) / 100.) * index.tile - index.origin[axis]
                };
                compare(
                    &a.world,
                    &b.world,
                    at(0, id.0, ix),
                    at(1, id.1, iy),
                    &mut hits,
                );
            }
        }
        // Test actual off-tile blockers at their endpoints. Publish a
        // fall by ordinal, as the live physics owner does. Do this after
        // all unchanged-world comparisons, on these disposable copies.
        for (ordinal, section) in bank.sections().iter().enumerate() {
            let [ax, ay, bx, by] = section.endpoints.map(f64::from);
            for [x, y] in [[ax, ay], [bx, by]] {
                let owner =
                    |axis: usize, v: f64| ((v + index.origin[axis]) / index.tile).floor() as i32;
                if TileId(owner(0, x), owner(1, y)) == id || !section.blocks(x, y, 0.1, 0.) {
                    continue;
                }
                let query = |w: &World| w.crowd_fence(x, y, 0.1, 0., &|_, _| true).unwrap();
                assert!(query(&a.world) && query(&b.world));
                assert!(
                    !b.world
                        .crowd_fence(x, y, 0.1, 0., &|i, j| TileId(i, j) != id)
                        .unwrap()
                );
                across += 1;
                for state in [full, support] {
                    assert!(state.publish(ordinal, sop_world::mapped_fences::Fall::Positive)?);
                    assert!(!state.publish(ordinal, sop_world::mapped_fences::Fall::Negative)?);
                }
                dropped += 1;
                assert_eq!(
                    query(&a.world),
                    query(&b.world),
                    "{key} fallen fence {ordinal}"
                );
                freed += usize::from(!query(&b.world));
                break;
            }
        }
        println!(
            "{key} full={full_time:.2?} support={small_time:.2?} full_world={} support_world={}",
            a.world.retained_bytes()?
                + a.benches
                    .as_ref()
                    .ok()
                    .and_then(Option::as_ref)
                    .map_or(0, |r| r.retained_bytes()),
            b.retained_bytes()?
        );
        if let Some((private, loan)) = held {
            drop(a);
            // The private result may never become a visual or physics page.
            // A fresh job reacquires the source even for the same coordinates.
            let d = Demand {
                tile: id,
                priority: 0,
                cpu_required: true,
                gpu_requested: true,
                required: true,
            };
            cache.reconcile([d])?;
            let budget = WorkerBudget::Maximum.bytes();
            let pressure = cache
                .reserve_temporary_cpu(cache.cpu_headroom() - budget + 1)
                .unwrap();
            assert!(
                cache
                    .requests_admitted(0, |c, _| c.reserve_temporary_cpu(budget).is_some())
                    .is_empty()
            );
            assert_eq!(cache.resident(id).unwrap().readiness, Readiness::Queued);
            drop(pressure);
            let cancelled = cache.requests()[0];
            let permit = cache.reserve_temporary_cpu(budget).unwrap();
            let stopped = prepare(false)?.build_r1(
                index.clone(),
                Some(sources.clone()),
                catalogue.clone(),
                || true,
            );
            let error = stopped.err().expect("cancelled capture built a tile");
            anyhow::ensure!(
                format!("{error:#}").to_lowercase().contains("cancel"),
                "unexpected cancellation error {error:#}"
            );
            assert!(cache.finish_prepared(cancelled, Err(error), permit));
            assert_eq!(cache.resident(id).unwrap().readiness, Readiness::Failed);
            assert!(cache.retry(id));
            assert_eq!(cache.cpu_headroom(), initial - loan.bytes());
            for stale in [true, false] {
                let worker = cache.reserve_temporary_cpu(budget).unwrap();
                let t = cache.requests()[0];
                assert_ne!(private, t);
                assert!(cache.resident(id).unwrap().payload.is_none());
                let start = Instant::now();
                let input =
                    prepare(false)?.with_land_use_request(sop_world::land_use::Request::Requested);
                let rebuilt = input.build_r1(
                    index.clone(),
                    Some(sources.clone()),
                    catalogue.clone(),
                    || false,
                )?;
                let elapsed = start.elapsed();
                assert_eq!(b.source_digest, rebuilt.source_digest);
                assert!(!Arc::ptr_eq(&b.world, &rebuilt.world));
                assert!(!rebuilt.chunks.is_empty());
                assert!(rebuilt.physics.as_ref().is_ok_and(Option::is_some));
                assert_eq!(
                    b.world.source_roof_readiness(),
                    rebuilt.world.source_roof_readiness()
                );
                let bytes = rebuilt.cpu_budget_bytes;
                if stale {
                    cache.reconcile([])?;
                    cache.reconcile([d])?;
                    assert_ne!(cache.resident(id).unwrap().ticket, t);
                    assert!(!cache.finish_prepared(t, Ok((rebuilt, bytes)), worker));
                    assert_eq!(cache.cpu_headroom(), initial - loan.bytes());
                    continue;
                }
                // Replay the original live queries before the synthetic falls.
                // A fresh IR has standing shapes. A real host must reapply
                // any later falls through physics before switching owners.
                let fresh = rebuilt.world.fence_sections.get().unwrap();
                assert_eq!(fresh.count(), 0);
                assert_eq!(fresh.sections().len(), support.sections().len());
                for (left, right) in fresh.sections().iter().zip(support.sections()) {
                    assert_eq!(bytemuck::bytes_of(left), bytemuck::bytes_of(right));
                }
                for q in live.iter().filter(|q| TileId(q.i, q.j) == id) {
                    q.check(
                        &rebuilt.world,
                        rebuilt.benches.as_ref().ok().and_then(|r| r.as_deref()),
                        false,
                    )?;
                }
                assert!(cache.finish_prepared(t, Ok((rebuilt, bytes)), worker));
                let r = cache.resident(id).unwrap();
                assert_eq!(r.readiness, Readiness::Collision);
                assert_eq!(r.gpu_bytes, 0);
                assert_eq!(cache.cpu_headroom(), initial - loan.bytes() - bytes);
                println!(
                    "{key} upgrade_us={} support_charge={} full_charge={bytes} peak_reserved={}",
                    elapsed.as_micros(),
                    loan.bytes(),
                    budget + loan.bytes()
                );
            }
            drop(b);
            drop(loan);
            cache.reconcile([])?;
            assert_eq!(cache.cpu_headroom(), initial);
        }
        passed += 1;
    }
    if chunks || land {
        anyhow::ensure!(passed > 0, "no input tiles");
        return Ok(());
    }
    if !live.is_empty() {
        println!("live_queries={} matched={}", live.len(), live_checked.len());
        anyhow::ensure!(live_checked.len() == live.len(), "incomplete live replay");
    }
    if !retries.is_empty() {
        let requested: usize = retries.iter().map(|r| r.missing.len()).sum();
        println!(
            "paths={} requested={requested} prepared={} touched={touched} probes={probes} fence_hits={fence_hits}",
            retries.len(),
            checked.len()
        );
        anyhow::ensure!(
            requested > 0 && checked.len() == requested && probes > 0,
            "incomplete retry coverage"
        );
    }
    println!("sections={sections} off_owner={across} fallen={dropped} cleared={freed}");
    println!(
        "furniture_cells={occupied} removable={movable} overlapping={overlaps} removals={removals} cleared={furniture_cleared}"
    );
    println!("released_rgb_bytes={released}");
    println!("compared={passed} fallback={fallback} road/roof/solid/level/fence hits={hits:?}");
    anyhow::ensure!(!upgrade || fallback == 0, "upgrade coverage incomplete");
    anyhow::ensure!(passed > 0, "no comparable tiles");
    Ok(())
}

fn land_digest(parts: &[sop_world::land_use::Part], charge: bool) -> Result<String> {
    use sop_world::asset_hash::sha256;
    use std::fmt::Write;
    let mut manifest = String::new();
    for part in parts {
        writeln!(
            manifest,
            "{} {:?} {:?} {:?} {:?} {}",
            part.layer,
            part.visibility,
            part.bounds.map(|axis| axis.map(f32::to_bits)),
            sha256(bytemuck::cast_slice(&part.vertices)),
            sha256(bytemuck::cast_slice(&part.indices)),
            if charge {
                part.retained_bytes()
            } else {
                part.gpu_bytes()
            }
        )?;
    }
    let digest: String = sha256(manifest.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(digest)
}
