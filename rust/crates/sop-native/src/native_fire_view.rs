//! Read-only actual service/owned/loose body pictures. Wheel history follows
//! each full City ID; no renderer extraction advances a gameplay clock or RNG.
use crate::{
    native_fire::State, native_motion::NativeMotion, native_player_vehicle::NativePlayerVehicle,
};
use anyhow::{Result, ensure};
use sop_core::{
    city_identity::CityActorId,
    driving::Car,
    network::{GraphBudget, GraphMemory},
    play::{Game, Ground},
    presentation::{self, Transform},
    traffic::CityVehicle,
};
use sop_render::{
    Renderer,
    fire_service::{self, Instance},
    hatch::{ExternalWheels, HatchAppearance, HatchMotion, HatchPose},
};
struct Wheel {
    id: CityActorId,
    motion: HatchMotion,
}
pub(crate) struct View {
    wheels: Vec<Wheel>,
    input: Vec<Instance>,
    _memory: GraphMemory,
}
impl View {
    pub fn new(budget: &GraphBudget, population: usize) -> Result<Self> {
        ensure!(
            population > 0 && population <= fire_service::CAPACITY,
            "fire actual City draw envelope"
        );
        let bytes = population * (std::mem::size_of::<Wheel>() + std::mem::size_of::<Instance>())
            + std::mem::size_of::<Self>();
        let memory = budget.reserve_memory(bytes)?;
        Ok(Self {
            wheels: Vec::with_capacity(population),
            input: Vec::with_capacity(population),
            _memory: memory,
        })
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual service, owned and Source loose bodies retain independent owners"
    )]
    pub fn update(
        &mut self,
        state: &mut State,
        motion: &NativeMotion,
        player: &NativePlayerVehicle,
        game: &Game,
        ground: &impl Ground,
        renderer: &mut Renderer,
        street: bool,
        eye: bool,
        night: bool,
        time: f64,
        visible: &impl Fn([f64; 2]) -> bool,
    ) -> Result<()> {
        ensure!(
            renderer.fire_engines_ready(&state.assets().body),
            "actual fire_engine GPU model owner"
        );
        self.input.clear();
        // Keep history for each genuinely live same model body even outside the
        // current view. Visual LOD changes never manufacture a new registration.
        self.wheels.retain(|w| {
            state.vehicle(w.id).is_some()
                || motion
                    .vehicle(w.id)
                    .is_some_and(|v| crate::native_fire::source_body(v.id(),&v.car))
                || player.city_id() == Some(w.id)
        });
        for r in state.rigs() {
            if visible([r.vehicle.car.x, r.vehicle.car.y]) {
                self.body(
                    &state.assets().body,
                    r.vehicle.id(),
                    &r.vehicle.car,
                    r.transform,
                    if r.policy.wrecked {
                        [0.; 2]
                    } else {
                        flash(time)
                    },
                    street,
                    false,
                    night,
                )?;
            }
        }
        for loose in motion.loose() {
            let v = loose.vehicle();
            if crate::native_fire::source_body(v.id(),&v.car) && visible([v.car.x, v.car.y]) {
                let transform = presentation::car_transform(&v.car, &v.support, ground)
                    .map_err(|e| anyhow::anyhow!("actual loose fire_engine view: {e:?}"))?;
                self.body(
                    &state.assets().body,
                    v.id(),
                    &v.car,
                    transform,
                    [0.; 2],
                    street,
                    false,
                    night,
                )?;
            }
        }
        if let Some(id) = player.city_id()
            && crate::native_fire::source_body(id,&game.car)
        {
            let transform = presentation::car_transform(&game.car, &game.car_support, ground)
                .map_err(|e| anyhow::anyhow!("actual owned fire_engine view: {e:?}"))?;
            self.body(
                &state.assets().body,
                id,
                &game.car,
                transform,
                if game.car.burnt!=Some(true)&&car_beacon(&game.car) {
                    flash(time)
                } else {
                    [0.; 2]
                },
                street,
                eye && game.driving,
                night,
            )?;
        }
        renderer.update_fire_engines(&state.assets().body, &self.input)?;
        state.refresh_pictures(street, |m| visible(m.policy.point))?;
        for member in 0..2 {
            renderer.update_fire_packets(
                member,
                &state.assets().fighters[member].source,
                state.pictures(member),
            )?;
        }
        renderer.update_fire_gear(&state.assets().body,state.gear())?;
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One actual body and its independent view/light controls"
    )]
    fn body(
        &mut self,
        source: &sop_world::models::fire_service::PreparedFire,
        id: CityActorId,
        car: &Car,
        transform: Transform,
        flash: [f32; 2],
        street: bool,
        hide_glass: bool,
        night: bool,
    ) -> Result<()> {
        ensure!(
            CityVehicle::supported_fire_body(car)
                && !self.input.iter().any(|i| i.id == id)
                && self.input.len() < self.input.capacity(),
            "fire actual draw body/full-ID capacity"
        );
        let i = if let Some(i) = self.wheels.iter().position(|w| w.id == id) {
            i
        } else {
            ensure!(
                self.wheels.len() < self.wheels.capacity(),
                "fire retained wheel owner capacity"
            );
            let c = source.metadata.visual_wheels.street.centres;
            let mounts = std::array::from_fn(|i| c[i / 3][i % 3]);
            self.wheels.push(Wheel {
                id,
                motion: HatchMotion::from_mounts(&mounts, [car.x, car.y])?,
            });
            self.wheels.len() - 1
        };
        let physical = car.physical.is_some() || car.external_motion.is_some();
        let steer = if physical {
            car.steer
        } else if car.forward().abs() > 0.25 {
            (car.w * (source.metadata.axles.front-source.metadata.axles.rear) / car.forward()).atan().clamp(-0.55, 0.55)
        } else {
            0.
        };
        let (wheels, external) = if let Some(e) = car.external_motion {
            ensure!(
                e.valid_wheels() && e.wheel_count == 4 && car.physical.is_none(),
                "actual fire_engine sole four-wheel readback"
            );
            let motion = &mut self.wheels[i].motion;
            let wheels = motion.external([car.x, car.y], car.steer, e.wheel_rotation[0])?;
            let offset = motion.external_offset().unwrap();
            (
                wheels,
                Some(ExternalWheels::from_readback(
                    e.wheel_rotation.map(|v| v - offset),
                    car.travel,
                    e.wheel_steering,
                )?),
            )
        } else {
            (
                self.wheels[i].motion.update(
                    [car.x, car.y],
                    car.h,
                    steer,
                    if physical { car.travel } else { [0.; 4] },
                )?,
                None,
            )
        };
        let on = car.burnt!=Some(true)&&night && (physical || car.speed() >= 0.5);
        let lamps = u32::from(car.damage_state().map_or(0, |d| d.broken()))
            + if on { 16 } else { 0 }
            + if car.braking {
                64
            } else if on {
                32
            } else {
                0
            };
        let pose = HatchPose::new(
            transform.render_matrix(),
            HatchAppearance::from_hex(CityVehicle::SOURCE_FIRE_PAINT, lamps)?,
            [0.; 4],
            wheels,
        )?;
        self.input.push(Instance {
            id,
            pose,
            external,
            street:street&&car.burnt!=Some(true),
            burnt:car.burnt==Some(true),
            hide_glass,
            flash,
        });
        Ok(())
    }
}

fn car_beacon(car: &Car) -> bool {
    car.beacon != Some(sop_core::driving::Beacon::Off)
}
fn flash(time: f64) -> [f32; 2] {
    let p = (time * 1.2) % 1.;
    let on = |q: f64| {
        if (0. ..0.5).contains(&q) && q % 0.25 < 0.13 {
            1.
        } else {
            0.
        }
    };
    [on(p), on(p - 0.5)]
}
