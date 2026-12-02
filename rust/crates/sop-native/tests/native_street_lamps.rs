#[allow(dead_code)]
#[path = "../src/native_street_lamps.rs"]
mod native_street_lamps;
use native_street_lamps::*;
use sop_world::{AssetSource, MapIndex, streaming::TileId, tile_job::TileBytes};
use std::{path::PathBuf, sync::Arc};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(p)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
#[test]
fn actual_view_origin_pause_photo_and_scene_reset() {
    let mut s = ViewOrigin::default();
    let actor = Actor {
        point: [2.7, -184.],
        velocity: [3., -2.],
        height: 100.,
        lead: 0.3,
    };
    let a = s.update(1, actor, 1., None, true, 55., 1.5, 0.).unwrap();
    assert_eq!(a.point, actor.point);
    assert_eq!(a.height, 100.);
    assert!(a.box_xy.is_none());
    let b = s.update(1, actor, 1., None, true, 55., 1.5, 0.1).unwrap();
    assert!((b.point[0] - 3.06).abs() < 1e-12);
    let held = s.update(1, actor, 1., None, true, 55., 1.5, 0.).unwrap();
    assert_eq!(b.point, held.point);
    let p = s
        .update(1, actor, 1., Some([91., -22.]), false, 38., 1.5, 0.)
        .unwrap();
    assert_eq!(p.point, [91., -22.]);
    assert!(p.box_xy.is_none());
    let reset = s.update(2, actor, 1., None, false, 38., 1.5, 0.).unwrap();
    assert_eq!(reset.point, actor.point);
    assert!(reset.box_xy.is_some());
    assert!(
        s.update(2, actor, 1., None, false, f64::NAN, 1.5, 0.)
            .is_err()
    );
}
struct Env<'a>(&'a sop_world::bounded::World);
impl Environment for Env<'_> {
    fn terrain(&self, p: [f64; 2]) -> Option<f64> {
        self.0.lamp_terrain(p[0], p[1])
    }
    fn deck(&self, p: [f64; 2]) -> anyhow::Result<Option<f64>> {
        self.0.lamp_deck(p[0], p[1])
    }
    fn facing(&self, p: [f64; 2], work: &mut u64) -> anyhow::Result<Option<f64>> {
        let mut best = 30.;
        let mut out = None;
        for e in &self.0.tiles[0].metadata.drive {
            if e.tunnel {
                continue;
            }
            for line in e.pts.windows(2) {
                charge(work)?;
                let a = line[0];
                let b = line[1];
                let d = [b[0] - a[0], b[1] - a[1]];
                let den = d[0] * d[0] + d[1] * d[1];
                let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1])
                    / if den == 0. { 1. } else { den })
                .clamp(0., 1.);
                let q = [a[0] + t * d[0] - p[0], a[1] + t * d[1] - p[1]];
                let distance = q[0].hypot(q[1]);
                if distance < best {
                    best = distance;
                    out = Some(q[1].atan2(q[0]));
                }
            }
        }
        Ok(out)
    }
}
#[tokio::test]
#[ignore = "actual local Ujezd Home source/terrain/deck/packet; CPU only"]
async fn actual_home_packet_has_real_height_known_street_and_retained_owner() -> anyhow::Result<()>
{
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&files.read("index.json").await?)?);
    let source = Loaded::prepare(files.read("lamps.bin.gz").await?, Arc::clone(&index)).await?;
    let inputs = Arc::new(sop_world::tile_sources::TileSources::fetch(&files).await?);
    let tile = TileBytes::fetch(&files, &index, TileId(2, 1))
        .await?
        .build_with_sources(index.clone(), Some(inputs))?;
    let env = Env(&tile.world);
    assert!(
        env.terrain([-4.874392032623291, -186.6783447265625])
            .is_some()
    );
    assert!(env.terrain([1e6, 1e6]).is_none());
    assert!(env.deck([1e6, 1e6]).is_err());
    let mut state = State::new()?;
    let view = state.view(
        1,
        Actor {
            point: [2.7, -184.],
            velocity: [0.; 2],
            height: 100.,
            lead: 0.3,
        },
        1.,
        None,
        true,
        55.,
        1.5,
        0.,
    )?;
    let owners = state.sync_owners(Some(std::iter::once(&tile.world)))?;
    state.prepare(&source, &env, view, 1, owners, 0., true, 1., 79200.)?;
    let sample = state
        .samples()
        .into_iter()
        .flatten()
        .find(|p| p.id == 1085)
        .expect("actual nearest pole");
    assert_eq!(sample.kind, 0);
    assert!(sample.known);
    assert_eq!(sample.z, env.terrain(sample.point).unwrap());
    assert!(state.status.models > 0 && state.status.pools > 0 && state.status.glows > 0);
    let gathers = state.status.gathers;
    let capacity = (
        state.models.capacity(),
        state.pools.capacity(),
        state.glows.capacity(),
    );
    state.prepare(&source, &env, view, 1, owners, 10., true, 1., 79201.)?;
    assert_eq!(gathers, state.status.gathers);
    assert_eq!(
        capacity,
        (
            state.models.capacity(),
            state.pools.capacity(),
            state.glows.capacity()
        )
    );
    assert!(
        state
            .prepare(&source, &env, view, 1, owners, f64::NAN, true, 1., 79201.)
            .is_err()
    );
    let owners2 = state.sync_owners(Some(std::iter::empty()))?;
    assert_ne!(owners2, owners);
    eprintln!(
        "Lamp Home source={} models={} state={} near={} modelsN={} pools={} pending={} work={} GPU-geometry={}",
        source.survey.retained_bytes(),
        source.models.retained_bytes(),
        state.status.cpu_bytes,
        state.status.near,
        state.status.models,
        state.status.pools,
        state.status.pending,
        state.status.work,
        source.models.gpu_bytes()
    );
    Ok(())
}
