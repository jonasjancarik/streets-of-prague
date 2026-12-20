//! Compare immutable queries only. Run with a prepared map directory and i_j tile IDs.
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

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let files = Files(PathBuf::from(args.next().expect("prepared map directory")));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(TileSources::fetch(&files))?);
    // Optional full-build replay. Digesting output is outside the timer.
    let mut args = args.peekable();
    let chunks = args.next_if(|a| a == "--chunks").is_some();
    let mut passed = 0;
    let mut fallback = 0;
    let mut hits = [0; 5];
    for key in args {
        let (i, j) = key.split_once('_').expect("tile i_j");
        let id = TileId(i.parse()?, j.parse()?);
        let prepare = || -> Result<TileBytes> {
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
            Ok(input)
        };
        let full = prepare()?.with_land_use_request(sop_world::land_use::Request::Requested);
        let start = Instant::now();
        let a = full.build_with_sources_and_coverage_and_bins(
            index.clone(),
            Some(sources.clone()),
            &[],
            None,
            || false,
        )?;
        let full_time = start.elapsed();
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
        let small = prepare()?;
        let start = Instant::now();
        let b = match small.build_source_support_world(index.clone(), sources.clone(), || false) {
            Ok(w) => w,
            Err(e) => {
                fallback += 1;
                println!("{key} fallback {e:#}");
                continue;
            }
        };
        let small_time = start.elapsed();
        assert_eq!(
            a.world.landmark_base_grid_digest(),
            b.world.landmark_base_grid_digest()
        );
        assert_eq!(a.world.level_grids_ready(), b.world.level_grids_ready());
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
        println!(
            "{key} full={full_time:.2?} support={small_time:.2?} full_world={} support_world={}",
            a.world.retained_bytes()?,
            b.world.retained_bytes()?
        );
        passed += 1;
    }
    if chunks {
        anyhow::ensure!(passed > 0, "no input tiles");
        return Ok(());
    }
    println!("compared={passed} fallback={fallback} road/roof/solid/level/fence hits={hits:?}");
    anyhow::ensure!(passed > 0, "no comparable tiles");
    Ok(())
}
