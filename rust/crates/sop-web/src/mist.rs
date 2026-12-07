//! Source default sheets: paid accepted view/ground recipe, no geometry or clock.
use anyhow::{Context as _, Result, ensure};
use sop_core::{
    play::{Game, Ground},
    support::ROOFTOP,
};
use sop_render::source_viewpoint::{Actor, View, ViewOrigin};
use sop_world::{
    MapIndex,
    streaming::{Cache, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
#[derive(Clone, Copy, serde::Serialize)]
struct Recipe {
    epoch: u32,
    view: View,
    point: [f64; 3],
    radius: f64,
    time: f64,
}
pub(crate) struct Candidate {
    view: View,
    origin: ViewOrigin,
    map: Weak<MapIndex>,
    epoch: u32,
    recipe: Option<Recipe>,
    wanted: bool,
    detail: bool,
    pending: bool,
}
pub(crate) struct Context {
    pub epoch: u64,
    pub view_time:crate::host::frame::ViewTime,
    pub zoom: f64,
    pub street: bool,
    pub fov: f64,
    pub aspect: f64,
    pub time: f64,
    pub amount: f64,
    pub detail: bool,
}
pub(crate) struct State {
    view: Option<View>,
    origin: ViewOrigin,
    map: Weak<MapIndex>,
    epoch: Option<u32>,
    recipe: Option<Recipe>,
    pending: bool,
    wanted: bool,
    detail: bool,
    // All recipes/weak ownership drop before their same-cache loan.
    memory: TemporaryCpu,
}
impl State {
    pub fn new(cache: &Cache<PreparedTile>) -> Result<Self> {
        let bytes = size_of::<Self>()
            + size_of::<Candidate>()
            + size_of::<Context>()
            + size_of::<Actor>()
            + size_of::<View>()
            + size_of::<ViewOrigin>()
            + size_of::<MapIndex>()
            + 16;
        let memory = cache
            .reserve_temporary_cpu(bytes)
            .context("Source default mist current/candidate CPU credit")?;
        Ok(Self {
            view: None,
            origin: ViewOrigin::default(),
            map: Weak::new(),
            epoch: None,
            recipe: None,
            pending: false,
            wanted: false,
            detail: true,
            memory,
        })
    }
    pub fn bytes(&self) -> usize {
        self.memory.bytes()
    }
    pub fn clear(&mut self) {
        self.origin = ViewOrigin::default();
        self.view = None;
        self.map = Weak::new();
        self.epoch = None;
        self.recipe = None;
        self.pending = false;
        self.wanted = false;
    }
    /// No state publication until every actual body consumer accepts. Missing
    /// ground retains the prior grounded recipe while Source follow progresses;
    /// optional mist never freezes gameplay or invents a floor.
    pub fn candidate(
        &self,
        game: &Game,
        ground: &impl Ground,
        map: &Arc<MapIndex>,
        c: Context,
    ) -> Result<Candidate> {
        ensure!(
            c.time.is_finite() && c.time >= 0. && (0. ..=1.).contains(&c.amount),
            "mist actual existing weather phase/amount"
        );
        let epoch = u32::try_from(c.epoch)?;
        let actor = if game.driving {
            let car = &game.car;
            Actor {
                point: [car.x, car.y],
                velocity: [car.vx, car.vy],
                height: 120. + car.vx.hypot(car.vy) * 3.4,
                lead: 0.7,
            }
        } else {
            let w = &game.walker;
            Actor {
                point: [w.x, w.y],
                velocity: [w.vx, w.vy],
                height: 100.,
                lead: 0.3,
            }
        };
        let mut origin = if self.epoch == Some(epoch) && self.map.ptr_eq(&Arc::downgrade(map)) {
            self.origin
        } else {
            ViewOrigin::default()
        };
        let mut steps=c.view_time.steps();
        let mut view=origin.update(epoch,actor,c.zoom,None,c.street,c.fov,c.aspect,steps.next().expect("one real view sample"))?;
        for dt in steps{view=origin.update(epoch,actor,c.zoom,None,c.street,c.fov,c.aspect,dt)?;}
        let wanted = c.detail && c.amount > 0.01;
        let mut pending = false;
        let recipe = if wanted {
            let p = view.point;
            let support = if game.driving {
                &game.car_support
            } else {
                &game.walker_support
            };
            let level = support.level;
            let selected = level.map_or(f64::NAN, |l| {
                if l == ROOFTOP {
                    ground.rooftop_at(p[0], p[1])
                } else {
                    ground.raw_level_height(p[0], p[1], l)
                }
            });
            let height = game.active_ground(ground).height(p[0], p[1]);
            if !ground.ready(p[0], p[1])
                || !support.height.is_some_and(f64::is_finite)
                || !selected.is_finite()
                || !height.is_finite()
            {
                pending = true;
                self.recipe
                    .filter(|_| self.epoch == Some(epoch) && self.map.ptr_eq(&Arc::downgrade(map)))
            } else {
                Some(Recipe {
                    epoch,
                    view,
                    point: [p[0], height, -p[1]],
                    radius: view.radius - 10.,
                    time: c.time,
                })
            }
        } else {
            None
        };
        Ok(Candidate {
            view,
            origin,
            map: Arc::downgrade(map),
            epoch,
            recipe,
            wanted,
            detail: c.detail,
            pending,
        })
    }
    pub fn publish(&mut self, c: Candidate) {
        self.origin = c.origin;
        self.view = Some(c.view);
        self.map = c.map;
        self.epoch = Some(c.epoch);
        self.recipe = c.recipe;
        self.wanted = c.wanted;
        self.detail = c.detail;
        self.pending = c.pending;
    }
    pub fn view(&self, map: &Arc<MapIndex>, epoch: u64) -> Option<View> {
        if self.epoch != u32::try_from(epoch).ok() || !self.map.ptr_eq(&Arc::downgrade(map)) {
            return None;
        }
        self.view
    }
    pub fn picture(&self, map: &Arc<MapIndex>, epoch: u64) -> Option<([f64; 3], f64)> {
        if self.epoch != u32::try_from(epoch).ok() || !self.map.ptr_eq(&Arc::downgrade(map)) {
            return None;
        }
        self.recipe.map(|r| (r.point, r.radius))
    }
    pub fn status(&self, map: &Arc<MapIndex>, epoch: u64, sheets: u64) -> serde_json::Value {
        serde_json::json!({"mode":"sheets","implemented":true,"volume_implemented":false,"wanted":self.wanted,"weather_detail":self.detail,"pending":self.pending,"current_owner":self.epoch==u32::try_from(epoch).ok()&&self.map.ptr_eq(&Arc::downgrade(map)),"recipe":self.recipe,"sheets":sheets,"cpu_bytes":self.bytes(),"gpu_added_bytes":0,"queue_added_bytes":0,"existing_uniform_bytes":48,"existing_frame_queue_bytes":240,"photo_transit_inputs":false})
    }
}
