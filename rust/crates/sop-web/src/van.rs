//! Explicit saved ordinary road profiles. The canonical prepared catalogue, linear
//! city lease/return slot and shared Scene remain the sole model/body owners.
use anyhow::{Context, Result, ensure};
use sop_app::{
    mvp::Mvp,

    road_motion::{self as motion, Key, NativeMotion},
    road_player::NativePlayerVehicle,
};
use sop_core::{
    city_identity::{CityActorId, CityIds},
    driving::Car,
    network::{GraphBudget, GraphLimits},
    play::{Game, Ground, View},
    support::Support,
    vehicle::FourWheelClass,
};
use sop_render::{
    Renderer,
    hatch::HatchAppearance,
    near_city_cars::{
        self, NearView,
        dents::Dents,
        player::{ControlledMotion, DrivenInput, DrivenInstance},
    },
};
use sop_world::{
    AssetSource,
    models::{near_traffic::PreparedNearTraffic, traffic::{CLASSES, PreparedTrafficBodies}},
    streaming::{Cache, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::{mem::size_of, sync::Arc};
const ASSET_COLD: usize = 32 * 1024 * 1024;
const FAR_PICTURE_CPU: usize = 256 * 1024;
const GRAPH_BYTES: usize = 1024 * 1024;
#[path="formed.rs"] mod formed;
#[path="owned_bus.rs"] mod bus;
pub(crate) use bus::Family as BusFamily;
pub enum Restored{Road(sop_app::persistence::four_wheel::Restored),Cycle(sop_app::persistence::cycle::Restored)}
impl Restored{pub fn car(&self)->&Car{match self{Self::Road(c)=>&c.car,Self::Cycle(c)=>&c.car}}}
pub fn read_restored(data:&sop_app::persistence::SaveData,plan:&sop_app::persistence::live::RestorePlan,target:[f64;2],paint:&str,request:Request)->Result<Option<Restored>>{
    if request==Request::Traffic&&let Some(c)=sop_app::persistence::cycle::read(data,plan,target)?{return Ok(Some(Restored::Cycle(c)));}
    Ok(sop_app::persistence::four_wheel::read_with_hatch_paint(data,plan,target,Some(paint))?.map(Restored::Road))
}
/// Requested browser capability, not a Source save schema or a model fallback.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Request { None, Van, Ordinary, Sedan, Coupe, Bus, Minibus, Traffic }
impl Request {
    pub fn admits(self,car:&Car)->bool{
        let Some(p)=car.four_wheel()else{return self==Self::Traffic&&car.two_wheel().is_some();};
        match self {
            Self::None=>false,
            Self::Van=>p.class==FourWheelClass::Van&&p.variant.is_none(),
            Self::Traffic=>p.class.ordinary()||matches!(p.class,FourWheelClass::Police|FourWheelClass::Bus|FourWheelClass::Minibus),
            Self::Ordinary=>matches!(p.class,FourWheelClass::Hatch|FourWheelClass::Van|FourWheelClass::Suv|FourWheelClass::Estate|FourWheelClass::Pickup|FourWheelClass::Taxi),
            Self::Sedan=>p.class==FourWheelClass::Sedan&&p.variant.is_some(),
            Self::Coupe=>p.class==FourWheelClass::Coupe&&p.variant.is_some(),
            Self::Bus=>p.class==FourWheelClass::Bus&&p.variant.is_none(),
            Self::Minibus=>p.class==FourWheelClass::Minibus&&p.variant.is_none(),
        }
    }
}
pub struct Assets {
    pub near: Arc<PreparedNearTraffic>,
    pub far: Arc<PreparedTrafficBodies>,
    gpu: usize,
    request:Request,
    formed:[Option<Box<formed::Family>>;2],
    bus:Option<Arc<bus::Family>>,
    police:Option<Arc<crate::police::Assets>>,
    _retained: TemporaryCpu,
}
impl Assets {
    pub async fn prepare(
        cache: &Cache<PreparedTile>,
        mvp: &Mvp,
        source: &impl AssetSource,
        request:Request,
    ) -> Result<Self> {
        ensure!(request!=Request::None,"actual ordinary road capability required");
        let cold = cache
            .reserve_temporary_cpu(ASSET_COLD)
            .context("saved road body actual Source catalogue decode credit")?;
        let raw = source.read("cars.glb").await?;
        let near = Arc::new(PreparedNearTraffic::from_portable(&raw)?);
        let far = mvp
            .traffic_bodies
            .clone()
            .context("saved Van actual shared overview catalogue absent")?;
        ensure!(
            near.bodies().len() == CLASSES.len() && far.bodies().len() == CLASSES.len(),
            "complete ordinary Source catalogue"
        );
        let gpu = near.bytes()
            + sop_render::city_cars::MAX_INSTANCES * (near_city_cars::INSTANCE_BYTES + 64 + 256)
            + far
                .bodies()
                .iter()
                .map(|b| b.vertices.len() * 40 + b.indices.len() * 4)
                .sum::<usize>()
            + sop_render::city_cars::MAX_INSTANCES * sop_render::city_cars::INSTANCE_BYTES + sop_render::city_cars::FAR_IMPACT_BYTES;
        let retained = cache
            .reserve_temporary_cpu(
                near.retained_bytes()
                    + include_bytes!("../../../assets/near-traffic-v1.bin.gz").len()
                    + size_of::<Self>()
                    + near_city_cars::BODY_PICTURE_CPU_BYTES
                    + FAR_PICTURE_CPU + formed::EMBEDDED + sop_world::models::bus_service::PORTABLE_BYTES.len(),
            )
            .context("saved Van catalogue/current-picture retained CPU credit")?;
        // raw + expanded cache + decoded complete geometry/metadata all coexist
        // only within this paid cold phase; far is the already charged MVP Arc.
        ensure!(
            raw.capacity() + 8_710_263 + near.retained_bytes() + 256 * 1024 <= cold.bytes(),
            "saved Van actual catalogue decode overlap"
        );
        drop(raw);
        drop(cold);
        let formed=if request==Request::Traffic {
            [formed::Family::prepare(cache,source,Request::Sedan).await?.map(Box::new),formed::Family::prepare(cache,source,Request::Coupe).await?.map(Box::new)]
        }else{[formed::Family::prepare(cache,source,request).await?.map(Box::new),None]};
        let bus_request=if request==Request::Traffic&&mvp.world.index.area=="praha"{Request::Bus}else{request};
        let bus=bus::Family::prepare(cache,source,bus_request).await?.map(Arc::new);
        let gpu=gpu+formed.iter().flatten().map(|f|f.gpu_bytes()).sum::<usize>()+bus.as_ref().map_or(0,|b|b.gpu_bytes());
        Ok(Self {
            near,
            far,
            gpu,request,formed,bus,police:None,
            _retained: retained,
        })
    }
    pub fn request(&self)->Request{self.request}
    pub(crate) fn bus_family(&self)->Option<Arc<bus::Family>>{self.bus.clone()}
    pub fn bind_police(&mut self,police:&Arc<crate::police::Assets>,map:&Arc<sop_world::MapIndex>)->Result<()>{ensure!(self.request==Request::Traffic&&police.owns(map),"same actual Police road/model map");self.police=Some(police.clone());Ok(())}
    pub fn gpu_bytes(&self) -> usize {
        self.gpu
    }
    /// Part of `gpu_bytes` that is resident but never copied through the
    /// browser Queue (the bus caption arrays); its x2 half is not owed.
    pub fn queue_free_gpu_bytes(&self) -> usize {
        self.bus.as_ref().map_or(0, |b| b.queue_free_gpu_bytes())
    }
    /// Only the actual far bank exists before the material upload phase. The
    /// complete near/selected banks are still required by the following phase.
    pub fn deferred_gpu_bytes(&self,r:&Renderer)->Result<usize>{
        ensure!(r.city_cars_ready()&&r.retained_near_city_car_buffer_bytes()==0&&r.retained_formed_sedan_bytes()==0&&r.retained_formed_coupe_bytes()==0&&r.retained_bus_buffer_bytes()==0&&r.retained_bus_texture_bytes()==0,"deferred road banks were already allocated");
        let far=self.far.bodies().iter().map(|b|b.vertices.len()*40+b.indices.len()*4).sum::<usize>()+sop_render::city_cars::MAX_INSTANCES*sop_render::city_cars::INSTANCE_BYTES;
        ensure!(r.retained_city_car_buffer_bytes()as usize==far,"actual prepared far bank differs from deferred road proof");
        ensure!(r.retained_city_car_texture_bytes() as usize==sop_render::city_cars::FAR_IMPACT_BYTES,"actual far damage texture");
        self.gpu.checked_sub(far+sop_render::city_cars::FAR_IMPACT_BYTES).context("deferred actual road GPU recipe")
    }
    pub async fn prepare_far(&self, r: &mut Renderer) -> Result<()> {
        r.prepare_city_cars(&self.far).await
    }
    pub async fn prepare_near(&self, r: &mut Renderer,cache:&Cache<PreparedTile>) -> Result<()> {
        let upload=crate::source::ActorUpload::new(cache,r,self.deferred_gpu_bytes(r)?.checked_sub(self.queue_free_gpu_bytes()).context("road actual upload invoice")?)?;
        let cold=cache.reserve_temporary_cpu(sop_render::source_material_assets::GPU_PREPARATION_CPU_BYTES).context("near body GPU preparation cold credit")?;
        let ready = r.prepare_near_city_cars(&self.near).await?;
        ensure!(
            (ready.buffer_bytes()+ready.pose_texture_bytes())as usize + r.retained_city_car_buffer_bytes() as usize + r.retained_city_car_texture_bytes() as usize <= self.gpu,
            "saved Van actual GPU buffers exceed prepaid family"
        );
        ensure!(
            ready.retained_cpu_bytes() <= near_city_cars::BODY_PICTURE_CPU_BYTES
                && r.retained_city_car_cpu_bytes() <= FAR_PICTURE_CPU + sop_render::city_cars::FAR_IMPACT_BYTES,
            "saved Van actual picture CPU exceeds prepaid family"
        );
        r.install_near_city_cars(ready, &self.near)?;
        // Registration atlas aliases the existing detailed Hatch owner.
        ensure!(
            r.retained_near_city_car_texture_bytes() == r.retained_near_city_car_pose_texture_bytes(),
            "saved Van unexpected duplicate atlas owner"
        );
        drop(cold);
        for formed in self.formed.iter().flatten(){formed.prepare_gpu(cache,r).await?;}
        ensure!(r.retained_near_city_car_cpu_bytes()+r.retained_formed_sedan_cpu_bytes()+r.retained_formed_coupe_cpu_bytes()<=near_city_cars::BODY_PICTURE_CPU_BYTES+self.formed.iter().flatten().count()*formed::PICTURE_CPU,"all admitted road picture CPU owners");
        if let Some(bus)=&self.bus{bus.prepare_gpu(cache,r).await?;}
        upload.acknowledged(r).await?;
        Ok(())
    }
    pub fn ready(&self, r: &Renderer) -> bool {
        r.city_cars_ready() && r.near_city_cars_owns(&self.near)&&self.formed.iter().flatten().all(|f|f.ready(r))&&self.bus.as_ref().is_none_or(|b|b.ready(r))
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"retained_cpu":self._retained.bytes(),"gpu":self.gpu,"request":format!("{:?}",self.request),"catalogue":self.near.bodies().len(),"near_geometry":self.near.bytes(),"far_shared":true,"registration_shared":true,"formed":if self.request==Request::Traffic{Some(serde_json::json!({"retained_cpu":self.formed.iter().flatten().map(|f|f.cpu_bytes()).sum::<usize>(),"families":self.formed.iter().flatten().map(|f|f.status()).collect::<Vec<_>>()}))}else{self.formed.iter().flatten().next().map(|f|f.status())},"bus":self.bus.as_ref().map(|b|b.status())})
    }
}

