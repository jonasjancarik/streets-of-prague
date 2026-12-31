use super::*;
use sop_world::{
    AssetSource,
    streaming::{Budget, Cache, Demand, TileId},
    tile_job::TileBytes,
};
use std::{
    future::Future,
    path::PathBuf,
    task::{Context as TaskContext, Poll, Waker},
};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        let p = self.0.join(p);
        ensure!(
            std::fs::metadata(&p)?.len() <= 16 * 1024 * 1024,
            "bounded actual lamp input"
        );
        Ok(std::fs::read(p)?)
    }
    async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
        if self.0.join(p).exists() {
            self.read(p).await.map(Some)
        } else {
            Ok(None)
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        _ => panic!("immediate real Source input"),
    }
}
struct Env<'a> {
    cache: &'a Cache<sop_world::tile_job::PreparedTile>,
}
impl Environment for Env<'_> {
    fn terrain(&self, p: [f64; 2]) -> Option<f64> {
        self.cache
            .residents()
            .filter_map(|r| r.payload.as_ref())
            .find_map(|r| r.world.lamp_terrain(p[0], p[1]))
    }
    fn deck(&self, p: [f64; 2]) -> Result<Option<f64>> {
        for r in self.cache.residents().filter_map(|r| r.payload.as_ref()) {
            if r.world.lamp_terrain(p[0], p[1]).is_some() {
                return r.world.lamp_deck(p[0], p[1]);
            }
        }
        anyhow::bail!("actual neighbor terrain pending")
    }
    fn facing(&self, p: [f64; 2], work: &mut u64) -> Result<Option<f64>> {
        let (mut best, mut angle) = (30., None);
        for r in self.cache.residents().filter_map(|r| r.payload.as_ref()) {
            for road in &r.world.tiles[0].metadata.drive {
                if road.tunnel {
                    continue;
                }
                for line in road.pts.windows(2) {
                    charge(work)?;
                    let ex = line[1][0] - line[0][0];
                    let ey = line[1][1] - line[0][1];
                    let d = ex * ex + ey * ey;
                    let t = (((p[0] - line[0][0]) * ex + (p[1] - line[0][1]) * ey)
                        / if d == 0. { 1. } else { d })
                    .clamp(0., 1.);
                    let dx = line[0][0] + ex * t - p[0];
                    let dy = line[0][1] + ey * t - p[1];
                    let distance = dx.hypot(dy);
                    if distance < best {
                        best = distance;
                        angle = Some(dy.atan2(dx));
                    }
                }
            }
        }
        Ok(angle)
    }
    fn post_owner(
        &self,
        p: [f64; 2],
    ) -> Result<(
        sop_world::streaming::Ticket,
        Arc<sop_world::bounded::World>,
        [u8; 32],
    )> {
        for r in self.cache.residents() {
            if let Some(tile) = &r.payload
                && tile.world.lamp_terrain(p[0], p[1]).is_some()
            {
                return Ok((r.ticket, tile.world.clone(), tile.source_digest));
            }
        }
        anyhow::bail!("actual Source owner pending")
    }
}
fn post_tile(
    files: &Files, id: TileId, work: sop_world::ground_work::Profile,
) -> (Cache<sop_world::tile_job::PreparedTile>, Arc<Loaded>) {
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(files)).unwrap());
    let mut cache = Cache::new(Budget {
        cpu_bytes: 768 * 1024 * 1024,
        ..Default::default()
    })
    .unwrap();
    cache
        .reconcile([Demand { cpu_required: false, gpu_requested: true,
            tile: id,
            priority: 0,
            required: true,
        }])
        .unwrap();
    let ticket = cache.requests()[0];
    let tile = ready(TileBytes::fetch(files, &index, ticket.tile))
        .unwrap()
        .with_source_ground()
        .with_ground_work(work)
        .build_r1(index.clone(), Some(context), None, || false)
        .unwrap();
    let bytes = tile.cpu_budget_bytes;
    assert!(cache.finish(ticket, Ok((tile, bytes))));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let loaded = runtime
        .block_on(Loaded::prepare(
            ready(files.read("lamps.bin.gz")).unwrap(),
            Ok(Some(ready(files.read("lit.bin.gz")).unwrap())),
            index,
        ))
        .unwrap();
    (cache, loaded)
}

