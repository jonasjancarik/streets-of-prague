//! Optional portable Original-Hatch authority over the SAME shared CPU Scene.
//! No IO, alternate movement/boarding, wall clock or GPU ownership.
use anyhow::{Context, Result, ensure};
use sop_core::{
    driving::Controls,
    play::{Game, Ground, PlayOptions},
    presentation::car_transform,
};
use sop_physics::{CookLimits, Cooked, Error, Limits, Scene, actors::Inputs, bins};
use sop_world::{
    MapIndex,
    streaming::{Cache, Coverage, Demand, TemporaryCpu, Ticket, TileId},
    tile_job::PreparedTile,
};
use std::sync::Arc;
pub const SCENE_BYTES: usize = sop_physics::R2_OWNER_RECORD_BYTES + sop_physics::R2_SHAPE_BYTES;
pub struct State {
    pub scene: Box<Scene>,
    pub epoch: u64,
    input: Inputs,
    required: Vec<TileId>,
    pub wait: Option<&'static str>,
    _charge: TemporaryCpu,
}
fn error(e: Error) -> anyhow::Error {
    anyhow::anyhow!("Source Rapier authority: {e:?}")
}
#[inline(never)]
fn boxed_scene(epoch: u64, index: Arc<MapIndex>, assets: Arc<bins::Assets>) -> Result<Box<Scene>> {
    Ok(Box::new(
        Scene::new(
            epoch,
            index,
            assets,
            Limits {
                shape_bytes: sop_physics::R2_SHAPE_BYTES,
                ..Default::default()
            },
        )
        .map_err(error)?,
    ))
}
impl State {
    pub fn new(cache: &Cache<PreparedTile>, index: Arc<MapIndex>, epoch: u64) -> Result<Self> {
        // Canonical fixed bins recipe:180229B decode +3984*44+108*36 geometry
        // +32768B JSON reservation and owner headers fit this prepaid child.
        const ASSET_COLD: usize = 512 * 1024;
        let host = Inputs::heap_capacity_bytes()
            + std::mem::size_of::<Self>()
            + 9 * std::mem::size_of::<TileId>()
            + 6 * std::mem::size_of::<usize>();
        let mut charge = cache
            .reserve_temporary_cpu(SCENE_BYTES + host + ASSET_COLD)
            .context("Source Rapier cold Scene/host CPU reservation")?;
        let model = Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare()?);
        let assets = Arc::new(bins::Assets::prepare(model)?);
        ensure!(
            assets.source_bytes() + assets.owned_bytes() <= ASSET_COLD,
            "Source Rapier actual asset envelope"
        );
        charge.shrink_to(SCENE_BYTES + host + assets.source_bytes() + assets.owned_bytes())?;
        let mut scene = boxed_scene(epoch, index, assets)?;
        scene.configure_r2_budget().map_err(error)?;
        Ok(Self {
            scene,
            epoch,
            input: Inputs::default(),
            required: Vec::with_capacity(9),
            wait: Some("source_colliders"),
            _charge: charge,
        })
    }
    pub fn demands(&self) -> impl Iterator<Item = Demand> + '_ {
        self.required
            .iter()
            .map(|&tile| Demand {
                tile,
                required: true,
                priority: 0,
            })
            .chain(self.scene.support_demands())
    }
    pub fn plan(&mut self, coverage: &Coverage, game: &Game) -> Result<()> {
        self.required.clear();
        let car = &game.car;
        for p in [[car.x, car.y], [car.x + car.vx, car.y + car.vy]] {
            for dx in [-8., 0., 8.] {
                for dy in [-8., 0., 8.] {
                    if let Some(tile) = coverage.at([p[0] + dx, p[1] + dy])
                        && !self.required.contains(&tile)
                    {
                        ensure!(
                            self.required.len() < 9,
                            "complete Source Rapier support tile bound"
                        );
                        self.required.push(tile);
                    }
                }
            }
        }
        Ok(())
    }
    pub fn needs(&self, ticket: Ticket, tile: &PreparedTile) -> bool {
        (self.required.contains(&ticket.tile)
            || self.scene.support_demands().any(|d| d.tile == ticket.tile))
            && tile
                .physics
                .as_ref()
                .ok()
                .and_then(Option::as_ref)
                .is_none_or(|p| !self.scene.matches_source(ticket, p))
    }
    pub fn ready(&mut self, game: &Game, ground: &impl Ground) -> Result<bool> {
        if !game.step_ready_with_options(ground, 1. / 60., PlayOptions::default()) {
            self.wait = Some("source_ground");
            return Ok(false);
        }
        let matrix = car_transform(&game.car, &game.car_support, ground)
            .map_err(|e| anyhow::anyhow!("Source Rapier car support pose: {e:?}"))?
            .render_matrix_f64()
            .to_cols_array_2d();
        match self
            .scene
            .prepare_r2(self.epoch, &game.car, matrix, &self.input)
        {
            Ok(()) => {
                self.wait = None;
                Ok(true)
            }
            Err(Error::Support(_)) => {
                self.wait = Some("source_colliders");
                Ok(false)
            }
            Err(e) => Err(error(e)),
        }
    }
    pub fn step(
        &mut self,
        game: &mut Game,
        ground: &impl Ground,
        controls: Controls,
        road: sop_core::vehicle::RoadConditions,
    ) -> Result<bool> {
        let options = PlayOptions {
            road_conditions: road,
            ..Default::default()
        };
        let scene = &mut self.scene;
        let input = &self.input;
        let epoch = self.epoch;
        let ran = game.tick_with_car_step(
            ground,
            controls,
            1. / 60.,
            options,
            |car, support, request, _| -> Result<sop_core::play::native_car::Step> {
                ensure!(
                    !request.held,
                    "Source Rapier actual body held after preflight"
                );
                let step = scene
                    .run_r2(epoch, car, request.controls, input, road)
                    .map_err(error)?;
                support.track(ground, car.x, car.y);
                Ok(step)
            },
        )?;
        if ran {
            // This bounded profile has no admitted loose prop participants. Consume the
            // actual empty same-step tail; future family owners must consume their rules.
            let batch = scene.take_r2_prop_impacts(epoch).map_err(error)?;
            ensure!(
                batch.records().next().is_none(),
                "Source prop effects require their actual family consumer"
            );
            scene.acknowledge_r2(epoch).map_err(error)?;
        }
        Ok(ran)
    }
    pub fn retire(&mut self, ticket: Ticket) -> Result<()> {
        self.scene.retire(self.epoch, ticket).map_err(error)
    }
    pub fn reset(
        &self,
        cache: &Cache<PreparedTile>,
        index: Arc<MapIndex>,
        coverage: &Coverage,
        game: &Game,
        ground: &impl Ground,
    ) -> Result<Self> {
        let mut candidate = Self::new(
            cache,
            index,
            self.epoch
                .checked_add(1)
                .context("Source physics epoch overflow")?,
        )?;
        candidate.plan(coverage, game)?;
        for resident in cache
            .residents()
            .filter(|r| r.payload.is_some() && candidate.required.contains(&r.ticket.tile))
        {
            let tile = resident.payload.as_ref().unwrap();
            let source = tile
                .physics
                .as_ref()
                .map_err(|e| anyhow::anyhow!("Source restore physics IR: {e}"))?
                .as_ref()
                .context("Source restore physics IR absent")?;
            let conversion = Cooked::conversion_bytes(source)
                .map_err(|e| anyhow::anyhow!("Source cook conversion: {e:?}"))?;
            let _cold = cache
                .reserve_temporary_cpu(
                    tile.cpu_budget_bytes + conversion + CookLimits::default().reservation_bytes,
                )
                .context("Source restore collider construction credit")?;
            let cooked = cook(tile, || false)?;
            candidate
                .scene
                .expect(candidate.epoch, resident.ticket)
                .map_err(error)?;
            candidate
                .scene
                .install(candidate.epoch, resident.ticket, cooked)
                .map_err(error)?;
        }
        // Readiness with a paused candidate is checked without advancing Game/Scene.
        let mut query = game.clone();
        query.paused = false;
        ensure!(
            candidate.ready(&query, ground)?,
            "Source restored Rapier support unavailable"
        );
        Ok(candidate)
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"requested":true,"epoch":self.epoch,"scene":self.scene.status(),"r2":self.scene.r2_status(),"wait":self.wait,"cpu_reservation":self._charge.bytes(),"scene_category_bytes":SCENE_BYTES,"remaining_full_browser_gameplay":true})
    }
}
pub fn cold_bytes(
    source: &sop_world::physics_source::Prepared,
    world_bytes: usize,
) -> Result<usize> {
    let conversion = Cooked::conversion_bytes(source)
        .map_err(|e| anyhow::anyhow!("Source cook conversion: {e:?}"))?;
    let bytes = world_bytes
        .checked_add(conversion)
        .and_then(|b| b.checked_add(CookLimits::default().reservation_bytes))
        .context("Source cook cold accounting")?;
    ensure!(
        bytes <= sop_world::tile_job::physics_budget::WORKER_BYTES,
        "Source collider construction overlap exceeds cold credit"
    );
    Ok(bytes)
}
pub fn cook(tile: &PreparedTile, cancelled: impl Fn() -> bool) -> Result<Cooked> {
    let source = tile
        .physics
        .as_ref()
        .map_err(|e| anyhow::anyhow!("Source physics capture: {e}"))?
        .as_ref()
        .context("requested Source physics IR absent")?;
    ensure!(
        Arc::ptr_eq(source.world(), &tile.world),
        "Source physics World owner mismatch"
    );
    cook_source(source, tile.cpu_budget_bytes, cancelled)
}
pub fn cook_source(
    source: &Arc<sop_world::physics_source::Prepared>,
    world_bytes: usize,
    cancelled: impl Fn() -> bool,
) -> Result<Cooked> {
    cold_bytes(source, world_bytes)?;
    let conversion = Cooked::conversion_bytes(source)
        .map_err(|e| anyhow::anyhow!("Source cook conversion: {e:?}"))?;
    Cooked::prepare_with_conversion(source, CookLimits::default(), conversion, cancelled)
        .map_err(|e| anyhow::anyhow!("Source real collider cook: {e:?}"))
}
