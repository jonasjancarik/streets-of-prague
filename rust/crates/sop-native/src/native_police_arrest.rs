//! Actual Source busted/taken choreography over the existing player/body owners.
//! Main owns mission interruption, shared frozen state and retirement consumers.
use super::*;
use crate::{
    native_onfoot_arrival::{Arrival,Density},
    native_player_vehicle::{self as player, KeptVehicle, Retired, ScriptLeave},
};
use native_motion::{Key, NativeMotion};
use sop_app::progress::Progress;
use sop_core::{
    arrest::{self, Body},
    interaction::Door,
    player::Walker,
};
use sop_world::MapIndex;
#[cfg(not(target_arch="wasm32"))]
type DefaultDensity=Arc<crate::native_footfall::Prepared>;
#[cfg(target_arch="wasm32")]
type DefaultDensity=Arc<dyn Density>;
fn source_cell(index:&MapIndex,stars:u8)->Result<Option<Point>,NetworkError>{
    let projection=index.projection().map_err(|_|NetworkError::Invalid("Source prison actual map projection"))?;
    let point=if stars>=3&&projection.contains(14.43747,50.05786){[14.43747,50.05786]}else{[14.41636,50.08256]};
    if projection.contains(point[0],point[1]){projection.to_local(point[0],point[1]).map(Some).map_err(|_|NetworkError::Invalid("Source prison actual geography"))}else{Ok(None)}
}
pub trait Transitions {
    fn busted(&mut self,wallet:&mut sop_core::money::Wallet);
    fn frozen(&self) -> f64;
    fn set_frozen(&mut self, value: f64);
    /// Actual ordinary leave receipt, including synchronous shared-bike billing
    /// and velocity-dependent health. The host must consume it once, now.
    fn left(
        &mut self,
        receipt: ScriptLeave,
        game: &mut sop_core::play::Game,
        motion: &mut NativeMotion,
        progress: &mut Progress,
        random: &mut dyn FnMut() -> f64,
        police: &mut State,
    ) -> Result<(), NetworkError>;
    /// Remove matching render/contact/physics registrations before consuming
    /// the proof. A rental-only logical Car may retain the real City lease.
    fn retired(
        &mut self,
        proof: &mut Option<Retired>,
        police: &mut State,
    ) -> Result<(), NetworkError>;
}
pub struct Scene<F=DefaultDensity> {
    core: arrest::Arrest<Key, CityActorId>,
    kept: Option<KeptVehicle>,
    pub retired: Option<Retired>,
    pub arrival: Option<Arrival>,
    pub hold: Option<&'static str>,
    pub visible: bool,
    pub fade: bool,
    pub busted: u64,
    pub last_jump: Option<f64>,
    cell: Option<Point>,
    index: Arc<MapIndex>,
    footfall: F,
}
impl<F:Density> Scene<F> {
    pub fn new(
        index: Arc<MapIndex>,
        footfall: F,
        nav: &Navigation,
    ) -> Result<Self, NetworkError> {
        if !footfall.owns(&index, &nav.walk) {
            return Err(NetworkError::Invalid("police arrival map/graph"));
        }
        let projection = index
            .projection()
            .map_err(|_| NetworkError::Invalid("police actual map projection"))?;
        let cell = if projection.contains(14.41636, 50.08256) {
            Some(
                projection
                    .to_local(14.41636, 50.08256)
                    .map_err(|_| NetworkError::Invalid("Bartolomejska projection"))?,
            )
        } else {
            None
        };
        Ok(Self {
            core: Default::default(),
            kept: None,
            retired: None,
            arrival: None,
            hold: None,
            visible: true,
            fade: false,
            busted: 0,
            last_jump: None,
            cell,
            index,
            footfall,
        })
    }
    pub fn active(&self) -> bool {
        self.core.active() || self.arrival.is_some()
    }
    pub fn scripted(&self) -> bool {
        self.core.active()
    }
    pub fn demand(&self) -> Option<Point> {
        self.arrival
            .as_ref()
            .map(|a| a.target)
            .or_else(|| self.core.active().then_some(self.cell).flatten())
    }
    pub fn fault(&self) -> Option<NetworkError> {
        self.core.fault()
    }
    /// Call ONLY after the real mission onBusted receipt was observed/acked.
    /// Source cancels GetIn BEFORE deciding whether a current car was kept.
    #[allow(clippy::too_many_arguments)]
    pub fn begin<E: Environment, T: Transitions>(
        &mut self,
        police: &mut State,
        player: &mut player::Bodies<'_>,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
        environment: &E,
        progress: &mut Progress,
        epoch: u64,
        mut step: Option<player::ScriptReturn>,
        person: CityActorId,
        tackled: bool,
        transitions: &mut T,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        if self.active()
            || self.core.fault().is_some()
            || transitions.frozen() > 0.
            || self.retired.is_some()
            || self.busted == u64::MAX
        {
            return Err(NetworkError::Invalid("arrest actual player phase"));
        }
        if police.officers.iter().all(|o| o.id() != person) {
            return Err(NetworkError::Invalid("arrest actual officer lease"));
        }
        player
            .arrest_cancel(motion, step.as_mut())
            .map_err(player_error)?;
        self.kept = player.arrest_keep(epoch).map_err(player_error)?;
        if player.game().driving && player.game().car.two_wheel().is_some() {
            let receipt = player
                .arrest_leave(motion, environment.world(), None, step.as_mut())
                .map_err(player_error)?;
            transitions.left(receipt, player.game_mut(), motion, progress, random, police)?;
        }
        let car = player.game().driving.then(|| player.controlled_key());
        if let Some(key) = car {
            let body = player
                .body(key)
                .ok_or(NetworkError::Invalid("arrest current body"))?;
            let (at, support) = ([body.car.x, body.car.y], body.support.clone());
            let game = player.game_mut();
            [game.walker.x, game.walker.y] = at;
            game.walker_support = support;
        }
        transitions.busted(&mut progress.wallet);
        self.busted += 1;
        transitions.set_frozen(f64::INFINITY);
        let mut core = std::mem::take(&mut self.core);
        let result = core.begin(
            &mut Host {
                scene: self,
                police,
                player,
                traffic,
                motion,
                environment,
                progress,
                epoch,
                step,
                transitions,
                random,
            },
            Some(person),
            car,
            tackled && car.is_none(),
        );
        self.core = core;
        result
    }
    #[allow(clippy::too_many_arguments)]
    pub fn step<E: Environment, T: Transitions>(
        &mut self,
        police: &mut State,
        player: &mut player::Bodies<'_>,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
        environment: &E,
        progress: &mut Progress,
        epoch: u64,
        dt: f64,
        transitions: &mut T,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        let mut core = std::mem::take(&mut self.core);
        let result = core.update(
            &mut Host {
                scene: self,
                police,
                player,
                traffic,
                motion,
                environment,
                progress,
                epoch,
                step: None,
                transitions,
                random,
            },
            dt,
        );
        self.core = core;
        result
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Borrow the same real arrival World/Crowd/Traffic/graph/RNG owners"
    )]
    #[cfg(target_arch="wasm32")]
    pub fn arrive(
        &mut self,
        police: &mut State,
        game: &mut sop_core::play::Game,
        nav: &Navigation,
        coverage: &Coverage,
        ground: &impl Ground,
        crowd: &mut NativeCrowd,
        traffic: &mut NativeTraffic,
        random: &mut dyn FnMut() -> f64,
        release:&mut dyn FnMut(&mut NativeTraffic,&State)->anyhow::Result<usize>,
    ) -> anyhow::Result<bool> {
        self.arrive_with_services(police,game,nav,coverage,ground,crowd,traffic,random,None,&mut |traffic,police,_|{
            let n=release(traffic,police)?;
            police.reset_for_arrival()?;
            Ok(n)
        })
    }
    #[allow(clippy::too_many_arguments)]
    pub fn arrive_with_services(
        &mut self,
        police: &mut State,
        game: &mut sop_core::play::Game,
        nav: &Navigation,
        coverage: &Coverage,
        ground: &impl Ground,
        crowd: &mut NativeCrowd,
        traffic: &mut NativeTraffic,
        random: &mut dyn FnMut() -> f64,
        district: Option<&dyn crate::native_onfoot_arrival::District>,
        release:&mut dyn FnMut(&mut NativeTraffic,&mut State,&mut sop_core::play::Game)->anyhow::Result<usize>,
    ) -> anyhow::Result<bool> {
        let Some(at) = &mut self.arrival else {
            return Ok(false);
        };
        let ready = crate::native_onfoot_arrival::step_with_density(
            at,
            &mut self.hold,
            &self.footfall,
            district,
            &self.index,
            game,
            nav,
            coverage,
            ground,
            crowd,
            traffic,
            random,
            &mut |traffic,game|release(traffic, police, game),
        )?;
        if ready {
            self.arrival = None;
        }
        Ok(ready)
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"active":self.active(),"phase":self.core.phase(),"elapsed":self.core.elapsed(),"dark":self.core.dark(),"fault":self.fault().map(|e|format!("{e:?}")),"visible":self.visible,"fade":self.fade,"busted":self.busted,"last_jump":self.last_jump,"kept":self.kept.as_ref().map(|k|format!("{:?}",k.key())),"arrival":self.arrival.as_ref().map(|a|serde_json::json!({"target":a.target,"began":a.began,"placed":a.placed,"crowd":a.crowd,"traffic_released":a.traffic_released})),"hold":self.hold,"cell":self.cell})
    }
}
fn player_error(_: player::Error) -> NetworkError {
    NetworkError::Invalid("actual arrest player transition")
}
struct Host<'a, 'b, F:Density, E: Environment, T: Transitions, R: FnMut() -> f64> {
    scene: &'a mut Scene<F>,
    police: &'a mut State,
    player: &'a mut player::Bodies<'b>,
    traffic: &'a mut NativeTraffic,
    motion: &'a mut NativeMotion,
    environment: &'a E,
    progress: &'a mut Progress,
    epoch: u64,
    step: Option<player::ScriptReturn>,
    transitions: &'a mut T,
    random: &'a mut R,
}
impl<F:Density,E: Environment, T: Transitions, R: FnMut() -> f64> Host<'_, '_, F, E, T, R> {
    fn car(&self, key: Key) -> Result<&Car, NetworkError> {
        self.player
            .body(key)
            .map(|b| b.car)
            .or_else(|| match key {
                Key::City(id) => self
                    .police
                    .vehicle(id)
                    .or_else(|| self.motion.vehicle(id))
                    .or_else(|| self.traffic.vehicle(id))
                    .map(|v| &v.car),
                _ => None,
            })
            .ok_or(NetworkError::Invalid("arrest actual body key"))
    }
    fn car_mut(&mut self, key: Key) -> Result<&mut Car, NetworkError> {
        if self.player.body(key).is_some() {
            return self
                .player
                .car_mut(key)
                .ok_or(NetworkError::Invalid("arrest player body"));
        }
        let Key::City(id) = key else {
            return Err(NetworkError::Invalid("arrest absent original"));
        };
        let body = if self.police.vehicle(id).is_some() {
            self.police.vehicle_mut(id)
        } else if self.motion.vehicle(id).is_some() {
            self.motion.vehicle_mut(id)
        } else {
            self.traffic.vehicle_mut(id)
        };
        body.map(|v| &mut v.car)
            .ok_or(NetworkError::Invalid("arrest stale city body"))
    }
}
impl<F:Density,E: Environment, T: Transitions, R: FnMut() -> f64> arrest::Host for Host<'_, '_, F, E, T, R> {
    type Car = Key;
    type Person = CityActorId;
    fn walker(&self) -> &Walker {
        &self.player.game().walker
    }
    fn walker_mut(&mut self) -> &mut Walker {
        &mut self.player.game_mut().walker
    }
    fn officer(&self, id: CityActorId) -> Result<&Actor, NetworkError> {
        self.police
            .officers
            .iter()
            .find(|o| o.id() == id)
            .map(|o| &o.actor)
            .ok_or(NetworkError::Invalid("arrest officer identity"))
    }
    fn officer_mut(&mut self, id: CityActorId) -> Result<&mut Actor, NetworkError> {
        self.police
            .officers
            .iter_mut()
            .find(|o| o.id() == id)
            .map(|o| &mut o.actor)
            .ok_or(NetworkError::Invalid("arrest officer identity"))
    }
    fn officer_car(&self, id: CityActorId) -> Result<Key, NetworkError> {
        self.police
            .officers
            .iter()
            .find(|o| o.id() == id)
            .map(|o| Key::City(o.car))
            .ok_or(NetworkError::Invalid("arrest officer car"))
    }
    fn body(&self, key: Key) -> Result<Body, NetworkError> {
        Body::from_car(self.car(key)?)
    }
    fn doors(&self, key: Key) -> Result<&[Door], NetworkError> {
        Ok(&self.car(key)?.interaction_geometry.doors)
    }
    fn blocked(&self, point: Point) -> Result<bool, NetworkError> {
        blocked(self.environment.world(), point)
    }
    fn open(&mut self, key: Key, door: u8, on: bool) -> Result<(), NetworkError> {
        let car = self.car_mut(key)?;
        if !car.interaction_geometry.doors.iter().any(|d| d.n == door) {
            return Err(NetworkError::Invalid("arrest actual door"));
        }
        car.open_door(door, on);
        Ok(())
    }
    fn with_car_walker<V>(
        &mut self,
        key: Key,
        f: impl FnOnce(&Car, &mut Walker) -> V,
    ) -> Result<V, NetworkError> {
        if self.player.body(key).is_some() {
            return self
                .player
                .arrest_with_car_walker(key, f)
                .map_err(player_error);
        }
        let Key::City(id) = key else {
            return Err(NetworkError::Invalid("arrest script car"));
        };
        let car = self
            .police
            .vehicle(id)
            .or_else(|| self.motion.vehicle(id))
            .or_else(|| self.traffic.vehicle(id))
            .ok_or(NetworkError::Invalid("arrest script car lease"))?;
        Ok(f(&car.car, &mut self.player.game_mut().walker))
    }
    fn leave(&mut self, key: Key, at: Option<Point>) -> Result<(), NetworkError> {
        if !self.player.game().driving || self.player.controlled_key() != key {
            return Err(NetworkError::Invalid("arrest leave actual current body"));
        }
        let receipt = self
            .player
            .arrest_leave(
                self.motion,
                self.environment.world(),
                at,
                self.step.as_mut(),
            )
            .map_err(player_error)?;
        self.transitions.left(
            receipt,
            self.player.game_mut(),
            self.motion,
            self.progress,
            self.random,
            self.police,
        )
    }
    fn hold(&mut self, on: bool) -> Result<(), NetworkError> {
        self.police.arresting = on;
        Ok(())
    }
    fn fade(&mut self, on: bool) -> Result<(), NetworkError> {
        self.scene.fade = on;
        Ok(())
    }
    fn visible(&mut self, on: bool) -> Result<(), NetworkError> {
        self.scene.visible = on;
        Ok(())
    }
    fn taken(&mut self) -> Result<(), NetworkError> {
        if self.scene.retired.is_some() {
            return Err(NetworkError::Invalid("unconsumed arrest retirement"));
        }
        // Source chooses from CURRENT stars before leave/forgive. An actual
        // out-of-map cell remains absent, including both cells in Ujezd.
        let cell=if self.police.full_source(){source_cell(&self.scene.index,self.police.wanted.stars())?}else{self.scene.cell};
        self.player
            .arrest_cancel(self.motion, None)
            .map_err(player_error)?;
        if self.player.game().driving {
            let key = self.player.controlled_key();
            self.leave(key, None)?;
        }
        let proof = self
            .player
            .arrest_take(self.epoch, self.motion, &mut self.scene.kept)
            .map_err(player_error)?;
        if !matches!(proof, Retired::None) {
            self.scene.retired = Some(proof);
            self.transitions
                .retired(&mut self.scene.retired, self.police)?;
        }
        self.scene.cell=cell;
        self.police.wanted.forgive();
        let seconds = (3. + sample(self.random)? * 5.) * 3600.;
        self.progress.clock.advance(seconds);
        self.scene.last_jump = Some(seconds);
        if let Some(target) = self.scene.cell {
            let game = self.player.game_mut();
            game.walker.end_flight();
            game.walker_support.invalidate_teleport_position();
            [game.walker.x, game.walker.y] = target;
            game.walker.vx = 0.;
            game.walker.vy = 0.;
            let mut arrival = Arrival::new(target);
            arrival.began = true;
            self.scene.arrival = Some(arrival);
        }
        Ok(())
    }
    fn done(&mut self) -> Result<(), NetworkError> {
        self.transitions.set_frozen(0.3);
        Ok(())
    }
}