#[test]
#[ignore = "requires full Prague lamp and level inputs in SOP_PRAGUE_DATA"]
fn evropska_lamp_mask_without_a_finite_sample_is_not_a_pending_street() {
    let files = Files(PathBuf::from(std::env::var_os("SOP_PRAGUE_DATA").unwrap()));
    let (cache, loaded) = post_tile(
        &files, TileId(34, 68), sop_world::ground_work::Profile::NativeFullCityCache49,
    );
    let env = Env { cache: &cache };
    let row = *loaded.survey.rows().iter().find(|r| r.id == 84841).unwrap();
    let [x, y] = row.point;
    let (_, world, _) = env.post_owner(row.point).unwrap();

    // A clipped edge of the mask reaches the lamp. The adjacent bridge
    // ramp covers the traffic lane, but ends before the lamp itself.
    assert!(world.level_grids_ready());
    assert!(world.raw_level_height(x, y, 1).is_nan());
    let terrain = world.lamp_terrain(x, y).unwrap();
    let lane = [-8714.194219946792, 3958.5345920678633];
    let deck = world.raw_level_height(lane[0], lane[1], 1);
    assert!(deck.is_finite());
    assert_eq!(env.deck(lane).unwrap(), Some(deck));
    assert!(env.deck([x + 250., y]).is_err());
    assert_eq!(env.deck(row.point).unwrap(), Some(terrain));

    let mut state = State::new().unwrap();
    let actor = Actor { point: row.point, velocity: [0.; 2], height: terrain, lead: 0.3 };
    let view = state.view(1, actor, 1., None, true, std::f64::consts::FRAC_PI_3, 1.5, 0.).unwrap();
    let owners = state.sync_owners(Some(std::iter::once(&world))).unwrap();
    state.prepare(&loaded, &env, view, 1, owners, 0., true, 1., 79200.).unwrap();
    let placed = state.placed.iter().find(|p| p.row.id == row.id).unwrap();
    let bounds = [x - 0.2, y - 0.2, x + 0.2, y + 0.2];
    let outside = state.post_offers(
        &loaded, &env, 0, |visit| visit(bounds, deck, &|_| false), &[]
    ).unwrap();
    assert!(outside.is_empty());
    assert!(state.post_offers(
        &loaded, &env, 0, |visit| visit(bounds, deck, &|_| true), &[]
    ).is_err());
    let offers = state.post_offers(
        &loaded, &env, 32, |visit| visit(bounds, deck, &|_| true), &[]
    ).unwrap();
    assert_eq!(offers.len(), 1);
    assert_eq!(offers[0].ground(), terrain);
    assert_eq!(offers[0].rest(), matrix(*placed).matrix);
    assert_eq!(world.raw_level_height(lane[0], lane[1], 1), deck);
    eprintln!("Evropska row {} at {x},{y} terrain {terrain} deck {deck}", row.id);
}

