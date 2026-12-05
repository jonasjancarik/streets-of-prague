//! Accepted Source tyre-spray picture. No actor, World pin or gameplay RNG.
use anyhow::{Context as _, Result, ensure};
use sop_core::{
    Camera,
    city_identity::CityActorId,
    driving::{Car, VehicleKind},
    play::{Game, Ground},
    support::{ROOFTOP, Support},
};
use sop_world::{
    MapIndex,
    spray::{self, Emitter},
    streaming::{Cache, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
const CARS: usize = 2048;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Original,
    City(CityActorId),
}
// Target-sized typed invoices; no inferred physical-roster maximum.
const _: () = assert!(
    size_of::<Key>() <= 16 && size_of::<Emitter<Key>>() <= 96 && size_of::<(Key, f64)>() <= 24
);
pub(crate) struct State {
    ring: spray::State<Key>,
    cars: Vec<Emitter<Key>>,
    alive: Vec<Key>,
    map: Weak<MapIndex>,
    epoch: Option<u64>,
    waiting: bool,
    visible: bool,
    // Drop retained buffers before returning their same-cache loan.
    memory: TemporaryCpu,
}
pub(crate) struct Context {
    pub epoch: u64,
    pub now: f64,
    pub wet: f64,
    pub rain: f64,
    pub camera: Camera,
    pub extent: [u32; 2],
    pub street: bool,
}
impl State {
    pub fn new(cache: &Cache<PreparedTile>) -> Result<Self> {
        let bytes = size_of::<Self>()
            + spray::DROPS * spray::DROP_BYTES
            + CARS * (size_of::<Emitter<Key>>() + size_of::<Key>() + size_of::<(Key, f64)>())
            + size_of::<MapIndex>()
            + 16;
        let memory = cache
            .reserve_temporary_cpu(bytes)
            .context("Source spray actual ring/emitter/identity CPU credit")?;
        let mut cars = Vec::new();
        cars.try_reserve_exact(CARS)?;
        let mut alive = Vec::new();
        alive.try_reserve_exact(CARS)?;
        ensure!(
            cars.capacity() == CARS && alive.capacity() == CARS,
            "Source spray exact picture capacities"
        );
        Ok(Self {
            memory,
            ring: spray::State::new(CARS, 0x53505259)?,
            cars,
            alive,
            map: Weak::new(),
            epoch: None,
            waiting: false,
            visible: false,
        })
    }
    pub fn bytes(&self) -> usize {
        self.memory.bytes()
    }
    pub fn clear(&mut self) {
        self.map = Weak::new();
        self.epoch = None;
        self.visible = false;
        self.waiting = false;
        self.cars.clear();
        self.alive.clear();
    }
    /// A complete actual picture only. Unknown selected support holds the ring,
    /// private random state and previous surface; it never becomes a fake floor.
    pub fn accept(
        &mut self,
        game: &Game,
        ground: &impl Ground,
        owners: crate::post::Owners<'_>,
        map: &Arc<MapIndex>,
        c: Context,
    ) -> Result<bool> {
        ensure!(
            c.now.is_finite()
                && c.now >= 0.
                && (0. ..=1.).contains(&c.wet)
                && (0. ..=1.).contains(&c.rain)
                && c.extent[0] > 0
                && c.extent[1] > 0,
            "Source spray accepted context"
        );
        let height = if c.street {
            100.
        } else {
            c.camera.eye[1] - c.camera.target[1]
        };
        let radius = height
            * (c.camera.fov.to_radians() / 2.).tan()
            * 1f64.hypot(c.extent[0] as f64 / c.extent[1] as f64)
            + 27.;
        ensure!(
            radius.is_finite() && radius > 0. && radius <= 2402.,
            "Source spray actual view rectangle"
        );
        let center = [c.camera.target[0], -c.camera.target[2]];
        self.cars.clear();
        self.alive.clear();
        let controlled = owners
            .owner
            .and_then(|o| o.player.city_id())
            .map_or(Key::Original, Key::City);
        let mut offer = |key: Key, car: &Car, support: &Support, driven: bool| -> Result<bool> {
            ensure!(
                self.alive.len() < CARS && !self.alive.contains(&key),
                "Source spray complete full-ID picture union"
            );
            self.alive.push(key);
            if !driven
                && ((car.x - center[0]).abs() >= radius || (car.y - center[1]).abs() >= radius)
            {
                return Ok(true);
            }
            if !ground.ready(car.x, car.y) {
                return Ok(false);
            }
            let Some(level) = support.level else {
                return Ok(false);
            };
            if !support.height.is_some_and(f64::is_finite) {
                return Ok(false);
            }
            let selected = if level == ROOFTOP {
                ground.rooftop_at(car.x, car.y)
            } else {
                ground.raw_level_height(car.x, car.y, level)
            };
            if !selected.is_finite() {
                return Ok(false);
            }
            let h = support.view(ground).height(car.x, car.y);
            if !h.is_finite() {
                return Ok(false);
            }
            let d = car.dimensions();
            self.cars.push(Emitter {
                key,
                point: [car.x, car.y],
                heading: car.h,
                ground: h,
                velocity: [car.vx, car.vy],
                dimensions: [d.length, d.width],
                two: car.two_wheel().is_some(),
                bike: matches!(
                    car.kind(),
                    VehicleKind::TwoWheel(sop_core::two_wheel::Kind::Bike)
                ),
            });
            Ok(true)
        };
        // Source allCars order, no implicit Original alias of an owned City car.
        let complete = (|| -> Result<bool> {
            if game.driving && !offer(controlled, &game.car, &game.car_support, true)? {
                return Ok(false);
            }
            if let Some(owner) = owners.owner {
                use sop_app::road_motion::Key as RoadKey;
                if (!game.driving || controlled != Key::Original)
                    && let Some((car, support)) = owner.player.body(game, RoadKey::Foreground)
                    && !offer(Key::Original, car, support, false)?
                {
                    return Ok(false);
                }
                for row in owner.motion.loose() {
                    let v = row.vehicle();
                    if !offer(Key::City(v.id()), &v.car, &v.support, false)? {
                        return Ok(false);
                    }
                }
            } else if !game.driving && !offer(Key::Original, &game.car, &game.car_support, false)? {
                return Ok(false);
            }
            if let Some(city) = owners.city {
                for row in city.runtime.traffic.agents() {
                    let v = row.vehicle();
                    if !offer(Key::City(v.id()), &v.car, &v.support, false)? {
                        return Ok(false);
                    }
                }
            }
            Ok(true)
        })()?;
        if !complete {
            self.waiting = true;
            return Ok(false);
        }
        if self.epoch != Some(c.epoch) || !self.map.ptr_eq(&Arc::downgrade(map)) {
            self.ring.reset(c.now);
            self.epoch = Some(c.epoch);
            self.map = Arc::downgrade(map);
        }
        // No retained ID is looked up against a partial or replaced roster.
        self.ring.retain(|key| self.alive.contains(&key));
        self.ring.update(c.now, c.wet, c.rain, &self.cars)?;
        self.visible = c.wet * (0.5 + 0.5 * c.rain) > 0.05 || c.now - self.ring.last < spray::LIFE;
        self.waiting = false;
        Ok(true)
    }
    /// Camera-only restage, including paused device recovery, never a Car lookup.
    pub fn project(
        &self,
        map: &Arc<MapIndex>,
        epoch: u64,
        renderer: &sop_render::Renderer,
        camera: Camera,
        extent: [u32; 2],
        sky: &sop_render::atmosphere::SourceSkyFrame,
    ) -> Result<()> {
        if self.epoch != Some(epoch) || !self.map.ptr_eq(&Arc::downgrade(map)) {
            renderer.clear_spray();
            return Ok(());
        }
        let (frame, witness) = sop_render::spray::Frame::new(camera, extent, self.ring.time, sky)?;
        renderer.stage_spray(
            map,
            u32::try_from(epoch)?,
            &self.ring.drops,
            self.ring.sequence,
            self.visible,
            frame,
            witness,
        )
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"epoch":self.epoch,"time":self.ring.time,"last":self.ring.last,"sequence":self.ring.sequence,"emitted":self.ring.emitted,"live":self.ring.live(),"hash":self.ring.hash().to_string(),"owners":self.ring.owners(),"offered":self.alive.len(),"emitters":self.cars.len(),"capacity":CARS,"waiting_for_support":self.waiting,"visible":self.visible,"cpu_bytes":self.bytes(),"emitter_bytes":size_of::<Emitter<Key>>(),"key_bytes":size_of::<Key>(),"owed_bytes":size_of::<(Key,f64)>(),"cutaway_input":false,"remaining_police_and_native_parked_pool":true})
    }
}
