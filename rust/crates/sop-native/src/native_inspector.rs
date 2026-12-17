//! Actual independent Source inspector. A capacity credit is not an actor ID.
use super::*;
use sop_core::{
    city_identity::ActorCapacity,
    crowd::{Look, Wardrobe},
    inspector::{self, Phase},
    money::{CHECK_METRO, Wallet},
};
use sop_world::models::{
    ActionSample, Model, ModelIdentity, avatar::AvatarLook, figure_parts::PreparedFigureParts,
};
use std::cell::RefCell;
/// Source Police.riding and Inspector.inVehicle are different for small boats.
#[derive(Clone, Copy)]
pub struct PlayerContext {
    pub riding: bool,
    pub suppress_foot: bool,
    pub in_vehicle: bool,
    pub air: Option<AirObserver>,
}
/// Read-only observation from the existing occupied aircraft, never a mover.
#[derive(Clone, Copy)]
pub struct AirObserver {
    key: sop_core::helicopter::Key,
    target: Target,
}
impl AirObserver {
    pub(crate) fn new(
        key: sop_core::helicopter::Key,
        target: Target,
    ) -> Result<Self, NetworkError> {
        target.validate()?;
        if target.in_car || target.riding || target.level != 0 {
            return Err(NetworkError::Invalid("inspector aircraft target context"));
        }
        Ok(Self { key, target })
    }
}
impl PlayerContext {
    fn air_target(
        self,
        epoch: u64,
        host: &impl HostBodies,
    ) -> Result<Option<Target>, NetworkError> {
        let Some(air) = self.air else {
            return Ok(None);
        };
        if u64::from(air.key.epoch()) != epoch
            || host.player_air() != Some((air.key, air.target.point))
            || host.game().driving
            || !self.suppress_foot
            || !self.in_vehicle
            || self.riding
        {
            return Err(NetworkError::Invalid(
                "inspector actual aircraft owner/epoch",
            ));
        }
        air.target.validate()?;
        Ok(Some(air.target))
    }
}
pub struct Visual {
    pub id: CityActorId,
    pub look: Look,
    pub animation: sop_core::player::AnimationState,
    pub transform: Transform,
}
pub struct NoTicketPermit {
    scope: Arc<()>,
    epoch: u64,
}
#[cfg(not(target_arch = "wasm32"))]
#[path = "native_inspector_notice.rs"]
pub mod notice;

