//! Bounded immutable-kit preparation; the existing App owns clocks and bodies.
use crate::*;
use anyhow::ensure;
use sop_world::{
    models::heavy_road::PreparedHeavyRoad,
    streaming::{Cache, TemporaryCpu},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
#[derive(Clone)]
struct Key {
    scope: Arc<()>,
    serial: u64,
}
impl Key {
    fn same(&self, k: &Self) -> bool {
        Arc::ptr_eq(&self.scope, &k.scope) && self.serial == k.serial
    }
}
struct Pending {
    key: Key,
    cancel: Arc<AtomicBool>,
}
pub(crate) struct Completed {
    key: Key,
    result: Result<Arc<PreparedHeavyRoad>, String>,
    cpu: TemporaryCpu,
}
impl Completed {
    pub fn owned_by<T>(&self, cache: &Cache<T>) -> bool {
        cache.owns_temporary_cpu(&self.cpu)
    }
}
#[derive(Default)]
pub(crate) struct State {
    pub source: Option<Arc<PreparedHeavyRoad>>,
    pub view: Option<native_heavy_road_view::View>,
    cpu: Option<TemporaryCpu>,
    pending: Option<Pending>,
    scope: Arc<()>,
    serial: u64,
    epoch: Option<u32>,
    gpu_attempt: Option<sop_render::RendererOwner>,
    pub error: Option<String>,
    pub gpu_error: Option<String>,
}
impl State {
    pub fn replace_scene(&mut self, epoch: u32) {
        if let Some(p) = &self.pending {
            p.cancel.store(true, Ordering::Release);
        }
        self.view = None;
        self.epoch = Some(epoch);
        self.gpu_attempt = None;
        self.error = None;
        self.gpu_error = None;
    }
    pub fn rebind_presentation(&mut self, epoch: u32) {
        self.epoch = Some(epoch);
        self.gpu_attempt = None;
        self.gpu_error = None;
    }
    pub fn complete(&mut self, done: Completed, current: bool) {
        let Some(p) = self.pending.as_ref().filter(|p| p.key.same(&done.key)) else {
            return;
        };
        let cancelled = p.cancel.load(Ordering::Acquire);
        self.pending = None;
        if cancelled || !current {
            return;
        }
        match done.result {
            Ok(source) => {
                self.source = Some(source);
                self.cpu = Some(done.cpu);
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }
    pub fn ready<T>(&self, r: &Renderer, cache: &Cache<T>) -> bool {
        self.view.is_some()
            && self
                .cpu
                .as_ref()
                .is_some_and(|p| cache.owns_temporary_cpu(p))
            && self.source.as_ref().is_some_and(|s| r.heavy_roads_ready(s))
    }
    pub fn status(&self, r: Option<&Renderer>) -> serde_json::Value {
        serde_json::json!({"assets_ready":self.source.is_some(),"loading":self.pending.is_some(),"cpu_credit":self.cpu.as_ref().map(|p|p.bytes()),"source_cpu_bytes":self.source.as_ref().map(|p|p.retained_bytes()),"error":self.error,"gpu_error":self.gpu_error,"view_cpu_bytes":self.view.as_ref().map(|_|native_heavy_road_view::View::capacity_bytes()),"render":r.and_then(|r|r.heavy_road_status()),"renderer_cpu_bytes":r.map(|r|r.retained_heavy_road_cpu_bytes())})
    }
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some(p) = &self.pending {
            p.cancel.store(true, Ordering::Release);
        }
    }
}
impl App {
    pub(crate) fn prepare_heavy_roads(&mut self) -> Result<()> {
        if self.options.near_traffic_cache.is_none() {
            return Ok(());
        }
        let Some(stream) = &self.streaming else {
            return Ok(());
        };
        if self.heavy_roads.epoch != Some(self.scene_epoch) {
            self.heavy_roads.replace_scene(self.scene_epoch);
        }
        if self
            .heavy_roads
            .cpu
            .as_ref()
            .is_some_and(|p| !stream.cache.owns_temporary_cpu(p))
        {
            let Some(source) = &self.heavy_roads.source else {
                return Ok(());
            };
            let Some(cpu) = stream.cache.reserve_temporary_cpu(
                source.retained_bytes()
                    + 2 * size_of::<usize>()
                    + sop_render::heavy_road::frame_cpu_bytes(),
            ) else {
                return Ok(());
            };
            self.heavy_roads.cpu = Some(cpu);
            self.heavy_roads.view = None;
        }
        if self.heavy_roads.source.is_none()
            && self.heavy_roads.pending.is_none()
            && self.heavy_roads.error.is_none()
        {
            let Some(mut cpu) = stream
                .cache
                .reserve_temporary_cpu(sop_world::models::heavy_road::PREPARATION_CPU_BYTES)
            else {
                return Ok(());
            };
            self.heavy_roads.serial = self
                .heavy_roads
                .serial
                .checked_add(1)
                .context("heavy preparation serial")?;
            let key = Key {
                scope: self.heavy_roads.scope.clone(),
                serial: self.heavy_roads.serial,
            };
            let cancel = Arc::new(AtomicBool::new(false));
            self.heavy_roads.pending = Some(Pending {
                key: key.clone(),
                cancel: cancel.clone(),
            });
            let proxy = self.proxy.clone();
            self.runtime.spawn_blocking(move || {
                let result = (|| {
                    ensure!(
                        !cancel.load(Ordering::Acquire),
                        "heavy preparation cancelled"
                    );
                    let source = Arc::new(PreparedHeavyRoad::prepare()?);
                    ensure!(
                        !cancel.load(Ordering::Acquire),
                        "heavy preparation cancelled"
                    );
                    let bytes = source.retained_bytes()
                        + 2 * size_of::<usize>()
                        + sop_render::heavy_road::frame_cpu_bytes();
                    cpu.shrink_to(bytes)?;
                    Ok(source)
                })()
                .map_err(|e: anyhow::Error| format!("{e:#}"));
                let _ = proxy.send_event(Event::HeavyRoadPrepared(Box::new(Completed {
                    key,
                    result,
                    cpu,
                })));
            });
        }
        let Some(source) = self.heavy_roads.source.clone() else {
            return Ok(());
        };
        if self.heavy_roads.view.is_none() {
            self.heavy_roads.view = Some(native_heavy_road_view::View::new(
                stream.navigation.drive.budget(),
            )?);
            self.heavy_roads.error = None;
        }
        if let Some(gpu) = &mut self.gpu
            && !gpu.renderer.heavy_roads_ready(&source)
            && !self
                .heavy_roads
                .gpu_attempt
                .as_ref()
                .is_some_and(|o| o.current(&gpu.renderer))
        {
            let Some(_preparation) = stream
                .cache
                .reserve_temporary_cpu(sop_render::heavy_road::PREPARATION_CPU_BYTES)
            else {
                return Ok(());
            };
            self.heavy_roads.gpu_attempt = Some(gpu.renderer.owner_stamp());
            let result = self.runtime.block_on(async {
                let _phase = crate::native_cpu_phase("prepare_heavy_road_gpu");
                let prepared = gpu.renderer.prepare_heavy_roads(&source).await?;
                gpu.renderer.install_heavy_roads(prepared, &source)
            });
            match result {
                Ok(()) => self.heavy_roads.gpu_error = None,
                Err(e) => self.heavy_roads.gpu_error = Some(format!("{e:#}")),
            }
        }
        Ok(())
    }
    pub(crate) fn heavy_roads_ready(&self) -> bool {
        self.streaming
            .as_ref()
            .zip(self.gpu.as_ref())
            .is_some_and(|(s, g)| self.heavy_roads.ready(&g.renderer, &s.cache))
    }
    pub(crate) fn heavy_road_status(&self) -> serde_json::Value {
        let mut status = self
            .heavy_roads
            .status(self.gpu.as_ref().map(|g| &g.renderer));
        status["requested"] = self.options.near_traffic_cache.is_some().into();
        status["owned"]=self.player_vehicle.city_id().filter(|_|native_heavy_road_view::source_body(&self.game.car)).map(|id|serde_json::json!({"id":id,"class":self.game.car.body_key(),"draw_dents":self.gpu.as_ref().and_then(|g|g.renderer.heavy_road_draw_dents(id.encoded()))})).unwrap_or(serde_json::Value::Null);
        status
    }
}

impl App {
    pub(crate) fn refresh_heavy_road_view(&mut self) -> Result<()> {
        let fleet = self.camera.map(|camera| self.fleet_view(camera));
        let peers = self.street_lamps.peer_view(self.scene_epoch, self.source_cutaway_picture().cut_option());
        let (
            Some(source),
            Some(view),
            Some((motion, _)),
            Some(mvp),
            Some(stream),
            Some(gpu),
            Some(camera),
            Some(fleet),
            Some(window),
        ) = (
            &self.heavy_roads.source,
            &mut self.heavy_roads.view,
            &self.city_motion,
            &self.mvp,
            &self.streaming,
            &mut self.gpu,
            self.camera,
            fleet,
            &self.window,
        )
        else {
            return Ok(());
        };
        if !gpu.renderer.heavy_roads_ready(source) {
            return Ok(());
        }
        let size = window.inner_size();
        let radius = self.overhead_zoom.offscreen_radius(
            camera.fov,
            f64::from(size.width.max(1)) / f64::from(size.height.max(1)),
        )?;
        let (centre,radius)=self.street_lamps.city_view(self.scene_epoch,camera,radius);
        let visible =
            |p: [f64; 2]| (p[0] - centre[0]).hypot(p[1] - centre[1]) <= radius + 10.;
        let world = GroundView::new(&mvp.world, Some(stream));
        let eye = matches!(self.cockpit.map(|c| c.body), Some(CockpitBody::Heavy(_)));
        view.update(
            source,
            self.city_traffic.as_ref(),
            motion,
            &self.player_vehicle,
            &self.game,
            &world,
            &mut gpu.renderer,
            fleet,
            eye,
            self.progress.clock.night(),
            self.progress.weather.conditions().wet as f32,
            &|v| if peers.view.is_some() { peers.vehicle(v) } else { visible([v.car.x, v.car.y]) },
            &mut|id,at,lamps|self.car_areas.pack(id.encoded(),at,lamps,&world),
        )
    }
}
