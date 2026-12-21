// The standalone lighting carrier includes the production post producer too.
#[allow(dead_code)]
#[path="../src/native_lamp_shadows.rs"]
mod native_lamp_shadows;
#[cfg(feature = "rapier-physics")]
#[allow(dead_code)]
#[path = "../src/native_lamp_post_source.rs"]
mod native_lamp_post_source;
#[allow(dead_code)]
#[path = "../src/native_generated_lamps.rs"]
mod native_generated_lamps;
#[allow(dead_code)]
#[path = "../src/native_lamp_cables.rs"]
mod native_lamp_cables;
#[allow(dead_code)]
#[path = "../src/native_street_lamps.rs"]
mod native_street_lamps;
#[allow(dead_code)]
#[path = "../src/native_tram_lights.rs"]
mod native_tram_lights;
#[allow(dead_code)]
#[path = "../src/native_vehicle_lights.rs"]
mod native_vehicle_lights;
// Reuse this lighting carrier for the car-atlas source ownership checks.
#[allow(dead_code)]
#[path = "../src/native_car_environment.rs"]
mod native_car_environment;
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
    // The browser stages this SAME canonical follow before accepting its full
    // picture; a discarded candidate cannot advance Native/accepted camPos.
    let mut candidate=s;
    candidate.update(1,actor,1.,None,true,55.,1.5,0.1).unwrap();
    assert_eq!(s.update(1,actor,1.,None,true,55.,1.5,0.).unwrap().point,a.point);
    assert_eq!(s.epoch(),Some(1));candidate.rebind_epoch(9);assert_eq!(candidate.epoch(),Some(9));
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
    let source = Loaded::prepare(
        files.read("lamps.bin.gz").await?,
        Ok(None),
        Arc::clone(&index),
    )
    .await?;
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
    assert!(state.cable_state.status.contributions > 0 && state.cable_state.status.ready > 0);
    assert!(!state.cables.is_empty() && state.cables.len().is_multiple_of(2));
    let cable_capacity = state.cables.capacity();
    let cable_snapshot = state.cables.clone();
    let gathers = state.status.gathers;
    let capacity = (
        state.models.capacity(),
        state.pools.capacity(),
        state.glows.capacity(),
    );
    state.prepare(&source, &env, view, 1, owners, 10., true, 1., 79201.)?;
    assert_eq!(gathers, state.status.gathers);
    assert_eq!(cable_capacity, state.cables.capacity());
    assert_eq!(cable_snapshot, state.cables);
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
    state.prepare(&source, &env, view, 1, owners2, 20., true, 1., 79201.)?;
    assert!(state.cables.is_empty());
    assert_eq!(state.cable_state.status.contributions, 0);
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
struct CharlesEnv<'a>(&'a [sop_world::tile_job::PreparedTile]);
impl Environment for CharlesEnv<'_> {
    fn terrain(&self, p: [f64; 2]) -> Option<f64> {
        self.0.iter().find_map(|t| t.world.lamp_terrain(p[0], p[1]))
    }
    fn deck(&self, p: [f64; 2]) -> anyhow::Result<Option<f64>> {
        self.0
            .iter()
            .find(|t| t.world.lamp_terrain(p[0], p[1]).is_some())
            .ok_or_else(|| anyhow::anyhow!("actual neighbor pending"))?
            .world
            .lamp_deck(p[0], p[1])
    }
    fn rail(&self, p: [f64; 2]) -> anyhow::Result<Option<[f64; 3]>> {
        let mut best = 1.6 * 1.6;
        let mut foot = None;
        for t in self.0 {
            if let Some(r) = t.lamp_rails.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?
                && let Some(at) = r.nearest(&t.world, t.source_digest, p)?
            {
                let d = (at[0] - p[0]).powi(2) + (at[1] - p[1]).powi(2);
                if d < best {
                    best = d;
                    foot = Some(at);
                }
            }
        }
        Ok(foot)
    }
    fn facing(&self, _p: [f64; 2], _work: &mut u64) -> anyhow::Result<Option<f64>> {
        Ok(None)
    }
}
#[tokio::test]
#[ignore = "actual three Praha Charles tile/query owners; CPU only"]
async fn actual_charles_complete_source_relocation_and_live_query_ownership() -> anyhow::Result<()>
{
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&files.read("index.json").await?)?);
    let source =
        Loaded::prepare(files.read("lamps.bin.gz").await?, Ok(None), index.clone()).await?;
    assert_eq!((source.survey.relocated, source.survey.suppressed), (33, 9));
    let mut tiles = Vec::new();
    for id in [TileId(52, 64), TileId(53, 64), TileId(54, 64)] {
        let tile = TileBytes::fetch(&files, &index, id)
            .await?
            .build(index.clone())?;
        let rails = tile
            .lamp_rails
            .as_ref()
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .as_ref()
            .expect("actual Source Charles query");
        assert!(rails.owns(&tile.world, tile.source_digest));
        assert!(
            rails
                .nearest(&tile.world, [0; 32], [-4000., 3000.])
                .is_err()
        );
        assert!(rails.retained_bytes() <= sop_world::street_lamps::rails::RETAINED_BYTES);
        assert!(rails.preparation_bytes <= sop_world::street_lamps::rails::PREPARATION_BYTES);
        eprintln!(
            "Charles tile={id:?} rails={} query={} phase={} packet={}",
            rails.rails().len(),
            rails.retained_bytes(),
            rails.preparation_bytes,
            tile.cpu_budget_bytes
        );
        tiles.push(tile);
    }
    let env = CharlesEnv(&tiles);
    let rows: Vec<_> = source
        .survey
        .rows()
        .iter()
        .filter(|r| r.kind == 8)
        .collect();
    let mut aligned = 0;
    let mut no_rail = 0;
    for row in &rows {
        if let Some(at) = env.rail(row.point)? {
            assert!(at.into_iter().all(f64::is_finite));
            assert!((at[0] - row.point[0]).hypot(at[1] - row.point[1]) < 1.6);
            aligned += 1;
        } else {
            // Source nearestRailFoot intentionally returns undefined beyond
            // strict1.6m. Complete evaluation is distinct from missing owner;
            // the actual deckAt/terrain path remains the Source fallback.
            assert!(env.terrain(row.point).is_some());
            assert!(env.deck(row.point)?.is_some());
            no_rail += 1;
            eprintln!("Charles completed NoRail Source row={}", row.id);
        }
    }
    assert!(aligned > 0);
    assert_eq!(aligned + no_rail, 33);
    eprintln!("Charles aligned={aligned} completedNoRail={no_rail}");
    let point = rows[16].point;
    let mut state = State::new()?;
    let view = state.view(
        1,
        Actor {
            point,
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
    let owners = state.sync_owners(Some(tiles.iter().map(|t| &t.world)))?;
    state.prepare(&source, &env, view, 1, owners, 0., true, 1., 79200.)?;
    assert_eq!(state.status.parapet_rows, 33);
    assert_eq!(state.status.suppressed_rows, 9);
    assert!(state.status.models > 0 && state.status.high > 0 && state.status.glows > 0);
    let first = rows[0];
    let foot = env.rail(first.point)?.unwrap();
    let mut actual = None;
    source.survey.near_with_positions(
        [foot[0], foot[1]],
        0.1,
        5600,
        &[sop_world::street_lamps::Position {
            id: first.id,
            point: [foot[0], foot[1]],
            order: 1,
        }],
        |r| {
            if r.id == first.id {
                actual = Some(r.point)
            }
        },
    )?;
    assert_eq!(actual, Some([foot[0], foot[1]]));
    // Foreign digest/cancellation cannot publish a replacement query. Drop of
    // the actual owner invalidates the existing Weak receipt without a pin.
    // The actual replacement/capture builder creates a new World and a new
    // exact query even when the source bytes/digest are unchanged.
    let replacement = TileBytes::fetch(&files, &index, TileId(53, 64))
        .await?
        .build_with_sources_and_coverage_and_bins_and_physics(
            index.clone(),
            None,
            &[],
            None,
            true,
            || false,
        )?;
    let old = &tiles[1];
    let old_query = old.lamp_rails.as_ref().unwrap().as_ref().unwrap();
    let next_query = replacement
        .lamp_rails
        .as_ref()
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .as_ref()
        .expect("actual replacement rail query");
    assert!(!old_query.owns(&replacement.world, replacement.source_digest));
    assert!(next_query.owns(&replacement.world, replacement.source_digest));
    assert!(replacement.cpu_budget_bytes <= 96 * 1024 * 1024);
    eprintln!(
        "Charles captured replacement packet={} query={} physics_ready={}",
        replacement.cpu_budget_bytes,
        next_query.retained_bytes(),
        replacement.physics.as_ref().is_ok_and(Option::is_some)
    );
    let mut t = tiles.pop().unwrap();
    let r = t.lamp_rails.as_ref().unwrap().as_ref().unwrap();
    let raw = files.read("tiles/54_64.json").await?;
    assert!(
        sop_world::street_lamps::rails::prepare(
            &t.world,
            t.source_digest,
            b"{}",
            131072,
            8 * 1024 * 1024,
            &|| false
        )
        .is_err()
    );
    assert!(
        sop_world::street_lamps::rails::prepare(
            &t.world,
            t.source_digest,
            &raw,
            131072,
            8 * 1024 * 1024,
            &|| true
        )
        .is_err()
    );
    assert!(
        sop_world::street_lamps::rails::prepare(
            &t.world,
            t.source_digest,
            &raw,
            0,
            8 * 1024 * 1024,
            &|| false
        )
        .is_err()
    );
    assert!(r.owns(&t.world, t.source_digest));
    let weak = Arc::downgrade(&t.world);
    let kept_query = std::mem::replace(&mut t.lamp_rails, Ok(None))
        .unwrap()
        .unwrap();
    drop(t);
    assert!(weak.upgrade().is_none());
    assert!(!kept_query.rails().is_empty());
    Ok(())
}

#[tokio::test]
#[ignore = "actual local Ujezd generated fill/owner lifecycle; CPU only"]
async fn actual_generated_fill_uses_real_inputs_and_retires_last_owner() -> anyhow::Result<()> {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&files.read("index.json").await?)?);
    let source = Loaded::prepare(
        files.read("lamps.bin.gz").await?,
        Ok(Some(files.read("lit.bin.gz").await?)),
        index.clone(),
    )
    .await?;
    assert!(source.lit_error.is_none());
    assert_eq!(source.lit.as_ref().unwrap().segments(), 4003);
    let inputs = Arc::new(sop_world::tile_sources::TileSources::fetch(&files).await?);
    let a = TileBytes::fetch(&files, &index, TileId(2, 1))
        .await?
        .build_with_sources(index.clone(), Some(inputs.clone()))?;
    let b = TileBytes::fetch(&files, &index, TileId(2, 1))
        .await?
        .build_with_sources(index.clone(), Some(inputs))?;
    let env = Env(&a.world);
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
    let owners = state.sync_owners(Some(std::iter::once(&a.world)))?;
    state.prepare(&source, &env, view, 1, owners, 0., true, 1., 79200.)?;
    eprintln!(
        "Generated Home {} samples={} kit={}",
        serde_json::to_string(&state.generated.status)?,
        serde_json::to_string(&state.generated.samples([2.7, -184.]))?,
        state.status.cpu_bytes
    );
    let generated = state.generated.status.lamps;
    let mapped_cable_contributions = state.cable_state.status.contributions;
    assert!(mapped_cable_contributions > 0);
    assert!(generated > 0);
    assert_eq!(generated, 2);
    assert_eq!(state.generated.status.paths, 2);
    assert_eq!(state.status.generated_ready, 2);
    assert_eq!(state.status.models, 35);
    assert_eq!(state.status.pools, 35);
    assert!(source.survey_lit_peak_bytes <= 16 * 1024 * 1024);
    let samples = serde_json::to_value(state.generated.samples([2.7, -184.]))?;
    let owners = state.sync_owners(Some([&a.world, &b.world].into_iter()))?;
    state.prepare(&source, &env, view, 1, owners, 10., true, 1., 79200.)?;
    assert_eq!(generated, state.generated.status.lamps);
    assert!(state.generated.status.shared > 0);
    assert_eq!(
        state.cable_state.status.contributions,
        mapped_cable_contributions * 2
    );
    let owners = state.sync_owners(Some(std::iter::once(&b.world)))?;
    state.prepare(&source, &env, view, 1, owners, 20., true, 1., 79200.)?;
    assert_eq!(generated, state.generated.status.lamps);
    let owners = state.sync_owners(Some(std::iter::empty()))?;
    state.prepare(&source, &env, view, 1, owners, 30., true, 1., 79200.)?;
    assert_eq!(state.generated.status.lamps, 0);
    assert!(state.generated.status.retired >= generated);
    assert_eq!(state.cable_state.status.contributions, 0);
    let owners = state.sync_owners(Some(std::iter::once(&a.world)))?;
    state.prepare(&source, &env, view, 1, owners, 40., true, 1., 79200.)?;
    assert_eq!(generated, state.generated.status.lamps);
    assert_eq!(
        samples,
        serde_json::to_value(state.generated.samples([2.7, -184.]))?
    );
    let broken = Loaded::prepare(
        files.read("lamps.bin.gz").await?,
        Err("injected actual input failure".into()),
        index,
    )
    .await?;
    assert!(broken.lit_error.is_some());
    state.prepare(&broken, &env, view, 2, owners, 50., true, 1., 79200.)?;
    assert_eq!(state.generated.status.lamps, 0);
    assert!(state.status.models > 0);
    Ok(())
}

