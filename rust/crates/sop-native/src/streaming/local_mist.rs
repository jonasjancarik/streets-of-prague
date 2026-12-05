//! Source-local cosmetic bank; no Scene job, actor or gameplay clock.
use super::*;
use anyhow::{Context, ensure};
use sop_world::local_mist::{self, Environment, Key, Vertex};
use std::{
    cell::RefCell,
    mem::size_of,
    sync::{Arc, Weak},
};
const OWNERS: usize = 64;
struct Proof {
    ticket: Ticket,
    digest: [u8; 32],
    world: Weak<World>,
}
struct Bank {
    vertices: Vec<Vertex>,
    proofs: Vec<Proof>,
}
impl Bank {
    fn new() -> Result<Self> {
        let mut proofs = Vec::new();
        proofs.try_reserve_exact(OWNERS)?;
        ensure!(proofs.capacity() == OWNERS, "mist exact owner capacity");
        Ok(Self {
            vertices: local_mist::vertices()?,
            proofs,
        })
    }
    fn current(&self, cache: &Cache<PreparedTile>) -> bool {
        !self.vertices.is_empty()
            && self.proofs.iter().all(|p| {
                cache
                    .resident(p.ticket.tile)
                    .filter(|r| {
                        r.ticket == p.ticket
                            && matches!(r.readiness, Readiness::Coarse | Readiness::Fine)
                    })
                    .and_then(|r| r.payload.as_ref())
                    .is_some_and(|t| {
                        t.source_digest == p.digest && p.world.ptr_eq(&Arc::downgrade(&t.world))
                    })
            })
    }
}
pub(super) const CPU_BYTES: usize = size_of::<RefCell<State>>()
    + 2 * local_mist::VERTICES * size_of::<Vertex>()
    + 2 * OWNERS * (size_of::<Proof>() + size_of::<World>() + 16)
    + 1024 // bounded retained/pending diagnostic strings
    + size_of::<MapIndex>()
    + 16;
