//! Actual picture/full-Car readers feed src/spray.ts; no second vehicle mover.
mod skids;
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
fn emitter(key: Key, ground: f64, car: &sop_core::driving::Car) -> Emitter<Key> {
    let d = car.dimensions();
    Emitter {
        key,
        point: [car.x, car.y],
        heading: car.h,
        ground,
        velocity: [car.vx, car.vy],
        dimensions: [d.length, d.width],
        two: car.two_wheel().is_some(),
        bike: matches!(car.kind(), sop_core::driving::VehicleKind::TwoWheel(sop_core::two_wheel::Kind::Bike)),
    }
}

// The light packet groups models by renderer. Restore main.ts drawn order
// before consuming either the skid ring or the spray random stream.
struct Drawn {
    family: u8,
    order: u64,
    ordinal: usize,
    row: Emitter<Key>,
    back: f64,
    front: f64,
}

fn draw_buffer(count: usize) -> Result<Vec<Drawn>> {
    let mut buffer = Vec::new();
    buffer.try_reserve_exact(count)?;
    ensure!(buffer.capacity() == count, "exact drawn vehicle order capacity");
    Ok(buffer)
}

pub struct State {
    drawn: Vec<Drawn>,
    ring: spray::State<Key>,
    tracks: skids::Tracks<Key>,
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
            + skids::Tracks::<Key>::wheel_bytes(CARS) + sop_render::skids::BUFFER_BYTES as usize
            + CARS * (size_of::<Drawn>() + size_of::<Emitter<Key>>() + spray::State::<Key>::OWNER_BYTES)
            + size_of::<MapIndex>()
            + 16
            + 1024;
        let Some(memory)=cache.reserve_temporary_cpu(bytes)else{return Ok(None);};
        let mut cars = Vec::new();
        cars.try_reserve_exact(CARS)?;
        ensure!(cars.capacity() == CARS, "spray exact emitter capacity");
        Ok(Some(Self {
            drawn: draw_buffer(CARS)?,
            _memory: memory,
            tracks: skids::Tracks::new(CARS)?,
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
        let bytes=skids::Tracks::<Key>::wheel_bytes(count)+count*(size_of::<Drawn>()+size_of::<Emitter<Key>>()+spray::State::<Key>::OWNER_BYTES)+size_of::<(Vec<Emitter<Key>>,Vec<(Key,f64)>,Vec<Key>,Vec<Drawn>,Option<TemporaryCpu>)>();
        let Some(memory)=cache.reserve_temporary_cpu(bytes)else{return Ok(false);};
        let mut cars=Vec::new();cars.try_reserve_exact(count)?;ensure!(cars.capacity()==count,"Source spray grown emitters");cars.extend_from_slice(&state.cars);
        let drawn = draw_buffer(count)?;
        let install=state.tracks.prepare_growth(count)?;
        state.ring.grow_capacity(count)?;install();state.drawn=drawn;state.cars=cars;state.logical_memory=Some(memory);Ok(true)
    }
    pub fn status(&self, epoch: u32, map: &Arc<MapIndex>) -> serde_json::Value {
        serde_json::json!({"epoch":self.epoch,"current_owner":epoch==self.epoch&&self.map.ptr_eq(&Arc::downgrade(map)),"time":self.ring.time,"emitted":self.ring.emitted,"live":self.ring.live(),"skid_pieces":self.tracks.pieces.len(),"skid_laid":self.tracks.laid,"skid_missing":self.tracks.missing,"next":self.ring.next,"sequence":self.ring.sequence,"rows_hash":format!("{:016x}",self.ring.hash()),"emitters":self.cars.len(),"live_car_owed":self.ring.owners(),"logical_capacity":self.ring.capacity(),"logical_credit":self.logical_memory.as_ref().map(|m|m.bytes()),"cpu_credit":self._memory.bytes(),"cpu_bytes":size_of::<Self>()+self.ring.bytes()+self.tracks.bytes()-size_of::<spray::State<Key>>()+self.cars.capacity()*size_of::<Emitter<Key>>()+self.drawn.capacity()*size_of::<Drawn>()+size_of::<MapIndex>()+16+1024,"audio":"Source has no spray-specific cue","error":self.error})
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

    /// Capture only the newest mark pieces. Keep ordinary status independent
    /// of the ring size and never expose pieces from a retired scene.
    pub(super) fn capture_skid_rows(&self)->Option<serde_json::Value>{
        let stream=self.streaming.as_ref()?;
        let state=stream.spray.as_ref().filter(|s|s.epoch==self.scene_epoch
            && s.map.ptr_eq(&Arc::downgrade(stream.index())))?;
        let tracks=&state.tracks;
        let rows:Vec<_>=(tracks.laid.saturating_sub(24)..tracks.laid).map(|id|{
            let p=tracks.pieces[id as usize%sop_render::skids::SLOTS];
            (id,p.corners,p.mark)
        }).collect();
        Some(serde_json::json!({"time":state.ring.time,"laid":tracks.laid,"rows":rows}))
    }

    fn spray_body<'a>(
        &'a self,
        key: Key,
        parked: &mut impl Iterator<Item = &'a sop_core::traffic::ParkedCar>,
    ) -> Option<(&'a sop_core::driving::Car, &'a sop_core::support::Support)> {
        match key {
            Key::Original => self
                .player_vehicle
                .body(&self.game, crate::native_motion::Key::Foreground)
                .map(|p| (p.0,p.1)),
            Key::City(id) => {
                if self.player_vehicle.city_id() == Some(id) {
                    return Some((&self.game.car,&self.game.car_support));
                }
                self.city_motion
                    .as_ref()
                    .and_then(|(m, _)| m.vehicle(id))
                    .or_else(|| self.city_traffic.as_ref().and_then(|t| t.vehicle(id)))
                    .or_else(|| self.police.owner.as_ref().and_then(|p| p.vehicle(id)))
                    .or_else(|| self.fire.owner.as_ref().and_then(|p| p.vehicle(id)))
                    .or_else(|| self.medical.owner.as_ref().and_then(|p| p.vehicle(id)))
                    .map(|v| (&v.car,&v.support))
                    // The accepted light picture also contains genuine logical
                    // parked cars, before their lease moves into Motion/Traffic.
                    // Shade and lights visit the current logical owners in
                    // registry order. Walk that same iterator once, including
                    // any gaps from the cutaway or radius. Retained wheel
                    // histories and reordered pictures use the full lookup.
                    .or_else(|| parked.find(|p| p.id() == id)
                        .or_else(|| self.parking.live.as_ref()?.logical().find(|p| p.id() == id))
                        .map(|p| (p.car(), p.support())))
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
        gpu.renderer.stage_spray(stream.index(),self.scene_epoch,&state.ring,
            detail.spray_visible(state.ring.time - state.ring.last),
            frame,witness)?;
        gpu.renderer.stage_skids(stream.index(),self.scene_epoch,&state.tracks.pieces,state.tracks.laid)
    }
    pub(super) fn refresh_spray_picture(&mut self) -> Result<()> {
        let _phase=crate::native_cpu_phase("paint_spray_skids");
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
            let now = self.weather.borrow().spray_steps.time();
            if state.epoch != self.scene_epoch || !state.map.ptr_eq(&Arc::downgrade(&map)) {
                state.ring.reset(now);
                state.tracks.reset();
                self.weather.borrow_mut().spray_steps.reset(now);
                state.epoch = self.scene_epoch;
                state.map = Arc::downgrade(&map);
            }
            state.ring.retain(|key| self.spray_body(key, &mut std::iter::empty()).is_some());
            state.tracks.retain(|key| self.spray_body(key, &mut std::iter::empty()).is_some());
            let weather=self.progress.weather.conditions();
            let snow=weather.cover*(1.-weather.cleared);
            let world=self.streaming.as_ref().context("skid world unavailable")?;
            state.cars.clear();
            let cut = self.standing_tree_cut()?;
            let scope = self.city_ids.as_ref().map(|ids| ids.source_loose_scope()).transpose()?;
            let mut parked = self.parking.live.iter().flat_map(|r| r.logical());
            state.drawn.clear();
            let mut gather = |key, ground, loose: bool| -> Result<()> {
                let controlled = self.game.driving && match key {
                    Key::Original => self.player_vehicle.city_id().is_none(),
                    Key::City(id) => self.player_vehicle.city_id() == Some(id),
                };
                let (car, _) = self.spray_body(key, &mut parked)
                    .context("spray actual picture Car absent")?;
                if !crate::native_vehicle_lights::drawn(view, cut, controlled, [car.x,car.y], ground) {
                    return Ok(());
                }
                let ordinal = state.drawn.len();
                ensure!(ordinal < state.drawn.capacity(), "spray actual visible Car capacity");
                let loose_position = scope.as_ref()
                    .map(|s| s.position(car.source_loose())).transpose()?.flatten();
                let (family, order) = if controlled {
                    (0, 0)
                } else if let Some(position) = loose_position {
                    (1, position)
                } else if loose {
                    // A standalone scene can predate the city namespace.
                    (1, u64::MAX)
                } else if let Key::City(id) = key {
                    if self.police.owner.as_ref().is_some_and(|p| p.vehicle(id).is_some()) {
                        (3, ordinal as u64)
                    } else if self.fire.owner.as_ref().is_some_and(|p| p.vehicle(id).is_some()) {
                        (4, ordinal as u64)
                    } else if self.medical.owner.as_ref().is_some_and(|p| p.vehicle(id).is_some()) {
                        (5, ordinal as u64)
                    } else {
                        let agent = self.city_traffic.as_ref().and_then(|t|
                            t.agents().iter().position(|a| a.vehicle().id() == id));
                        (2, agent.map_or(u64::MAX, |index| index as u64))
                    }
                } else {
                    (1, u64::MAX)
                };
                state.drawn.push(Drawn {
                    family, order, ordinal, row: emitter(key, ground, car),
                    back: car.skid_back, front: car.skid_front,
                });
                Ok(())
            };
            self.street_lamps.vehicles.spray_bodies(&mut gather)?;
            state.drawn.sort_unstable_by_key(|d| (d.family, d.order, d.ordinal));
            for d in &state.drawn {
                let row = d.row;
                let tyre = skids::Car {
                    key: row.key, point: row.point, heading: row.heading, dimensions: row.dimensions,
                    speed: row.velocity[0].hypot(row.velocity[1]), back: d.back, front: d.front,
                    two: row.two, bike: row.bike, traffic: d.family == 2,
                };
                // Sorted order need not match parking storage. Query the actual
                // support lazily, only for a wheel about to lay geometry.
                let support = std::cell::OnceCell::new();
                state.tracks.update(now, snow, tyre, |x,y| {
                    use sop_core::play::Ground;
                    let (_, support) = (*support.get_or_init(||
                        self.spray_body(row.key, &mut std::iter::empty())))?;
                    world.ready(x,y).then(||support.view(world).height(x,y))
                })?;
                state.cars.push(row);
            }
            let conditions = self.progress.weather.conditions();
            let detail = crate::native_weather_detail::Detail::new(conditions, self.graphics_settings.inputs().look);
            let spray_phase=crate::native_cpu_phase("spray_emit_stage");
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
                &state.ring,
                detail.spray_visible(now - state.ring.last),
                frame,
                witness,
            )?;
            drop(spray_phase);
            gpu.renderer.stage_skids(&map,self.scene_epoch,&state.tracks.pieces,state.tracks.laid)
        })();
        state.error = result.as_ref().err().map(|e| format!("{e:#}"));
        self.streaming.as_mut().unwrap().spray = Some(state);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{driving::Car, two_wheel, vehicle::{self, FourWheelClass}};

    // Exercise the real picture adapter with the authored dimensions for
    // every body. Use the fixed Source clock, independent of render rate.
    fn wheel_origins(mut car: Car, dimensions: vehicle::Dimensions, two: bool, bike: bool) {
        let fx = car.h.cos();
        let fy = car.h.sin();
        for sign in [1., -1.] {
            car.vx = sign * 18. * fx;
            car.vy = sign * 18. * fy;
            let row = emitter(Key::Original, 17.5, &car);
            assert_eq!(row.two, two);
            assert_eq!(row.bike, bike);
            let mut ring = spray::State::new(1, 0x53505259).unwrap();
            let mut steps = spray::PictureSteps::default();
            let dt = 1. / 60.;
            let mut t = 0.;
            for tick in 1..=15 {
                t += dt;
                steps.record(t, dt).unwrap();
                if tick % 3 == 0 {
                    ring.update_steps(&mut steps, t, 1., 1., &[row]).unwrap();
                }
            }
            if bike {
                assert_eq!((ring.emitted, ring.owners()), (0, 0));
                continue;
            }
            assert_eq!(ring.emitted, 22, "{}", car.body_key());
            let mut sides = [false; 2];
            for drop in &ring.drops[..ring.next] {
                let dx = f64::from(drop.from[0]) - car.x;
                let dy = -f64::from(drop.from[2]) - car.y;
                let trail = -(dx * fx + dy * fy) * sign;
                let across = dy * fx - dx * fy;
                assert!((trail - (dimensions.length / 2. - 0.6)).abs() < 3e-6);
                let width = if two { 0. } else { dimensions.width / 2. - 0.25 };
                assert!((across.abs() - width).abs() < 3e-6);
                sides[usize::from(across > 0.)] = true;
                assert_eq!(drop.from[1], 17.75);
                assert!((0. ..=0.25).contains(&drop.born));
                assert!((1. ..=3.).contains(&drop.velocity[1]));
                let along = f64::from(drop.velocity[0]) * fx - f64::from(drop.velocity[2]) * fy;
                assert!((0.35..=0.60).contains(&(along * sign / 18.)));
            }
            assert!(two || sides == [true, true]);
        }
    }

    #[test]
    fn wet_picture_profiles_forward_reverse_and_two_wheel_rules() {
        use FourWheelClass::*;
        let extra = [Bus, Minibus, Ambulance, Fire, Truck, Artic, Garbage];
        let mut keys = std::collections::BTreeSet::new();
        let mut count = 0;
        for profile in vehicle::profiles().chain(extra.map(|c| vehicle::profile(c, None).unwrap())) {
            keys.insert(profile.body_key());
            let dimensions = profile.dimensions();
            wheel_origins(Car::from_profile(profile, 10., -20., 0.75).unwrap(), dimensions, false, false);
            count += 1;
        }
        assert_eq!(keys.len(), 17);
        for kind in [two_wheel::Kind::Bike, two_wheel::Kind::Moto] {
            wheel_origins(Car::from_two_wheel(kind, 10., -20., 0.75).unwrap(),
                two_wheel::profile(kind).dimensions(), true, kind == two_wheel::Kind::Bike);
        }
        eprintln!("Source spray verified {count} four-wheel profiles plus bike and moto");
    }
}
