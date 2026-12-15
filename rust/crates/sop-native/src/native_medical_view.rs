//! Read-only actual service/owned/loose body pictures. Wheel history follows
//! each full City ID; no renderer extraction advances a gameplay clock or RNG.
use crate::{
    native_medical::State, native_motion::NativeMotion, native_player_vehicle::NativePlayerVehicle,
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
    ambulance_service::{self, Instance},
    hatch::{ExternalWheels, HatchAppearance, HatchMotion, HatchPose},
};
use sop_render::city_cars::fleet::{Mode, View as FleetView};

struct Wheel {
    id: CityActorId,
    motion: HatchMotion,
}
pub(crate) struct View {
    #[cfg(not(target_arch="wasm32"))]
    roles:Box<crate::native_avatar_roles::Pictures>,
    wheels: Vec<Wheel>,
    input: Vec<Instance>,
    _memory: GraphMemory,
}
impl View {
    #[cfg(not(target_arch="wasm32"))]
    pub fn new_owned(budget:&GraphBudget,population:usize)->Result<Box<Self>>{let staging=budget.reserve_memory(std::mem::size_of::<Self>())?;let owned=Box::new(Self::new(budget,population)?);drop(staging);Ok(owned)}

    #[cfg(not(target_arch="wasm32"))]
    pub fn replay(&self,assets:&crate::native_medical_assets::Assets,model:&sop_world::models::Model,map:&std::sync::Arc<sop_world::MapIndex>,epoch:u32,r:&mut Renderer)->Result<bool>{
        if !self.roles.replay(r,sop_render::city_avatars::RoleFamily::Medical,[&assets.medics[0].source,&assets.medics[1].source],model,map,epoch)?{return Ok(false);}
        r.update_ambulances(&assets.body,&self.input)?;Ok(true)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn role_status(&self)->serde_json::Value{self.roles.status()}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn scripted_roles(&self)->(usize,impl Iterator<Item=sop_core::presentation::avatar_claims::Key>+Clone+'_,impl Iterator<Item=sop_core::presentation::avatar_claims::Key>+Clone+'_){self.roles.scripted_roles()}
    const fn role_bytes(capacity:usize)->usize{#[cfg(not(target_arch="wasm32"))]{crate::native_avatar_roles::Pictures::owned_bytes(capacity)}#[cfg(target_arch="wasm32")]{let _=capacity;0}}
    pub const fn capacity_bytes(population:usize)->usize{population * (std::mem::size_of::<Wheel>() + std::mem::size_of::<Instance>())
            + std::mem::size_of::<Self>()+Self::role_bytes(population)}
    pub fn new(budget: &GraphBudget, population: usize) -> Result<Self> {
        ensure!(
            population > 0 && population <= ambulance_service::CAPACITY,
            "medical actual City draw envelope"
        );
        let bytes=Self::capacity_bytes(population);
        let memory = budget.reserve_memory(bytes)?;
        Ok(Self {
            #[cfg(not(target_arch="wasm32"))]
            roles:crate::native_avatar_roles::Pictures::new_owned(population,budget,&memory)?,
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
        packets:&mut crate::native_service_packets::Packets,
        motion: &NativeMotion,
        player: &NativePlayerVehicle,
        game: &Game,
        ground: &impl Ground,
        renderer: &mut Renderer,
        street: bool,
        fleet: FleetView,
        eye: bool,
        night: bool,
        time: f64,
        visible: &impl Fn([f64; 2]) -> bool,
        vehicle_visible: &impl Fn(&sop_core::traffic::CityVehicle) -> bool,
        pack:&mut impl FnMut(CityActorId,[f64;2],u32)->Result<u32>,
        #[cfg(not(target_arch="wasm32"))]model:&sop_world::models::Model,
        #[cfg(not(target_arch="wasm32"))]claims:Option<&sop_core::presentation::avatar_claims::Selection>,
        #[cfg(not(target_arch="wasm32"))]map:&std::sync::Arc<sop_world::MapIndex>,
        #[cfg(not(target_arch="wasm32"))]epoch:u32,
    ) -> Result<()> {
        ensure!(
            renderer.ambulances_ready(&state.assets().body),
            "actual ambulance GPU model owner"
        );
        self.input.clear();
        // Keep history for each genuinely live same model body even outside the
        // current view. Visual LOD changes never manufacture a new registration.
        self.wheels.retain(|w| {
            state.vehicle(w.id).is_some()
                || motion
                    .vehicle(w.id)
                    .is_some_and(|v| crate::native_medical::source_body(v.id(),&v.car))
                || player.city_id() == Some(w.id)
        });
        for r in state.rigs() {
            if vehicle_visible(&r.vehicle) {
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
                    fleet, if r.driven() { Mode::Service } else { Mode::Loose },
                    false,
                    night,
                    pack,
                )?;
            }
        }
        for loose in motion.loose() {
            let v = loose.vehicle();
            if crate::native_medical::source_body(v.id(),&v.car) && vehicle_visible(v) {
                let transform = presentation::car_transform(&v.car, &v.support, ground)
                    .map_err(|e| anyhow::anyhow!("actual loose ambulance view: {e:?}"))?;
                self.body(
                    &state.assets().body,
                    v.id(),
                    &v.car,
                    transform,
                    [0.; 2],
                    fleet, Mode::Loose,
                    false,
                    night,
                    pack,
                )?;
            }
        }
        if let Some(id)=player.city_id()
            && crate::native_medical::source_body(id,&game.car)
        {
            let transform = presentation::car_transform(&game.car, &game.car_support, ground)
                .map_err(|e| anyhow::anyhow!("actual owned ambulance view: {e:?}"))?;
            self.body(
                &state.assets().body,
                id,
                &game.car,
                transform,
                if car_beacon(&game.car) {
                    flash(time)
                } else {
                    [0.; 2]
                },
                fleet, Mode::owned(game.driving),
                eye && game.driving,
                night,
                pack,
            )?;
        }
        renderer.update_ambulances(&state.assets().body, &self.input)?;
        #[cfg(not(target_arch="wasm32"))]
        self.roles.begin();
        for member in 0..2 {
            #[cfg(target_arch="wasm32")]
            {
            state.pictures_into(member,street,|m|visible(m.policy.point),packets)?;
            renderer.update_medical_packets(
                member,
                &state.assets().medics[member].source,
                &packets.entries,
            )?;
            }
            #[cfg(not(target_arch="wasm32"))]
            {packets.clear();let assets=state.assets().clone();
            for m in state.crew.iter().filter(|m|usize::from(m.policy.member)==member&&visible(m.policy.point)){
                let key=sop_core::presentation::avatar_claims::Key::role(m.id(),sop_core::presentation::avatar_claims::Revision::Medical(m.revision),member);
                if claims.is_none_or(|c|c.contains(key)){let p=state.scratch.packet(&assets,m,street)?;self.roles.full(key,member,p)?;}
                else{let root=crate::native_avatar_roles::root(m.policy.point,m.policy.heading,m.support.height)?;self.roles.simple(key,member,crate::native_avatar_roles::coarse(model,key,m.policy.animation,root.render_matrix_f64(),street)?)?;}
            }

            }
        }
        #[cfg(not(target_arch="wasm32"))]
        self.roles.commit(renderer,sop_render::city_avatars::RoleFamily::Medical,[&state.assets().medics[0].source,&state.assets().medics[1].source],model,map,epoch)?;
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One actual body and its independent view/light controls"
    )]
    fn body(
        &mut self,
        source: &sop_world::models::ambulance_service::PreparedAmbulance,
        id: CityActorId,
        car: &Car,
        transform: Transform,
        flash: [f32; 2],
        fleet: FleetView,
        mode: Mode,
        hide_glass: bool,
        night: bool,
        pack:&mut impl FnMut(CityActorId,[f64;2],u32)->Result<u32>,
    ) -> Result<()> {
        ensure!(
            crate::native_medical::source_body(id,car)
                && !self.input.iter().any(|i| i.id == id)
                && self.input.len() < self.input.capacity(),
            "medical actual draw body/full-ID capacity"
        );
        let i = if let Some(i) = self.wheels.iter().position(|w| w.id == id) {
            i
        } else {
            ensure!(
                self.wheels.len() < self.wheels.capacity(),
                "medical retained wheel owner capacity"
            );
            let c = source.metadata.visual_wheels.street.centres;
            let mounts = std::array::from_fn(|i| if i % 4 < 3 { c[i / 4][i % 4] } else { 0. });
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
            (car.w * 3.6 / car.forward()).atan().clamp(-0.55, 0.55)
        } else {
            0.
        };
        let (wheels, external) = if let Some(e) = car.external_motion {
            ensure!(
                e.valid_wheels() && e.wheel_count == 4 && car.physical.is_none(),
                "actual ambulance sole four-wheel readback"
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
        let lamps = mode.lamps(car, night) + if car.burnt == Some(true) { 128 } else { 0 };
        let mut pose = HatchPose::new(
            transform.render_matrix(),
            HatchAppearance::from_hex(CityVehicle::SOURCE_AMBULANCE_PAINT, lamps)?,
            [0.; 4],
            wheels,
        )?;
        pose.paint[3]=pack(id,[car.x,car.y],lamps)? as f32;
        pose.validate()?;
        self.input.push(Instance {
            dents:sop_render::city_cars::near::dents::Dents::from_car(car),
            id,
            pose,
            external,
            street: fleet.detail,
            hide_glass,
            flash:if car.burnt==Some(true){[0.;2]}else{flash},
        });
        Ok(())
    }
}

fn car_beacon(car: &Car) -> bool {
    car.beacon != Some(sop_core::driving::Beacon::Off)
}
fn flash(time: f64) -> [f32; 2] {
    let p = (time * 1.6) % 1.;
    let on = |q: f64| {
        if (0. ..0.5).contains(&q) && q % 0.25 < 0.13 {
            1.
        } else {
            0.
        }
    };
    [on(p), on(p - 0.5)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_ambulance_cold_body_and_retained_wheel_history_publish_without_a_device() {
        let source = sop_world::models::ambulance_service::PreparedAmbulance::prepare().unwrap();
        let budget = GraphBudget::new(Default::default());
        let ids = sop_core::city_identity::CityIds::new(&budget, 4).unwrap();
        let lease = ids.allocate().unwrap();
        let profile = sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Ambulance, None).unwrap();
        let mut car = Car::from_profile(profile, 1., -179., 0.).unwrap();
        let blow = sop_core::damage::Blow { x: 1., y: 1.2, z: 0.7, dx: -1., dy: 0., dz: 0., r: 0.8, depth: 0.2, landed: false };
        car.restore_dents(sop_core::damage::DentState::from_saved(Some(&[blow]), 0, false).unwrap()).unwrap();
        let dents = sop_render::city_cars::near::dents::Dents::from_car(&car);
        assert_ne!(dents, Default::default());
        let mut view = View::new(&budget, 4).unwrap();
        let transform = |car: &Car| Transform {
            origin: [car.x, car.y, 0.],
            axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
        };
        view.body(&source, lease.id(), &car, transform(&car), [1., 0.], FleetView { eye: [car.x, 3., -car.y], detail: true, reach: 30. }, Mode::Service, false, false,&mut|id,at,lamps|{assert_eq!(id,lease.id());assert_eq!(at,[car.x,car.y]);sop_render::car_environment::frame::pack_area(lamps,6)}).unwrap();
        assert_eq!(view.input.len(), 1);
        assert_eq!(sop_render::car_environment::frame::unpack_area(view.input[0].pose.paint[3] as u32).1,6);
        assert_eq!(view.input[0].id, lease.id());
        assert_eq!(view.wheels.len(), 1);
        let first = view.input[0].pose.roll;
        view.input.clear();
        car.x += 2.;
        view.body(&source, lease.id(), &car, transform(&car), [0., 1.], FleetView { eye: [car.x, 3., -car.y], detail: true, reach: 30. }, Mode::Service, false, false,&mut|_,_,lamps|Ok(lamps)).unwrap();
        assert_eq!(view.wheels.len(), 1, "same actual City ID keeps its wheel history");
        assert_ne!(view.input[0].pose.roll, first);
        assert!(view.input[0].pose.roll.iter().all(|v| v.is_finite()));
        assert_eq!(view.input[0].flash, [0., 1.]);
        assert_eq!(view.input[0].id, lease.id());
        assert_eq!(view.input[0].dents, dents, "same real Source blows survive retained wheel/pose updates");
        assert_eq!(car.damage_state().unwrap().blows(), &[blow]);
    }
}