pub(super) struct State {
    map: Weak<MapIndex>,
    epoch: u32,
    current: Bank,
    candidate: Bank,
    key: Option<Key>,
    next: f64,
    token: u64,
    pub interest: Option<[[f64; 2]; 2]>,
    pub requested: bool,
    pub pending: bool,
    pub error: Option<String>,
}
impl State {
    pub fn new() -> Result<Self> {
        Ok(Self {
            map: Weak::new(),
            epoch: 0,
            current: Bank::new()?,
            candidate: Bank::new()?,
            key: None,
            next: 0.,
            token: 0,
            interest: None,
            requested: false,
            pending: false,
            error: None,
        })
    }
    fn update(
        &mut self,
        stream: &Streaming,
        epoch: u32,
        point: [f64; 2],
        radius: f64,
        time: f64,
        renderer: &Renderer,
    ) -> Result<Option<(u64, u32)>> {
        ensure!(time.is_finite() && time >= 0., "mist existing visual time");
        self.requested = true;
        if self.epoch != epoch || !self.map.ptr_eq(&Arc::downgrade(&stream.index)) {
            self.epoch = epoch;
            self.map = Arc::downgrade(&stream.index);
            self.key = None;
            self.token = 0;
            self.current.vertices.clear();
            self.current.proofs.clear();
            self.next = 0.;
        }
        let key = Key::from_source(point, radius)?;
        self.interest = Some(key.query_bounds());
        if self.key == Some(key)
            && time < self.next
            && self.current.current(&stream.cache)
            && self.token > 0
            && renderer.local_mist_current(epoch, &stream.index, self.token)
        {
            self.pending = false;
            return Ok(Some((self.token, key.count() as u32)));
        }
        self.candidate.proofs.clear();
        let mut env = Env {
            stream,
            proofs: &mut self.candidate.proofs,
        };
        local_mist::prepare(key, &mut env, &mut self.candidate.vertices)?;
        ensure!(
            self.candidate.current(&stream.cache),
            "mist candidate Source changed before publication"
        );
        let token = renderer.stage_local_mist(epoch, &stream.index, &self.candidate.vertices)?;
        std::mem::swap(&mut self.current, &mut self.candidate);
        self.key = Some(key);
        self.token = token;
        self.next = time + 2.;
        self.pending = false;
        Ok(Some((token, key.count() as u32)))
    }
}
struct Env<'a> {
    stream: &'a Streaming,
    proofs: &'a mut Vec<Proof>,
}
impl Env<'_> {
    fn world(&mut self, p: [f64; 2]) -> Result<&World> {
        let id = self
            .stream
            .coverage
            .at(p)
            .context("local mist actual sample outside Source map")?;
        let r = self
            .stream
            .cache
            .resident(id)
            .filter(|r| matches!(r.readiness, Readiness::Coarse | Readiness::Fine))
            .context("local mist actual Source tile preparing")?;
        let t = r
            .payload
            .as_ref()
            .context("local mist actual Source payload preparing")?;
        ensure!(
            Arc::ptr_eq(&t.world.index, &self.stream.index),
            "local mist actual map owner"
        );
        if !self.proofs.iter().any(|p| p.ticket == r.ticket) {
            ensure!(
                self.proofs.len() < OWNERS,
                "local mist Source owner capacity"
            );
            self.proofs.push(Proof {
                ticket: r.ticket,
                digest: t.source_digest,
                world: Arc::downgrade(&t.world),
            });
        }
        Ok(&t.world)
    }
}
impl Environment for Env<'_> {
    fn terrain(&mut self, p: [f64; 2]) -> Result<f64> {
        self.world(p)?
            .weather_terrain(p[0], p[1], false)
            .context("local mist authentic terrain unavailable")
    }
    fn water(&mut self, p: [f64; 2]) -> Result<Option<f64>> {
        let w = self.world(p)?;
        match w.water_at(p[0], p[1]) {
            Some(true) => Ok(Some(
                w.weather_terrain(p[0], p[1], true)
                    .context("local mist genuine water-side height unavailable")?,
            )),
            Some(false) => Ok(None),
            None => anyhow::bail!("local mist actual water raster unavailable"),
        }
    }
}
impl Streaming {
    pub fn local_mist_packet(
        &self,
        epoch: u32,
        point: [f64; 2],
        radius: f64,
        time: f64,
        renderer: &Renderer,
    ) -> Result<Option<(u64, u32)>> {
        let mut s = self.local_mist.borrow_mut();
        match s.update(self, epoch, point, radius, time, renderer) {
            Ok(v) => {
                s.error = None;
                Ok(v)
            }
            Err(e) => {
                s.pending = true;
                let text = format!("{e:#}");
                ensure!(
                    text.capacity() <= 512,
                    "local mist bounded Source diagnostic"
                );
                s.error = Some(text);
                Ok(None)
            }
        }
    }
    pub fn clear_local_mist(&self) {
        let mut s = self.local_mist.borrow_mut();
        s.requested = false;
        s.interest = None;
    }
    pub fn local_mist_status(&self, epoch: u32) -> serde_json::Value {
        let s = self.local_mist.borrow();
        serde_json::json!({"requested":s.requested,"pending":s.pending,"error":s.error,"epoch":s.epoch,"banks":s.key.map(Key::count),"bank_key":s.key.map(|k|[k.x,k.z,k.rings]),"vertices":s.current.vertices.len(),"source_owners":s.current.proofs.len(),"current_epoch":s.epoch==epoch,"current_owner":s.epoch==epoch&&s.map.ptr_eq(&Arc::downgrade(&self.index)),"source_current":s.epoch==epoch&&s.current.current(&self.cache),"cpu_allowance_bytes":CPU_BYTES,"interest":s.interest,"token":s.token})
    }
    pub(super) fn add_local_mist_demands(&self, demand: &mut Vec<sop_world::streaming::Demand>) {
        let s = self.local_mist.borrow();
        let Some(bounds) = s.interest else {
            return;
        };
        if !s.requested || !s.map.ptr_eq(&Arc::downgrade(&self.index)) {
            return;
        }
        let i = &self.index;
        let mut lo = [0; 2];
        let mut hi = [0; 2];
        for a in 0..2 {
            let limits = i.grid_limits();
            lo[a] = ((bounds[0][a] + i.origin[a]) / i.tile)
                .floor()
                .clamp(f64::from(limits[0][a]), f64::from(limits[1][a])) as i32;
            hi[a] = ((bounds[1][a] + i.origin[a]) / i.tile)
                .floor()
                .clamp(f64::from(limits[0][a]), f64::from(limits[1][a])) as i32;
        }
        if !TileId(lo[0],lo[1]).cells_through(TileId(hi[0],hi[1])).is_some_and(|n|n<=64) {
            return;
        }
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                let tile = TileId(x, y);
                let p = [
                    (f64::from(x) + 0.5) * i.tile - i.origin[0],
                    (f64::from(y) + 0.5) * i.tile - i.origin[1],
                ];
                if self.coverage.at(p) == Some(tile) {
                    if let Some(row)=demand.iter_mut().find(|d|d.tile==tile){row.gpu_requested=true;continue;}
                    demand.push(sop_world::streaming::Demand { cpu_required: false, gpu_requested: true,
                        tile,
                        priority: 1950,
                        required: false,
                    });
                }
            }
        }
    }
}
