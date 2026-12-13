//! Actual picture/full-Car readers feed src/spray.ts; no second vehicle mover.
use crate::{App, native_vehicle_lights::Key};
use anyhow::{Context, Result, ensure};
use sop_world::{
    MapIndex,
    spray::{self, Emitter},
    streaming::{Cache, TemporaryCpu},
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
const CARS: usize = crate::native_vehicle_lights::MAX_BODIES;
pub struct State {
    ring: spray::State<Key>,
    cars: Vec<Emitter<Key>>,
    map: Weak<MapIndex>,
    epoch: u32,
    pub error: Option<String>,
    // All buffers drop before either retained Cache loan.
    _memory:TemporaryCpu,
    logical_memory:Option<TemporaryCpu>,
}
impl State {
    fn new<T>(cache: &Cache<T>) -> Result<Self> {Self::try_new(cache)?.context("Source spray retained CPU credit")}
    fn try_new<T>(cache:&Cache<T>)->Result<Option<Self>>{
        let bytes = size_of::<Self>()
            + spray::DROPS * spray::DROP_BYTES
            + CARS * (size_of::<Emitter<Key>>() + size_of::<(Key, f64)>())
            + size_of::<MapIndex>()
            + 16
            + 1024;
        let Some(memory)=cache.reserve_temporary_cpu(bytes)else{return Ok(None);};
        let mut cars = Vec::new();
        cars.try_reserve_exact(CARS)?;
        ensure!(cars.capacity() == CARS, "spray exact emitter capacity");
        Ok(Some(Self {
            _memory: memory,
            ring: spray::State::new(CARS, 0x53505259)?,
            cars,
            map: Weak::new(),
            epoch: 0,
            error: None,logical_memory:None,
        }))
    }
    pub fn prepare_logical<T>(slot:&mut Option<Self>,cache:&Cache<T>,count:usize)->Result<bool>{
        const _:()=assert!(spray::LOGICAL_WORK_LIMIT==sop_render::city_cars::MAX_CANDIDATES);
        let count=count.max(CARS);if count>spray::LOGICAL_WORK_LIMIT{return Ok(false);}
        if slot.is_none(){let Some(state)=Self::try_new(cache)?else{return Ok(false);};*slot=Some(state);}
        let state=slot.as_mut().unwrap();if count<=state.ring.capacity(){return Ok(true);}
        let bytes=count*(size_of::<Emitter<Key>>()+size_of::<(Key,f64)>())+size_of::<(Vec<Emitter<Key>>,Vec<(Key,f64)>,Option<TemporaryCpu>)>();
        let Some(memory)=cache.reserve_temporary_cpu(bytes)else{return Ok(false);};
        let mut cars=Vec::new();cars.try_reserve_exact(count)?;ensure!(cars.capacity()==count,"Source spray grown emitters");cars.extend_from_slice(&state.cars);
        state.ring.grow_capacity(count)?;state.cars=cars;state.logical_memory=Some(memory);Ok(true)
    }
    pub fn status(&self, epoch: u32, map: &Arc<MapIndex>) -> serde_json::Value {
        serde_json::json!({"epoch":self.epoch,"current_owner":epoch==self.epoch&&self.map.ptr_eq(&Arc::downgrade(map)),"time":self.ring.time,"emitted":self.ring.emitted,"live":self.ring.live(),"next":self.ring.next,"sequence":self.ring.sequence,"rows_hash":format!("{:016x}",self.ring.hash()),"emitters":self.cars.len(),"live_car_owed":self.ring.owners(),"logical_capacity":self.ring.capacity(),"logical_credit":self.logical_memory.as_ref().map(|m|m.bytes()),"cpu_credit":self._memory.bytes(),"cpu_bytes":size_of::<Self>()+self.ring.bytes()-size_of::<spray::State<Key>>()+self.cars.capacity()*size_of::<Emitter<Key>>()+size_of::<MapIndex>()+16+1024,"audio":"Source has no spray-specific cue","error":self.error})
    }
}
impl App {
    /// Capture-only subset of the accepted ring for camera/depth checks.
    /// Keep ring indices and f32 attributes, including drops from nearby peers.
    pub(super) fn capture_spray_rows(&self) -> Option<serde_json::Value> {
        let stream = self.streaming.as_ref()?;
        let state = stream.spray.as_ref().filter(|s| s.epoch == self.scene_epoch
            && s.map.ptr_eq(&Arc::downgrade(stream.index())))?;
        let car = &self.game.car;
        let now = state.ring.time as f32;
        let mut rows = Vec::new();
        for (i,d) in state.ring.drops.iter().enumerate() {
            if (0.0..spray::LIFE as f32).contains(&(now - d.born))
                && (f64::from(d.from[0]) - car.x).hypot(f64::from(d.from[2]) + car.y) < 12.
            {
                rows.push((i, d.from, d.born, d.velocity));
                if rows.len() == 64 { break; }
            }
        }
        Some(serde_json::json!({"time":now, "sequence":state.ring.sequence, "rows":rows}))
    }

    fn spray_car(&self, key: Key) -> Option<&sop_core::driving::Car> {
        match key {
            Key::Original => self
                .player_vehicle
                .body(&self.game, crate::native_motion::Key::Foreground)
                .map(|p| p.0),
            Key::City(id) => {
                if self.player_vehicle.city_id() == Some(id) {
                    return Some(&self.game.car);
                }
                self.city_motion
                    .as_ref()
                    .and_then(|(m, _)| m.vehicle(id))
                    .or_else(|| self.city_traffic.as_ref().and_then(|t| t.vehicle(id)))
                    .or_else(|| self.police.owner.as_ref().and_then(|p| p.vehicle(id)))
                    .or_else(|| self.fire.owner.as_ref().and_then(|p| p.vehicle(id)))
                    .or_else(|| self.medical.owner.as_ref().and_then(|p| p.vehicle(id)))
                    .map(|v| &v.car)
                    // The accepted light picture also contains genuine logical
                    // parked cars, before their lease moves into Motion/Traffic.
                    .or_else(|| self.parking.live.as_ref()
                        .and_then(|r| r.logical().find(|p| p.id() == id))
                        .map(|p| p.car()))
            }
        }
    }
    /// Reproject the last accepted world-space particle ring while Source
    /// Population owns an unpublished roster. Camera/extent/GPU recovery are
    /// presentation changes: no emitter lookup, retain/update, RNG, time or
    /// sequence advancement is allowed at this boundary.
    pub(super) fn refresh_held_spray_picture(&self) -> Result<()> {
        let (Some(stream),Some(gpu),Some(camera))=(&self.streaming,&self.gpu,self.camera)else{return Ok(());};
        let Some(state)=stream.spray.as_ref().filter(|s|s.epoch==self.scene_epoch&&s.map.ptr_eq(&Arc::downgrade(stream.index())))else{
            // A semantic scene replacement has no accepted ring in this
            // namespace. Its old rows cannot acquire the new map/epoch.
            gpu.renderer.clear_spray();return Ok(());
        };
        if gpu.renderer.spray_status().is_none(){return Ok(());}
        let sky=self.sky_state.as_ref().context("held spray actual same-frame sky")?;
        let (frame,witness)=sop_render::spray::Frame::new(camera,[gpu.config.width,gpu.config.height],state.ring.time,sky)?;
        let conditions=self.progress.weather.conditions();
        let detail = crate::native_weather_detail::Detail::new(conditions, self.graphics_settings.inputs().look);
        gpu.renderer.stage_spray(stream.index(),self.scene_epoch,&state.ring.drops,state.ring.sequence,
            detail.spray_visible(state.ring.time - state.ring.last),
            frame,witness)
    }
    pub(super) fn refresh_spray_picture(&mut self) -> Result<()> {
        if !self.options.stream
            || !self.options.source_atmosphere
            || self.street_lamps.input.is_none()
            || self.street_lamps.error.is_some()
        {
            if let Some(g) = &self.gpu {
                g.renderer.clear_spray();
            }
            return Ok(());
        }
        let (Some(stream), Some(gpu), Some(camera), Some(view)) = (
            &mut self.streaming,
            &self.gpu,
            self.camera,
            self.street_lamps.view,
        ) else {
            return Ok(());
        };
        if stream.spray.is_none() {
            stream.spray = Some(State::new(&stream.cache)?);
        }
        let map = Arc::clone(stream.index());
        let mut state = stream.spray.take().unwrap();
        let result = (|| -> Result<()> {
            let now = self.weather.borrow().time;
            if state.epoch != self.scene_epoch || !state.map.ptr_eq(&Arc::downgrade(&map)) {
                state.ring.reset(now);
                self.weather.borrow_mut().spray_steps.reset(now);
                state.epoch = self.scene_epoch;
                state.map = Arc::downgrade(&map);
            }
            state.ring.retain(|key| self.spray_car(key).is_some());
            state.cars.clear();
            let cut = self.standing_tree_cut()?;
            // Source order: controlled, loose, traffic, police, fire, medical. Within a
            // family use the current actual picture order; never add an Original alias.
            for family in 0..6 {
                let mut failure = None;
                self.street_lamps.vehicles.spray_bodies(|key, ground, loose| {
                    if failure.is_some() { return; }
                    let controlled = self.game.driving && match key {
                        Key::Original => self.player_vehicle.city_id().is_none(),
                        Key::City(id) => self.player_vehicle.city_id() == Some(id),
                    };
                    let rank = if controlled { 0 } else if loose { 1 }
                    else if matches!(key, Key::City(id) if self.police.owner.as_ref().is_some_and(|p| p.vehicle(id).is_some())) { 3 }
                    else if matches!(key, Key::City(id) if self.fire.owner.as_ref().is_some_and(|p| p.vehicle(id).is_some())) { 4 }
                    else if matches!(key, Key::City(id) if self.medical.owner.as_ref().is_some_and(|p| p.vehicle(id).is_some())) { 5 }
                    else { 2 };
                    if rank != family { return; }
                    let Some(car) = self.spray_car(key) else {
                        failure = Some(anyhow::anyhow!("spray actual picture Car absent")); return;
                    };
                    if !crate::native_vehicle_lights::drawn(view, cut, controlled, [car.x,car.y], ground) {
                        return;
                    }
                    if state.cars.len() == state.cars.capacity() {
                        failure = Some(anyhow::anyhow!("spray actual visible Car capacity")); return;
                    }
                    let d = car.dimensions();
                    state.cars.push(Emitter {
                        key, point: [car.x,car.y], heading: car.h, ground,
                        velocity: [car.vx,car.vy], dimensions: [d.length,d.width],
                        two: car.two_wheel().is_some(),
                        bike: matches!(car.kind(), sop_core::driving::VehicleKind::TwoWheel(sop_core::two_wheel::Kind::Bike)),
                    });
                });
                if let Some(e) = failure {
                    return Err(e);
                }
            }
            let conditions = self.progress.weather.conditions();
            let detail = crate::native_weather_detail::Detail::new(conditions, self.graphics_settings.inputs().look);
            state
                .ring
                .update_steps(&mut self.weather.borrow_mut().spray_steps, now,
                    conditions.wet, detail.spray_rain, &state.cars)?;
            let sky = self
                .sky_state
                .as_ref()
                .context("same-frame spray Source tint")?;
            let (frame, witness) = sop_render::spray::Frame::new(
                camera,
                [gpu.config.width, gpu.config.height],
                now,
                sky,
            )?;
            gpu.renderer.stage_spray(
                &map,
                self.scene_epoch,
                &state.ring.drops,
                state.ring.sequence,
                detail.spray_visible(now - state.ring.last),
                frame,
                witness,
            )
        })();
        state.error = result.as_ref().err().map(|e| format!("{e:#}"));
        self.streaming.as_mut().unwrap().spray = Some(state);
        result
    }
}
