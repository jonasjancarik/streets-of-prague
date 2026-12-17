//! Source blinkers.ts composition (main.ts:3503): the actual controlled road
//! body, its Scene epoch/identity and the visible Satnav driving line. Owns
//! only the Source blink phase; Satnav, the mover, Physics and saves are
//! untouched. The phase advances with completed real frames; each presented
//! frame rechecks the rule and uses the body pose its extraction published.
use crate::{App, native_vehicle_lights::Key};
use anyhow::{Context, Result, ensure};
use sop_core::{
    driving::{Car, VehicleKind},
    indicators::{self, Blinkers, Lamps, Side},
    presentation::Transform,
};
use sop_render::navigation_indicators::{
    COLD_CPU_BYTES, Picture, QUEUE_IMAGES, RETAINED_CPU_BYTES, UNIFORM_BYTES,
};
use sop_world::streaming::{Cache, TemporaryCpu, TemporaryGpu};
use std::mem::size_of;

/// Actual body identity: a seat/role change, retired lease or Scene commit
/// never inherits another body's phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Owner {
    pub epoch: u32,
    pub key: Key,
}
/// One evaluation of the Source inputs. `signal` is the raw Satnav rule over
/// the visible driving line; `on` adds the eligible actual body.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Input {
    pub on: Option<(Owner, Side)>,
    pub signal: Option<Side>,
    pub station: f64,
    pub speed: f64,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
struct Frame {
    input: Input,
    pose: bool,
    clock: f64,
    lamps: Option<Lamps>,
    published: bool,
}
/// Fixed inline App state with no heap at all: the refusal is a static text.
#[derive(Default)]
pub struct State {
    marker_clocks: [f64;2],
    blink: Blinkers<Owner>,
    frame: Option<Frame>,
    steps: u64,
    frames: u64,
    refusals: u64,
    error: Option<&'static str>,
    adoption: Option<&'static str>,
}
const _: () = assert!(size_of::<State>() <= 512);

/// Same-Cache, Gpu-owned funding for the NEW indicator family only (the
/// pre-existing route ribbon stays outside it, as before). Reserved before
/// the cold renderer is created; a Gpu field declared after its Renderer, so
/// resources retire before the permits refund (as target/M013 credits).
pub(super) struct Credit {
    gpu: TemporaryGpu,
    cpu: TemporaryCpu,
    cold: Option<TemporaryCpu>,
}
/// Renderer kit headers, this credit's own Gpu slot and the inline App
/// State (funded while a kit can consume it).
const GUIDE_BYTES:u64=sop_render::navigation_indicators::steer_guide::BYTES;
const GPU_ALLOWANCE_BYTES:u64 = 2 * sop_render::navigation_indicators::GPU_ALLOWANCE_BYTES + (1+QUEUE_IMAGES)*GUIDE_BYTES;
pub(super) const CPU_BYTES: usize =
    RETAINED_CPU_BYTES + size_of::<Option<Credit>>() + size_of::<State>() + size_of::<crate::native_steer_guide::State>();
