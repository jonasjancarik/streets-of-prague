//! Read-only pictures of the same actual commercial road bodies and City leases.
use crate::{
    native_motion::NativeMotion, native_player_vehicle::NativePlayerVehicle,
    native_traffic::NativeTraffic,
};
use anyhow::{Result, ensure};
use sop_core::{
    city_identity::CityActorId,
    driving::Car,
    network::{GraphBudget, GraphMemory},
    play::{Game, Ground},
    presentation,
    vehicle::FourWheelClass,
};
use sop_render::{
    Renderer,
    city_cars::near::dents::Dents,
    hatch::HatchAppearance,
    heavy_road::{self, Instance},
};
use sop_world::models::heavy_road::PreparedHeavyRoad;
pub(crate) fn source_body(car: &Car) -> bool {
    car.four_wheel().is_some_and(|c| c.class.heavy_road()) && sop_core::vehicle::matches_car(car)
}
pub(crate) fn kind(class: FourWheelClass) -> Option<u32> {
    match class {
        FourWheelClass::Truck => Some(0),
        FourWheelClass::Artic => Some(1),
        FourWheelClass::Garbage => Some(2),
        _ => None,
    }
}
use sop_render::city_cars::fleet::{Mode, View as FleetView};

struct Paint {
    close: bool,
    previous: bool,
    id: CityActorId,
    value: [f32; 4],
}
pub(crate) struct View {
    rows: Vec<Instance>,
    paint: Vec<Paint>,
    _memory: GraphMemory,
}
impl View {
    pub const fn capacity_bytes() -> usize {
        std::mem::size_of::<Self>()
            + heavy_road::MAX_INSTANCES * std::mem::size_of::<Instance>()
            + 1024 * std::mem::size_of::<Paint>()
    }
    pub fn new(budget: &GraphBudget) -> Result<Self> {
        let memory = budget.reserve_memory(Self::capacity_bytes())?;
        Ok(Self {
            rows: Vec::with_capacity(heavy_road::MAX_INSTANCES),
            paint: Vec::with_capacity(1024),
            _memory: memory,
        })
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual Traffic, loose and owned sources retain their own identities and authority"
    )]
    pub fn update(
        &mut self,
        source: &PreparedHeavyRoad,
        traffic: Option<&NativeTraffic>,
        motion: &NativeMotion,
        player: &NativePlayerVehicle,
        game: &Game,
        ground: &impl Ground,
        renderer: &mut Renderer,
        fleet: FleetView,
        eye: bool,
        night: bool,
        wet: f32,
        vehicle_visible: &impl Fn(&sop_core::traffic::CityVehicle) -> bool,
        pack:&mut impl FnMut(CityActorId,[f64;2],u32)->Result<u32>,
    ) -> Result<()> {
        ensure!(
            renderer.heavy_roads_ready(source),
            "actual heavy model GPU owner"
        );
        self.rows.clear();
        self.paint.retain_mut(|p| {
            p.previous = std::mem::take(&mut p.close);
            traffic.is_some_and(|t| t.vehicle(p.id).is_some())
                || motion.vehicle(p.id).is_some()
                || player.city_id() == Some(p.id)
        });
        if let Some(t) = traffic {
            for v in t.agents().iter().map(|a| a.vehicle()) {
                if source_body(&v.car) && vehicle_visible(v) {
                    let pose = presentation::car_transform(&v.car, &v.support, ground)
                        .map_err(|e| anyhow::anyhow!("actual heavy Traffic support: {e:?}"))?;
                    self.body(
                        source,
                        v.id(),
                        &v.car,
                        v.paint(),
                        pose.render_matrix_f64().to_cols_array_2d(),
                        fleet, Mode::Service,
                        !v.has_empty_cabin(),
                        false,
                        night,
                        wet,
                        pack,
                )?;
                }
            }
        }
        for loose in motion.loose() {
            let v = loose.vehicle();
            if source_body(&v.car) && vehicle_visible(v) {
                let pose = presentation::car_transform(&v.car, &v.support, ground)
                    .map_err(|e| anyhow::anyhow!("actual heavy loose support: {e:?}"))?;
                self.body(
                    source,
                    v.id(),
                    &v.car,
                    v.paint(),
                    pose.render_matrix_f64().to_cols_array_2d(),
                    fleet, Mode::Loose,
                    !v.has_empty_cabin(),
                    false,
                    night,
                    wet,
                    pack,
                )?;
            }
        }
        let cockpit = if let Some(id) = player.city_id().filter(|_| source_body(&game.car)) {
            let pose = player
                .retained_transform(crate::native_motion::Key::City(id))
                .ok_or_else(|| anyhow::anyhow!("actual owned heavy body pose"))?;
            self.body(
                source,
                id,
                &game.car,
                player
                    .city_paint()
                    .ok_or_else(|| anyhow::anyhow!("actual owned heavy paint"))?,
                pose.render_matrix_f64().to_cols_array_2d(),
                fleet, Mode::owned(game.driving),
                false,
                eye,
                night,
                wet,
                pack,
            )?;
            eye.then_some(id.encoded())
        } else {
            None
        };
        renderer.update_heavy_roads(source, &self.rows, cockpit)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One actual body's authored source data and same-camera display inputs"
    )]
    fn body(
        &mut self,
        source: &PreparedHeavyRoad,
        id: CityActorId,
        car: &Car,
        paint: &str,
        model: [[f64; 4]; 4],
        fleet: FleetView,
        mode: Mode,
        driver: bool,
        eye: bool,
        night: bool,
        wet: f32,
        pack:&mut impl FnMut(CityActorId,[f64;2],u32)->Result<u32>,
    ) -> Result<()> {
        ensure!(source_body(car), "canonical heavy source body");
        let kind = kind(car.four_wheel().unwrap().class).unwrap();
        ensure!(
            source.metadata.bodies[kind as usize].class == car.four_wheel().unwrap().class,
            "actual heavy body/profile identity"
        );
        let record = if let Some(p) = self.paint.iter_mut().find(|p| p.id == id) {
            p
        } else {
            ensure!(self.paint.len() < 1024, "heavy same-car picture envelope");
            let [r, g, b] = HatchAppearance::from_hex(paint, 0)?.linear;
            let c = [r, g, b, 1.];
            self.paint.push(Paint { id, value: c, close: false, previous: false });
            self.paint.last_mut().unwrap()
        };
        let burnt = car.burnt == Some(true);
        let street = fleet.close(car, mode, record.previous, eye);
        record.close = street;
        let colour = record.value;
        let lamps = mode.lamps(car, night) + if burnt { 128 } else { 0 };
        let row = Instance {
            id: id.encoded(),
            kind,
            surface: u32::from(street),
            lamps:pack(id,[car.x,car.y],lamps)?,
            wet,
            paint: colour,
            model,
            doors: car.door.map_or([0.; 4], |d| [d[0], d[1], d[2], d[3]]),
            dents: Dents::from_car(car),
        };
        let need = 1 + usize::from(street && !eye) + usize::from(driver && street && !burnt);
        ensure!(
            self.rows.len() + need <= heavy_road::MAX_INSTANCES,
            "complete heavy body surface envelope"
        );
        self.rows.push(row);
        if street && !eye {
            self.rows.push(Instance { surface: 2, ..row });
        }
        if driver && street && !burnt {
            self.rows.push(Instance { surface: 3, ..row });
        }
        Ok(())
    }
}