pub struct Owner {
    pub player: NativePlayerVehicle,
    pub motion: NativeMotion,
    pub id: Option<CityActorId>,
    pub epoch: u64,
    paint: String,
    kind:sop_core::driving::VehicleKind,
    appearance:Option<crate::body_picture::ControlledAppearance>,
    variant:Option<String>,
    ids: CityIds,
    graph: GraphBudget,
    picture: Option<ControlledMotion>,
    bus_draw:Option<bus::Picture>,
    police_pose:Option<(sop_core::police::BodyKey,glam::DMat4,Dents)>,
    pub draw: Option<DrivenInstance>,
    pub outcome: Option<sop_app::road_player::PlayerOutcome>,
    carrier: Option<people::Carrier>,
    /// The host's in-cab eye is this frame's camera for this body; only then
    /// are its own glass and SELF hidden (native: with the cockpit camera).
    in_cab: bool,
    _retained: Arc<TemporaryCpu>,
}
fn player_error(e: impl std::fmt::Debug) -> anyhow::Error {
    anyhow::anyhow!("saved Van linear owner: {e:?}")
}
impl Owner {
    pub(crate) fn cpu_bytes(&self)->usize{self._retained.bytes()}
    pub fn traffic_startup(cache:&Cache<PreparedTile>,mvp:&Mvp,epoch:u64,graph:&GraphBudget,ids:&CityIds)->Result<Self>{
        ensure!(epoch!=0&&ids.capacity()==1024,"traffic player shared city identity");
        let limits=motion::Limits::default();
        let credit=Arc::new(cache.reserve_temporary_cpu(NativeMotion::preparation_bytes(limits).map_err(player_error)?+size_of::<Self>()+256+mvp.car_paint.len()).context("traffic actual linear player/motion credit")?);
        let mut player=NativePlayerVehicle::default();player.set_source_original_paint(&mvp.car_paint).map_err(player_error)?;
        Ok(Self{player,motion:NativeMotion::with_storage(limits,motion::MotionStorage::shared_cache(credit.clone(),limits).map_err(player_error)?).map_err(player_error)?,id:None,epoch,paint:mvp.car_paint.clone(),kind:sop_core::driving::VehicleKind::FourWheel(FourWheelClass::Hatch),appearance:None,variant:None,ids:ids.clone(),graph:graph.clone(),picture:None,bus_draw:None,police_pose:None,draw:None,outcome:None,carrier:None,in_cab:false,_retained:credit})
    }