impl Credit {
    pub(super) fn reserve<T>(cache: &Cache<T>) -> Result<Self> {
        let gpu = cache
            .reserve_temporary_gpu(usize::try_from(GPU_ALLOWANCE_BYTES)?)
            .context("Source indicator retained uniform + outstanding Queue images")?;
        let cpu = cache
            .reserve_temporary_cpu(CPU_BYTES)
            .context("Source indicator retained headers/State")?;
        let cold = cache
            .reserve_temporary_cpu(COLD_CPU_BYTES)
            .context("Source indicator cold shader/pipeline preparation")?;
        Ok(Self { gpu, cpu, cold: Some(cold) })
    }
    /// After the kit's scopes popped clean and its device owner checked:
    /// check the actual retained invoice, then return the cold band only.
    pub(super) fn prepared(&mut self, renderer: &sop_render::Renderer) -> Result<()> {
        let s = renderer.navigation_indicators_status();
        ensure!(
            s.prepared && s.guide_buffer_bytes==GUIDE_BYTES
                && s.buffer_bytes + s.taxi_buffer_bytes + s.guide_buffer_bytes + QUEUE_IMAGES*(2*UNIFORM_BYTES+GUIDE_BYTES) <= self.gpu.bytes() as u64
                && s.retained_cpu_bytes + size_of::<Option<Credit>>() + size_of::<State>() + size_of::<crate::native_steer_guide::State>()
                    <= self.cpu.bytes(),
            "actual Source indicator invoice exceeds its credit"
        );
        self.cold = None;
        Ok(())
    }
    /// Incoming Cache prepayment for the SAME installed kit: its actual
    /// retained uniform, every outstanding Queue image and the retained CPU
    /// headers/State. No cold band (nothing is prepared) and no GPU allocation.
    fn reused<T>(cache: &Cache<T>, renderer: &sop_render::Renderer) -> Result<Option<Self>> {
        let s = renderer.navigation_indicators_status();
        if !s.prepared {
            // No kit was installed by this Gpu: nothing to keep funded.
            return Ok(None);
        }
        let gpu = cache
            .reserve_temporary_gpu(usize::try_from(s.buffer_bytes + s.taxi_buffer_bytes + s.guide_buffer_bytes + QUEUE_IMAGES*(2*UNIFORM_BYTES+GUIDE_BYTES))?)
            .context("Source indicator incoming resident uniform + Queue prepayment")?;
        let cpu = cache
            .reserve_temporary_cpu(CPU_BYTES)
            .context("Source indicator incoming retained headers/State prepayment")?;
        Ok(Some(Self { gpu, cpu, cold: None }))
    }
    pub(super) fn owns<T>(&self, cache: &Cache<T>) -> bool {
        cache.owns_temporary_gpu(&self.gpu)
            && cache.owns_temporary_cpu(&self.cpu)
            && self.cold.as_ref().is_none_or(|c| cache.owns_temporary_cpu(c))
    }
    pub(super) fn status(&self) -> serde_json::Value {
        serde_json::json!({"gpu":self.gpu.bytes(),"cpu":self.cpu.bytes(),"cold":self.cold.as_ref().map(TemporaryCpu::bytes)})
    }
}
/// LoadedMvp publishes a new Streaming/Cache while the same Gpu and kit stay.
/// `prepare` funds the reused kit against the incoming Cache before that
/// publication; `publish` is the infallible swap right after it. The old
/// credit is released only once the new one is installed; renderer resources
/// are untouched (still dropped before any Gpu credit on retirement).
pub(super) struct CacheHandoff {
    credit: Option<Credit>,
    replace: bool,
}
impl CacheHandoff {
    pub(super) fn prepare<T>(cache: &Cache<T>, gpu: Option<&crate::Gpu>) -> Result<Self> {
        let Some(g) = gpu.filter(|g| g.indicator_credit.is_some()) else {
            return Ok(Self { credit: None, replace: false });
        };
        // A refused cold kit installed nothing; its whole credit stays with
        // its own ledger until this Gpu retires (failed resources/loans kept).
        let credit = Credit::reused(cache, &g.renderer)?;
        let replace = credit.is_some();
        Ok(Self { credit, replace })
    }
    pub(super) fn publish(self, gpu: Option<&mut crate::Gpu>) {
        if self.replace
            && let Some(g) = gpu
        {
            let old = std::mem::replace(&mut g.indicator_credit, self.credit);
            drop(old);
        }
    }
}
/// The Ready/adoption boundary and the ordinary per-frame retry: a cold Gpu
/// task can finish after LoadedMvp published a different Cache. Prepay its
/// installed kit against `cache` with the same handoff, swap infallibly, and
/// report whether the kit is now funded there. A refusal changes nothing:
/// the old loan keeps the live resources funded and the next frame retries.
/// Reservation attempts are atomic counters only; no allocation or GPU work.
pub(super) fn adopt<T>(cache: &Cache<T>, gpu: &mut crate::Gpu) -> bool {
    let Some(credit) = gpu.indicator_credit.as_ref() else {
        return false;
    };
    if credit.owns(cache) {
        return gpu.renderer.navigation_indicators_status().prepared;
    }
    match CacheHandoff::prepare(cache, Some(&*gpu)) {
        Ok(handoff) if handoff.replace => {
            handoff.publish(Some(gpu));
            true
        }
        _ => false,
    }
}