fn actual_packet_outage(row_id: u32, point: [f64; 2], design: Option<u8>) {
    let files = Files(std::env::var_os("SOP_TEST_UJEZD_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now")));
    let (cache, loaded) = post_tile(&files, TileId(2, 1), Default::default());
    let mut state = State::new().unwrap();
    let world = &cache.residents().find_map(|r| r.payload.as_ref()).unwrap().world;
    let env = Env { cache: &cache };
    let row = *loaded
        .survey
        .rows()
        .iter()
        .find(|r| r.id == row_id)
        .unwrap();
    let actor = Actor {
        point,
        velocity: [0.; 2],
        height: 100.,
        lead: 0.3,
    };
    let view = state
        .view(
            1,
            actor,
            1.,
            None,
            true,
            std::f64::consts::FRAC_PI_3,
            1.5,
            0.,
        )
        .unwrap();
    let owners = state.sync_owners(Some(std::iter::once(world))).unwrap();
    state
        .prepare(&loaded, &env, view, 1, owners, 0., true, 1., 79200.)
        .unwrap();
    let sample = state
        .samples()
        .into_iter()
        .flatten()
        .find(|s| s.id == row_id)
        .unwrap();
    assert!(!sample.down && sample.known);
    assert_eq!(sample.banner_design, design);
    let banner_before = state.banners.len();
    let before = (state.models.len(), state.pools.len(), state.glows.len());
    assert!(before.0 > 0 && before.1 > 0 && before.2 > 0);
    let offers = state
        .post_offers(
            &loaded,
            &env,
            32,
            |visit| {
                visit(
                    [
                        row.point[0] - 0.2,
                        row.point[1] - 0.2,
                        row.point[0] + 0.2,
                        row.point[1] + 0.2,
                    ],
                    sample.z, &|_| true,
                )
            },
            &[],
        )
        .unwrap();
    assert_eq!(offers.len(), 1);
    let lamp = &offers[0];
    let reused = state
        .post_offers(
            &loaded,
            &env,
            32,
            |visit| {
                visit(
                    [
                        row.point[0] - 0.2,
                        row.point[1] - 0.2,
                        row.point[0] + 0.2,
                        row.point[1] + 0.2,
                    ],
                    sample.z, &|_| true,
                )
            },
            &offers,
        )
        .unwrap();
    assert!(
        Arc::ptr_eq(lamp, &reused[0]),
        "unchanged source retains actual descriptor, no per-frame style rebuild"
    );
    let placed = state.placed.iter().find(|p| p.row.id == row_id).unwrap();
    assert_eq!(
        lamp.rest(),
        matrix(*placed).matrix,
        "same Source model/ground/facing before authority handoff"
    );
    // The banner shader uses xyz of the four columns. Close electric
    // lamps store their colour in the three unused affine components.
    let rest = lamp.rest();
    let same_post = |m: &Model| {
        m.matrix.iter().zip(rest).all(|(column, pose)| column[..3] == pose[..3])
    };
    if let Some(design) = design {
        let banner = state
            .banners
            .iter()
            .find(|r| same_post(&state.models[r.matrix as usize]))
            .expect("actual banner uses same Source lamp transform");
        assert_eq!(banner.design, design);
        let mut expected = rest;
        assert!(loaded.models.meshes()[banner.part as usize].info.close);
        for (axis, value) in expected.iter_mut().zip(colour(&loaded.models, row)) {
            axis[3] = value;
        }
        assert_eq!(state.models[banner.matrix as usize].matrix, expected);
    }
    let mut down = [None; 32];
    down[31] = Some(lamp.key().origin);
    state.set_post_down(down);
    assert_eq!(state.post_down_end, 32);
    state.set_post_down([None; 32]);
    assert_eq!(state.post_down_end, 0);
    state.set_post_down(down);
    state
        .prepare(&loaded, &env, view, 1, owners, 0., true, 1., 79200.)
        .unwrap();
    let after = (state.models.len(), state.pools.len(), state.glows.len());
    assert_eq!(
        after,
        (before.0 - 1, before.1 - 1, before.2 - 1),
        "remove exactly this model, glow and pool; preserve every unrelated lamp"
    );
    assert!(
        state
            .samples()
            .into_iter()
            .flatten()
            .find(|s| s.id == row_id)
            .unwrap()
            .down
    );
    assert!(!state.models.iter().any(same_post));
    assert_eq!(
        state.banners.len(),
        banner_before - usize::from(design.is_some())
    );
    assert!(
        state
            .banners
            .iter()
            .all(|r| !same_post(&state.models[r.matrix as usize]))
    );
    assert!(state.status.cpu_bytes <= 8 * 1024 * 1024);
    eprintln!(
        "actual lamp full runtime={}B generated={}B, before={before:?} after={after:?}",
        state.status.cpu_bytes, state.generated.status.bytes
    );
}

#[test]
fn actual_ujezd_lamp1085_complete_static_outage_and_fixed_invoice() {
    actual_packet_outage(1085, [2.7, -184.], None);
}
#[test]
fn actual_ujezd_lamp1150_banner_matrix_outage_and_family_invoice() {
    actual_packet_outage(1150, [-11.120802837175253, -99.40535978582857], Some(2));
}
