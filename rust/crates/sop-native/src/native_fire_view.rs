//! Read-only actual service/owned/loose body pictures. Wheel history follows
//! each full City ID; no renderer extraction advances a gameplay clock or RNG.
use crate::{
    native_fire::State, native_motion::NativeMotion, native_player_vehicle::NativePlayerVehicle,
};
use anyhow::{Context, Result, ensure};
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
use sop_render::city_cars::fleet::{Mode, View as FleetView};

struct Wheel {
    previous: bool,
    close: bool,
    id: CityActorId,
    motion: HatchMotion,
}
pub(crate) struct View {
    #[cfg(not(target_arch="wasm32"))]
    roles:Box<crate::native_avatar_roles::Pictures>,
    wheels: Vec<Wheel>,
    input: Vec<Instance>,
    hoses: Vec<[[f64; 4]; 4]>,
    _memory: GraphMemory,
}
impl View {
    #[cfg(not(target_arch="wasm32"))]
    pub fn new_owned(budget:&GraphBudget,population:usize)->Result<Box<Self>>{let staging=budget.reserve_memory(std::mem::size_of::<Self>())?;let owned=Box::new(Self::new(budget,population)?);drop(staging);Ok(owned)}

    #[cfg(not(target_arch="wasm32"))]
    pub fn replay(&self,assets:&crate::native_fire_assets::Assets,gear:&[sop_render::fire_gear::Instance],model:&sop_world::models::Model,map:&std::sync::Arc<sop_world::MapIndex>,epoch:u32,r:&mut Renderer)->Result<bool>{
        if !self.roles.replay(r,sop_render::city_avatars::RoleFamily::Fire,[&assets.fighters[0].source,&assets.fighters[1].source],model,map,epoch)?{return Ok(false);}
        r.update_fire_engines(&assets.body,&self.input)?;r.update_fire_gear(&assets.body,gear)?;r.update_fire_hoses(&assets.body,&self.hoses)?;Ok(true)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn role_status(&self)->serde_json::Value{self.roles.status()}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn scripted_roles(&self)->(usize,impl Iterator<Item=sop_core::presentation::avatar_claims::Key>+Clone+'_,impl Iterator<Item=sop_core::presentation::avatar_claims::Key>+Clone+'_){self.roles.scripted_roles()}
    const fn role_bytes(capacity:usize)->usize{#[cfg(not(target_arch="wasm32"))]{crate::native_avatar_roles::Pictures::owned_bytes(capacity)}#[cfg(target_arch="wasm32")]{let _=capacity;0}}
    pub const fn capacity_bytes(population:usize)->usize{sop_render::fire_gear::HOSES * std::mem::size_of::<[[f64; 4]; 4]>()
            + population * (std::mem::size_of::<Wheel>() + std::mem::size_of::<Instance>())
            + std::mem::size_of::<Self>()+Self::role_bytes(population)}
    pub fn new(budget: &GraphBudget, population: usize) -> Result<Self> {
        ensure!(
            population > 0 && population <= fire_service::CAPACITY,
            "fire actual City draw envelope"
        );
        let bytes=Self::capacity_bytes(population);
        let memory = budget.reserve_memory(bytes)?;
        Ok(Self {
            #[cfg(not(target_arch="wasm32"))]
            roles:crate::native_avatar_roles::Pictures::new_owned(population,budget,&memory)?,
            wheels: Vec::with_capacity(population),
            input: Vec::with_capacity(population),
            hoses: Vec::with_capacity(sop_render::fire_gear::HOSES),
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
        sources: &crate::native_fire_sources::Sources,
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
            renderer.fire_engines_ready(&state.assets().body),
            "actual fire_engine GPU model owner"
        );
        self.input.clear();
        // Keep history for each genuinely live same model body even outside the
        // current view. Visual LOD changes never manufacture a new registration.
        self.wheels.retain_mut(|w| {
            w.previous = std::mem::take(&mut w.close);
            state.vehicle(w.id).is_some()
                || motion
                    .vehicle(w.id)
                    .is_some_and(|v| crate::native_fire::source_body(v.id(), &v.car))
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
            if crate::native_fire::source_body(v.id(), &v.car) && vehicle_visible(v) {
                let transform = presentation::car_transform(&v.car, &v.support, ground)
                    .map_err(|e| anyhow::anyhow!("actual loose fire_engine view: {e:?}"))?;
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
        if let Some(id) = player.city_id()
            && crate::native_fire::source_body(id, &game.car)
        {
            let transform = presentation::car_transform(&game.car, &game.car_support, ground)
                .map_err(|e| anyhow::anyhow!("actual owned fire_engine view: {e:?}"))?;
            self.body(
                &state.assets().body,
                id,
                &game.car,
                transform,
                if game.car.burnt != Some(true) && car_beacon(&game.car) {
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
        renderer.update_fire_engines(&state.assets().body, &self.input)?;
        state.begin_pictures();
        #[cfg(not(target_arch="wasm32"))]
        self.roles.begin();
        for member in 0..2 {
            #[cfg(target_arch="wasm32")]
            {
            state.pictures_into(member,street,|m|visible(m.policy.point),packets)?;
            renderer.update_fire_packets(
                member,
                &state.assets().fighters[member].source,
                &packets.entries,
            )?;
            }
            #[cfg(not(target_arch="wasm32"))]
            {packets.clear();let assets=state.assets().clone();
            for f in state.crew.iter().filter(|f|usize::from(f.policy.member)%2==member&&visible(f.policy.point)){
                let key=sop_core::presentation::avatar_claims::Key::role(f.id(),sop_core::presentation::avatar_claims::Revision::Fire(f.revision),member);
                if claims.is_none_or(|c|c.contains(key)){let(p,gear)=state.scratch.picture(&assets,f,street)?;self.roles.full(key,member,p)?;state.gear.push(gear);}
                else{let root=crate::native_avatar_roles::root(f.policy.point,f.policy.heading,f.support.height)?;self.roles.simple(key,member,crate::native_avatar_roles::coarse(model,key,f.policy.animation,root.render_matrix_f64(),street)?)?;}
            }

            }
        }
        #[cfg(not(target_arch="wasm32"))]
        self.roles.commit(renderer,sop_render::city_avatars::RoleFamily::Fire,[&state.assets().fighters[0].source,&state.assets().fighters[1].source],model,map,epoch)?;
        renderer.update_fire_gear(&state.assets().body, state.gear())?;
        self.hoses.clear();
        for f in state
            .crew()
            .iter()
            .filter(|f| f.policy.spraying && visible(f.policy.point))
        {
            #[cfg(not(target_arch="wasm32"))]
            if claims.is_some_and(|c|!c.contains(sop_core::presentation::avatar_claims::Key::role(f.id(),sop_core::presentation::avatar_claims::Revision::Fire(f.revision),usize::from(f.policy.member)%2))){continue;}
            if self.hoses.len() == sop_render::fire_gear::HOSES {
                break;
            }
            let key = sop_core::fire::Key::City(f.memo.car.id);
            let car = sources
                .body(key)
                .context("Source spraying hose actual engine reference")?;
            let h = car.heading;
            let (cx, cy) = (h.cos(), h.sin());
            let foot = f.policy.point;
            let side = if (foot[1] - car.point[1]) * cx - (foot[0] - car.point[0]) * cy >= 0. {
                1.
            } else {
                -1.
            };
            let pump = [
                car.point[0] - cx * (car.length / 2. - 0.55),
                car.point[1] - cy * (car.length / 2. - 0.55),
            ];
            let mut p = [glam::DVec3::ZERO; 7];
            p[0] = glam::DVec3::new(
                pump[0] - side * cy * car.width / 2.,
                car.ground + 0.97,
                -pump[1] - side * cx * car.width / 2.,
            );
            p[1] = p[0] + glam::DVec3::new(-side * cy * 0.30, -0.19, -side * cx * 0.30);
            p[2] = p[1] + glam::DVec3::new(-side * cy * 0.34, 0., -side * cx * 0.34);
            let level = f
                .support
                .level
                .context("actual spraying firefighter level")?;
            p[2].y = ground.level_height(p[2].x, -p[2].z, level) + 0.035;
            let (fx, fy) = (f.policy.heading.cos(), f.policy.heading.sin());
            p[6] = glam::DVec3::new(
                foot[0] - 1.30 * fx - 0.51 * fy,
                f.support
                    .height
                    .context("actual spraying firefighter support")?
                    + 0.04,
                -foot[1] + 1.30 * fy - 0.51 * fx,
            );
            for i in 3..6 {
                let t = (i - 2) as f64 / 4.;
                p[i] = p[2].lerp(p[6], t);
                p[i].x -= side * cy * 0.24 * (std::f64::consts::PI * t).sin();
                p[i].z -= side * cx * 0.24 * (std::f64::consts::PI * t).sin();
                p[i].y = ground.level_height(p[i].x, -p[i].z, level) + 0.035;
            }
            ensure!(
                p.iter().all(|v| v.is_finite()),
                "Source hose current support preparing"
            );
            for pair in p.windows(2) {
                if self.hoses.len() == sop_render::fire_gear::HOSES {
                    break;
                }
                let delta = pair[0] - pair[1];
                let len = delta.length();
                let z = if len == 0. {
                    glam::DVec3::Z
                } else {
                    delta / len
                };
                let mut x = glam::DVec3::Y.cross(z);
                if x.length_squared() == 0. {
                    let z = (z + glam::DVec3::new(0.0001, 0., 0.)).normalize();
                    x = glam::DVec3::Y.cross(z);
                }
                x = x.normalize();
                let y = z.cross(x);
                let m = glam::DMat4::from_cols(
                    x.extend(0.),
                    y.extend(0.),
                    (z * (len + 0.015)).extend(0.),
                    ((pair[0] + pair[1]) * 0.5).extend(1.),
                );
                self.hoses.push(m.to_cols_array_2d());
            }
        }
        renderer.update_fire_hoses(&state.assets().body, &self.hoses)?;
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
        fleet: FleetView,
        mode: Mode,
        hide_glass: bool,
        night: bool,
        pack:&mut impl FnMut(CityActorId,[f64;2],u32)->Result<u32>,
    ) -> Result<()> {
        ensure!(
            crate::native_fire::source_body(id, car)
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
            let mounts = std::array::from_fn(|i| if i % 4 < 3 { c[i / 4][i % 4] } else { 0. });
            self.wheels.push(Wheel {
                previous: false,
                close: false,
                id,
                motion: HatchMotion::from_mounts(&mounts, [car.x, car.y])?,
            });
            self.wheels.len() - 1
        };
        let physical = car.physical.is_some() || car.external_motion.is_some();
        let steer = if physical {
            car.steer
        } else if car.forward().abs() > 0.25 {
            (car.w * (source.metadata.axles.front - source.metadata.axles.rear) / car.forward())
                .atan()
                .clamp(-0.55, 0.55)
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
        let lamps = mode.lamps(car, night);
        let street = fleet.close(car, mode, self.wheels[i].previous, hide_glass);
        self.wheels[i].close = street;
        let mut pose = HatchPose::new(
            transform.render_matrix(),
            HatchAppearance::from_hex(CityVehicle::SOURCE_FIRE_PAINT, lamps)?,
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
            street,
            burnt: car.burnt == Some(true),
            hide_glass,
            flash: if car.burnt == Some(true) { [0.; 2] } else { flash },
        });
        Ok(())
    }
}

fn car_beacon(car: &Car) -> bool {
    car.beacon != Some(sop_core::driving::Beacon::Off)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_fire_cold_body_and_same_full_id_wheel_history_do_not_advance_the_car() {
        let source=sop_world::models::fire_service::PreparedFire::prepare().unwrap();
        let budget=GraphBudget::new(Default::default());
        let ids=sop_core::city_identity::CityIds::new(&budget,4).unwrap();let lease=ids.allocate().unwrap();
        let profile=sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Fire,None).unwrap();
        let mut car=Car::from_profile(profile,1.,-179.,0.).unwrap();
        let blow=sop_core::damage::Blow{x:1.,y:1.2,z:0.7,dx:-1.,dy:0.,dz:0.,r:0.8,depth:0.2,landed:false};
        car.restore_dents(sop_core::damage::DentState::from_saved(Some(&[blow]),0,false).unwrap()).unwrap();
        let dents=sop_render::city_cars::near::dents::Dents::from_car(&car);assert_ne!(dents,Default::default());
        let mut view=View::new(&budget,4).unwrap();
        let transform=|car:&Car|Transform{origin:[car.x,car.y,0.],axes:[[1.,0.,0.],[0.,1.,0.],[0.,0.,1.]]};
        let before=(car.x,car.y,car.h,car.travel,car.external_motion);
        view.body(&source,lease.id(),&car,transform(&car),[1.,0.],FleetView { eye: [car.x, 3., -car.y], detail: true, reach: 30. }, Mode::Service,false,false,&mut|id,at,lamps|{assert_eq!(id,lease.id());assert_eq!(at,[car.x,car.y]);sop_render::car_environment::frame::pack_area(lamps,6)}).unwrap();
        assert_eq!((car.x,car.y,car.h,car.travel,car.external_motion),before);
        assert_eq!(view.input.len(),1);assert_eq!(view.wheels.len(),1);assert_eq!(view.input[0].id,lease.id());
        assert_eq!(sop_render::car_environment::frame::unpack_area(view.input[0].pose.paint[3]as u32).1,6);
        let roll=view.input[0].pose.roll;let plate=view.wheels[0].motion.registration();
        assert!(view.body(&source,lease.id(),&car,transform(&car),[1.,0.],FleetView { eye: [car.x, 3., -car.y], detail: true, reach: 30. }, Mode::Service,false,false,&mut|_,_,lamps|Ok(lamps)).is_err(),"duplicate current draw/full ID still refuses");
        view.input.clear();car.x+=2.;
        view.body(&source,lease.id(),&car,transform(&car),[0.,1.],FleetView { eye: [car.x, 3., -car.y], detail: true, reach: 30. }, Mode::Service,false,false,&mut|_,_,lamps|Ok(lamps)).unwrap();
        assert_eq!(view.wheels.len(),1);assert_eq!(view.wheels[0].motion.registration(),plate);
        assert_ne!(view.input[0].pose.roll,roll);assert!(view.input[0].pose.roll.iter().all(|v|v.is_finite()));
        assert_eq!(view.input[0].flash,[0.,1.]);assert_eq!(view.input[0].dents,dents);
        assert_eq!(car.damage_state().unwrap().blows(),&[blow]);

        // Follow a real Source burn transition on this same lease. A wreck
        // keeps its registered wheels and dents but loses its blue lights.
        use sop_core::fire::{Blaze, Body, Key, BURNING};
        let mut blaze = Blaze::default();
        car.damage = BURNING;
        let body = Body { damage: car.damage, burnt: false, pedal_bike: false, driven: car.service_driven(false) };
        let mut draws = 0;
        for tick in 1..=361 {
            let step = blaze.advance(body, 1./60., 10., true, false, &mut || { draws += 1; 0.5 }).unwrap();
            if step.explode {
                car.burn_from_source(blaze.take_burn(1, Key::City(lease.id()), tick).unwrap()).unwrap();
                break;
            }
        }
        assert_eq!(draws, 2);
        view.input.clear();
        let lens = FleetView { eye: [car.x, 3., -car.y], detail: true, reach: 30. };
        let other = ids.allocate().unwrap();
        assert!(view.body(&source, other.id(), &car, transform(&car), [1.,0.], lens, Mode::Loose,
            false, true, &mut |_,_,lamps| Ok(lamps)).is_err());
        view.body(&source, lease.id(), &car, transform(&car), [1.,0.], lens, Mode::Loose,
            false, true, &mut |_,_,lamps| Ok(lamps)).unwrap();
        assert!(view.input[0].burnt && !view.input[0].street);
        assert_eq!(view.input[0].flash,[0.;2]);
        assert_eq!(view.wheels[0].motion.registration(),plate);
        assert_eq!(view.input[0].dents,dents);
    }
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