#[tokio::test]
#[ignore = "actual local Ujezd inferred street fill; CPU only"]
async fn actual_generated_street_fill_connects_source_heads_to_existing_frame() -> anyhow::Result<()>
{
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&files.read("index.json").await?)?);
    let source = Loaded::prepare(
        files.read("lamps.bin.gz").await?,
        Ok(Some(files.read("lit.bin.gz").await?)),
        index.clone(),
    )
    .await?;
    // This small map supplies the actual wall outlines for lamp placement,
    // but its traffic signs have no production art bank.
    let inputs = Arc::new(sop_world::tile_sources::TileSources::decode(
        files.read_optional("landmarks.json").await?.as_deref(),
    )?);
    let tile = TileBytes::fetch(&files, &index, TileId(1, 1))
        .await?
        .build_with_sources(index, Some(inputs))?;
    assert!(
        tile.world.tiles[0]
            .metadata
            .drive
            .iter()
            .any(|e| e.id == "172515>1030967180>0")
    );
    let mut state = State::new()?;
    let view = state.view(
        1,
        Actor {
            point: [-162., -183.],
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
    state.prepare(
        &source,
        &Env(&tile.world),
        view,
        1,
        owners,
        0.,
        true,
        1.,
        79200.,
    )?;
    let samples = state.generated_samples();
    assert!(
        samples
            .iter()
            .any(|p| p["kind"] == 7 && p["pictured"] == true)
    );
    assert!(state.status.generated_ready > 0 && state.status.models > 0 && state.status.pools > 0);
    assert_eq!(state.generated.status.truncated, 0);
    assert!(state.cable_state.status.ready > 0 && state.cable_state.status.segments >= 10);
    assert!(state.cables.iter().flatten().all(|v| v.is_finite()));
    assert!(state.cables.len() <= sop_render::street_lamps::MAX_CABLE_VERTICES);
    // The existing street light remains the source of illumination, even
    // though its round housing and its separate cable disappear on upload.
    let cable = state.cable_state.samples().into_iter().flatten()
        .find(|s| s.partner.is_none() && s.id >= native_generated_lamps::FIRST)
        .expect("generated hanging lamp");
    let [x,y] = cable.point;
    let lens = [x+1.4, y, cable.ground + source.models.metadata().kinds[7].head - 0.4];
    let before = (state.models.len(), state.pools.len(), state.cables.len());
    state.prepare_with_size(&source, &Env(&tile.world), view, 1, owners, 1., true, 1.,
        79200., sop_render::street_lamps::SIZE, 1, [lens].into_iter())?;
    assert_eq!(state.status.suspended_replacements, 1);
    assert_eq!((state.models.len()+1, state.pools.len(), state.cables.len()+20), before);
    assert!(state.glows.iter().any(|g| g.at[..3] == [lens[0] as f32,lens[2] as f32,-lens[1] as f32]));
    assert!(state.pools.iter().any(|p| p.at[..2] == [lens[0] as f32,-lens[1] as f32]));
    // A tile retirement must restore the old fixture without a camera move.
    state.prepare_with_size(&source, &Env(&tile.world), view, 1, owners, 2., true, 1.,
        79200., sop_render::street_lamps::SIZE, 2, std::iter::empty())?;
    assert_eq!(state.status.suspended_replacements, 0);
    assert_eq!((state.models.len(), state.pools.len(), state.cables.len()), before);
    eprintln!(
        "Cable real street {} runtime-kit={}",
        serde_json::to_string(&state.cable_state.status)?,
        state.status.cpu_bytes
    );
    eprintln!(
        "Generated real street {} frame-ready={} samples={}",
        serde_json::to_string(&state.generated.status)?,
        state.status.generated_ready,
        serde_json::to_string(&samples)?
    );
    Ok(())
}

#[tokio::test]
#[ignore = "actual local Prague paired Source cable heads/support; CPU only"]
async fn actual_paired_cables_keep_three_spans_and_single_leader() -> anyhow::Result<()> {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&files.read("index.json").await?)?);
    let source = Loaded::prepare(
        files.read("lamps.bin.gz").await?,
        Ok(Some(files.read("lit.bin.gz").await?)),
        index.clone(),
    )
    .await?;
    use sop_world::street_lamps::CablePartner;
    assert_eq!(
        source.survey.cable_partner(137296),
        CablePartner::Leader(137297)
    );
    assert_eq!(source.survey.cable_partner(137297), CablePartner::Follower);
    let inputs = Arc::new(sop_world::tile_sources::TileSources::fetch(&files).await?);
    let tile = TileBytes::fetch(&files, &index, TileId(52, 59))
        .await?
        .build_with_sources(index, Some(inputs))?;
    let mut state = State::new()?;
    let point = source.survey.rows()[137296].point;
    let view = state.view(
        1,
        Actor {
            point,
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
    state.prepare(
        &source,
        &Env(&tile.world),
        view,
        1,
        owners,
        0.,
        true,
        1.,
        79200.,
    )?;
    let sample = state
        .cable_state
        .samples()
        .into_iter()
        .flatten()
        .find(|p| p.id == 137296)
        .expect("actual paired leader cable");
    assert_eq!(sample.partner, Some(137297));
    assert_eq!(sample.vertices[1] - sample.vertices[0], 30);
    assert_eq!(sample.owners, 1);
    assert!(
        state
            .cable_state
            .samples()
            .into_iter()
            .flatten()
            .all(|p| p.id != 137297)
    );
    assert_eq!(state.cable_state.status.paired, 2);
    assert_eq!(state.cable_state.status.clipped, 0);
    assert!(state.cables.iter().flatten().all(|v| v.is_finite()));
    assert_eq!(
        state.cables[sample.vertices[0]][0],
        sample.anchors[0][0] as f32
    );
    eprintln!(
        "Actual paired cable {} sample={} source-peak={}",
        serde_json::to_string(&state.cable_state.status)?,
        serde_json::to_string(&sample)?,
        source.survey_lit_peak_bytes
    );
    Ok(())
}
