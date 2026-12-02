//! Cold Source standAtStart street selection. No live actor movement, clock or RNG.
use crate::{native_player_vehicle::NativePlayerVehicle, navigation::Navigation};
use anyhow::{Context, Result, ensure};
use sop_core::{
    driving::Car,
    network::{DriveEdge, DriveGraphIdentity, GraphMemory},
    play::{Game, Ground, native_car},
};
use sop_world::{
    MapIndex,
    streaming::{Coverage, NearbyTiles, TileId},
};
use std::sync::{Arc, Weak};
const OWNER_BYTES: usize = 16 * 1024;
const MAX_EDGES: usize = 65_536;
const MAX_SAMPLES: usize = 1_000_000;
struct Selection {
    edge: Arc<DriveEdge>,
    revision: u64,
    station: f64,
    score: f64,
    pose: [f64; 3],
    samples: usize,
}
pub struct State {
    index: Weak<MapIndex>,
    graph: DriveGraphIdentity,
    epoch: u64,
    target: [f64; 2],
    nearby: NearbyTiles,
    wanted: [TileId; 128],
    len: usize,
    selected: Option<Selection>,
    hold: Option<&'static str>,
    omitted: Option<&'static str>,
    committed: bool,
    _memory: GraphMemory,
}
impl State {
    pub fn new(
        index: &Arc<MapIndex>,
        nav: &Navigation,
        coverage: &Coverage,
        epoch: u64,
        target: [f64; 2],
    ) -> Result<Self> {
        ensure!(
            epoch > 0 && target.into_iter().all(f64::is_finite),
            "invalid startup stock scope"
        );
        ensure!(coverage.at(target).is_some(), "startup stock outside map");
        let memory = nav.drive.budget().reserve_memory(OWNER_BYTES)?;
        let mut nearby = NearbyTiles::new(128)?;
        coverage.around(target, 380., &mut nearby)?;
        ensure!(
            size_of::<Self>() + nearby.retained_bytes() <= OWNER_BYTES,
            "startup stock owner bytes"
        );
        let mut wanted = [TileId(0, 0); 128];
        let len = nearby.entries().len();
        for (out, (_, tile)) in wanted.iter_mut().zip(nearby.entries()) {
            *out = *tile;
        }
        Ok(Self {
            index: Arc::downgrade(index),
            graph: nav.drive.identity(),
            epoch,
            target,
            nearby,
            wanted,
            len,
            selected: None,
            hold: Some("metadata"),
            omitted: None,
            committed: false,
            _memory: memory,
        })
    }
    pub fn matches(
        &self,
        index: &Arc<MapIndex>,
        nav: &Navigation,
        epoch: u64,
        target: [f64; 2],
    ) -> bool {
        self.epoch == epoch
            && self.target == target
            && self.index.ptr_eq(&Arc::downgrade(index))
            && nav.drive.owns_identity(&self.graph)
    }
    pub fn wanted(&self) -> &[TileId] {
        if self.committed {
            &[]
        } else {
            &self.wanted[..self.len]
        }
    }
    pub fn position(&self) -> Option<[f64; 2]> {
        if self.committed {
            None
        } else {
            self.selected.as_ref().map(|s| [s.pose[0], s.pose[1]])
        }
    }
    pub fn ready(
        &mut self,
        index: &Arc<MapIndex>,
        nav: &Navigation,
        epoch: u64,
        target: [f64; 2],
        world: &impl Ground,
    ) -> Result<bool> {
        ensure!(
            self.matches(index, nav, epoch, target),
            "foreign startup stock scope"
        );
        if !nav.startup_scope_ready(index, &self.wanted[..self.len])? {
            self.hold = Some("metadata");
            return Ok(false);
        }
        if self
            .selected
            .as_ref()
            .is_none_or(|s| s.revision != nav.revision())
        {
            let near = nav
                .near(&self.nearby)
                .map_err(|t| anyhow::anyhow!("startup metadata missing {t:?}"))?;
            let count = near.drive_shared().count();
            ensure!(count <= MAX_EDGES, "startup edge bound");
            // Scratch is borrowed edge references, not a second graph or source-map pin.
            let bytes = count
                .checked_mul(size_of::<&Arc<DriveEdge>>())
                .context("startup scratch overflow")?;
            let _scratch = nav.drive.budget().reserve_memory(bytes)?;
            let mut edges = Vec::new();
            edges.try_reserve_exact(count)?;
            edges.extend(near.drive_shared());
            ensure!(
                edges.capacity() * size_of::<&Arc<DriveEdge>>() <= bytes,
                "startup scratch allocation"
            );
            edges.sort_unstable_by_key(|e| e.serial().0);
            edges.dedup_by(|a, b| Arc::ptr_eq(a, b));
            let mut best: Option<Selection> = None;
            let mut samples = 0;
            for edge in edges {
                let mut d = 0.;
                while d <= edge.path().length() {
                    samples += 1;
                    ensure!(samples <= MAX_SAMPLES, "startup street sample bound");
                    let q = edge.path().at(d);
                    let raw = edge.raw();
                    let score = (q.x - target[0]).hypot(q.y - target[1])
                        + if raw.name.as_ref().is_some_and(|s| !s.is_empty()) {
                            0.
                        } else {
                            60.
                        };
                    ensure!(score.is_finite(), "invalid startup street score");
                    if best.as_ref().is_none_or(|b| score < b.score) {
                        let side = raw.kerb.and_then(|k| k[0]).unwrap_or(raw.width / 2.) + 1.2;
                        let pose = [
                            q.x + q.ang.sin() * (side - 2.3),
                            q.y - q.ang.cos() * (side - 2.3),
                            q.ang,
                        ];
                        ensure!(
                            pose.into_iter().all(f64::is_finite),
                            "invalid startup stock pose"
                        );
                        best = Some(Selection {
                            edge: edge.clone(),
                            revision: nav.revision(),
                            station: d,
                            score,
                            pose,
                            samples: 0,
                        });
                    }
                    d += 3.;
                }
            }
            let mut best = best.context("startup has no genuine street")?;
            best.samples = samples;
            self.selected = Some(best);
        }
        let s = self.selected.as_ref().unwrap();
        let car = Car::new(s.pose[0], s.pose[1], s.pose[2]);
        match native_car::readiness(&car, world, 0.) {
            Err(native_car::Error::Unready) => {
                self.hold = Some("support");
                return Ok(false);
            }
            Err(e) => anyhow::bail!("startup stock support: {e:?}"),
            Ok(()) => {}
        }
        // Missing is not blocked. Inspect the complete footprint before accepting omission.
        let mut blocked = false;
        for p in car.world_samples() {
            if !world.ready(p[0], p[1]) {
                self.hold = Some("support");
                return Ok(false);
            }
            blocked |= world.base_cell(p[0], p[1]) != 0;
        }
        self.omitted = if blocked {
            Some("source_world_samples_blocked")
        } else if (car.x - target[0]).hypot(car.y - target[1]) < 5. {
            Some("source_owned_overlap")
        } else {
            None
        };
        self.hold = None;
        Ok(true)
    }
    pub fn prepare(
        &mut self,
        index: &Arc<MapIndex>,
        nav: &Navigation,
        epoch: u64,
        target: [f64; 2],
        game: &mut Game,
        world: &impl Ground,
    ) -> Result<NativePlayerVehicle> {
        ensure!(
            self.ready(index, nav, epoch, target, world)?,
            "startup stock is not ready"
        );
        let s = self.selected.as_ref().unwrap();
        let player = NativePlayerVehicle::from_source_startup(
            game,
            Car::new(s.pose[0], s.pose[1], s.pose[2]),
            target,
            world,
        )
        .map_err(|e| anyhow::anyhow!("startup stock owner: {e:?}"))?;
        ensure!(
            player.original_present() == self.omitted.is_none(),
            "startup stock omission differs"
        );
        Ok(player)
    }
    pub fn commit(&mut self) {
        self.committed = true;
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"source_stand_at_start","epoch":self.epoch,"target":self.target,"metadata_tiles":self.len,"hold":self.hold,"omitted":self.omitted,"committed":self.committed,"byte_reservation":OWNER_BYTES,"selected":self.selected.as_ref().map(|s|serde_json::json!({"edge":s.edge.raw().id,"station":s.station,"score":s.score,"pose":s.pose,"samples":s.samples,"revision":s.revision}))})
    }
}