pub struct Inspector {
    scope: Arc<()>,
    pub core: inspector::State,
    ids: CityIds,
    epoch: u64,
    credit: Option<ActorCapacity>,
    lease: Option<ActorLease>,
    #[cfg(feature="rapier-physics")]
    pub(crate) r2_people: crate::native_crowd::rigid_contacts::Frame,
    look: Option<Look>,
    model: Option<ModelIdentity>,
    pub support: Support,
    trip_reserved: bool,
    pub checks: u64,
    pub activity:[u32;2],
    pub last_roll: Option<f64>,
    pub fines: u64,
    pub last_paid: Option<f64>,
    #[cfg(not(target_arch = "wasm32"))]
    pub notice: notice::Notice,
    arrest_fare_paid: Option<f64>,
    _memory: GraphMemory,
}
impl Inspector {
    #[cfg(feature="rapier-physics")]
    pub(crate) fn rigid_snapshot(&self,people:&crate::native_physics::people_primitives::PeoplePrimitives)->Result<Option<crate::native_physics::actors::Snapshot>,NetworkError>{
        use crate::native_physics::actors::{Key,Snapshot};
        let (Some(id),Some(p))=(self.id(),self.core.person.as_ref())else{return Ok(None)};
        let height=self.support.height.filter(|h|h.is_finite()).ok_or(NetworkError::Invalid("inspector actual rigid support"))?;
        Ok(Some(Snapshot{
            key:Key::ExternalPerson(id),primitive:people.primitive(p.down>0.,p.animation),
            matrix:glam::DMat4::from_rotation_translation(glam::DQuat::from_rotation_y(p.heading),glam::DVec3::new(p.point[0],height,-p.point[1])).to_cols_array_2d(),
            velocity:[p.velocity[0],0.,-p.velocity[1]],angular_velocity:[0.;3],mass:0.,
        }))
    }
    pub fn new(
        ids: CityIds,
        budget: &sop_core::network::GraphBudget,
        epoch: u64,
    ) -> Result<Self, NetworkError> {
        if size_of::<Self>()
            + size_of::<sop_render::simple_people::Instance>() * 2
            + size_of::<crate::native_traffic::PersonObstacle>()
            + 128
            > 4096
        {
            return Err(NetworkError::Limit("inspector retained bytes"));
        }
        let memory = budget.reserve_memory(4096)?;
        Ok(Self {
            scope: Arc::new(()),
            core: Default::default(),
            ids,
            epoch,
            credit: None,
            lease: None,
            #[cfg(feature="rapier-physics")]
            r2_people: Default::default(),
            look: None,
            model: None,
            support: Default::default(),
            trip_reserved: false,
            checks: 0,
            activity:[0;2],
            last_roll: None,
            fines: 0,
            last_paid: None,
            #[cfg(not(target_arch = "wasm32"))]
            notice: Default::default(),
            arrest_fare_paid: None,
            _memory: memory,
        })
    }
    pub fn rebind(&mut self, epoch: u64) {
        self.epoch = epoch;
    }
    pub fn id(&self) -> Option<CityActorId> {
        self.lease.as_ref().map(ActorLease::id)
    }
    pub fn reserve_trip(
        &mut self,
        model: &Model,
        figures: &PreparedFigureParts,
        renderer: &sop_render::Renderer,
        protected: usize,
        required_people: usize,
    ) -> Result<NoTicketPermit, NetworkError> {
        if self.core.fault().is_some() {
            return Err(NetworkError::Invalid("inspector faulted owner"));
        }
        if !figures.owns(model)
            || !renderer.simple_people_owns(model)
            || renderer
                .simple_people_status()
                .is_none_or(|s| required_people > s.capacity)
        {
            return Err(NetworkError::Invalid(
                "inspector actual all-Look renderer/capacity",
            ));
        }
        if self.credit.is_none() {
            if self.ids.available() <= protected {
                return Err(NetworkError::Limit("inspector protected actor capacity"));
            }
            self.credit = Some(self.ids.reserve_capacity(1)?);
        }
        self.model = Some(model.identity());
        self.trip_reserved = true;
        Ok(NoTicketPermit {
            scope: self.scope.clone(),
            epoch: self.epoch,
        })
    }
    pub fn owns_permit(&self, permit: &NoTicketPermit, epoch: u64) -> bool {
        epoch == self.epoch
            && permit.epoch == epoch
            && Arc::ptr_eq(&self.scope, &permit.scope)
            && self.trip_reserved
            && self.credit.is_some()
            && self.model.is_some()
    }
    pub fn start_tram(
        &mut self,
        permit: &NoTicketPermit,
        epoch: u64,
        point: Point,
        roll: f64,
    ) -> Result<(), NetworkError> {
        if !self.owns_permit(permit, epoch)
            || !point.into_iter().all(f64::is_finite)
            || !(0. ..1.).contains(&roll)
            || self.checks == u64::MAX
        {
            return Err(NetworkError::Invalid("tram inspector admission"));
        }
        self.core.start(inspector::Where::Tram, point)?;self.activity[0]=self.activity[0].saturating_add(1);
        self.reconcile();
        self.checks += 1;
        self.last_roll = Some(roll);
        Ok(())
    }
    pub fn start_funicular(&mut self,permit:&NoTicketPermit,epoch:u64,point:Point,roll:f64)->Result<(),NetworkError>{
        if !self.owns_permit(permit,epoch)||!point.into_iter().all(f64::is_finite)||!(0. ..1.).contains(&roll)||self.checks==u64::MAX{return Err(NetworkError::Invalid("funicular inspector admission"));}
        self.core.start(inspector::Where::Funicular,point)?;self.activity[0]=self.activity[0].saturating_add(1);self.reconcile();self.checks+=1;self.last_roll=Some(roll);Ok(())
    }
    pub fn start_ferry(&mut self,permit:&NoTicketPermit,epoch:u64,point:Point,roll:f64)->Result<(),NetworkError>{
        if !self.owns_permit(permit,epoch)||!point.into_iter().all(f64::is_finite)||!(0. ..1.).contains(&roll)||self.checks==u64::MAX{return Err(NetworkError::Invalid("ferry inspector admission"));}
        self.core.start(inspector::Where::Ferry,point)?;self.activity[0]=self.activity[0].saturating_add(1);self.reconcile();self.checks+=1;self.last_roll=Some(roll);Ok(())
    }
    pub fn cancel_trip(&mut self) {
        self.trip_reserved = false;
        if self.core.phase != Phase::Decide {
            self.credit = None;
            if self.core.person.is_none() {
                self.model = None;
            }
        }
    }
    /// ONE actual arrival callback after teleport/forgive, never a status probe.
    pub fn arrived(
        &mut self,
        dodging: bool,
        roll: Option<f64>,
        point: Point,
    ) -> Result<(), NetworkError> {
        if !point.into_iter().all(f64::is_finite) {
            return Err(NetworkError::Invalid("inspector arrival point"));
        }
        if dodging {
            let roll = roll.ok_or(NetworkError::Invalid("inspector arrival roll absent"))?;
            if !self.trip_reserved
                || self.credit.is_none()
                || self.model.is_none()
                || self.core.fault().is_some()
                || !(0. ..1.).contains(&roll)
                || self.checks == u64::MAX
            {
                return Err(NetworkError::Invalid("inspector arrival ownership/roll"));
            }
            self.checks += 1;
            self.last_roll = Some(roll);
            self.reset_for_teleport();
            if roll < CHECK_METRO {
                self.core.start(inspector::Where::Street, point)?;self.activity[0]=self.activity[0].saturating_add(1);
            }
        }
        if !dodging {
            self.reset_for_teleport();
        }
        self.cancel_trip();
        self.reconcile();
        Ok(())
    }
    pub fn reset_for_teleport(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        { self.notice = Default::default(); }
        self.arrest_fare_paid = None;
        self.core.reset();
        #[cfg(feature="rapier-physics")]
        if let Some(id)=self.id(){self.r2_people.retired(id);}
        self.lease = None;
        self.look = None;
        if !self.trip_reserved {
            self.credit = None;
            self.model = None;
        }
    }
    pub fn wasted(&mut self) {
        self.reset_for_teleport();
        self.core.owed = 0.;
        self.cancel_trip();
    }
    pub fn busted(&mut self, wallet: &mut Wallet) -> f64 {
        self.reset_for_teleport();
        self.cancel_trip();
        let fare_due = self.core.owed > 0.;
        let paid = if self.core.owed > 0. {
            wallet.take(self.core.owed, "fine")
        } else {
            0.
        };
        self.core.owed = 0.;
        self.last_paid = Some(paid);
        // A zero payment still belongs in the Source busted message when the
        // player owed a fare fine but had no money. Ordinary arrests have none.
        self.arrest_fare_paid = fare_due.then_some(paid);
        paid
    }
    pub(crate) fn arrest_fare_paid(&self) -> Option<f64> {
        self.arrest_fare_paid
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn finish_fare_frame(&mut self, completed: bool, stars: u8) {
        if completed {
            self.forgive_debt_if_clear(stars);
        }
    }
    pub fn forgive_debt_if_clear(&mut self, stars: u8) {
        if stars == 0 {
            self.core.owed = 0.;
        }
    }
    fn reconcile(&mut self) {
        if self.core.person.is_none() {
            #[cfg(feature="rapier-physics")]
            if let Some(id)=self.id(){self.r2_people.retired(id);}
            self.lease = None;
            self.look = None;
        }
        if self.core.phase == Phase::Off && !self.trip_reserved {
            self.credit = None;
            self.model = None;
        }
    }
    pub fn visual(&self) -> anyhow::Result<Option<Visual>> {
        let Some(p) = self.core.person.as_ref().filter(|_| self.core.delay <= 0.) else {
            return Ok(None);
        };
        let id = self
            .id()
            .ok_or_else(|| anyhow::anyhow!("inspector actual actor absent"))?;
        let look = self
            .look
            .ok_or_else(|| anyhow::anyhow!("inspector actual Look absent"))?;
        let (c, s) = (p.heading.cos(), p.heading.sin());
        let transform = Transform {
            origin: [
                p.point[0],
                p.point[1],
                self.support
                    .height
                    .ok_or_else(|| anyhow::anyhow!("inspector actual support absent"))?,
            ],
            axes: [[c, s, 0.], [-s, c, 0.], [0., 0., 1.]],
        };
        Ok(Some(Visual {
            id,
            look,
            animation: p.animation,
            transform,
        }))
    }
    pub fn picture(
        &self,
        model: &Model,
        life_size: bool,
    ) -> anyhow::Result<Option<sop_render::simple_people::Instance>> {
        let Some(v) = self.visual()? else {
            return Ok(None);
        };
        anyhow::ensure!(
            self.model.as_ref().is_some_and(|id| model.owns(id)),
            "inspector actual model owner"
        );
        let a = v.animation;
        Ok(Some(sop_render::simple_people::Instance {
            id: v.id,
            frame: v.transform.render_matrix_f64().as_mat4().to_cols_array_2d(),
            sample: model.action_sample(ActionSample {
                clip: a.name.as_str(),
                time: a.t,
                from: a.from.map(|c| c.as_str()),
                from_time: a.ft,
                weight: a.w,
            })?,
            look: AvatarLook::from_hex(v.look.hex, v.look.sleeves)?,
            figure_size: if life_size { 1. } else { 1.35 },
        }))
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"native_known_metro_street_inspector","reserved_cpu_bytes":4096,"epoch":self.epoch,"phase":self.core.phase,"left":self.core.left,"called":self.core.called,"owed":self.core.owed,"elapsed":self.core.elapsed,"delay":self.core.delay,"at":self.core.at,"person":self.core.person.as_ref().map(|p|serde_json::json!({"id":self.id(),"point":p.point,"h":p.heading,"velocity":p.velocity,"down":p.down,"look":self.look,"animation":p.animation,"gz":self.support.height,"level":self.support.level})),"reserved":self.credit.is_some(),"trip_reserved":self.trip_reserved,"checks":self.checks,"last_roll":self.last_roll,"fines":self.fines,"last_paid":self.last_paid,"arrest_fare_paid":self.arrest_fare_paid,"fault":self.core.fault().map(|e|format!("{e:?}"))})
    }
    #[allow(clippy::too_many_arguments)]
    #[allow(
        dead_code,
        reason = "Legacy non-transit host wrapper preserves existing consumers"
    )]
    pub fn update<E: Environment, H: HostBodies>(
        &mut self,
        epoch: u64,
        dt: f64,
        host: &H,
        police: &mut State,
        traffic: &NativeTraffic,
        crowd: &NativeCrowd,
        nav: &Navigation,
        coverage: &Coverage,
        env: &E,
        dim: f64,
        wardrobe: Wardrobe,
        model: &Model,
        figures: &PreparedFigureParts,
        random: &mut dyn FnMut() -> f64,
        wallet: &mut Wallet,
        pay: bool,
    ) -> Result<(), NetworkError> {
        self.update_with_transit(
            epoch, dt, host, police, traffic, crowd, nav, coverage, env, dim, wardrobe, model,
            figures, random, wallet, pay, false, false, false,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn update_with_transit<E: Environment, H: HostBodies>(
        &mut self,
        epoch: u64,
        dt: f64,
        host: &H,
        police: &mut State,
        traffic: &NativeTraffic,
        crowd: &NativeCrowd,
        nav: &Navigation,
        coverage: &Coverage,
        env: &E,
        dim: f64,
        wardrobe: Wardrobe,
        model: &Model,
        figures: &PreparedFigureParts,
        random: &mut dyn FnMut() -> f64,
        wallet: &mut Wallet,
        pay: bool,
        riding: bool,
        suppress_foot:bool,
        run_now: bool,
    ) -> Result<(), NetworkError> {
        let context=PlayerContext{riding,suppress_foot,in_vehicle:host.game().driving,air:None};
        self.update_with_context(epoch,dt,host,police,traffic,crowd,nav,coverage,env,dim,wardrobe,model,figures,random,wallet,pay,context,run_now)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn update_with_context<E: Environment, H: HostBodies>(
        &mut self,
        epoch: u64,
        dt: f64,
        host: &H,
        police: &mut State,
        traffic: &NativeTraffic,
        crowd: &NativeCrowd,
        nav: &Navigation,
        coverage: &Coverage,
        env: &E,
        dim: f64,
        wardrobe: Wardrobe,
        model: &Model,
        figures: &PreparedFigureParts,
        random: &mut dyn FnMut() -> f64,
        wallet: &mut Wallet,
        pay: bool,
        context:PlayerContext,
        run_now: bool,
    ) -> Result<(), NetworkError> {
        let riding=context.riding;let suppress_foot=context.suppress_foot;
        if self
            .credit
            .as_ref()
            .is_some_and(|c| !police.ids.owns_capacity(c))
            || self.lease.as_ref().is_some_and(|l| !police.ids.owns(l))
        {
            return Err(NetworkError::Invalid("foreign inspector actor namespace"));
        }
        if epoch != self.epoch {
            return Err(NetworkError::Invalid("inspector actual epoch"));
        }
        let game = host.game();
        let air_target=context.air_target(epoch,host)?;
        let point = if let Some(target)=air_target {target.point} else if game.driving {
            [game.car.x, game.car.y]
        } else {
            [game.walker.x, game.walker.y]
        };
        let heading = if game.driving {
            game.car.h
        } else {
            game.walker.h
        };
        if self.fines == u64::MAX {
            return Err(NetworkError::Limit("inspector fine receipt capacity"));
        }
        if self.core.phase != Phase::Off {
            let target=if let Some(target)=air_target {target} else {
            let support = if game.driving {
                &game.car_support
            } else {
                &game.walker_support
            };
            if !env.world().ready(point[0], point[1]) {
                return Err(NetworkError::Invalid(
                    "inspector current observer support unavailable",
                ));
            }
            Target {
                point,
                z: support.view(env.world()).height(point[0], point[1]),
                level: support
                    .level
                    .ok_or(NetworkError::Invalid("inspector current observer level"))?,
                velocity: if game.driving {
                    [game.car.vx, game.car.vy]
                } else {
                    [game.walker.vx, game.walker.vy]
                },
                speed: if game.driving {
                    game.car.speed()
                } else {
                    game.walker.vx.hypot(game.walker.vy)
                },
                in_car: game.driving,
                air: game.walker.flight.is_some()
                    || support.level == Some(sop_core::support::ROOFTOP),
                riding,
                armed:false, duty: false,
            }};
            target.validate()?;
            police.target = Some(target);
        }
        let deciding=self.core.phase==Phase::Decide;
        let mut core = std::mem::take(&mut self.core);
        let result = {
            let mut frame = Frame {
                owner: self,
                police,
                traffic,
                crowd,
                nav,
                coverage,
                env,
                dim,
                wardrobe,
                model,
                figures,
                random: RefCell::new(random),
            };
            if run_now {
                core.run(point, heading, &mut frame)
            } else if pay && core.phase == Phase::Decide {
                core.pay(wallet, &mut frame)
            } else {
                core.update(
                    dt,
                    point,
                    heading,
                    !game.driving && !suppress_foot,
                    context.in_vehicle,
                    wallet,
                    &mut frame,
                )
            }
        };
        if result.is_ok()&&deciding&&core.phase==Phase::Chase{self.activity[1]=self.activity[1].saturating_add(1);}
        self.core = core;
        if result.is_ok() {
            if let Some(p) = &self.core.person {
                self.support.track(env.world(), p.point[0], p.point[1]);
            }
            self.reconcile();
        }
        result
    }
}
struct Frame<'a, E: Environment> {
    owner: &'a mut Inspector,
    police: &'a mut State,
    traffic: &'a NativeTraffic,
    crowd: &'a NativeCrowd,
    nav: &'a Navigation,
    coverage: &'a Coverage,
    env: &'a E,
    dim: f64,
    wardrobe: Wardrobe,
    model: &'a Model,
    figures: &'a PreparedFigureParts,
    random: RefCell<&'a mut dyn FnMut() -> f64>,
}
impl<E: Environment> inspector::Host for Frame<'_, E> {
    fn preflight_person(&self, point: Point, h: f64) -> Result<(), NetworkError> {
        if self
            .owner
            .credit
            .as_ref()
            .is_none_or(|c| !self.owner.ids.owns_capacity(c))
            || !self.figures.owns(self.model)
            || self
                .owner
                .model
                .as_ref()
                .is_none_or(|id| !self.model.owns(id))
        {
            return Err(NetworkError::Invalid("inspector retained admission owner"));
        }
        for side in [0., 1., -1.] {
            let angle = h + side * std::f64::consts::FRAC_PI_2;
            let d = if side == 0. { 0. } else { 1.5 };
            let p = [point[0] + angle.cos() * d, point[1] + angle.sin() * d];
            let denied = self.blocked(p)?;
            if denied && d != 0. {
                continue;
            }
            if !self.env.world().ready(p[0], p[1]) {
                return Err(NetworkError::Invalid("inspector current admission World"));
            }
            let mut support = Support::default();
            support.track(self.env.world(), p[0], p[1]);
            if support.height.is_none_or(|h| !h.is_finite()) {
                return Err(NetworkError::Invalid("inspector actual admission height"));
            }
        }
        Ok(())
    }
    fn admit_person(&mut self, point: Point, _heading: f64) -> Result<(), NetworkError> {
        let draws = std::array::from_fn(|_| self.random());
        if draws.into_iter().any(|d| !(0. ..1.).contains(&d)) {
            return Err(NetworkError::Invalid("inspector source Look RNG"));
        }
        let look = sop_core::crowd::look_from_samples(draws, self.wardrobe);
        let credit = self
            .owner
            .credit
            .as_mut()
            .ok_or(NetworkError::Invalid("inspector future actor credit"))?;
        let lease = self.owner.ids.allocate_reserved(credit)?;
        self.owner.support = Default::default();
        self.owner
            .support
            .track(self.env.world(), point[0], point[1]);
        if self.owner.support.height.is_none() {
            return Err(NetworkError::Invalid("inspector real support"));
        }
        self.owner.lease = Some(lease);
        self.owner.look = Some(look);
        self.owner.credit = None;
        Ok(())
    }
    fn blocked(&self, p: Point) -> Result<bool, NetworkError> {
        if self.coverage.at(p).is_none() {
            return Ok(true);
        }
        if !self.env.world().ready(p[0], p[1]) {
            return Err(NetworkError::Invalid(
                "inspector actual collision coverage unavailable",
            ));
        }
        Ok(self.env.world().grid_at(p[0], p[1]) != 0)
    }
    fn body_clear(&self, p: Point) -> Result<bool, NetworkError> {
        Ok(!body_at(self.traffic, p, 0.3, None)?)
    }
    fn offscreen(&self, p: Point) -> bool {
        self.env.offscreen(p)
    }
    fn random(&self) -> f64 {
        (self.random.borrow_mut())()
    }
    fn crime(&mut self, p: Point) -> Result<(), NetworkError> {
        self.police
            .report(
                Crime::FareDodge,
                p,
                self.env,
                self.traffic,
                self.crowd,
                self.nav,
                self.coverage,
                self.dim,
                &mut || self.random.get_mut()(),
            )?;
        #[cfg(not(target_arch = "wasm32"))]
        self.owner.notice.called();
        Ok(())
    }
    fn fined(&mut self, amount: f64) -> Result<(), NetworkError> {
        self.owner.fines = self
            .owner
            .fines
            .checked_add(1)
            .ok_or(NetworkError::Limit("inspector fine receipts"))?;
        self.owner.last_paid = Some(amount);
        #[cfg(not(target_arch = "wasm32"))]
        self.owner.notice.fined(amount);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aircraft_observer_requires_the_same_full_owner_and_epoch() {
        let key = sop_core::helicopter::Key::new(7, 3).unwrap();
        let target = Target {
            point: [124., 256.],
            z: 90.,
            level: 0,
            velocity: [8., -3.],
            speed: 8f64.hypot(3.),
            in_car: false,
            air: true,
            riding: false,
            armed:false, duty: false,
        };
        let observation = AirObserver::new(key, target).unwrap();
        let context = PlayerContext {
            riding: false,
            suppress_foot: true,
            in_vehicle: true,
            air: Some(observation),
        };
        let mut player = crate::native_player_vehicle::NativePlayerVehicle::default();
        let mut game = sop_core::play::Game::default();
        game.walker.h = 1.25;
        {
            let bodies = player
                .bodies(&mut game)
                .with_player_air(Some((key, target.point)));
            let actual = context.air_target(7, &bodies).unwrap().unwrap();
            assert_eq!(actual.point, target.point);
            assert_eq!(actual.z, 90.);
            assert_eq!(actual.velocity, target.velocity);
            assert_ne!(
                actual.point,
                [bodies.game().walker.x, bodies.game().walker.y]
            );
            assert_eq!(
                bodies.game().walker.h,
                1.25,
                "Source keeps Walker.h for Inspector even in air"
            );
            assert!(context.air_target(8, &bodies).is_err());
            for invalid in [
                PlayerContext {
                    in_vehicle: false,
                    ..context
                },
                PlayerContext {
                    suppress_foot: false,
                    ..context
                },
                PlayerContext {
                    riding: true,
                    ..context
                },
            ] {
                assert!(invalid.air_target(7, &bodies).is_err());
            }
        }
        for owner in [
            None,
            Some((sop_core::helicopter::Key::new(7, 4).unwrap(), target.point)),
            Some((key, [124., 257.])),
        ] {
            let bodies = player.bodies(&mut game).with_player_air(owner);
            assert!(context.air_target(7, &bodies).is_err());
        }
        assert!(
            AirObserver::new(
                key,
                Target {
                    in_car: true,
                    ..target
                }
            )
            .is_err()
        );
        assert!(
            AirObserver::new(
                key,
                Target {
                    z: f64::NAN,
                    ..target
                }
            )
            .is_err()
        );
    }
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn late_fare_settlement_waits_for_the_last_substep_and_late_police_effects() {
        let budget = sop_core::network::GraphBudget::new(Default::default());
        let ids = CityIds::new(&budget, 32).unwrap();
        for final_stars in [0,1,2] {
            let mut owner=Inspector::new(ids.clone(),&budget,1).unwrap();
            owner.core.owed=sop_core::money::FINE_LATE;
            for interim_stars in [0,1,0] {
                owner.finish_fare_frame(false,interim_stars);
                assert_eq!(owner.core.owed,sop_core::money::FINE_LATE);
            }
            owner.finish_fare_frame(true,final_stars);
            let due=if final_stars==0 {0.} else {sop_core::money::FINE_LATE};
            assert_eq!(owner.core.owed,due);
            let mut wallet=Wallet::new(Some(3000.));
            assert_eq!(owner.busted(&mut wallet),due);
            assert_eq!(owner.busted(&mut wallet),0.);
            assert_eq!(wallet.balance,3000.-due);
        }
    }

    #[test]
    fn actual_busted_boundary_collects_late_debt_once_and_releases_only_its_owner() {
        let budget = sop_core::network::GraphBudget::new(Default::default());
        let ids = CityIds::new(&budget, 32).unwrap();
        let unrelated = ids.allocate().unwrap();
        for balance in [3000., 70., 0.] {
            let mut owner = Inspector::new(ids.clone(), &budget, 1).unwrap();
            owner
                .core
                .start(inspector::Where::Street, [1., 2.])
                .unwrap();
            // Core's real_run_boundary test covers the actual FareDodge callback;
            // this boundary test isolates its outstanding debt and lease cleanup.
            owner.core.owed = sop_core::money::FINE_LATE;
            let mut credit = ids.reserve_capacity(1).unwrap();
            owner.lease = Some(ids.allocate_reserved(&mut credit).unwrap());
            let retired = owner.id().unwrap();
            owner.credit = Some(credit);
            let mut wallet = Wallet::new(Some(balance));
            let paid = balance.min(1500.);
            assert_eq!(owner.busted(&mut wallet), paid);
            assert_eq!(owner.arrest_fare_paid(), Some(paid));
            assert_eq!(wallet.balance, balance - paid);
            assert_eq!(owner.core.owed, 0.);
            assert_eq!(owner.core.phase, Phase::Off);
            assert_eq!(ids.available(), 31);
            assert!(!ids.is_live(retired));
            assert!(ids.is_live(unrelated.id()));
            assert_eq!(
                owner.fines, 0,
                "arrest debt is not a second ordinary 1200 fine"
            );
            assert_eq!(owner.busted(&mut wallet), 0.);
            assert_eq!(owner.arrest_fare_paid(), None, "no stale fare notice on a later ordinary arrest");
            assert_eq!(wallet.balance, balance - paid);
        }
    }
    #[test]
    fn count_only_credit_cannot_forge_model_admission_and_failed_arrival_keeps_exact_owner() {
        let budget = sop_core::network::GraphBudget::new(Default::default());
        let ids = CityIds::new(&budget, 32).unwrap();
        let before = budget.usage().bytes;
        let mut i = Inspector::new(ids.clone(), &budget, 1).unwrap();
        i.core.start(inspector::Where::Street, [1., 2.]).unwrap();
        i.core.owed = 1500.;
        i.credit = Some(ids.reserve_capacity(1).unwrap());
        i.trip_reserved = true;
        let permit = NoTicketPermit {
            scope: i.scope.clone(),
            epoch: 1,
        };
        assert!(
            !i.owns_permit(&permit, 1),
            "real capacity alone is not model/GPU admission"
        );
        let foreign = NoTicketPermit {
            scope: Arc::new(()),
            epoch: 1,
        };
        assert!(!i.owns_permit(&foreign, 1));
        let phase = i.core.phase;
        let left = i.core.left;
        assert!(i.arrived(true, Some(0.1), [3., 4.]).is_err());
        assert_eq!(i.core.phase, phase);
        assert_eq!(i.core.left, left);
        assert_eq!(i.core.owed, 1500.);
        assert_eq!(i.checks, 0);
        assert!(i.id().is_none());
        assert_eq!(ids.available(), 31);
        i.rebind(2);
        assert!(!i.owns_permit(&permit, 2));
        assert_eq!(i.core.owed, 1500.);
        assert_eq!(i.core.left, left);
        drop(i);
        assert_eq!(ids.available(), 32);
        assert_eq!(budget.usage().bytes, before);
    }
}