    pub(crate) fn adopt_cold_police(&mut self,game:&mut Game,mut restored:sop_app::persistence::four_wheel::Restored,world:&impl Ground,assets:&Assets,mvp:&Mvp)->Result<()>{
        ensure!(self.player.city_id().is_none()&&!game.driving&&!game.boarding.active()&&self.motion.loose().is_empty()&&self.id.is_none(),"Police restore only in inert cold owner");
        ensure!(restored.car.four_wheel().is_some_and(|p|p.class==FourWheelClass::Police)&&restored.car.physical.is_none()&&restored.car.external_motion.is_none(),"actual unadopted Police constructor");
        restored.support.track(world,restored.car.x,restored.car.y);
        ensure!(sop_core::play::native_car::ready(&restored.car,world,0.),"actual Police cold support");
        let source=&assets.police.as_ref().context("same Police restore bank")?.models.bodies;
        let key=sop_core::traffic::CityVehicle::police_body_key_for(&restored.car,&restored.paint).context("actual Police restore livery")?;
        let pose=sop_core::presentation::car_transform(&restored.car,&restored.support,world).map_err(player_error)?.render_matrix_f64();
        sop_render::police_cars::player_seat(source.get(key),mvp.driver_seats.as_ref().context("same Source SELF donor")?,pose,Dents::from_car(&restored.car))?;
        if self.player.original_present()&&self.player.retained_transform(Key::Foreground).is_none(){self.player.prepare_original(game,world).map_err(player_error)?;}
        let vehicle=sop_core::traffic::CityVehicle::from_restored_four_wheel(&self.graph,&self.ids,restored.car,restored.support,&restored.paint)?;
        let transfer=self.motion.reserve_control_return(vehicle).map_err(|r|player_error(r.error))?;
        if let Err(rejected)=self.player.adopt_restored_four_wheel(game,transfer,&self.motion,world,sop_core::crowd::Look::SOURCE_SELF){let error=self.player.retain_bus_refusal(rejected);anyhow::bail!("Police preflighted cold adoption changed: {error:?}");}
        self.adopt_police_picture(game)?;Ok(())
    }
    pub fn restore(
        cache: &Cache<PreparedTile>,
        assets: &Assets,
        mvp: &Mvp,
        game: &mut Game,
        restored: Restored,
        ground: &impl Ground,
        epoch: u64,
    ) -> Result<Self> {
        Self::restore_in_city(cache,assets,mvp,game,restored,ground,epoch,None)
    }
    #[allow(clippy::too_many_arguments,reason="Same Source body and Scene restore with optional authenticated city issuer")]
    pub fn restore_in_city(
        cache: &Cache<PreparedTile>,
        assets: &Assets,
        mvp: &Mvp,
        game: &mut Game,
        restored: Restored,
        ground: &impl Ground,
        epoch: u64,
        city:Option<(&GraphBudget,&CityIds)>,
    ) -> Result<Self> {
        let restored=match restored{Restored::Road(c)=>c,Restored::Cycle(c)=>return Self::restore_cycle(cache,assets,mvp,game,c,ground,epoch,city)};
        ensure!(epoch!=0&&assets.request.admits(&restored.car),"actual requested ordinary Source descriptor required");
        let profile=restored.car.four_wheel().context("actual ordinary road profile absent")?;
        let class=profile.class;
        let variant_bytes=profile.variant.as_ref().map_or(0,|v|v.name.len());
        let limits = motion::Limits::default();
        let credit = Arc::new(cache
            .reserve_temporary_cpu(
                NativeMotion::preparation_bytes(limits).map_err(player_error)?
                    + if city.is_none(){GRAPH_BYTES}else{0}
                    + size_of::<Self>()
                    + 256 + variant_bytes + restored.paint.len(),
            )
            .context("saved Van canonical ownership allocation credit")?);
        let (graph,ids)=match city{
            Some((graph,ids))=>{ensure!(ids.capacity()==1024,"actual shared primary city issuer");(graph.clone(),ids.clone())},
            None=>{let graph=GraphBudget::new(GraphLimits{bytes:GRAPH_BYTES,..Default::default()});let ids=CityIds::new(&graph,1024)?;(graph,ids)}
        };
        let motion=NativeMotion::with_storage(limits,motion::MotionStorage::shared_cache(credit.clone(),limits).map_err(player_error)?).map_err(player_error)?;
        let original = game.car.clone();
        let mut player = NativePlayerVehicle::from_source_startup_with_owned_at(
            game,
            original,
            Some([restored.car.x, restored.car.y]),
            ground,
        )
        .map_err(player_error)?;
        player
            .set_source_original_paint(&mvp.car_paint)
            .map_err(player_error)?;
        let variant=restored.car.four_wheel().and_then(|p|p.variant.as_ref()).map(|v|v.name.clone());
        let paint = restored.paint;
        let vehicle = sop_core::traffic::CityVehicle::from_restored_four_wheel(
            &graph,
            &ids,
            restored.car,
            restored.support,
            &paint,
        )?;
        let id = vehicle.id();
        let pose = sop_core::presentation::car_transform(&vehicle.car, &vehicle.support, ground)
            .map_err(player_error)?
            .render_matrix_f64();
        if let Some(bus)=&assets.bus&&matches!(class,FourWheelClass::Bus|FourWheelClass::Minibus){bus.preflight_seat(class,pose,Dents::from_car(&vehicle.car),mvp.driver_seats.as_ref().context("Bus real SELF donor seat")?)?;}else{near_city_cars::player::preflight_seat(
            &assets.near,
            mvp.driver_seats
                .as_ref()
                .context("Van real SELF seat donor absent")?,
            class,
            pose,
        )?;}
        let transfer = motion
            .reserve_control_return(vehicle)
            .map_err(|r| player_error(r.error))?;
        player
            .adopt_restored_four_wheel(
                game,
                transfer,
                &motion,
                ground,
                sop_core::crowd::Look::SOURCE_SELF,
            )
            .map_err(|r| player_error(r.error))?;
        let picture = if matches!(class,FourWheelClass::Bus|FourWheelClass::Minibus){None}else{Some(ControlledMotion::new(&assets.near, id, class)?)};
        ensure!(
            motion.scratch_bytes()
                + size_of::<NativeMotion>()
                + if city.is_none(){GRAPH_BYTES}else{0}
                + size_of::<Self>()
                + paint.capacity() + variant.as_ref().map_or(0,String::capacity)
                <= credit.bytes(),
            "saved Van actual retained ownership invoice"
        );
        let appearance=Some(crate::body_picture::ControlledAppearance::from_owner(game,&player)?);
        Ok(Self {
            player,
            motion,
            id:Some(id),
            epoch,
            paint,kind:sop_core::driving::VehicleKind::FourWheel(class),appearance,variant,
            ids,
            graph,
            picture,
            bus_draw:None,police_pose:None,
            draw: None,
            outcome: None,
            carrier: None,
            in_cab: false,
            _retained: credit,
        })
    }
    #[allow(clippy::too_many_arguments,reason="Same Source cold cycle, real Original and authenticated shared city namespace")]
    fn restore_cycle(cache:&Cache<PreparedTile>,assets:&Assets,mvp:&Mvp,game:&mut Game,mut restored:sop_app::persistence::cycle::Restored,ground:&impl Ground,epoch:u64,city:Option<(&GraphBudget,&CityIds)>)->Result<Self>{
        ensure!(assets.request==Request::Traffic&&restored.car.two_wheel().is_some(),"actual shared cycle restore capability");
        let (graph,ids)=city.context("actual Traffic city issuer required for cycle restore")?;
        let limits=motion::Limits::default();
        let credit=Arc::new(cache.reserve_temporary_cpu(NativeMotion::preparation_bytes(limits).map_err(player_error)?+size_of::<Self>()+256+restored.paint.len()).context("actual same-bank cycle cold owner allocation")?);
        ensure!(sop_core::play::native_car::ready(&restored.car,ground,0.),"actual saved cycle support");
        restored.support.track(ground,restored.car.x,restored.car.y);ensure!(restored.support.height.is_some_and(f64::is_finite),"actual saved cycle finite height");
        let side=restored.car.dimensions().width/2.+0.6;let beside=[restored.car.x-restored.car.h.sin()*side,restored.car.y+restored.car.h.cos()*side];
        ensure!(ground.ready(beside[0],beside[1])&&!ground.solid(beside[0],beside[1]),"actual Source saved cycle side blocked");
        let motion=NativeMotion::with_storage(limits,motion::MotionStorage::shared_cache(credit.clone(),limits).map_err(player_error)?).map_err(player_error)?;
        let mut player=NativePlayerVehicle::from_source_startup_with_owned_at(game,game.car.clone(),Some([restored.car.x,restored.car.y]),ground).map_err(player_error)?;
        player.set_source_original_paint(&mvp.car_paint).map_err(player_error)?;
        [game.walker.x,game.walker.y]=beside;game.walker.h=restored.car.h;game.walker_support=Default::default();game.walker_support.track(ground,beside[0],beside[1]);
        let vehicle=sop_core::traffic::CityVehicle::from_restored_cycle(graph,ids,restored.car,restored.support,&restored.paint)?;let id=vehicle.id();
        let transfer=motion.reserve_control_return(vehicle).map_err(|e|player_error(e.error))?;
        player.adopt_restored(game,transfer,&motion,ground,sop_core::crowd::Look::SOURCE_SELF).map_err(|e|player_error(e.error))?;
        player.advance_presentation(game,0.).map_err(player_error)?;
        let appearance=Some(crate::body_picture::ControlledAppearance::from_owner(game,&player)?);
        ensure!(motion.scratch_bytes()+size_of::<NativeMotion>()+size_of::<Self>()+restored.paint.capacity()<=credit.bytes(),"actual retained cycle owner invoice");
        Ok(Self{player,motion,id:Some(id),epoch,paint:restored.paint,kind:game.car.kind(),appearance,variant:None,ids:ids.clone(),graph:graph.clone(),picture:None,bus_draw:None,police_pose:None,draw:None,outcome:None,carrier:None,in_cab:false,_retained:credit})
    }
    pub fn body<'a>(&'a self, game: &'a Game) -> Result<(&'a Car, &'a Support)> {
        let id=self.id.context("actual city body absent")?;
        ensure!(
            self.ids.is_live(id),
            "saved Van full-ID lease no longer live"
        );
        if self.player.city_id() == Some(id) {
            return Ok((&game.car, &game.car_support));
        }
        let v = self
            .motion
            .loose()
            .iter()
            .find(|v| v.vehicle().id() == id)
            .context("same saved Van body absent from actual loose owner")?;
        ensure!(!v.held(), "saved Van parked body awaits actual support");
        Ok((&v.vehicle().car, &v.vehicle().support))
    }
    /// Native `HostBodies::body(controlled_key())`: the unleased Source Original
    /// while it is the driven body, otherwise the same live full-ID city lease
    /// this facade owns. Never substitutes a parked/loose owned body.
    pub fn controlled_body<'a>(&'a self,game:&'a Game)->Result<(&'a Car,&'a Support)>{
        let key=self.player.controlled_key();
        if let Key::City(id)=key{
            ensure!(self.id==Some(id),"controlled full-ID differs from actual owned identity");
            ensure!(self.ids.is_live(id),"controlled full-ID lease no longer live");
        }
        self.player.body(game,key).context("actual controlled body absent")
    }
    pub fn picture(
        &mut self,
        assets: &Assets,
        game: &Game,
        ground: &impl Ground,
        camera: sop_core::Camera,
        aspect: f32,
        night: bool,
    ) -> Result<()> {
        self.picture_with_areas(assets,game,ground,camera,aspect,night,&mut|_,_,lamps|Ok(lamps))
    }
    #[allow(clippy::too_many_arguments,reason="Same retained picture with the existing Source per-body area classifier")]
    pub fn picture_with_areas(
        &mut self,
        assets: &Assets,
        game: &Game,
        ground: &impl Ground,
        camera: sop_core::Camera,
        aspect: f32,
        night: bool,
        area:&mut impl FnMut(u64,[f64;2],u32)->Result<u32>,
    ) -> Result<()> {
        let Some(id)=self.id else{self.draw=None;self.bus_draw=None;return Ok(());};
        let Some(class)=self.class()else{self.draw=None;self.bus_draw=None;return Ok(());};
        self.police_pose=None;
        let (car, support) = self.body(game)?;
        let transform = sop_core::presentation::car_transform(car, support, ground).map_err(player_error)?;
        if class==FourWheelClass::Police{
            let source=&assets.police.as_ref().context("same Police picture bank")?.models.bodies;
            let key=sop_core::traffic::CityVehicle::police_body_key_for(car,&self.paint).context("actual owned Police body/paint")?;
            ensure!(source.get(key).class==FourWheelClass::Police,"actual Police cabin/source body");
            let packet=(key,transform.render_matrix_f64(),Dents::from_car(car));
            self.police_pose=Some(packet);self.draw=None;self.bus_draw=None;return Ok(());
        }
        if let Some(bus)=&assets.bus&&matches!(class,FourWheelClass::Bus|FourWheelClass::Minibus){
            let picture=bus.picture(id,car,transform,self.player.city_id()==Some(id),camera,game.view!=View::Overhead,night,self.view(game).cockpit,area)?;
            self.bus_draw=Some(picture);self.draw=None;return Ok(());
        }
        let pose=transform.render_matrix_f64();
        let on = night
            && car.burnt != Some(true)
            && (self.player.city_id() == Some(id) && game.driving || car.speed() >= 0.5);
        let lamps = u32::from(car.burnt == Some(true)) * 128
            + u32::from(car.damage_state().map_or(0, |d| d.broken()))
            + if on { 16 } else { 0 }
            + if car.braking && game.driving {
                64
            } else if on {
                32
            } else {
                0
            };
        let lamps=area(id.encoded(),[car.x,car.y],lamps)?;
        let input = DrivenInput {
            dents: near_city_cars::dents::Dents::from_car(car),
            external: car.external_motion,
            id,
            class,
            model: pose,
            paint: {
                let p = HatchAppearance::from_hex(&self.paint, lamps)?.linear;
                [p[0], p[1], p[2], 1.]
            },
            lamps,
            position: [car.x, car.y],
            heading: car.h,
            steering: car.steer,
            travel: car.travel,
            doors: car.door.map_or([0.; 4], |d| [d[0], d[1], d[2], d[3]]),
            occupied: self.player.city_id() == Some(id),
            seated: self.player.city_id() == Some(id) && game.driving,
            forward_speed: car.vx * car.h.cos() + car.vy * car.h.sin(),
        };
        let view = self.view(game);
        self.draw = Some(
            self.picture.as_mut().context("actual ordinary source picture absent")?
                .prepare(&assets.near, camera, aspect, view, input)?,
        );
        Ok(())
    }
    pub fn view(&self,game:&Game)->NearView{
        NearView{street:game.view!=View::Overhead,reach:30.,cockpit:self.id.filter(|id|self.in_cab&&game.view==View::Eye&&game.driving&&self.player.city_id()==Some(*id))}
    }
    /// Set by the host each frame before `picture`: whether its in-cab eye
    /// (crate::cockpit) is the camera for this same body.
    pub fn set_in_cab(&mut self, in_cab: bool) {
        self.in_cab = in_cab;
    }
    /// The actual cabin the browser draws this owned body with, in native
    /// prepare_cockpit order, or None while its GPU family is not ready.
    /// Only for the body the player is driving (same transform as `picture`).
    pub fn seat<'a>(
        &'a self,
        assets: &'a Assets,
        mvp: &'a Mvp,
        game: &'a Game,
        ground: &impl Ground,
        r: &Renderer,
    ) -> Result<Option<crate::cockpit::Seat<'a>>> {
        use crate::cockpit::{Body, Cabin};
        let Some(id)=self.id.filter(|id|self.player.city_id()==Some(*id))else{return Ok(None);};
        let (car, support) = self.body(game)?;
        let transform = sop_core::presentation::car_transform(car, support, ground).map_err(player_error)?;
        let class = car.four_wheel().context("actual owned four-wheel chassis")?.class;
        let (body, cabin) = if class==FourWheelClass::Police{
            let source=&assets.police.as_ref().context("actual Police cabin assets")?.models.bodies;
            if !r.police_cars_ready(source){return Ok(None);}
            let key=sop_core::traffic::CityVehicle::police_body_key_for(car,&self.paint).context("same Police cabin key")?;
            (Body::City(id),Cabin::Police(source.get(key)))
        }else if let Some(bus) = assets.bus.as_deref().filter(|_|matches!(class,FourWheelClass::Bus|FourWheelClass::Minibus)) {
            let models = bus.models();
            if !r.buses_ready(models) {
                return Ok(None);
            }
            (Body::Bus(id), Cabin::Bus(models))
        } else if class == FourWheelClass::Hatch {
            let Some(hatch) = mvp.formed_hatch.as_ref().filter(|_| r.hatch_active()) else { return Ok(None) };
            (Body::City(id), Cabin::Hatch(hatch))
        } else if class == FourWheelClass::Sedan {
            let Some(sedan) = assets.formed.iter().flatten().find_map(|f|f.sedan()).filter(|s| r.formed_sedan_owns(s)) else { return Ok(None) };
            (Body::City(id), Cabin::Sedan(sedan))
        } else {
            let Some(near) = Some(&assets.near).filter(|n| r.near_city_cars_owns(n)).and_then(|n| n.get(class)) else { return Ok(None) };
            (Body::City(id), Cabin::Ordinary(near))
        };
        Ok(Some(crate::cockpit::Seat { body, cabin, transform }))
    }
    pub fn publish(
        &self,
        assets: &Assets,
        game: &Game,
        camera: sop_core::Camera,
        aspect: f32,
        r: &mut Renderer,
        weather:sop_render::formed_sedan::Weather,
    ) -> Result<()> {
        ensure!(assets.ready(r), "saved Van real GPU banks unavailable");
        if let Some(bus)=&assets.bus&&self.class().is_some_and(|c|matches!(c,FourWheelClass::Bus|FourWheelClass::Minibus)){return bus.publish(r,self.bus_draw.as_ref().context("actual current Bus picture absent")?);}
        r.update_city_cars_with_player_and_weather(camera, aspect, self.view(game), &[], self.draw.as_ref(),weather)?;
        Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"id":self.id,"epoch":self.epoch,"kind":self.descriptor().type_key,"class":self.class(),"variant":self.variant,"paint":self.paint,"controlled":self.player.city_id(),"source_police_taken":self.player.source_police_taken(),"phase":self.player.phase(),"parked":self.motion.loose().iter().any(|v|Some(v.vehicle().id())==self.id),"parked_pose":self.id.and_then(|id|self.motion.vehicle(id)).map(|v|serde_json::json!({"id":v.id(),"x":v.car.x,"y":v.car.y,"h":v.car.h,"speed":v.car.speed()})),"return_reserved":self.player.return_reservation().is_some(),"original_present":self.player.original_present(),"original_paint":self.player.original_paint(),"cpu":self._retained.bytes(),"motion_cpu":self.motion.scratch_bytes(),"identity_cpu":self.graph.usage().bytes,"live":self.id.is_some_and(|id|self.ids.is_live(id)),"registration":self.picture.as_ref().and_then(|p|p.registration()),"external_wheels":self.picture.as_ref().is_some_and(|p|p.external_history()),"source_bus_picture":self.bus_draw.is_some(),"source_area":self.bus_draw.as_ref().and_then(bus::Picture::packed_lamps).or_else(||self.draw.as_ref().map(DrivenInstance::packed_lamps)).map(sop_render::car_environment::frame::unpack_area)})
    }
    pub fn avatar_seat(&self,assets:&Assets,seats:&sop_world::models::avatar::AvatarDriverSeats)->Result<Option<sop_world::models::avatar::AvatarSeat>>{
        if self.class()==Some(FourWheelClass::Police){
            let (key,matrix,dents)=self.police_pose.context("same-frame actual Police SELF pose")?;
            let source=&assets.police.as_ref().context("same Police SELF bank")?.models.bodies;
            return Ok(Some(sop_render::police_cars::player_seat(source.get(key),seats,matrix,dents)?));
        }
        if let Some(bus)=&assets.bus&&self.class().is_some_and(|c|matches!(c,FourWheelClass::Bus|FourWheelClass::Minibus)){return bus.seat(self.bus_draw.as_ref().context("actual same-frame Bus picture absent")?,seats);}
        self.draw.as_ref().context("actual same-frame owned road picture absent")?.seat(&assets.near,seats)
    }
}

