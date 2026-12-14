//! Linear ordinary Traffic takeover cursor shared by existing hosts.
//! Reserves and publishes the same Source driver and full-ID authority once.
use crate::native_crowd;
use anyhow::{Context, Result, ensure};
use sop_core::{
    city_identity::CityActorId,
    network::{GraphBudget, GraphMemory},
};
pub(crate) enum Authority {
    Ordinary(sop_core::traffic::OrdinaryDriver),
    #[cfg(target_arch="wasm32")]
    Bus(sop_core::traffic::BusDriver),
}
pub(crate) struct Pending {
    pub(crate) epoch: u32,
    pub(crate) id: CityActorId,
    pub(crate) authority: Option<Authority>,
    pub(crate) driver: native_crowd::Driver,
    pub(crate) cursor: Option<sop_core::crowd::SpawnAtCursor>,
    pub(crate) region: Option<[[f64; 2]; 2]>,
    pub(crate) exit: Option<native_crowd::DriverExit>,
    pub(crate) anchor: Option<[f64; 3]>,
    pub(crate) cancel: bool,
    pub(crate) _memory: GraphMemory,
}
#[derive(Default)]
pub(crate) struct State {
    pub(crate) pending: Option<Box<Pending>>,
    pub(crate) last_car: Option<CityActorId>,
    pub(crate) last_driver: Option<CityActorId>,
    pub(crate) takeovers: u64,
    pub(crate) evictions: u64,
    pub(crate) cancellations: u64,
}
impl State {
    pub(crate) fn active(&self) -> bool {
        self.pending.is_some()
    }
    pub(crate) fn preparing(&self) -> bool {
        self.pending.as_ref().is_some_and(|p| p.anchor.is_some())
    }
    pub(crate) fn request_cancel(&mut self) {
        if let Some(p) = &mut self.pending {
            p.cancel = true;
        }
    }
    pub(crate) fn cancelling(&self) -> bool {
        self.pending.as_ref().is_some_and(|p| p.cancel)
    }
    pub(crate) fn support_region(&self) -> Option<[[f64; 2]; 2]> {
        self.pending.as_ref().and_then(|p| p.region)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn driver(&mut self) -> Option<&mut native_crowd::Driver> {
        self.pending.as_mut().map(|p| &mut p.driver)
    }
    pub(crate) fn reserve(budget: &GraphBudget) -> Result<GraphMemory> {
        Ok(budget.reserve_memory(Self::reservation_bytes())?)
    }
    pub(crate) const fn reservation_bytes() -> usize {
        std::mem::size_of::<Self>()
            + std::mem::size_of::<Pending>()
            + 2 * std::mem::size_of::<usize>()
    }
    pub(crate) fn status(&self) -> serde_json::Value {
        serde_json::json!({"record_capacity_bytes":Self::reservation_bytes(),"pending":self.pending.as_ref().map(|p|serde_json::json!({"epoch":p.epoch,"car":p.id,"support":p.region,"birth_started":p.anchor.is_some(),"cancel":p.cancel,"cursor_work":p.cursor.as_ref().map(|c|c.work()),"graph_bytes":p._memory.bytes()})),"last_car":self.last_car,"last_driver":self.last_driver,"takeovers":self.takeovers,"evictions":self.evictions,"cancellations":self.cancellations})
    }
}

impl State {
    #[allow(
        clippy::too_many_arguments,
        reason = "Borrowed existing Source driver preparation inputs; no new state or clock"
    )]
    pub(crate) fn prepare(
        &mut self,
        epoch: u32,
        player: &crate::native_player_vehicle::NativePlayerVehicle,
        game: &sop_core::play::Game,
        world: &impl sop_core::play::Ground,
        graph: &sop_core::network::WalkGraph,
        wardrobe: sop_core::crowd::Wardrobe,
        random: &mut impl FnMut() -> f64,
        ready: &mut impl FnMut(&sop_core::crowd::Person) -> bool,
        dt: f64,
        cancel: bool,
        crowd: &mut native_crowd::NativeCrowd,
    ) -> anyhow::Result<bool> {
        let p = self
            .pending
            .as_mut()
            .context("actual ordinary driver owner")?;
        ensure!(
            p.epoch == epoch && player.city_id() == Some(p.id),
            "ordinary eviction full owner changed"
        );
        p.cancel |= cancel;
        let pulled = if let Some(exit) = p.exit {
            Some(exit.pulled)
        } else if p.cancel {
            Some(false)
        } else {
            game.boarding.eviction_due(&game.car, &game.walker, dt)
        };
        let Some(pulled) = pulled else {
            return Ok(true);
        };
        let anchor = [game.car.x, game.car.y, game.car.h];
        if let Some(old) = p.anchor {
            ensure!(
                old == anchor,
                "ordinary Source exit pose changed during readiness hold"
            );
        } else {
            p.anchor = Some(anchor);
        }
        if p.exit.is_none() {
            let door = game
                .boarding
                .play
                .context("actual ordinary GetIn phase absent")?
                .door();
            match native_crowd::DriverExit::source_ready(&game.car, door, pulled, world, &game.walker, &game.walker_support)? {
                native_crowd::DriverPlacement::Ready(exit) => p.exit = Some(exit),
                native_crowd::DriverPlacement::Support(at) => {
                    p.region = Some([[at[0] - 8., at[1] - 8.], [at[0] + 8., at[1] + 8.]]);
                    return Ok(false);
                }
            }
        }
        #[cfg(target_arch="wasm32")]
        if matches!(p.authority,Some(Authority::Bus(_))){
            let prepared=crowd.prepare_bus_driver(&mut p.driver,p.exit.unwrap(),graph,world,wardrobe,random,ready)?;
            p.region=if prepared{None}else{p.driver.pending().map(|person|[[person.x-8.,person.y-8.],[person.x+8.,person.y+8.]])};
            return Ok(prepared);
        }
        #[cfg(not(target_arch="wasm32"))]
        if let Some(play) = game.boarding.play {
            p.driver.prepare_door(&game.car, play.door(), p.exit.unwrap());
        }
        crowd
            .prepare_ordinary_driver(
                &mut p.driver,
                &mut p.cursor,
                &mut p.region,
                p.exit.unwrap(),
                graph,
                world,
                wardrobe,
                random,
                ready,
            )
            .map_err(Into::into)
    }
    pub(crate) fn finish(
        &mut self,
        epoch: u32,
        player: &mut crate::native_player_vehicle::NativePlayerVehicle,
    ) -> anyhow::Result<()> {
        let p = self
            .pending
            .as_mut()
            .context("actual ordinary driver capability")?;
        ensure!(
            p.epoch == epoch && player.city_id() == Some(p.id),
            "ordinary release full owner changed"
        );
        let authority = p
            .authority
            .take()
            .context("ordinary driver already released")?;
        match authority{
            Authority::Ordinary(authority)=>if let Err(refused) = player.ordinary_driver_released(authority) {
                p.authority = Some(Authority::Ordinary(refused.driver));
                return Err(refused.error.into());
            },
            #[cfg(target_arch="wasm32")]
            Authority::Bus(authority)=>player.bus_driver_released(authority).map_err(|e|anyhow::anyhow!("same Bus driver release: {e:?}"))?,
        }
        self.evictions += 1;
        if p.cancel {
            self.cancellations += 1;
        }
        self.pending.take();
        Ok(())
    }
}
#[cfg(target_arch="wasm32")]
impl State{
    pub(crate) fn bus_driver_id(&self)->Option<CityActorId>{self.pending.as_ref().filter(|p|matches!(p.authority,Some(Authority::Bus(_)))).map(|p|p.id)}
    pub(crate) fn publish(&mut self,crowd:&mut native_crowd::NativeCrowd,world:&impl sop_core::play::Ground,random:&mut impl FnMut()->f64)->anyhow::Result<Option<(CityActorId,bool)>>{
        let Some(p)=self.pending.as_mut()else{return Ok(None)};
        Ok(Some(if matches!(p.authority,Some(Authority::Bus(_))){crowd.publish_bus_driver(&mut p.driver,world,random)?}else{crowd.publish_ordinary_driver(&mut p.driver,world,random)?}))
    }
}
