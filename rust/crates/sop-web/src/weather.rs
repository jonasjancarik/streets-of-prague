//! Same retained Native precipitation kernel and exact current roof cohort.
//! Browser scheduling supplies real accepted fixed steps and camera only.
use anyhow::{Context, Result};
use sop_world::{
    bounded::World,
    streaming::Ticket,
};
use std::sync::{Arc, Weak};
#[derive(Clone)]
enum Owner {
    World(Ticket, Weak<World>),
    Donor(crate::source::roofs::Key),
}
impl PartialEq for Owner {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::World(a, x), Self::World(b, y)) => a == b && x.ptr_eq(y),
            (Self::Donor(a), Self::Donor(b)) => a == b,
            _ => false,
        }
    }
}
pub(crate) struct State {
    kernel: sop_app::precipitation_cover::State,
    proof: [Option<Owner>; crate::source::roofs::MAX],
    map: Weak<sop_world::MapIndex>,
    revision: u64,
    pub coverage_ready: bool,
}
impl Default for State {
    fn default() -> Self {
        Self {
            kernel: Default::default(),
            proof: std::array::from_fn(|_| None),
            map: Weak::new(),
            revision: 0,
            coverage_ready: false,
        }
    }
}
impl std::ops::Deref for State {
    type Target = sop_app::precipitation_cover::State;
    fn deref(&self) -> &Self::Target {
        &self.kernel
    }
}
impl std::ops::DerefMut for State {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.kernel
    }
}
impl State {
    pub fn reset(&mut self) {
        *self = Default::default();
    }
    pub fn prepare(
        &mut self,
        view: &crate::source::View<'_>,
        eye: [f64; 3],
        conditions: sop_core::weather::Conditions,
    ) -> Result<()> {
        if conditions.rain <= 0.01 && conditions.snow <= 0.01 {
            return Ok(());
        }
        let crate::source::View::Source(g) = view else {
            return Ok(());
        };
        let cohort = crate::source::roofs::cohort(g.index, g.coverage, [eye[0], -eye[2]])?;
        let mut next = std::array::from_fn(|_| None);
        let mut complete = true;
        for (i, tile) in cohort.into_iter().enumerate() {
            if let Some(tile) = tile {
                next[i] = if let Some((ticket, world)) =
                    crate::roof::resident_world(g.cache, g.index, tile)
                {
                    Some(Owner::World(ticket, Arc::downgrade(world)))
                } else {
                    g.roofs.key(g.index, g.sources, tile).map(Owner::Donor)
                };
                complete &= next[i].is_some();
            }
        }
        let map = Arc::downgrade(g.index);
        if !self.map.ptr_eq(&map) || self.proof != next {
            self.map = map;
            self.proof = next;
            self.revision = self
                .revision
                .checked_add(1)
                .context("weather roof proof revision overflow")?;
            self.kernel.reset_cover();
        }
        self.coverage_ready = complete;
        let revision = self.revision;
        self.kernel.update_cover(eye, revision, |x, y| {
            if complete {
                crate::roof::precipitation_top(view, x, y).ok()
            } else {
                None
            }
        })?;
        Ok(())
    }
    pub fn status(
        &self,
        draws: Option<&sop_render::diagnostics::DrawStats>,
        gpu: bool,
    ) -> serde_json::Value {
        serde_json::json!({"requested":true,"gpu_ready":gpu,"source_coverage_ready":self.coverage_ready,"cover":self.cover,"cover_generation":self.published,"pending":self.pending,"samples":self.samples,"time":self.time,"rain_instances":draws.map_or(0,|d|d.rain_instances),"snow_instances":draws.map_or(0,|d|d.snow_instances),"cpu_bytes":std::mem::size_of::<Self>(),"remaining_mist_umbrellas_spray":true})
    }
}