impl Owner {
    pub fn positions(&self, game: &Game, visit: &mut impl FnMut([f64; 2], [f64; 2])) -> Result<()> {
        if let Some((c, _)) = self.player.body(game, Key::Foreground) {
            visit([c.x, c.y], [c.vx, c.vy]);
        }
        if self.id.is_some(){let (c,_) = self.body(game)?;visit([c.x,c.y],[c.vx,c.vy]);}
        Ok(())
    }
    pub fn ready(
        &self,
        scene: &mut sop_physics::Scene,
        game: &Game,
        ground: &impl Ground,
        input: &sop_physics::actors::Inputs,
    ) -> Result<bool> {
        scene.set_r2_walker_support((!game.driving && !game.boarding.active()).then_some(([game.walker.x,game.walker.y],[game.walker.vx,game.walker.vy]))).map_err(player_error)?;
        if self.id.is_none(){
            if !game.step_ready_with_options(ground,1./60.,self.player.play_options(Default::default())){return Ok(false);}
            let original=self.player.body(game,Key::Foreground).map(|(c,s)|sop_core::presentation::car_transform(c,s,ground).map(|m|(c,m.render_matrix_f64().to_cols_array_2d()))).transpose().map_err(player_error)?;
            return match scene.prepare_r2_original(self.epoch,original,input){Ok(())=>Ok(true),Err(sop_physics::Error::Support(_))=>Ok(false),Err(e)=>Err(player_error(e))};
        }

        let options = self.player.play_options(Default::default());
        if !game.step_ready_with_options(ground, 1. / 60., options) {
            return Ok(false);
        }
        let original = self
            .player
            .body(game, Key::Foreground)
            .map(|(c, s)| {
                sop_core::presentation::car_transform(c, s, ground)
                    .map(|m| (c, m.render_matrix_f64().to_cols_array_2d()))
            })
            .transpose()
            .map_err(player_error)?;
        let (car, support) = self.body(game)?;
        let pose=if let Some(source)=&car.physical{
            let Ok(frame)=source.handoff(car)else{return Ok(false);};
            sop_core::presentation::Transform{origin:frame.origin,axes:frame.axes}.render_matrix_f64().to_cols_array_2d()
        }else{
            sop_core::presentation::car_transform(car,support,ground).map_err(player_error)?.render_matrix_f64().to_cols_array_2d()
        };
        if !sop_core::play::native_car::ready(car, ground, 1. / 60.) {
            return Ok(false);
        }
        scene
            .set_r2_walker_support((!game.driving && !game.boarding.active()).then_some((
                [game.walker.x, game.walker.y],
                [game.walker.vx, game.walker.vy],
            )))
            .map_err(player_error)?;
        let result = scene
            .prepare_r2_original(self.epoch, original, input)
            .and_then(|_| {
                scene.prepare_r2_owned_original(self.epoch, self.id.expect("actual city body checked"), car, pose, original)
            });
        match result {
            Ok(()) => Ok(true),
            Err(sop_physics::Error::Support(_)) => Ok(false),
            Err(e) => Err(player_error(e)),
        }
    }
    pub fn step(
        &mut self,
        scene: &mut sop_physics::Scene,
        game: &mut Game,
        ground: &impl Ground,
        input: &sop_physics::actors::Inputs,
        controls: sop_core::driving::Controls,
        road: sop_core::vehicle::RoadConditions,
    ) -> Result<bool> {
        self.player.prepare_boarding_step(game,&self.motion).map_err(player_error)?;
        let owned_id=self.id;
        let loose_owned=self.motion.vehicles_mut().find(|v|Some(v.id())==owned_id);
        let mut riders=Vec::new();
        solve(scene,game,ground,&mut self.player,loose_owned,input,controls,road,self.epoch,&mut riders)?;
        let player=&mut self.player;let motion=&mut self.motion;
        let stamp = scene.r2_contacts_stamp().map_err(player_error)?;
        let records = scene.r2_contacts().filter_map(|c| {
            if let sop_physics::actors::Key::Car(Some(other)) = c.key {
                Some(Some(motion::CarContact {
                    source: c.source.map_or(Key::Foreground, Key::City),
                    other: Key::City(other),
                    response: if c.already_solved {
                        motion::ExternalResponse::AlreadySolved
                    } else {
                        motion::ExternalResponse::LegacyRelay
                    },
                    contact: sop_core::driving::body_contact::Contact {
                        hit: c.closing_speed,
                        point: [c.point[0], -c.point[2]],
                        normal: [c.normal[0], -c.normal[2]],
                        impulse: true,
                    },
                    impulse: [c.impulse[0], -c.impulse[2]],
                    incoming_velocity: [c.hatch_velocity[0], -c.hatch_velocity[2]],
                    other_velocity: [c.other_velocity[0], -c.other_velocity[2]],
                }))
            } else {
                None
            }
        });
        motion
            .queue_car_contacts_iter(stamp.0, stamp.1, records)
            .map_err(player_error)?;
        // Solved cars retain actual stamps. These canonical Source phases skip
        // legacy movement/impulses and consume only their rules/damage effects.
        motion
            .advance_loose_guarded(ground, 1. / 60., false)
            .map_err(player_error)?;
        player
            .advance_parked(game, ground, 1. / 60.)
            .map_err(player_error)?;
        let mut traffic = NoTraffic;
        motion
            .collide_owned_without_cycles(&mut player.bodies(game), &mut traffic, ground)
            .map_err(player_error)?;
        motion
            .collide_standing_owned_without_cycles(&mut player.bodies(game), &mut traffic, ground)
            .map_err(player_error)?;
        ensure!(
            !motion.has_external_contacts(),
            "saved Van solved pair effects not consumed"
        );
        let props = scene.take_r2_prop_impacts(self.epoch).map_err(player_error)?;
        ensure!(
            props.records().next().is_none(),
            "saved Van prop family requires actual Source consumer"
        );
        scene.acknowledge_r2(self.epoch).map_err(player_error)?;
        player
            .reconcile_boarding(game, motion)
            .map_err(player_error)?;
        player
            .prepare_original(game, ground)
            .map_err(player_error)?;
        Ok(true)
    }
    pub fn interact(
        &mut self,
        game: &mut Game,
        ground: &impl Ground,
        assets: &Assets,
        r: &Renderer,
    ) -> Result<bool> {
        ensure!(
            assets.ready(r),
            "saved Van E awaits actual body/seat/draw resources"
        );
        let class=self.class();
        let result = if self.id.is_some()&&self.player.city_id()==self.id {
            self.player
                .interact_owned_cabin(game, &mut self.motion, ground)
        } else {
            self.player.try_interact_loose_with_cabins(
                game,
                &mut self.motion,
                &[] as &[sop_core::traffic::Agent],
                ground,
                &[],
                sop_core::crowd::Look::SOURCE_SELF,
                &mut |v| {
                    Some(v.id()) == self.id
                        && v.car
                            .four_wheel()
                            .is_some_and(|p| Some(p.class) == class)
                },
            )
        };
        match result {
            Ok(sop_app::road_player::CabinAction::Legacy(
                sop_app::road_player::MountAction::None,
            )) => Ok(false),
            Ok(sop_app::road_player::CabinAction::Progress(
                sop_app::road_player::CabinProgress::None,
            )) => Ok(false),
            Ok(sop_app::road_player::CabinAction::ImmediateExit(outcome)) => {
                self.outcome = Some(outcome);
                Ok(true)
            }
            Ok(_) => Ok(true),
            Err(
                sop_app::road_player::Error::Unreachable | sop_app::road_player::Error::Occupied,
            ) => Ok(false),
            Err(e) => Err(player_error(e)),
        }
    }
}
/// The one physical step shared by saved-only and live traffic profiles.
/// Borrowed peers are actual leases; support/readback never constructs bodies.
#[allow(clippy::too_many_arguments,reason="Existing sole Scene step borrows the actual player, return-owned car and finite peer leases")]
pub(super) fn solve(scene:&mut sop_physics::Scene,game:&mut Game,ground:&impl Ground,player:&mut NativePlayerVehicle,loose_owned:Option<&mut sop_core::traffic::CityVehicle>,input:&sop_physics::actors::Inputs,controls:sop_core::driving::Controls,road:sop_core::vehicle::RoadConditions,epoch:u64,riders:&mut sop_physics::ridden::Inputs<'_>)->Result<bool>{
    solve_with_boarding(scene,game,ground,player,loose_owned,input,controls,road,epoch,riders,|_|false)
}
#[allow(clippy::too_many_arguments,reason="Same sole Scene step with the existing Source driver-release callback")]
pub(super) fn solve_with_boarding(scene:&mut sop_physics::Scene,game:&mut Game,ground:&impl Ground,player:&mut NativePlayerVehicle,loose_owned:Option<&mut sop_core::traffic::CityVehicle>,input:&sop_physics::actors::Inputs,controls:sop_core::driving::Controls,road:sop_core::vehicle::RoadConditions,epoch:u64,riders:&mut sop_physics::ridden::Inputs<'_>,evict:impl FnMut(bool)->bool)->Result<bool>{
    solve_with_player_policy(scene,game,ground,player,loose_owned,input,controls,road,epoch,riders,false,evict)
}
#[allow(clippy::too_many_arguments,reason="Same sole Scene step with the existing Source arrest Walker owner")]
pub(super) fn solve_with_player_policy(scene:&mut sop_physics::Scene,game:&mut Game,ground:&impl Ground,player:&mut NativePlayerVehicle,mut loose_owned:Option<&mut sop_core::traffic::CityVehicle>,input:&sop_physics::actors::Inputs,controls:sop_core::driving::Controls,road:sop_core::vehicle::RoadConditions,epoch:u64,riders:&mut sop_physics::ridden::Inputs<'_>,scripted:bool,evict:impl FnMut(bool)->bool)->Result<bool>{
    let mut options=player.play_options(sop_core::play::PlayOptions{road_conditions:road,..Default::default()});options.external_person_contacts=true;
    options.external_walker_motion=scripted;
    let controlled=player.city_id();let original=player.original_present();let before=scene.steps();
    if !original&&controlled.is_none(){
        scene.run_r2_without_original(epoch,loose_owned.as_deref_mut().map(|v|(v.id(),&mut v.car,None)),input,road,riders).map_err(player_error)?;
    }
    let ran=game.tick_with_car_step_and_boarding(ground,controls,1./60.,options,|car,support,request,_|->Result<sop_core::play::native_car::Step>{
        ensure!(!request.held,"actual Source vehicle support after physical preflight");
        let result=if let Some(id)=controlled{
            if original{scene.run_r2_pair_ridden(epoch,&mut player.parked_mut().context("same parked Original")?.car,None,Some((id,car,request.controls)),input,road,riders).map_err(player_error)?.1.context("controlled actual city step")?}
            else{scene.run_r2_without_original(epoch,Some((id,car,request.controls)),input,road,riders).map_err(player_error)?.context("controlled actual city step")?}
        }else{
            scene.run_r2_pair_ridden(epoch,car,request.controls,loose_owned.as_deref_mut().map(|v|(v.id(),&mut v.car,None)),input,road,riders).map_err(player_error)?.0
        };
        support.track(ground,car.x,car.y);Ok(result)
    },evict)?;
    ensure!(ran&&scene.steps()==before+1,"exactly one actual Scene step");
    if controlled.is_some(){if let Some(p)=player.parked_mut(){p.support.track(ground,p.car.x,p.car.y);}}
    else if let Some(v)=loose_owned{v.support.track(ground,v.car.x,v.car.y);}
    Ok(ran)
}
struct NoTraffic;
impl motion::TrafficAccess for NoTraffic {
    fn candidates(
        &self,
        _: [f64; 2],
        _: f64,
        _: &mut motion::Candidates,
    ) -> Result<(), motion::Error> {
        Ok(())
    }
    fn vehicle(&self, _: CityActorId) -> Option<&sop_core::traffic::CityVehicle> {
        None
    }
    fn vehicle_mut(&mut self, _: CityActorId) -> Option<&mut sop_core::traffic::CityVehicle> {
        None
    }
    fn take_for_shunt(&mut self, _: CityActorId) -> Option<sop_core::traffic::CityVehicle> {
        None
    }
}
impl motion::StandingTrafficAccess for NoTraffic {
    fn traffic_actors(&self, _: &mut motion::Candidates) -> Result<(), motion::Error> {
        Ok(())
    }
    fn resting_circles(
        &self,
        _: [f64; 2],
        _: f64,
        _: &mut motion::StandingCircles,
    ) -> Result<(), motion::Error> {
        Ok(())
    }
}

