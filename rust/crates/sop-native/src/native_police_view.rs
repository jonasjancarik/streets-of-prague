//! Retained actual police pictures; no gameplay/RNG/ownership clock is changed.
use crate::{
    native_motion::NativeMotion,
    native_police::{self, State},
    native_police_assets::Assets,
    native_traffic::NativeTraffic,
};
use anyhow::{Context, Result, ensure};
use sop_core::{
    Camera,
    city_identity::CityActorId,
    network::{GraphBudget, GraphMemory, NetworkError},
    play::Ground,
    presentation::Transform,
    random::SessionRandom,
    traffic::CityVehicle,
};
use sop_render::{
    Renderer,
    hatch::{HatchAppearance, HatchMotion, HatchPose},
    police_cars,
};
use sop_world::models::avatar::{
    AvatarAction, AvatarIdleDraw, AvatarVisualInput,
};

#[cfg(target_arch="wasm32")]
use sop_world::models::avatar::AvatarDrawPacket;

pub struct Ready<'a> {
    pub renderer: Option<&'a Renderer>,
    pub bodies: usize,
}
impl native_police::Pictures for Ready<'_> {
    fn air(&self,assets:&Assets,capacity:usize)->bool{self.renderer.is_some_and(|r|r.police_air_ready(&assets.air,capacity))}
    fn preflight(&self, assets: &Assets, additional_people: usize) -> Result<(), NetworkError> {
        if self.bodies >= police_cars::MAX_INSTANCES
            || additional_people > native_police::MAX_OFFICERS
            || self.renderer.is_none_or(|r| {
                !r.police_cars_ready(&assets.bodies)
                    || !assets.roles().iter().all(|role|r.police_people_ready_for(&role.source))
                    || !r.near_city_drivers_ready()
            })
        {
            return Err(NetworkError::Invalid(
                "actual police body/uniform renderer unavailable",
            ));
        }
        Ok(())
    }
}
/// A full-Source caller must borrow the actual model-bound, prepaid room.
/// Historical Native Ready retains its sixteen/eight admission unchanged.
#[cfg(any(target_arch="wasm32",feature="rapier-physics"))]
pub enum SourceScene<'a,'s>{Cold(&'a crate::native_physics::Scene),#[cfg(target_arch="wasm32")]Sealed(&'a std::cell::RefCell<&'s mut crate::native_physics::Scene>),#[cfg(not(target_arch="wasm32"))]Native(&'a std::cell::RefCell<&'s mut crate::native_physics_main::State>)}
#[cfg(any(target_arch="wasm32",feature="rapier-physics"))]
pub struct SourceReady<'a,'s>{pub renderer:&'a Renderer,pub view:&'a View,pub ids:&'a sop_core::city_identity::CityIds,pub bodies:usize,pub scene:SourceScene<'a,'s>,pub epoch:u64,pub sequence:Option<u64>,pub map:&'a std::sync::Arc<sop_world::MapIndex>}
#[cfg(any(target_arch="wasm32",feature="rapier-physics"))]
impl native_police::Pictures for SourceReady<'_,'_>{
    fn preflight(&self,assets:&Assets,additional:usize)->Result<(),NetworkError>{
        if additional>self.ids.capacity()||self.bodies>=police_cars::MAX_INSTANCES{return Err(NetworkError::Limit("Source Police actual picture obligations"));}
        self.source_room(assets,self.ids)
    }
    fn source_room(&self,assets:&Assets,ids:&sop_core::city_identity::CityIds)->Result<(),NetworkError>{
        self.source_room_for(assets,ids,ids.capacity())
    }
    fn air(&self,assets:&Assets,capacity:usize)->bool{self.renderer.police_air_ready(&assets.air,capacity)}
}
#[cfg(any(target_arch="wasm32",feature="rapier-physics"))]
impl SourceReady<'_,'_>{
    /// Same Scene/map/issuer/CPU room proof. Native keeps the whole primary
    /// GPU room; the browser supplies its pre-prefix complete demand room.
    pub(crate) fn source_room_for(&self,assets:&Assets,ids:&sop_core::city_identity::CityIds,room:usize)->Result<(),NetworkError>{
        let primary=ids.capacity();
        let check=|scene:&crate::native_physics::Scene|scene.owns_index(self.map)&&match self.sequence{
            None=>scene.r2_acknowledged(self.epoch).unwrap_or(false),
            Some(sequence)=>scene.r2_contacts_stamp()==Ok((self.epoch,sequence)),
        };
        let actual_phase=match &self.scene{
            SourceScene::Cold(scene)=>check(scene),
            #[cfg(target_arch="wasm32")]
            SourceScene::Sealed(scene)=>scene.try_borrow().is_ok_and(|scene|check(&scene)),
            #[cfg(not(target_arch="wasm32"))]
            SourceScene::Native(state)=>state.try_borrow().is_ok_and(|state|state.police_scene().is_some_and(check)),
        };
        if primary!=police_cars::MAX_INSTANCES||!(sop_render::city_avatars::MAX_INSTANCES..=primary).contains(&room)||!self.ids.same_pool(ids)||!self.view.source_has_room(self.bodies.saturating_add(2+sop_core::police::roadblock::Layout::CAPACITY).min(primary),room)
            ||!actual_phase
            ||!self.renderer.police_cars_ready(&assets.bodies)||!self.renderer.near_city_drivers_ready()
            ||assets.roles().iter().any(|role|!self.renderer.source_police_people_has_room(&role.source,room)){
            return Err(NetworkError::Invalid("full Source Police prepaid same-model picture room"));
        }Ok(())
    }
}
struct Wheel {
    id: CityActorId,
    motion: HatchMotion,
    close:bool,
    previous_close:bool,
}
pub struct View {
    wheels: Vec<Wheel>,
    detail:Option<([f64;2],f64)>,
    input: Vec<police_cars::Instance>,
    #[cfg(target_arch="wasm32")]
    people: Vec<(usize, CityActorId, AvatarDrawPacket)>,
    #[cfg(not(target_arch="wasm32"))]
    roles:Box<crate::native_avatar_roles::Pictures>,
    idle: SessionRandom,
    #[cfg(any(target_arch="wasm32",test))]
    budget: GraphBudget,
    _memory: GraphMemory,
    _room: GraphMemory,
}
impl View {
    pub fn new(budget: &GraphBudget) -> Result<Self> {
        Self::new_capacity(budget,police_cars::MAX_INSTANCES,native_police::MAX_OFFICERS)
    }
    #[cfg(any(target_arch="wasm32",feature="rapier-physics"))]
    pub fn new_source(budget:&GraphBudget,primary:usize)->Result<Self>{
        ensure!(primary==police_cars::MAX_INSTANCES,"full Source Police actual primary picture scope");
        Self::new_capacity(budget,primary,primary)
    }
    #[cfg(any(target_arch="wasm32",test))]
    pub(crate) fn new_source_room(budget:&GraphBudget,primary:usize,cars:usize,people:usize)->Result<Self>{
        ensure!(primary==police_cars::MAX_INSTANCES&&cars<=primary&&people<=primary,"Source Police actual CPU picture bound");
        Self::new_capacity(budget,cars,people)
    }
    fn room_bytes(cars:usize,people:usize)->usize{cars*(std::mem::size_of::<Wheel>()+std::mem::size_of::<police_cars::Instance>())+Self::packet_bytes(people)}
    const fn packet_bytes(people:usize)->usize{#[cfg(not(target_arch="wasm32"))]{crate::native_avatar_roles::Pictures::owned_bytes(people)}#[cfg(target_arch="wasm32")]{people*std::mem::size_of::<(usize,CityActorId,AvatarDrawPacket)>()}}
    fn picture_capacity(&self)->usize{#[cfg(not(target_arch="wasm32"))]{self.roles.capacity()}#[cfg(target_arch="wasm32")]{self.people.capacity()}}
    fn new_capacity(budget:&GraphBudget,cars:usize,people:usize)->Result<Self>{
        let memory=budget.reserve_memory(std::mem::size_of::<Self>())?;
        let room=budget.reserve_memory(Self::room_bytes(cars,people))?;
        Ok(Self {
            detail:None,
            wheels: Vec::with_capacity(cars),
            input: Vec::with_capacity(cars),
            #[cfg(target_arch="wasm32")]
            people: Vec::with_capacity(people),
            #[cfg(not(target_arch="wasm32"))]
            roles:crate::native_avatar_roles::Pictures::new_owned(people,budget,&room)?,
            idle: Default::default(),
            #[cfg(any(target_arch="wasm32",test))]
            budget:budget.clone(),
            _memory: memory,
            _room:room,
        })
    }
    #[cfg(any(target_arch="wasm32",feature="rapier-physics",test))]
    pub(crate) fn source_has_room(&self,cars:usize,people:usize)->bool{
        self.wheels.capacity()>=cars&&self.input.capacity()>=cars&&self.picture_capacity()>=people
    }
    /// Pure CPU replacement: keep all old buffers/credit until every candidate
    /// allocation succeeds, then move the same packets and full-ID histories.
    /// There is no Queue owner borrowing these Vecs after a synchronous upload.
    #[cfg(any(target_arch="wasm32",test))]
    pub(crate) fn reserve_source_room(&mut self,budget:&GraphBudget,cars:usize,people:usize)->Result<(),NetworkError>{
        if !self.budget.same_owner(budget){return Err(NetworkError::Invalid("Police CPU picture Graph owner"));}
        if cars>police_cars::MAX_INSTANCES||people>police_cars::MAX_INSTANCES{return Err(NetworkError::Limit("Source Police actual CPU picture obligations"));}
        if self.source_has_room(cars,people){return Ok(());}
        let cars=cars.max(self.wheels.capacity()).max(self.input.capacity());
        let people=people.max(self.picture_capacity());
        let credit=budget.reserve_memory(Self::room_bytes(cars,people))?;
        let mut wheels=Vec::new();let mut input=Vec::new();
        wheels.try_reserve_exact(cars).map_err(|_|NetworkError::Limit("Police funded wheel allocation"))?;input.try_reserve_exact(cars).map_err(|_|NetworkError::Limit("Police funded body picture allocation"))?;
        if wheels.capacity()!=cars||input.capacity()!=cars{return Err(NetworkError::Limit("Police actual CPU picture capacity"));}
        #[cfg(target_arch="wasm32")]
        let mut packets={let mut p=Vec::new();p.try_reserve_exact(people).map_err(|_|NetworkError::Limit("Police funded packet allocation"))?;if p.capacity()!=people{return Err(NetworkError::Limit("Police actual packet capacity"));}p};
        #[cfg(not(target_arch="wasm32"))]
        let mut roles=crate::native_avatar_roles::Pictures::new_owned(people,budget,&credit).map_err(|_|NetworkError::Limit("Police funded full/coarse allocation"))?;
        wheels.append(&mut self.wheels);input.append(&mut self.input);
        drop(std::mem::replace(&mut self.wheels,wheels));drop(std::mem::replace(&mut self.input,input));
        #[cfg(target_arch="wasm32")]
        {packets.append(&mut self.people);drop(std::mem::replace(&mut self.people,packets));}
        #[cfg(not(target_arch="wasm32"))]
        {roles.move_accepted_from(&mut self.roles);drop(std::mem::replace(&mut self.roles,roles));}
        self._room=credit;Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn car(
        &mut self,
        assets: &Assets,
        v: &CityVehicle,
        transform: Transform,
        occupied: bool,
        driven: bool,
        night: bool,
        areas: &mut crate::native_car_environment::CarAreas,
        ground: &impl Ground,
    ) -> Result<()> {
        let Some(key)=v.police_body_key()else{return Ok(())};
        self.car_parts(assets,v.id(),&v.car,key,transform,occupied,driven,night,false,false,areas,ground)
    }
    #[allow(clippy::too_many_arguments)]
    fn car_parts(&mut self,assets:&Assets,id:CityActorId,car:&sop_core::driving::Car,key:sop_core::police::BodyKey,transform:Transform,occupied:bool,driven:bool,night:bool,self_owned:bool,cockpit:bool,areas:&mut crate::native_car_environment::CarAreas,ground:&impl Ground)->Result<()>{
        ensure!(
            self.input.len() < self.input.capacity()
                && !self.input.iter().any(|i| i.id == id),
            "actual police picture capacity/identity"
        );
        let index = if let Some(i) = self.wheels.iter().position(|w| w.id == id) {
            i
        } else {
            ensure!(
                self.wheels.len() < self.wheels.capacity(),
                "police retained wheel capacity"
            );
            self.wheels.push(Wheel {
                id,
                close:false,previous_close:false,
                motion: HatchMotion::from_mounts(
                    &assets.bodies.get(key).wheel_mounts,
                    [car.x, car.y],
                )?,
            });
            self.wheels.len() - 1
        };
        let physical = car.physical.is_some() || car.external_motion.is_some();
        let steer = if physical {
            car.steer
        } else {
            if car.forward().abs() > 0.25 {
                (car.w
                    * (assets.bodies.get(key).wheel_mounts[0]
                        - assets.bodies.get(key).wheel_mounts[8])
                        .abs()
                    / car.forward())
                .atan()
                .clamp(-0.55, 0.55)
            } else {
                0.
            }
        };
        let (mut wheels,external)=if let Some(e)=car.external_motion {
            ensure!(e.wheel_count==4&&e.valid_wheels(),"actual police four-wheel readback");
            let motion=&mut self.wheels[index].motion;
            let wheels=motion.external([car.x,car.y],car.steer,e.wheel_rotation[0])?;
            let offset=motion.external_offset().unwrap();
            let actual=sop_render::hatch::ExternalWheels::from_readback(e.wheel_rotation.map(|r|r-offset),car.travel,e.wheel_steering)?;
            (wheels,Some(actual))
        }else{
            let wheels = self.wheels[index].motion.update(
            [car.x, car.y],
            car.h,
            if steer.is_finite() { steer } else { 0. },
            if physical { car.travel } else { [0.; 4] },
        )?;
            (wheels,None)
        };
        if !physical {
            wheels.roll[3] = wheels.roll[3].abs();
        }
        let lamps = sop_render::city_cars::fleet::Mode::owned(driven).lamps(car, night)
            + if car.burnt == Some(true) { 128 } else { 0 };
        // Source CarPool.areaOf: the police body's kind of area rides in paint.w.
        let lamps = areas.pack(id.encoded(), [car.x, car.y], lamps, ground)?;
        let distant=!assets.bodies.distant().is_empty() && !self.detail.is_some_and(|(eye,reach)|{
            let reach=if self_owned && driven{reach.max(24.)}else{reach};
            let reach=if self.wheels[index].previous_close{reach*1.15}else{reach};
            (car.x-eye[0]).powi(2)+(car.y-eye[1]).powi(2)<reach*reach
        });
        self.wheels[index].close = !distant;
        self.input.push(police_cars::Instance {
            distant,
            id,
            key,
            flash:[0.;2],
            dents:sop_render::near_city_cars::dents::Dents::from_car(car),self_owned,cockpit,
            pose: HatchPose::new(
                transform.render_matrix(),
                HatchAppearance::from_hex(key.livery.paint(), lamps)?,
                car.door.map_or([0.; 4], |d| [d[0], d[1], d[2], d[3]]),
                wheels,
            )?,
            occupied,
            external,
        });
        Ok(())
    }
    /// Reclassify the accepted immutable inputs for the actual current camera;
    /// do not advance wheels/doors/skin clocks or inspect unpublished owners.
    #[allow(clippy::too_many_arguments,reason="Actual held camera and same model/map/epoch accepted picture owner")]
    pub fn refresh_camera(&self, assets: &Assets, renderer: &mut Renderer, camera: Camera, aspect: f32,
        #[cfg(not(target_arch="wasm32"))]model:&sop_world::models::Model,
        #[cfg(not(target_arch="wasm32"))]map:&std::sync::Arc<sop_world::MapIndex>,
        #[cfg(not(target_arch="wasm32"))]epoch:u32,
    ) -> Result<()> {
        #[cfg(not(target_arch="wasm32"))]
        self.roles.replay(renderer,sop_render::city_avatars::RoleFamily::Police,[&assets.role(0).source,&assets.role(1).source],model,map,epoch)?;
        renderer.update_police_cars(&assets.bodies, camera, aspect, &self.input)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn role_status(&self)->serde_json::Value{self.roles.status()}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn scripted_roles(&self)->(usize,impl Iterator<Item=sop_core::presentation::avatar_claims::Key>+Clone+'_,impl Iterator<Item=sop_core::presentation::avatar_claims::Key>+Clone+'_){self.roles.scripted_roles()}
    pub fn body_count(police: &State, traffic: &NativeTraffic, motion: &NativeMotion) -> usize {
        traffic
            .agents()
            .iter()
            .filter(|a| a.vehicle().police_body_key().is_some())
            .count()
            + police.cars().len()
            + motion
                .loose()
                .iter()
                .filter(|l| l.vehicle().police_body_key().is_some())
                .count()
    }
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        police: &mut State,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        controlled:Option<(CityActorId,&sop_core::driving::Car,&sop_core::support::Support,bool,bool)>,
        ground: &impl Ground,
        areas: &mut crate::native_car_environment::CarAreas,
        renderer: &mut Renderer,
        camera: Camera,
        aspect: f32,
        dt: f64,
        life_size: bool,
        #[cfg(not(target_arch="wasm32"))] street_reach:Option<f64>,
        night: bool,
        time:f64,
        #[cfg(not(target_arch="wasm32"))]model:&sop_world::models::Model,
        #[cfg(not(target_arch="wasm32"))]claims:Option<&sop_core::presentation::avatar_claims::Selection>,
        #[cfg(not(target_arch="wasm32"))]map:&std::sync::Arc<sop_world::MapIndex>,
        #[cfg(not(target_arch="wasm32"))]epoch:u32,
        #[cfg(not(target_arch="wasm32"))] visible: &impl Fn(&CityVehicle) -> bool,
    ) -> Result<()> {
        #[cfg(target_arch="wasm32")]
        let visible = |_: &CityVehicle| true;
        ensure!(time.is_finite(),"actual shared Police flash clock");
        ensure!(dt.is_finite() && dt >= 0., "police picture dt");
        let assets = police.assets().clone();
        ensure!(police.contact_officers().len()<=self.picture_capacity(),"actual prepaid Police packet room");
        #[cfg(not(target_arch="wasm32"))]
        {self.detail=street_reach.map(|reach|([camera.eye[0],-camera.eye[2]],reach));}
        // KEEP applies only to the same full identity in the preceding picture.
        for wheel in &mut self.wheels{
            wheel.previous_close=std::mem::take(&mut wheel.close);
        }
        self.input.clear();
        // Prune genuinely retired wheel owners, keeping history across each
        // Traffic -> chase -> loose handoff of the SAME full City key.
        self.wheels.retain(|w| {
            traffic.vehicle(w.id).is_some()
                || police.vehicle(w.id).is_some()
                || motion.vehicle(w.id).is_some()
                || controlled.is_some_and(|(id,_,_,_,_)|id==w.id)
        });
        for a in traffic.agents() {
            let v = a.vehicle();
            if v.police_body_key().is_some() && visible(v) {
                let transform = traffic
                    .poses()
                    .iter()
                    .find(|p| p.id == v.id())
                    .context("actual police Traffic pose")?
                    .transform;
                self.car(&assets, v, transform, true, true, night, areas, ground)?;
            }
        }
        for c in police.cars() {
            if !visible(&c.vehicle) { continue; }
            self.car(&assets, &c.vehicle, c.transform, c.crew, c.driven(), night, areas, ground)?;
            if !c.calm&&!c.wrecked&&c.vehicle.car.burnt!=Some(true){self.input.last_mut().unwrap().flash=flash(time);}
        }
        for l in motion.loose() {
            if l.vehicle().police_body_key().is_some() && visible(l.vehicle()) {
                self.car(
                    &assets,
                    l.vehicle(),
                    l.retained_transform()
                        .context("actual loose police transform")?,
                    false,
                    false,
                    night,
                    areas,
                    ground,
                )?;
            }
        }
        if let Some((id,car,support,driving,cockpit))=controlled{
            let key=CityVehicle::police_body_key_for(car,if car.four_wheel().is_some_and(|c|c.body_style==sop_core::vehicle::BodyStyle::PoliceCity){sop_core::police::Livery::City.paint()}else{sop_core::police::Livery::Silver.paint()}).context("actual controlled Police body key")?;
            let pose=sop_core::presentation::car_transform(car,support,ground).map_err(|e|anyhow::anyhow!("Police owned pose: {e:?}"))?;
            self.car_parts(&assets,id,car,key,pose,driving,driving,night,true,cockpit,areas,ground)?;
            if driving&&car.burnt!=Some(true)&&car.beacon!=Some(sop_core::driving::Beacon::Off){self.input.last_mut().unwrap().flash=flash(time);}
        }
        renderer.update_police_cars(&assets.bodies, camera, aspect, &self.input)?;
        #[cfg(target_arch="wasm32")]
        self.people.clear();
        #[cfg(not(target_arch="wasm32"))]
        self.roles.begin();
        let forward = (glam::DVec3::from_array(camera.target)
            - glam::DVec3::from_array(camera.eye))
        .normalize()
        .to_array();
        for o in police.officers_mut() {
            if o.state.out > 0.4 {
                continue;
            }
            let member=o.role();
            let prepared=assets.role(member);
            let a = o.actor.animation;
            let h = o.actor.heading;
            let (c, s) = (h.cos(), h.sin());
            let z = o.support.height.context("actual officer picture support")?;
            let transform = Transform {
                origin: [o.actor.point[0], o.actor.point[1], z],
                axes: [[c, s, 0.], [-s, c, 0.], [0., 0., 1.]],
            };
            #[cfg(not(target_arch="wasm32"))]
            let key=sop_core::presentation::avatar_claims::Key::role(o.id(),sop_core::presentation::avatar_claims::Revision::Police(o.avatar_id()),member);
            let view = o.support.view(ground);
            let mut floor = |x: f64, z: f64| {
                if ground.ready(x, -z) {
                    view.height(x, -z)
                } else {
                    f64::NAN
                }
            };
            o.controller.update_with_idle_choice(
                &prepared.source,
                &prepared.clips,
                AvatarVisualInput {
                    target: transform.render_matrix_f64(),
                    action: AvatarAction {
                        name: a.name.as_str(),
                        time: a.t,
                        from: a.from.map(|c| c.as_str()),
                        from_time: a.ft,
                        from_weight: a.w,
                        looped: a.name.looping(),
                        from_looped: a.from.is_some_and(|c| c.looping()),
                        blend: a.blend,
                        gait: a.gait,
                        phase: a.phase,
                        foot_down: 0.,
                    },
                    seat: None,
                    dt,
                    camera_forward: forward,
                    idle_choice: 0.,
                },
                Some(&mut floor),
                &mut || AvatarIdleDraw::new(self.idle.draw()).expect("independent visual random"),
            )?;
            #[cfg(not(target_arch="wasm32"))]
            {
            if claims.is_some_and(|c|!c.contains(key)){
                self.roles.simple(key,member,crate::native_avatar_roles::coarse(model,key,a,transform.render_matrix_f64(),life_size)?)?;continue;
            }}
            #[cfg(not(target_arch="wasm32"))]
            self.roles.full(key,member,prepared.pose_with_figure_size(&o.controller,if life_size{1.}else{1.35})?)?;
            #[cfg(target_arch="wasm32")]
            self.people.push((
                member,
                o.id(),
                prepared.pose_with_figure_size(&o.controller, if life_size { 1. } else { 1.35 })?,
            ));
        }
        #[cfg(not(target_arch="wasm32"))]
        self.roles.commit(renderer,sop_render::city_avatars::RoleFamily::Police,[&assets.role(0).source,&assets.role(1).source],model,map,epoch)?;
        #[cfg(target_arch="wasm32")]
        renderer.clear_police_people();
        #[cfg(target_arch="wasm32")]
        for member in 0..2 {
            let prepared = assets.role(member);

            #[cfg(target_arch="wasm32")]
            {
            if police.full_source(){renderer.update_source_police_packets(&prepared.source,&self.people)?;continue;}
            let mut indices = [0usize; native_police::MAX_OFFICERS];
            let mut count = 0;
            for (i, (role, _, _)) in self.people.iter().enumerate() {
                if *role == member {
                    indices[count] = i;
                    count += 1;
                }
            }
            if count == 0 {
                renderer.update_police_people(&prepared.source, &[])?;
                continue;
            }
            let inputs: [sop_render::city_avatars::Instance<'_>; native_police::MAX_OFFICERS] =
                std::array::from_fn(|i| {
                    let (_, id, packet) = &self.people[indices[i.min(count - 1)]];
                    sop_render::city_avatars::Instance { id: *id, packet }
                });
            renderer.update_police_people(&prepared.source, &inputs[..count])?;
            }
        }
        Ok(())

    }
}

fn flash(time: f64) -> [f32; 2] {
    sop_render::street_lamps::ServiceBar::Police.flash(time)
}

#[cfg(test)]
mod retained_room_tests{
    use super::*;
    use sop_core::{city_identity::CityIds,network::GraphLimits};
    #[test]
    fn source_cpu_picture_grows_after_funding_and_preserves_full_id_history_on_refusal(){
        let budget=GraphBudget::new(GraphLimits{bytes:512*1024,..Default::default()});
        let ids=CityIds::new(&budget,1024).unwrap();let lease=ids.allocate().unwrap();let id=lease.id();
        let before=budget.usage().bytes;
        assert!(View::new_capacity(&budget,1024,1024).is_err(),"full absent-packet bank must not fit this real loan");
        assert_eq!(budget.usage().bytes,before,"failed initial admission refunds its header");
        let mut view=View::new_source_room(&budget,1024,8,8).unwrap();
        assert_eq!(budget.usage().bytes-before,std::mem::size_of::<View>()+View::room_bytes(8,8));
        // A wheel-history storage test, not a model/geometry qualification.
        let mut mounts=[0.;16];mounts[0]=1.;mounts[1]=0.3;mounts[2]=0.8;mounts[8]=-1.;
        let mut motion=HatchMotion::from_mounts(&mounts,[2.,3.]).unwrap();
        motion.external([3.,4.],0.1,0.2).unwrap();let plate=motion.registration();let offset=motion.external_offset();
        view.wheels.push(Wheel{id,motion,close:false,previous_close:false});
        let paid=budget.usage().bytes;
        let hold=budget.reserve_memory(budget.limits().bytes-paid-View::room_bytes(16,16)+1).unwrap();
        assert_eq!(view.reserve_source_room(&budget,16,16),Err(NetworkError::Limit("retained graph budget")));
        assert!(view.source_has_room(8,8));assert!(!view.source_has_room(9,9));assert_eq!(view.wheels[0].id,id);
        drop(hold);view.reserve_source_room(&budget,16,16).unwrap();
        assert_eq!(view.wheels[0].id,id);assert_eq!(view.wheels[0].motion.registration(),plate);assert_eq!(view.wheels[0].motion.external_offset(),offset);
        assert_eq!(budget.usage().bytes-before,std::mem::size_of::<View>()+View::room_bytes(16,16));
        let foreign=GraphBudget::new(Default::default());
        assert_eq!(view.reserve_source_room(&foreign,16,16),Err(NetworkError::Invalid("Police CPU picture Graph owner")));
        assert!(view.reserve_source_room(&budget,1025,16).is_err());
        drop(view);assert_eq!(budget.usage().bytes,before);drop(lease);
    }
}

/// One Native caller chooses its actual historical or authenticated full room.
#[cfg(not(target_arch="wasm32"))]
pub enum NativeReady<'a,'s>{Historical(Ready<'a>,std::marker::PhantomData<&'s ()>),#[cfg(feature="rapier-physics")]Full(SourceReady<'a,'s>)}
#[cfg(not(target_arch="wasm32"))]
impl native_police::Pictures for NativeReady<'_,'_>{
 fn preflight(&self,a:&Assets,n:usize)->Result<(),NetworkError>{match self{Self::Historical(p,_)=>p.preflight(a,n),#[cfg(feature="rapier-physics")]Self::Full(p)=>p.preflight(a,n)}}
 fn source_room(&self,a:&Assets,ids:&sop_core::city_identity::CityIds)->Result<(),NetworkError>{match self{Self::Historical(p,_)=>p.source_room(a,ids),#[cfg(feature="rapier-physics")]Self::Full(p)=>p.source_room(a,ids)}}
 fn air(&self,a:&Assets,n:usize)->bool{match self{Self::Historical(p,_)=>p.air(a,n),#[cfg(feature="rapier-physics")]Self::Full(p)=>p.air(a,n)}}
}