/// Source `car.spec.two === 'bike' || car.burnt`: motorbikes still indicate.
fn body_indicates(car: &Car) -> bool {
    car.burnt != Some(true)
        && !matches!(
            car.kind(),
            VehicleKind::TwoWheel(sop_core::two_wheel::Kind::Bike)
        )
}
impl State {
    /// Result of this frame's adoption attempt (`adopt`), for status only.
    pub fn adopted(&mut self, funded: bool) {
        self.adoption = (!funded).then_some("indicator kit not funded by the current Cache (adoption retried each frame)");
    }
    /// Scene reset/rebind: no body or phase survives.
    pub fn reset(&mut self) {
        self.marker_clocks=[0.;2];
        self.blink.reset();
        self.frame = None;
    }
    /// One completed game step (paused/held steps pass dt=0).
    pub fn step(&mut self, dt: f64, input: Input) {
        self.blink.step(dt, input.on);
        self.steps = self.steps.saturating_add(1);
    }
    /// The presented frame: Source's per-frame check with the actual pose.
    /// Returns the lit picture, or None for no signal, a dark half-beat or a
    /// missing pose. Never advances the phase.
    pub fn picture(&mut self, input: Input, pose: Option<Transform>, car: &Car) -> Option<Picture> {
        let lamps = self.blink.frame(input.on, pose.is_some());
        let picture = match (lamps, pose) {
            (Some(l), Some(pose)) if l.lit => {
                let d = car.dimensions();
                let [front, back] = indicators::side_lamps(d.length, d.width, d.height, l.side);
                Some(Picture {
                    model: pose.render_matrix(),
                    lamps: [front.map(|v| v as f32), back.map(|v| v as f32)],
                })
            }
            _ => None,
        };
        self.frames = self.frames.saturating_add(1);
        self.frame = Some(Frame {
            input,
            pose: pose.is_some(),
            clock: self.blink.clock(),
            lamps,
            published: picture.is_some(),
        });
        picture
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"source_blinkers","rate":indicators::RATE,"glow":indicators::GLOW,
            "owner":self.blink.owner(),"clock":self.blink.clock(),"frame":self.frame,
            "steps":self.steps,"frames":self.frames,"refusals":self.refusals,"error":self.error,"adoption":self.adoption})
    }
}
impl App {
    /// Source `blinkers.update(dt, inCar, !eyeStreet && inCar ? satnav.signal(inCar.speed) : null)`.
    /// Only the driven, occupied road body; passenger rides, aircraft and Metro
    /// show their own vehicle, never this Car. No line on the road, no signal.
    pub(super) fn navigation_indicator_input(&self) -> Input {
        let c = &self.game.car;
        let speed = c.speed();
        let station = self.satnav.station();
        let line = self.navigation_line.geometry().is_some() && !self.metro_trip.active();
        let signal = if line && !self.render_detail() { self.satnav.signal(speed) } else { None };
        let driven = self.game.driving
            && !self.game.boarding.active()
            && !self.player_air.active()
            && !self.tram_service.active()
            && !self.bus_service.active()
            && !self.funicular.active()
            && !self.ferries.active()
            && !self.boats.active()
            && body_indicates(c);
        let key = self.player_vehicle.city_id().map_or(Key::Original, Key::City);
        Input {
            on: signal.filter(|_| driven && self.indicator_glows).map(|side| {
                (
                    Owner {
                        epoch: self.scene_epoch,
                        key,
                    },
                    side,
                )
            }),
            signal,
            station,
            speed,
        }
    }
    /// Source main.ts:3503 uses the current speed before satnav.update.
    pub(super) fn step_navigation_indicators(&mut self, dt: f64) {
        let input = self.navigation_indicator_input();
        let dt = if self.game.paused { 0. } else { dt };
        self.navigation_indicators.step(dt, input);
        if !self.metro_trip.active() && self.missions.as_ref().and_then(|m|m.target()).is_some() {
            self.navigation_indicators.marker_clocks[0]+=dt;
        }
        if self.satnav.goal().is_some() {self.navigation_indicators.marker_clocks[1]+=dt;}
    }
    /// marker.ts and Satnav.pin are independent of route calculation. A
    /// chosen pin may still be visible while the job's target also moves.
    pub(super) fn road_goals(&self,world:&crate::GroundView<'_>)->[Option<sop_render::navigation_indicators::Destination>;2] {
        if self.metro_trip.active() || self.menu_loading || self.held_start_preview() || self.photo.active(){
            return [None;2];
        }
        let (job,contact)=self.missions.as_ref().map_or((None,false),|m|(m.target(),m.has_pedestrian_handoff()));
        let picked=self.satnav.goal().map(|g|g.point());
        let from=self.player_air.player_context().map_or_else(||crate::native_street_lamps::player_point(&self.game),|(_,p)|p);
        std::array::from_fn(|i|{
            let [x,y]=[job,picked][i]?;
            let height=sop_core::support::guess(world,x,y).1;
            Some(sop_render::navigation_indicators::Destination{
                at:[x,height,-y],distance:(x-from[0]).hypot(y-from[1]),contact:i==0&&contact,
                clock:self.navigation_indicators.marker_clocks[i],
            })
        })
    }
    /// Readonly: the kit is funded by the CURRENT streaming Cache.
    pub(super) fn navigation_indicators_funded(&self) -> bool {
        let (Some(g), Some(s)) = (&self.gpu, &self.streaming) else {
            return false;
        };
        g.indicator_credit.as_ref().is_some_and(|c| c.owns(&s.cache))
    }
    /// Source CarPool.matrixOf: this frame's BodyFrame.controlled transform,
    /// only when the bank that actually draws the controlled body has
    /// published this exact identity at exactly that transform. Readonly
    /// receipts; any missing, stale or moved picture returns None.
    pub(super) fn navigation_indicator_pose(&self) -> Option<Transform> {
        use sop_core::traffic::CityVehicle;
        let b = self.foreground_bodies.as_ref()?;
        let pose = b.controlled?;
        let r = &self.gpu.as_ref()?.renderer;
        let c = &self.game.car;
        let m32 = pose.render_matrix();
        let m64 = pose.render_matrix_f64().to_cols_array_2d();
        let drawn = match self.player_vehicle.city_id() {
            // Original Hatch: the formed pose this frame's ForegroundPoses
            // published (or the portable actor slot written from the same value).
            None => {
                b.frame.actors[1].visible
                    && (!r.hatch_active()
                        || r.hatch_pose_ready()
                            && self.poses.as_ref().and_then(|p| p.hatch_pose_model()) == Some(m32))
            }
            Some(id) if c.two_wheel().is_some() => {
                // The cycle owner's single SELF receipt: the exact frame its
                // last successful publication committed on this renderer.
                b.cycle.is_some_and(|m| m.id == id)
                    && self.cycle_visuals.as_ref().and_then(|v| v.player_picture(r, id)) == Some(m32)
            }
            Some(id) if CityVehicle::supported_ambulance_body(c) => {
                r.ambulance_body_drawn(id, m32).unwrap_or(false)
            }
            Some(id) if CityVehicle::supported_fire_body(c) => {
                r.fire_engine_body_drawn(id, m32).unwrap_or(false)
            }
            Some(id) if CityVehicle::supported_bus_body(c) => r.bus_body_model(id.encoded()) == Some(m64),
            Some(id) if CityVehicle::supported_police_body(c) => {
                r.police_body_drawn(id, m32).unwrap_or(false)
            }
            Some(id) if CityVehicle::supported_heavy_road_body(c) => {
                r.heavy_road_body_model(id.encoded()) == Some(m64)
            }
            // Source Hatch city body: published from this same car_transform
            // earlier in this refresh; its failure returns before presentation.
            Some(id) if r.source_hatch_id() == Some(id) => {
                b.city_four_wheel.is_some_and(|f| f.id == id)
            }
            Some(id) => b.city_four_wheel.filter(|f| f.id == id).is_some_and(|f| {
                self.controlled_view
                    .packet()
                    .is_some_and(|p| p.matches_body(id, f.class, f.driven_input()))
                    && r.near_city_body_drawn(id, m32).unwrap_or(false)
            }),
        };
        drawn.then_some(pose)
    }
    pub(super) fn navigation_indicators_status(&self) -> serde_json::Value {
        let mut v = self.navigation_indicators.status();
        v["render"] = serde_json::json!(self.gpu.as_ref().map(|g| g.renderer.navigation_indicators_status()));
        v["credit"] = self
            .gpu
            .as_ref()
            .and_then(|g| g.indicator_credit.as_ref())
            .map_or(serde_json::Value::Null, Credit::status);
        v["credit_current"] = self.navigation_indicators_funded().into();
        v
    }
}
/// End-of-refresh seam, after every body picture of this frame published.
/// `pose` is navigation_indicator_pose(); `funded` the current-Cache credit.
pub(super) fn publish(
    state: &mut State,
    input: Input,
    pose: Option<Transform>,
    funded: bool,
    car: &Car,
    renderer: Option<&mut sop_render::Renderer>,
) {
    let picture = state.picture(input, pose, car).filter(|_| funded);
    let Some(renderer) = renderer else { return };
    match renderer.update_navigation_indicators(picture) {
        Ok(()) if funded || pose.is_none() || input.on.is_none() => state.error = None,
        Ok(()) => state.error = Some("indicator kit not funded by the current Cache"),
        Err(_) => {
            state.refusals = state.refusals.saturating_add(1);
            state.error = Some("renderer refused the indicator picture");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_body_rules_identity_and_pose_reset() {
        assert!(body_indicates(&Car::new(0., 0., 0.)));
        let moto = Car::from_two_wheel(sop_core::two_wheel::Kind::Moto, 0., 0., 0.).unwrap();
        assert!(body_indicates(&moto), "Source motorbikes indicate");
        let bike = Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, 0., 0., 0.).unwrap();
        assert!(!body_indicates(&bike));
        let mut burnt = Car::new(0., 0., 0.);
        burnt.burnt = Some(true);
        assert!(!body_indicates(&burnt));

        let car = Car::new(10., 20., 0.3);
        let pose = Transform { origin: car.origin, axes: car.axes };
        let original = Owner { epoch: 4, key: Key::Original };
        let on = |owner, side| Input { on: Some((owner, side)), signal: Some(side), station: 0., speed: 0. };
        let mut s = State::default();
        // On at once over the actual pose, right side = +z (Source left is -z).
        let p = s.picture(on(original, Side::Right), Some(pose), &car).unwrap();
        assert!(p.lamps.iter().all(|l| l[2] > 0.));
        assert!(p.lamps[0][0] > 0. && p.lamps[1][0] < 0., "front then back");
        assert_eq!(p.model, pose.render_matrix());
        // Half a beat later: dark, nothing published.
        s.step(0.4, on(original, Side::Right));
        assert!(s.picture(on(original, Side::Right), Some(pose), &car).is_none());
        // Next Scene epoch (load/reset) or another body: fresh phase, on at once.
        let next = Owner { epoch: 5, key: Key::Original };
        assert!(s.picture(on(next, Side::Left), Some(pose), &car).is_some());
        assert_eq!(s.blink.clock(), 0.);
        // Missing authenticated pose resets; the next pose starts lit.
        s.step(0.4, on(next, Side::Left));
        assert!(s.picture(on(next, Side::Left), None, &car).is_none());
        assert_eq!((s.blink.owner(), s.blink.clock()), (None, 0.));
        assert!(s.picture(on(next, Side::Left), Some(pose), &car).is_some());
        s.reset();
        assert!(s.blink.owner().is_none() && s.frame.is_none());
    }
    #[test]
    fn same_cache_credit_refunds_failure_cold_band_and_retirement() {
        let cpu = CPU_BYTES + COLD_CPU_BYTES;
        let gpu = usize::try_from(GPU_ALLOWANCE_BYTES).unwrap();
        let cache = Cache::<()>::new(sop_world::streaming::Budget {
            tiles: 1, jobs: 1, cpu_bytes: cpu + cpu - 1, gpu_bytes: gpu + gpu,
        }).unwrap();
        let credit = Credit::reserve(&cache).unwrap();
        assert_eq!((cache.counts().cpu_bytes, cache.counts().external_gpu_bytes), (cpu, gpu));
        // A second (recovery candidate) credit refuses at its cold step and
        // refunds its own GPU/retained reservations; the live one stays charged.
        assert!(Credit::reserve(&cache).is_err());
        assert_eq!((cache.counts().cpu_bytes, cache.counts().external_gpu_bytes), (cpu, gpu));
        let mut live = Some(credit);
        let mut generation = 3;
        let (_, retired) = crate::native_gpu_retirement::take(&mut live, &mut generation).unwrap().unwrap();
        assert_eq!(cache.counts().external_gpu_bytes, gpu, "retired owner keeps its permit until dropped");
        drop(retired);
        assert_eq!((cache.counts().cpu_bytes, cache.counts().external_gpu_bytes), (0, 0));
    }
}
