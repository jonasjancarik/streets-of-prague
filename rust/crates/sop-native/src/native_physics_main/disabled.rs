use super::{LegacyHatchRole, MapScope};
use anyhow::{Result, ensure};
use sop_core::driving::Car;
use sop_world::{
    models::furniture_bins::PreparedBins,
    native_bins::RigidPose,
    streaming::{Cache, Demand, Ticket},
    tile_job::PreparedTile,
};
use std::sync::Arc;
pub struct State {
    requested: bool,
}
pub enum Work {}
pub enum Finished {}
#[derive(Clone, Copy)]
pub enum Key {}
impl State {
    // The scripted guard rejects zero. There is no physics scene to attest.
    pub fn epoch(&self) -> u64 { 0 }
    pub(crate) fn scripted_sequence(&self)->Option<u64>{None}
    pub(crate) fn scripted_error(&self)->Option<&str>{None}
    pub(crate) fn scripted_resource_check(&self,_original_present:bool)->Result<(),(&'static str,usize,usize)>{Err(("physics.compiled",0,1))}
    pub fn set_solve_timing(&mut self,_enabled:bool){}
    pub fn has_scene(&self)->bool{false}

    pub(crate) fn continuation_source_current(&self,_scope:(u64,u64),_tile:sop_world::streaming::TileId)->Result<bool>{Ok(false)}
    pub fn native_full_city_cache49_selected(&self)->bool{false}
    // The common Source coordinator compiles in both profiles. An uncompiled
    // provider never issues a sealed capability, geometry proof or fake receipt.
    pub fn sealed_placement_stamp(&self,_epoch:u64)->Result<(u64,u64)>{anyhow::bail!("sealed placement requires compiled Rapier R2")}
    pub fn sealed_car_placement_region_ready(&self,_stamp:(u64,u64),_bounds:[[f64;2];2])->Result<bool>{anyhow::bail!("sealed placement requires compiled Rapier R2")}
    pub fn sealed_car_placement_clear(&self,_stamp:(u64,u64),_car:&Car,_matrix:[[f64;4];4])->Result<bool>{anyhow::bail!("sealed placement requires compiled Rapier R2")}

    pub fn retire_player_air(&mut self,_key:sop_core::helicopter::Key)->Result<bool>{Ok(true)}
    pub fn prepare_player_air_body(&mut self,_cache:&Cache<PreparedTile>,_source:&sop_world::models::police_air::PreparedPoliceAir,_body:&sop_world::models::police_air::BodySource)->Result<bool>{Ok(false)}
    pub fn prepare_car_placement(&mut self,_epoch:u64,_bounds:[[f64;2];2])->Result<bool>{Ok(false)}
    pub fn car_placement_region_ready(&self,_epoch:u64,_bounds:[[f64;2];2])->Result<bool>{Ok(false)}
    pub fn car_placement_clear(&self,_epoch:u64,_car:&sop_core::driving::Car,_matrix:[[f64;4];4])->Result<bool>{Ok(false)}

    pub fn r2_weather_supported(&self)->bool{false}
    pub fn r2_trunks_active(&self)->bool{false}
    pub fn enable_r2(&mut self,requested:bool)->Result<()> {ensure!(!requested,"--rapier-r2 requires feature rapier-physics");Ok(())}
    pub fn new(requested: bool) -> Self {
        Self { requested }
    }
    pub fn requested(&self) -> bool {
        self.requested
    }
    pub fn plan_step_sources<'a>(&mut self,_epoch:u64,_flights:impl IntoIterator<Item=&'a sop_world::building_close::Flight>)->Result<()>{super::validate_request(self.requested)}
    pub fn plan_board_sources(&mut self,_epoch:u64,_boards:&[Arc<sop_world::building_close::Board>])->Result<()>{Ok(())}
    pub fn retain_boards(&mut self,_epoch:u64,boards:&[Arc<sop_world::building_close::Board>],_walker:Option<[f64;2]>)->Result<bool>{Ok(boards.is_empty())}
    pub fn can_retire_step(&self,_epoch:u64,_flight:&sop_world::building_close::Flight,_walker:Option<[f64;2]>)->Result<bool>{super::validate_request(self.requested)?;Ok(true)}
    pub fn mark_landmark_support(&self, _map: &Arc<sop_world::MapIndex>, _queries: &mut [([[f64; 3]; 2], bool)]) -> Result<()> {
        super::validate_request(self.requested)
    }
    pub fn plan_landmark_sources(&mut self,_map:&Arc<sop_world::MapIndex>,_tiles:&[sop_world::streaming::TileId])->Result<()>{super::validate_request(self.requested)}
    pub fn prepare_close(&mut self,_epoch:u64,_flights:&[Arc<sop_world::building_close::Flight>],boards:&[Arc<sop_world::building_close::Board>],_cache:&Cache<PreparedTile>,_walker:Option<[f64;2]>)->Result<bool>{super::validate_request(self.requested)?;Ok(boards.is_empty())}
    pub fn hold_benches(&mut self,_wait:bool){}
    pub fn enable_benches(&mut self,_enabled:bool){}
    pub fn bench_capacity(&self)->usize{0}
    pub fn bench_queries(&self)->impl Fn([f64;3])->bool + Copy + '_ { |_| false }
    pub fn bench_source_current(&self,_ticket:Ticket,_tile:&PreparedTile)->bool{false}
    pub fn bench_tickets(&self)->impl Iterator<Item=Ticket> {std::iter::empty()}
    pub fn bench_pose(&self,_epoch:u64,_b:&sop_world::native_benches::Bench)->Result<Option<([[f64;4];4],bool)>>{Ok(None)}
    pub fn bench_preparation_bytes(&self,_epoch:u64,_sources:&[sop_world::native_benches::LiveSource<'_>],_wanted:&[Arc<sop_world::native_benches::Bench>],_model:&sop_world::models::furniture_benches::PreparedBenches)->Result<usize>{Ok(0)}
    pub fn bench_transaction_needed(&self,_sources:&[sop_world::native_benches::LiveSource<'_>],_wanted:&[Arc<sop_world::native_benches::Bench>])->bool{false}
    #[allow(clippy::too_many_arguments)]
    pub fn publish_benches(&mut self,_epoch:u64,_sources:&[sop_world::native_benches::LiveSource<'_>],_wanted:&[Arc<sop_world::native_benches::Bench>],_model:&sop_world::models::furniture_benches::PreparedBenches,_cache:&Cache<PreparedTile>,_scratch:Option<&sop_world::streaming::TemporaryCpu>,publish:impl FnOnce())->Result<bool>{super::validate_request(self.requested)?;publish();Ok(true)}
    pub fn board_capacity(&self)->usize {0}
    pub fn can_retire_board(&self,_epoch:u64,_board:&sop_world::building_close::Board,_walker:Option<[f64;2]>)->Result<bool>{Ok(true)}
    pub fn board_pose(&self,_epoch:u64,_board:&sop_world::building_close::Board)->Result<Option<[[f64;4];4]>>{Ok(None)}
    pub fn kick_boards(&mut self,_epoch:u64,_walker:&sop_core::player::Walker,_level:i32,_active:bool)->Result<()>{Ok(())}
    pub fn with_board_knocks(&mut self,_epoch:u64,_consume:impl FnMut(u64,&sop_world::building_close::Board,f64,f64,[f64;3],Option<sop_core::city_identity::CityActorId>)->Result<()>)->Result<()>{Ok(())}
    pub fn step_keys(&self)->impl Iterator<Item=(Ticket,u32,u32,[u8;32])>+'_ {std::iter::empty()}
    pub(crate) fn missing_required_source(&self, _: &Cache<PreparedTile>) -> bool { false }
    pub fn capture_required(&self, _tile: sop_world::streaming::TileId) -> bool {
        false
    }
    pub fn awaiting_configuration(&self) -> bool {
        false
    }
    pub fn needs_cpu_preparation(
        &self,
        _cache: &sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,
    ) -> bool {
        false
    }
    pub fn reset(&mut self) {}
    pub fn reset_for_session(&mut self, _startup: bool) {}
    pub fn configure(
        &mut self,
        _epoch: u64,
        _scope: Arc<MapScope>,
        _model: Arc<PreparedBins>,
        _car: &Car,
        _role: LegacyHatchRole,
        _cache: &Cache<PreparedTile>,
    ) -> Result<()> {
        super::validate_request(self.requested)
    }
    pub fn refresh_demands(&mut self, _hatch: [[f64; 4]; 4]) -> Result<()> {
        super::validate_request(self.requested)
    }
    pub fn demands(&self) -> &[Demand] {
        &[]
    }
    pub(crate) fn eviction_distance(&self, _: [f64; 2], _: [f64; 4]) -> f64 { 0. }
    pub fn cooking_ahead(&self) -> Option<Ticket> { None }
    pub fn pending_jobs(&self) -> usize {
        0
    }
    pub fn synchronize_anchor(&mut self, anchor: [[f64;4];4], cache: &Cache<PreparedTile>) -> Result<()> {
        self.refresh_demands(anchor)?;
        self.synchronize(cache)
    }
    pub fn synchronize(&mut self, _cache: &Cache<PreparedTile>) -> Result<()> {
        super::validate_request(self.requested)
    }
    pub fn plan(
        &mut self,
        _cache: &Cache<PreparedTile>,
        _other_jobs: usize,
    ) -> Result<Option<Work>> {
        super::validate_request(self.requested)?;
        Ok(None)
    }
    pub fn complete(&mut self, _cache: &Cache<PreparedTile>, done: Finished) -> Result<bool> {
        match done {}
    }
    pub fn worker_failed(&mut self, key: Key, _message: String) {
        match key {}
    }
    pub fn retire(&mut self, _ticket: Ticket) -> Result<()> {
        super::validate_request(self.requested)
    }
    pub fn begin_fixed(
        &mut self,
        _epoch: u64,
        _dt: f64,
        _car: &Car,
        _role: LegacyHatchRole,
        _hatch: [[f64; 4]; 4],
        _cache: &Cache<PreparedTile>,
    ) -> Result<bool> {
        super::validate_request(self.requested)?;
        Ok(true)
    }
    pub fn finish_fixed(
        &mut self,
        _epoch: u64,
        _dt: f64,
        _car: &Car,
        _role: LegacyHatchRole,
        _hatch: [[f64; 4]; 4],
    ) -> Result<bool> {
        super::validate_request(self.requested)?;
        Ok(false)
    }
    pub fn with_render_poses<T>(
        &self,
        _epoch: u64,
        f: impl FnOnce(&[RigidPose<'_>]) -> T,
    ) -> Result<T> {
        super::validate_request(self.requested)?;
        Ok(f(&[]))
    }
    pub fn realtime_steps(&mut self, _elapsed: f64, _held: bool) -> Result<usize> {
        ensure!(!self.requested, "R1 engine is not compiled");
        Ok(0)
    }
    pub fn discard_wall_debt(&mut self) {}
    pub fn hold_support(&mut self) {}
    pub fn wait_for_data(&mut self, _elapsed: f64) -> Result<()> { Ok(()) }
    pub fn discard_planned(&mut self, _n: usize) {}
    pub fn ready(&self) -> bool {
        !self.requested
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"requested":self.requested,"ready":false,"compiled":false,"r2_weather_supported":self.r2_weather_supported()})
    }
}