use sop_app::road_people as people;
use sop_core::{network::NetworkError, person_contact::Capsule};
struct SelfContacts {
    bodies: [Option<people::Body>; 2],
    candidates: [Option<Key>; 2],
    count: usize,
    work: usize,
    records: usize,
    events: [Option<people::Event>; 16],
    event_count: usize,
}
impl SelfContacts {
    fn new(bodies: [Option<people::Body>; 2]) -> Self {
        Self {
            bodies,
            candidates: [None; 2],
            count: 0,
            work: 0,
            records: 0,
            events: [None; 16],
            event_count: 0,
        }
    }
}
impl people::Context for SelfContacts {
    fn body(&self, key: Key) -> Result<people::Body, NetworkError> {
        self.bodies
            .iter()
            .flatten()
            .find(|b| b.key == key)
            .copied()
            .ok_or(NetworkError::Invalid("current actual browser SELF/car key"))
    }
    fn query(&mut self, _point: [f64; 2]) -> Result<(), NetworkError> {
        self.charge()?;
        self.count = 0;
        self.candidates = [None; 2];
        for body in self.bodies.into_iter().flatten() {
            self.candidates[self.count] = Some(body.key);
            self.count += 1;
        }
        Ok(())
    }
    fn candidates(&self) -> usize {
        self.count
    }
    fn candidate(&self, i: usize) -> Result<Key, NetworkError> {
        self.candidates
            .get(i)
            .copied()
            .flatten()
            .ok_or(NetworkError::Invalid("actual browser SELF/car candidate"))
    }
    fn charge(&mut self) -> Result<(), NetworkError> {
        self.work += 1;
        if self.work > 1024 {
            Err(NetworkError::Limit("actual two-body SELF/car work"))
        } else {
            Ok(())
        }
    }
    fn record(&self) -> Result<(), NetworkError> {
        if self.records >= 64 {
            Err(NetworkError::Limit("actual two-body SELF/car records"))
        } else {
            Ok(())
        }
    }
    fn hit(&mut self) -> Result<(), NetworkError> {
        self.charge()
    }
    fn event(&mut self, e: people::Event) -> Result<(), NetworkError> {
        self.record()?;
        if self.event_count == self.events.len() {
            return Err(NetworkError::Limit("actual two-body SELF/car events"));
        }
        self.records += 1;
        self.events[self.event_count] = Some(e);
        self.event_count += 1;
        Ok(())
    }
    fn mutation(&mut self, _: people::Mutation) -> Result<(), NetworkError> {
        self.record()?;
        self.records += 1;
        Ok(())
    }
    fn free(&mut self, g: &impl Ground, p: [f64; 2]) -> Result<bool, NetworkError> {
        self.charge()?;
        Ok(g.ready(p[0], p[1]) && g.base_cell(p[0], p[1]) == 0)
    }
    fn walker_free(
        &mut self,
        g: &impl Ground,
        game: &Game,
        p: [f64; 2],
    ) -> Result<bool, NetworkError> {
        let level = game.walker_support.level.unwrap_or(0);
        let z = game.walker_support.height.ok_or(NetworkError::Invalid(
            "actual player contact support absent",
        ))?;
        for d in [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]] {
            self.charge()?;
            let (x, y) = (p[0] + d[0], p[1] + d[1]);
            if !g.ready(x, y) || g.cell_at(x, y, level, z) != 0 {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
impl Owner {
    pub fn self_contacts(
        &mut self,
        game: &mut Game,
        ground: &impl Ground,
    ) -> Result<[Option<people::Event>; 16]> {
        if game.driving
            || game.boarding.active()
            || game.walker.flight.is_some()
            || game.walker_support.level == Some(sop_core::support::ROOFTOP)
        {
            self.carrier = None;
            return Ok([None; 16]);
        }
        let original = self
            .player
            .body(game, Key::Foreground)
            .map(|(car, s)| {
                Capsule::from_car(car, s.height).map(|capsule| people::Body {
                    key: Key::Foreground,
                    capsule,
                })
            })
            .transpose()?;
        let van=if let Some(id)=self.id{let(car,support)=self.body(game)?;Some(people::Body{key:Key::City(id),capsule:Capsule::from_car(car,support.height)?})}else{None};
        let mut contacts=SelfContacts::new([original,van]);
        if self
            .carrier
            .is_some_and(|c| !contacts.bodies.iter().flatten().any(|b| b.key == c.key))
        {
            self.carrier = None;
        }
        people::apply(game, ground, 1. / 60., &mut self.carrier, &mut contacts)?;
        Ok(contacts.events)
    }
}

impl Owner {
    pub fn class(&self)->Option<FourWheelClass>{match self.kind{sop_core::driving::VehicleKind::FourWheel(c)=>Some(c),_=>None}}
    pub fn body_frame(&self,game:&Game,ground:&impl Ground,night:bool)->Result<crate::body_picture::BodyFrame>{
        crate::body_picture::BodyContext::from_owner(game,&self.player,self.appearance,self.player.retained_transform(Key::Foreground).map(|p|(Key::Foreground,p)))?.extract(ground,night)
    }
    pub fn adopt_cycle_picture(&mut self,game:&Game)->Result<()> {
        let id=self.player.city_id().context("same actual cycle owner")?;
        ensure!(game.car.two_wheel().is_some()&&self.player.city_kind()==Some(game.car.kind()),"actual controlled cycle identity");
        let paint=self.player.city_paint().context("actual cycle Source paint")?;ensure!(paint.len()<=256,"prepaid actual cycle appearance");
        self.paint=paint.to_owned();self.kind=game.car.kind();self.variant=None;self.id=Some(id);self.picture=None;self.bus_draw=None;self.draw=None;self.appearance=Some(crate::body_picture::ControlledAppearance::from_owner(game,&self.player)?);Ok(())
    }
    pub fn adopt_police_picture(&mut self,game:&Game)->Result<()>{
        let id=self.player.city_id().context("same actual Police controlled identity")?;
        let paint=self.player.city_paint().context("same Police actual paint")?;
        ensure!(paint.len()<=256&&self.player.source_police_taken()&&sop_core::traffic::CityVehicle::police_body_key_for(&game.car,paint).is_some(),"actual Source Police ownership/body");
        self.paint=paint.to_owned();self.kind=game.car.kind();self.variant=None;self.id=Some(id);
        self.picture=None;self.bus_draw=None;self.draw=None;self.police_pose=None;
        self.appearance=Some(crate::body_picture::ControlledAppearance::from_owner(game,&self.player)?);Ok(())
    }
    pub fn adopt_picture(&mut self,game:&Game,near:&PreparedNearTraffic,picture:Option<ControlledMotion>)->Result<()> {
        let id=self.player.city_id().context("same adopted full-ID")?;
        let profile=game.car.four_wheel().context("actual adopted road profile")?;
        let paint=self.player.city_paint().context("actual adopted Source paint")?;
        let variant=profile.variant.as_ref().map(|v|v.name.as_str());
        ensure!(paint.len()+variant.map_or(0,str::len)<=256,"prepaid actual owned appearance text");
        let picture=match picture{Some(p)=>p,None=>ControlledMotion::new(near,id,profile.class)?};
        self.paint=paint.to_owned();self.variant=variant.map(str::to_owned);self.kind=game.car.kind();self.appearance=Some(crate::body_picture::ControlledAppearance::from_owner(game,&self.player)?);self.id=Some(id);self.picture=Some(picture);self.bus_draw=None;self.draw=None;Ok(())
    }
    pub(crate) fn adopt_bus_picture(&mut self,game:&Game)->Result<()>{
        let id=self.player.city_id().context("same actual Bus controlled identity")?;
        let paint=self.player.city_paint().context("same Bus Source paint")?;
        ensure!(paint.len()<=256&&game.car.four_wheel().is_some_and(|p|matches!(p.class,FourWheelClass::Bus|FourWheelClass::Minibus)),"actual Source Bus body/paint");
        self.paint=paint.to_owned();self.kind=game.car.kind();self.variant=None;self.id=Some(id);self.picture=None;self.bus_draw=None;self.draw=None;self.police_pose=None;
        self.appearance=Some(crate::body_picture::ControlledAppearance::from_owner(game,&self.player)?);Ok(())
    }
    pub fn descriptor(&self) -> sop_app::persistence::live::QualifiedCarDescriptor<'_> {
        sop_app::persistence::live::QualifiedCarDescriptor {
            type_key: match self.kind{sop_core::driving::VehicleKind::FourWheel(c)=>c.body_key(),sop_core::driving::VehicleKind::TwoWheel(sop_core::two_wheel::Kind::Bike)=>"bike",sop_core::driving::VehicleKind::TwoWheel(sop_core::two_wheel::Kind::Moto)=>"moto"},
            paint: &self.paint,
            model: self.variant.as_deref(),
        }
    }
}
