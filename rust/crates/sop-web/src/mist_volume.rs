//! Actual Source volume banks; one accepted cosmetic recipe, no World/actor pins.
use crate::source::{
    grounds,
    weather_grounds::{self, WorldOwner},
};
use anyhow::{Context, Result, ensure};
use sop_world::{
    MapIndex,
    bounded::{World, weather_projection::WeatherProjection},
    local_mist::{self, Environment, Key, Vertex},
    streaming::{Cache, Coverage, TemporaryCpu, TileId},
    tile_job::PreparedTile,
    tile_sources::TileSources,
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
const OWNERS: usize = 25;
#[derive(Clone, Copy)]
pub(crate) struct Sources<'a> {
    pub cache: &'a Cache<PreparedTile>,
    pub index: &'a Arc<MapIndex>,
    pub coverage: &'a Coverage,
    pub inputs: &'a Arc<TileSources>,
    pub traffic: Option<&'a grounds::State>,
    pub weather: Option<&'a weather_grounds::State>,
}
enum Proof {
    World(WorldOwner, Weak<World>),
    Weather(weather_grounds::Key),
}
impl Proof {
    fn tile(&self) -> TileId {
        match self {
            Self::World(key, _) => key.tile(),
            Self::Weather(key) => key.tile,
        }
    }
    fn current(&self, s: Sources<'_>) -> bool {
        match self {
            Self::World(key, w) => {
                weather_grounds::world(s.cache, s.index, s.inputs, s.traffic, key.tile())
                    .is_some_and(|(k, world)| k == *key && w.ptr_eq(&Arc::downgrade(world)))
            }
            Self::Weather(key) => s
                .weather
                .and_then(|w| w.projection(s.index, s.inputs, key.tile))
                .is_some_and(|(k, _)| k == *key),
        }
    }
}
struct Bank {
    vertices: Vec<Vertex>,
    proofs: Vec<Proof>,
}
impl Bank {
    fn new() -> Result<Self> {
        let mut proofs = Vec::new();
        proofs.try_reserve_exact(OWNERS)?;
        ensure!(proofs.capacity() == OWNERS, "mist exact proof capacity");
        Ok(Self {
            vertices: local_mist::vertices()?,
            proofs,
        })
    }
    fn current(&self, s: Sources<'_>) -> bool {
        !self.vertices.is_empty() && self.proofs.iter().all(|p| p.current(s))
    }
}
pub(crate) struct State {
    map: Weak<MapIndex>,
    inputs: Weak<TileSources>,
    epoch: Option<u64>,
    current: Bank,
    candidate: Bank,
    key: Option<Key>,
    next: f64,
    token: u64,
    pub interest: Option<[[f64; 2]; 2]>,
    pending: bool,
    wait: Option<&'static str>,
    requested: bool,
    memory: TemporaryCpu,
}
impl State {
    pub fn new(cache: &Cache<PreparedTile>) -> Result<Self> {
        let tombstone = size_of::<World>().max(size_of::<WeatherProjection>()) + 16;
        let bytes = size_of::<Self>()
            + 2 * (local_mist::VERTICES * size_of::<Vertex>()
                + OWNERS * (size_of::<Proof>() + tombstone))
            + size_of::<Sources<'_>>()
            + size_of::<Env<'_>>()
            + size_of::<Key>()
            + size_of::<MapIndex>()
            + 16;
        let memory = cache
            .reserve_temporary_cpu(bytes)
            .context("Source volume current/candidate/proof CPU credit")?;
        Ok(Self {
            map: Weak::new(),
            inputs: Weak::new(),
            epoch: None,
            current: Bank::new()?,
            candidate: Bank::new()?,
            key: None,
            next: 0.,
            token: 0,
            interest: None,
            pending: false,
            wait: None,
            requested: false,
            memory,
        })
    }
    pub fn bytes(&self) -> usize {
        self.memory.bytes()
    }
    pub fn clear(&mut self) {
        self.map = Weak::new();
        self.inputs = Weak::new();
        self.epoch = None;
        self.current.vertices.clear();
        self.current.proofs.clear();
        self.candidate.vertices.clear();
        self.candidate.proofs.clear();
        self.key = None;
        self.token = 0;
        self.next = 0.;
        self.interest = None;
        self.pending = false;
        self.wait = None;
        self.requested = false;
    }
    fn accepted(&self) -> Option<(u64, u32)> {
        self.key
            .filter(|_| self.token > 0 && !self.current.vertices.is_empty())
            .map(|k| (self.token, k.count() as u32))
    }
    /// Only a refused gameplay cold reservation calls this. Keep accepted
    /// key/token/vertices and stale owner key; dropping an obsolete Weak cannot
    /// certify freshness, hide pixels or change the next real preparation.
    pub fn release_resident_proofs(&mut self,s:Sources<'_>){
        let Some(grounds)=s.traffic else{return;};
        for bank in [&mut self.current,&mut self.candidate]{
            for proof in &mut bank.proofs{
                if let Proof::World(WorldOwner::Traffic(key),weak)=proof
                    &&matches!(weather_grounds::world(s.cache,s.index,s.inputs,s.traffic,key.tile),Some((WorldOwner::Page(..),_))){
                    grounds.release_resident_weak(s.cache,s.index,s.inputs,s.coverage,*key,weak);
                }
            }
        }
    }
    pub fn prepare(
        &mut self,
        s: Sources<'_>,
        epoch: u64,
        view: sop_render::source_viewpoint::View,
        time: f64,
        requested: bool,
        renderer: &sop_render::Renderer,
    ) -> Result<Option<(u64, u32)>> {
        ensure!(time.is_finite() && time >= 0., "mist existing visual phase");
        if self.epoch != Some(epoch)
            || !self.map.ptr_eq(&Arc::downgrade(s.index))
            || !self.inputs.ptr_eq(&Arc::downgrade(s.inputs))
        {
            self.clear();
            self.epoch = Some(epoch);
            self.map = Arc::downgrade(s.index);
            self.inputs = Arc::downgrade(s.inputs);
        }
        self.requested = requested;
        if !requested {
            self.interest = None;
            self.pending = false;
            self.wait = None;
            return Ok(None);
        }
        let key = Key::from_source([view.point[0], -view.point[1]], view.radius - 10.)?;
        self.interest = Some(key.query_bounds());
        if self.key == Some(key)
            && time < self.next
            && self.current.current(s)
            && renderer.local_mist_current(u32::try_from(epoch)?, s.index, self.token)
        {
            self.pending = false;
            self.wait = None;
            return Ok(self.accepted());
        }
        self.candidate.proofs.clear();
        let mut env = Env {
            sources: s,
            proofs: &mut self.candidate.proofs,
            missing: None,
        };
        if let Err(error) = local_mist::prepare(key, &mut env, &mut self.candidate.vertices) {
            if let Some(reason) = env.missing {
                self.pending = true;
                self.wait = Some(reason);
                return Ok(self.accepted());
            }
            return Err(error);
        }
        ensure!(
            self.candidate.current(s),
            "mist actual Source changed during candidate"
        );
        let token =
            renderer.stage_local_mist(u32::try_from(epoch)?, s.index, &self.candidate.vertices)?;
        std::mem::swap(&mut self.current, &mut self.candidate);
        self.key = Some(key);
        self.token = token;
        self.next = time + 2.;
        self.pending = false;
        self.wait = None;
        Ok(self.accepted())
    }
    pub fn reupload(
        &mut self,
        map: &Arc<MapIndex>,
        epoch: u64,
        renderer: &sop_render::Renderer,
    ) -> Result<()> {
        if self.epoch == Some(epoch)
            && self.map.ptr_eq(&Arc::downgrade(map))
            && !self.current.vertices.is_empty()
        {
            self.token =
                renderer.stage_local_mist(u32::try_from(epoch)?, map, &self.current.vertices)?;
        }
        Ok(())
    }
    pub fn status(&self, s: Sources<'_>, renderer: &sop_render::Renderer) -> serde_json::Value {
        serde_json::json!({"implemented":true,"requested":self.requested,"pending":self.pending,"wait":self.wait,"epoch":self.epoch,"banks":self.key.map(Key::count),"key":self.key.map(|k|[k.x,k.z,k.rings]),"token":self.token,"rows_hash":local_mist::vertex_hash(&self.current.vertices).to_string(),"next_ground":self.next,"source_current":self.current.current(s),"current_owner":self.epoch.is_some()&&self.map.ptr_eq(&Arc::downgrade(s.index))&&self.inputs.ptr_eq(&Arc::downgrade(s.inputs)),"source_owners":self.current.proofs.len(),"interest":self.interest,"cpu_bytes":self.bytes(),"gpu":renderer.local_mist_status()})
    }
}
struct Env<'a> {
    sources: Sources<'a>,
    proofs: &'a mut Vec<Proof>,
    missing: Option<&'static str>,
}
impl Env<'_> {
    fn sample(&mut self, p: [f64; 2], water: bool) -> Result<Option<f64>> {
        let s = self.sources;
        let Some(tile) = s.coverage.at(p) else {
            self.missing = Some("outside_current_source_domain");
            anyhow::bail!("mist actual point outside indexed Source data");
        };
        if let Some((owner, w)) =
            weather_grounds::world(s.cache, s.index, s.inputs, s.traffic, tile)
        {
            if !self.proofs.iter().any(|v| v.tile() == tile) {
                ensure!(
                    self.proofs.len() < OWNERS,
                    "mist complete Source proof union"
                );
                self.proofs.push(Proof::World(owner, Arc::downgrade(w)));
            }
            if water {
                match w.water_at(p[0], p[1]) {
                    Some(false) => return Ok(None),
                    Some(true) => {
                        if let Some(h) = w.weather_terrain(p[0], p[1], true) {
                            return Ok(Some(h));
                        }
                    }
                    None => {}
                }
            } else if let Some(h) = w.weather_terrain(p[0], p[1], false) {
                return Ok(Some(h));
            }
            self.missing = Some("actual_terrain_or_water_source_pending");
            anyhow::bail!("mist actual terrain/water unavailable");
        }
        if let Some((key, w)) = s
            .weather
            .and_then(|w| w.projection(s.index, s.inputs, tile))
        {
            if !self.proofs.iter().any(|v| v.tile() == tile) {
                ensure!(
                    self.proofs.len() < OWNERS,
                    "mist complete projection proof union"
                );
                self.proofs.push(Proof::Weather(key));
            }
            if water {
                match w.water_at(p) {
                    Some(false) => return Ok(None),
                    Some(true) => {
                        if let Some(h) = w.weather_terrain(p, true) {
                            return Ok(Some(h));
                        }
                    }
                    None => {}
                }
            } else if let Some(h) = w.weather_terrain(p, false) {
                return Ok(Some(h));
            }
            self.missing = Some("actual_projection_terrain_or_water_pending");
            anyhow::bail!("mist actual projected terrain/water unavailable");
        }
        self.missing = Some("indexed_weather_ground_preparing");
        anyhow::bail!("mist actual indexed ground preparing")
    }
}
impl Environment for Env<'_> {
    fn terrain(&mut self, p: [f64; 2]) -> Result<f64> {
        self.sample(p, false)?.context("mist actual terrain height")
    }
    fn water(&mut self, p: [f64; 2]) -> Result<Option<f64>> {
        self.sample(p, true)
    }
}
