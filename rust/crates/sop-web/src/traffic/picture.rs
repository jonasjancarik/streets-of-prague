//! One Source car/cycle/driver picture cohort, with genuine retained owners.
use super::*;
use anyhow::Context;
use sop_app::mvp::Mvp;
use sop_core::{
    Camera,
    play::{Game, Ground, View},
};
use sop_render::{
    Renderer,
    near_city_cars::{
        self,
        drivers::DriverInstance,
    },
};
use sop_world::{
    streaming::{Cache, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::mem::size_of;
pub(crate) struct Pictures {
    pub areas: crate::native_car_environment::CarAreas,
    area_map:std::sync::Weak<sop_world::MapIndex>,
    near: Vec<near_city_cars::Instance>,
    drivers: Vec<DriverInstance>,
    pub doors: Vec<sop_app::road_motion::DoorShut>,
    _credit: TemporaryCpu,
}
impl Pictures {
    pub fn areas_for(&mut self,index:&std::sync::Arc<sop_world::MapIndex>)->Result<&mut crate::native_car_environment::CarAreas>{
        ensure!(std::sync::Weak::ptr_eq(&self.area_map,&std::sync::Arc::downgrade(index)),"actual Traffic car areas map owner changed");Ok(&mut self.areas)
    }
    pub fn reset_scene(&mut self) {
        self.areas.reset_scene();
        self.near.clear();
        self.drivers.clear();
        self.doors.clear();
    }
    pub fn bytes(&self) -> usize {
        self._credit.bytes()
    }
    pub async fn prepare(
        cache: &Cache<PreparedTile>,
        index: &std::sync::Arc<sop_world::MapIndex>,
        data: &crate::browser::FetchAssets,
    ) -> Result<Self> {
        let mut credit = cache
            .reserve_temporary_cpu(super::roads::COLD_BYTES)
            .context("traffic actual area/staging cold credit")?;
        let mut areas = crate::native_car_environment::CarAreas::new()?;
        areas.set_centre(index)?;
        let publish = areas
            .begin_load()
            .context("new genuine district source owner")?;
        let result = data
            .read_limited(
                "districts.json",
                None,
                crate::native_car_environment::DISTRICT_BYTES,
                true,
            )
            .await
            .and_then(|raw| {
                raw.as_ref()
                    .map(|b| crate::native_car_environment::decode(b))
                    .transpose()
            });
        publish
            .send(result)
            .map_err(|_| anyhow::anyhow!("actual district ownership publication"))?;
        drop(publish);
        areas.begin();
        let bytes = size_of::<Self>()
            + areas.retained_bytes()
            + 1024 * (size_of::<near_city_cars::Instance>() + size_of::<DriverInstance>())
            + 1025 * size_of::<sop_app::road_motion::DoorShut>();
        ensure!(
            bytes <= credit.bytes(),
            "actual district and complete city picture staging invoice"
        );
        credit.shrink_to(bytes)?;
        let mut near = Vec::new();
        near.try_reserve_exact(1024)?;
        let mut drivers = Vec::new();
        drivers.try_reserve_exact(1024)?;
        let mut doors = Vec::new();
        doors.try_reserve_exact(1025)?;
        Ok(Self {
            areas,area_map:std::sync::Arc::downgrade(index),
            near,
            drivers,
            doors,
            _credit: credit,
        })
    }
}
impl City {
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual completed Source owners and the one prepared renderer picture"
    )]
    pub fn picture(
        &mut self,
        owner: &mut crate::van::Owner,
        mvp: &Mvp,
        assets: &assets::Assets,
        game: &mut Game,
        world: &impl Ground,
        camera: Camera,
        aspect: f32,
        night: bool,
        time:f64,
        visual_time:f64,view_time:crate::host::frame::ViewTime,sky:&sop_render::atmosphere::SourceSkyFrame,
        weather: sop_render::formed_sedan::Weather,
        r: &mut Renderer,
        umbrella:Option<crate::umbrellas::Input<'_>>,
    ) -> Result<bool> {
        ensure!(
            !self.held && self.pending.is_none(),
            "incomplete city retains its last complete picture"
        );
        let pictures = self
            .pictures
            .as_mut()
            .context("actual traffic picture staging owner")?;
        let view=self.view.as_mut().context("actual shared cycle picture owner")?;
        let dt=view.consume_gameplay_elapsed(game.elapsed)?;
        pictures.near.clear();
        pictures.drivers.clear();
        if let Some(bus)=self.buses.as_mut(){
            if owner.id.is_some()&&owner.class().is_some_and(|c|matches!(c,sop_core::vehicle::FourWheelClass::Bus|sop_core::vehicle::FourWheelClass::Minibus)){bus.owner.restored=owner.id;}
            let owned=owner.player.city_id().filter(|_|sop_core::traffic::CityVehicle::supported_bus_body(&game.car))
                .and_then(|id|owner.player.retained_transform(sop_app::road_motion::Key::City(id)).map(|pose|(id,&game.car,pose,self.take.bus_driver_id()==Some(id))));
            bus.owner.update_pictures(r,&self.runtime.traffic,&owner.motion,world,camera,game.view!=View::Overhead,40.,night,game.driving,owned,owner.view(game).cockpit.filter(|id|owned.is_some_and(|p|p.0==*id&&!p.3)),&mut|id,at,lamps|pictures.areas.pack(id.encoded(),at,lamps,world))?;
            if r.stop_signs_ready()&&let Some(signs)=bus.signs.as_mut(){signs.refresh(&bus.stops,bus.owner.assets.service.source_sha256,world,r,camera,aspect,game.view!=View::Overhead,dt)?;}
        }
        for p in self.bridge.merged_poses(&self.runtime.traffic) {
            if matches!(p.class,sop_core::vehicle::FourWheelClass::Police|sop_core::vehicle::FourWheelClass::Bus|sop_core::vehicle::FourWheelClass::Minibus){continue;}
            if Some(p.id) == owner.id {
                continue;
            }
            ensure!(
                pictures.near.len() < 1024,
                "complete same-primary city picture union"
            );
            let on = night && !(p.loose && p.vx.hypot(p.vy) < 0.5);
            let lamps = u32::from(p.broken)
                + if on { 16 } else { 0 }
                + if p.braking && !p.loose {
                    64
                } else if on {
                    32
                } else {
                    0
                };
            let lamps = pictures
                .areas
                .pack(p.id.encoded(), [p.x, p.y], lamps, world)?;
            pictures.near.push(near_city_cars::Instance {
                id: p.id,
                class: p.class,
                model: p.transform.render_matrix(),
                paint: p.paint,
                lamps,
                position: [p.x, p.y],
                heading: p.h,
                forward_speed: p.vx * p.h.cos() + p.vy * p.h.sin(),
                angular_velocity: p.angular_velocity,
                occupied: !p.loose || p.seated_after_crash,
                wheel_picture: p.wheel_picture.map(|p| near_city_cars::WheelPicture {
                    dents: p.dents,
                    external: p.external,
                    steering: p.steering,
                    travel: p.travel,
                    doors: p.doors,
                    physical: p.physical,
                }),
            });
        }
        r.update_city_cars_with_player_and_weather(
            camera,
            aspect,
            near_city_cars::NearView {
                street: game.view != View::Overhead,
                reach: 30.,
                cockpit: owner.view(game).cockpit,
            },
            &pictures.near,
            owner.draw.as_ref(),
            weather,
        )?;
        // Same complete accepted body input/occupancy, never the wider Traffic
        // roster: Bus/Minibus/Police publish through their authentic own banks.
        for role in sop_render::near_city_drivers::civilian_roles(&pictures.near) {
            ensure!(pictures.drivers.len() < 1024, "actual driver role union");
            pictures.drivers.push(role);
        }
        if let Some(police)=self.wanted.police_mut(){
            let controlled=owner.player.city_id().filter(|_|sop_core::traffic::CityVehicle::supported_police_body(&game.car))
                .map(|id|(id,&game.car,&game.car_support,game.driving,game.driving&&game.view==View::Eye&&!game.boarding.active()));
            police.view.update(&mut police.owner,&self.runtime.traffic,&owner.motion,controlled,world,&mut pictures.areas,r,camera,aspect,dt,mvp.detailed_avatar.is_some(),night,time)?;
            let models=police.owner.assets().clone();
            if let Some(air)=police.owner.air_mut(){
                for entry in air.entries_mut(){
                    let state=entry.aircraft.snapshot();
                    let reach=75.*if entry.detailed{1.15}else{1.};
                    let distance=(camera.eye[0]-state.point[0]).powi(2)+(camera.eye[1]-state.z).powi(2)+(camera.eye[2]+state.point[1]).powi(2);
                    entry.detailed=game.view!=View::Overhead&&distance<reach*reach;
                }
                r.update_police_air_iter(&models.air,air.entries().iter().map(|entry|sop_render::police_air::Instance{key:(u64::from(entry.key.epoch)<<32)|u64::from(entry.key.serial),state:entry.aircraft.snapshot(),street:entry.detailed}))?;
            }else{r.clear_police_air();}
            let mut spot=None;
            if let Some(air)=police.owner.air()&&let Some(target)=air.target(){for entry in air.entries(){if let Some(point)=entry.aircraft.searchlight(target,visual_time)?{
                ensure!(spot.is_none(),"actual Source single watching helicopter");
                let height=if self.coverage.at(point).is_none(){0.}else if world.ready(point[0],point[1]){sop_core::support::guess(world,point[0],point[1]).1}else{continue;};
                ensure!(height.is_finite(),"actual Police searchlight ground");let state=entry.aircraft.snapshot();
                spot=Some(sop_render::police_air::Spot{origin:[state.point[0],state.point[1],state.z+0.75],target:[point[0],point[1],height],night:sky.lighting.dark,murk:sky.atmosphere.murk});
            }}}
            r.update_police_effects(&models.air,&police.owner.tracers,spot)?;
        }
        // The existing driver preparation borrows current authentic Police
        // cabin poses itself. It must follow that exact picture publication.
        r.update_near_city_drivers(&pictures.drivers)?;
        self.bridge
            .advance_cycle_presentation(&mut self.runtime.traffic, &mut owner.motion, dt)?;
        {
            let mut base=owner.player.bodies(game);
            let mut bodies=crate::native_police::Bodies::optional(&mut base,self.wanted.police_mut().map(|p|&mut *p.owner))?;
            self.bridge.refresh_poses_owned_with_cycles(&owner.motion,&mut self.runtime.traffic,&mut bodies,world,&mut self.contacts)?;
        }
        let inspector_reserved=self.wanted.police().and_then(|p|p.inspector.as_ref()).is_some_and(|i|i.id().is_some());
        if let Some(police)=self.wanted.police_mut()&&let Some(picture)=police.inspector_view.as_deref_mut(){
            ensure!(picture.owns(&assets.detailed),"Inspector same current avatar bank");
            let visual=police.inspector.as_deref().map(|i|i.visual()).transpose()?.flatten().map(|p|crate::native_inspector_view::Person{id:p.id,look:p.look,animation:p.animation,transform:p.transform});
            // Source lifeSize.frame uses unscaled frame time. Logical Inspector
            // action/pose already contains every accepted world tick; a batched
            // 12x ride must not feed that world delta into the view controller.
            // Drain genuine deferred real time without extra draw/Queue work.
            let life_size=game.view!=View::Overhead&&mvp.detailed_avatar.is_some();
            let detail=mvp.detailed_avatar.is_some()&&picture.ready(r);
            for real_dt in view_time.steps(){
                picture.update(visual,camera,real_dt,life_size,detail)?;
            }
        }
        view.plan_claims_with_life_size(
            self.bridge
                .merged_cycle_poses(&self.runtime.traffic)
                .copied(),
            crate::native_cycle_view::Input {
                camera,
                street: game.view != View::Overhead,
                bag_life_size: game.view != View::Overhead && mvp.detailed_avatar.is_some(),
                car_reach: 30.,
                avatar_reach: 36.,
                avatar_budget: 24-u8::from(inspector_reserved),
                night,
            },
            crate::native_cycle_view::Ready::from_renderer(r),
            mvp.detailed_avatar.is_some(),
        )?;
        let mut claim = |id, car: &mut sop_core::driving::Car| {
            view.commit_claim(id, car)
                .map_err(|_| sop_core::network::NetworkError::Invalid("actual browser cycle claim"))
        };
        self.runtime.traffic.visit_cycle_cars_mut(&mut claim)?;
        owner
            .motion
            .visit_cycle_cars_mut(&mut claim)
            .map_err(|e| anyhow::anyhow!("actual loose cycle claim: {e:?}"))?;
        view.finish_claims()?;
        {
            let mut base=owner.player.bodies(game);
            let mut bodies=crate::native_police::Bodies::optional(&mut base,self.wanted.police_mut().map(|p|&mut *p.owner))?;
            self.bridge.refresh_poses_owned_with_cycles(&owner.motion,&mut self.runtime.traffic,&mut bodies,world,&mut self.contacts)?;
        }
        let umbrella_rig=umbrella.as_ref().map(|u|u.rig(&self.crowd,view)).transpose()?.flatten();
        view.update_with_people_areas_and_umbrella(
            &mvp.avatar,
            self.bridge
                .merged_cycle_poses(&self.runtime.traffic)
                .copied(),
            self.crowd
                .poses()
                .iter()
                .map(|p| crate::native_cycle_view::PersonPose {
                    id: p.id,
                    revision: p.revision,
                    appearance: p.appearance,
                    rider_seed: p.rider_seed,
                    animation: p.animation,
                    texting: p.texting,
                    transform: p.transform,
                    held: p.held,
                }),
            self.contacts.bags(),
            dt,
            &mut |id, at, lamps| pictures.areas.pack(id.encoded(), at, lamps, world),
            umbrella_rig,
        )?;
        {
            let inspector=self.wanted.police().and_then(|p|p.inspector_view.as_deref()).filter(|p|p.owns(&assets.detailed)&&p.ready(r)).and_then(|p|p.instance());
            let mut roles = inspector.into_iter().chain(view.instances()).peekable();
            if let Some(first) = roles.peek().copied() {
                let mut cohort = [first; 48];
                let mut count = 0;
                for role in roles {
                    ensure!(
                        count < cohort.len(),
                        "actual Source M013 selected role capacity"
                    );
                    cohort[count] = role;
                    count += 1;
                }
                r.update_city_avatars(&assets.detailed.source, &cohort[..count])?;
            } else {
                r.clear_city_avatars();
            }
        }
        let bodies=owner.body_frame(game,world,night)?;
        let mounted:Option<crate::body_picture::MountedSelf>=bodies.cycle;
        let mut cycle=mounted.map(|c|c.cycle_instance_with_policy(game.view!=View::Overhead,game.view!=View::Overhead&&mvp.detailed_avatar.is_some(),night)).transpose()?;
        if let Some(packet)=&mut cycle{let c=mounted.unwrap();packet.lamps=pictures.areas.pack(c.id.encoded(),[c.frame.origin[0],c.frame.origin[1]],packet.lamps,world)?;}
        let simple=mounted.filter(|_|game.view==View::Overhead||mvp.detailed_avatar.is_none()).map(|c|c.simple_instance(&mvp.avatar,game.view!=View::Overhead&&mvp.detailed_avatar.is_some())).transpose()?;
        let detailed=self.wanted.police().and_then(|p|p.inspector_view.as_deref()).filter(|p|p.owns(&assets.detailed)&&p.ready(r)).and_then(|p|p.instance());
        let inspector=self.wanted.police().and_then(|p|p.inspector.as_deref()).map(|i|i.picture(&mvp.avatar,game.view!=View::Overhead&&mvp.detailed_avatar.is_some())).transpose()?.flatten().filter(|p|detailed.is_none_or(|d|d.id!=p.id));
        view.render_with_player_and_inspector(r,&mvp.avatar,cycle,simple,inspector)?;
        r.update_carried_bag(crate::body_picture::carried_bag_instance(game,&self.carried,&bodies.frame,game.view!=View::Overhead&&mvp.detailed_avatar.is_some())?)?;
        Ok(true)
    }
}
