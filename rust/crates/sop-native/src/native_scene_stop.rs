//! Explicit same-owner vehicle stop for Original reset. No new mover/clock.
//! Old ExternalMotion is historical until a genuine new Scene readback replaces it.
use crate::*;
use sop_core::{
    city_identity::{CityActorId, CityIds},
    driving::StoppedExternal,
    network::GraphMemory,
    traffic::CityVehicle,
};
#[cfg(feature = "rapier-physics")]
use std::mem::size_of;
use std::sync::{Arc, Weak};
struct Entry {
    id: CityActorId,
    proof: Option<StoppedExternal>,
}
pub(super) struct Plan {
    old: u32,
    next: u32,
    ids: CityIds,
    map: Weak<sop_world::MapIndex>,
    entries: Vec<Entry>,
    parking: Option<native_parking_registry::EpochStop>,
    _memory: GraphMemory,
}
#[derive(Default)]
pub(super) struct State {
    prepared: Option<Box<Plan>>,
    picture: Option<Box<Plan>>,
    pub pending_reset: bool,
    wait:Option<(&'static str,Option<CityActorId>)>,
}
impl State {
    pub fn holds_picture(&self) -> bool {
        self.picture.is_some()
    }
    pub fn picture_held(
        &self,
        epoch: u32,
        ids: Option<&CityIds>,
        map: Option<&Arc<sop_world::MapIndex>>,
    ) -> Result<bool> {
        let Some(p) = &self.picture else {
            return Ok(false);
        };
        anyhow::ensure!(
            p.next == epoch
                && ids.is_some_and(|ids| ids.same_pool(&p.ids))
                && map.is_some_and(|m| p.map.ptr_eq(&Arc::downgrade(m))),
            "stopped vehicle picture actual namespace/map/epoch"
        );
        Ok(true)
    }
    pub fn discard_prepared(&mut self) {
        self.prepared = None;
    }
    pub fn clear(&mut self) {
        self.prepared = None;
        self.picture = None;
        self.pending_reset = false;
        self.wait=None;
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"pending_reset":self.pending_reset,"wait":self.wait.map(|(reason,actor)|serde_json::json!({"reason":reason,"actor":actor})),"prepared":self.prepared.is_some(),"picture":self.picture.as_ref().map(|p|serde_json::json!({"old_epoch":p.old,"epoch":p.next,"cars":p.entries.len(),"credit":p._memory.bytes()}))})
    }
}
fn apply(v: &mut CityVehicle, p: &mut Plan) -> Result<()> {
    let at = p
        .entries
        .binary_search_by_key(&v.id().encoded(), |e| e.id.encoded())
        .map_err(|_| anyhow::anyhow!("stopped actual car preparation absent"))?;
    v.car.apply_external_stop(
        p.entries[at].proof.take(),
        Some(v.id()),
        u64::from(p.old),
        u64::from(p.next),
    )?;
    Ok(())
}
impl App {
    #[cfg(feature = "rapier-physics")]
    fn visit_scene_stop_cars(
        &self,
        visit: &mut impl FnMut(&CityVehicle, bool) -> Result<()>,
    ) -> Result<()> {
        if let Some(t) = &self.city_traffic {
            for a in t.agents() {
                visit(a.vehicle(), false)?;
            }
        }
        if let Some((m, _)) = &self.city_motion {
            for v in m.loose() {
                visit(v.vehicle(), false)?;
            }
        }
        if let Some(p) = &self.police.owner {
            for c in p.cars() {
                visit(&c.vehicle, false)?;
            }
            for v in &p.retired_logical {
                if let native_player_vehicle::Retired::City(v) = v {
                    visit(v.vehicle(), true)?;
                }
            }
        }
        if let Some(m) = &self.medical.owner {
            for r in m.rigs() {
                visit(&r.vehicle, false)?;
            }
        }
        if let Some(f) = &self.fire.owner {
            for r in f.rigs() {
                visit(&r.vehicle, false)?;
            }
        }
        if let Some(s) = &self.fire.sources {
            for v in s.retired() {
                visit(v, true)?;
            }
        }
        Ok(())
    }
    #[cfg(feature = "rapier-physics")]
    pub(super) fn prepare_scene_stop(&mut self) -> Result<bool> {
        match self.prepare_scene_stop_inner() {
            Err(e)
                if e.downcast_ref::<sop_core::network::NetworkError>()
                    .is_some_and(|e| matches!(e, sop_core::network::NetworkError::Limit(_))) =>
            {
                self.scene_stop.prepared = None;
                let reason=match e.downcast_ref::<sop_core::network::NetworkError>(){Some(sop_core::network::NetworkError::Limit(reason))=>*reason,_=>"stop preparation credit"};
                self.scene_stop.wait=Some((reason,None));
                Ok(false)
            }
            other => other,
        }
    }
    #[cfg(feature = "rapier-physics")]
    fn prepare_scene_stop_inner(&mut self) -> Result<bool> {
        self.scene_stop.prepared = None;
        self.scene_stop.wait=None;
        anyhow::ensure!(
            self.player_vehicle.city_id().is_none(),
            "controlled vehicle must return through its owner"
        );
        anyhow::ensure!(
            self.source_hatch
                .as_ref()
                .is_none_or(|s| s.owns(self.scene_epoch, s.id())),
            "stopped Source Hatch picture epoch"
        );
        if !self.options.rapier_r2 {
            return Ok(true);
        }
        macro_rules! hold_if{($held:expr,$reason:literal)=>{if $held{self.scene_stop.wait=Some(($reason,None));return Ok(false);}};}
        hold_if!(self.scene_stop.picture.is_some(),"accepted stopped picture");
        hold_if!(self.city_continuation.is_some(),"Source city continuation");
        hold_if!(self.contact_prefix.is_some(),"Source contacts prefix");
        hold_if!(self.r2_prefix.is_some(),"R2 retained pre-step credit");
        hold_if!(self.player_air.active()||self.player_air.pending(),"player aircraft active/preparing");
        hold_if!(self.police.active(),"player police transition");
        hold_if!(self.medical.pending(),"medical Source continuation");
        hold_if!(self.refuse.pending(),"refuse Source continuation");
        hold_if!(self.fire.credit.is_some()||self.fire.cannon_credit.is_some()||self.fire.birth.pending(),"fire Source continuation/birth");
        hold_if!(self.police.owner.as_ref().is_some_and(|p|p.air_pending()),"police aircraft continuation");
        hold_if!(self.medical.owner.as_ref().is_some_and(|m|!m.can_rebind_physics()),"medical physical borrower");
        hold_if!(self.fire.owner.as_ref().is_some_and(|f|!f.can_rebind_physics()),"fire physical borrower");
        hold_if!(self.traffic_take.active(),"ordinary driver transition");
        let has_city = self
            .city_traffic
            .as_ref()
            .is_some_and(|t| !t.agents().is_empty())
            || self
                .city_motion
                .as_ref()
                .is_some_and(|(m, _)| !m.loose().is_empty())
            || self.parking.live.is_some()
            || self
                .fire
                .sources
                .as_ref()
                .is_some_and(|s| !s.retired().is_empty())
            || self
                .police
                .owner
                .as_ref()
                .is_some_and(|p| !p.cars().is_empty())
            || self
                .medical
                .owner
                .as_ref()
                .is_some_and(|m| !m.rigs().is_empty())
            || self
                .fire
                .owner
                .as_ref()
                .is_some_and(|f| !f.rigs().is_empty());
        if !has_city {
            return Ok(true);
        }
        let old = self.scene_epoch;
        let next = old
            .checked_add(1)
            .context("stopped Scene epoch exhausted")?;
        anyhow::ensure!(
            self.street_lamps
                .vehicles
                .can_rebind_accepted_shades(old, next),
            "stopped accepted shade scope"
        );
        if let (Some(gpu), Some(stream)) = (&self.gpu, &self.streaming) {
            gpu.renderer
                .can_rebind_car_shade(stream.index(), old, next)?;
        }
        if let Some(stream)=&self.streaming&&let Some(fx)=&stream.light_fx {
            anyhow::ensure!(fx.paid_by(&stream.cache),"stopped LightFx paid owner");
            anyhow::ensure!(fx.can_rebind(stream.index(),old,next),"stopped accepted LightFx scope");
        }
        if !self.physics.external_stop_epoch_ready(u64::from(old))? {
            self.scene_stop.wait=Some(("Scene actual external stop frame",None));return Ok(false);
        }
        if let Some((m, bridge)) = &self.city_motion {
            if bridge.parked_picture_room(0, 0).is_err() {
                self.scene_stop.wait=Some(("Motion Bridge accepted picture",None));return Ok(false);
            }
            if m.frame_pending() {
                self.scene_stop.wait=Some(("Motion frame borrower",None));return Ok(false);
            }
        }
        if self
            .fire
            .sources
            .as_ref()
            .is_some_and(|s| s.pending_damage().next().is_some())
        {
            self.scene_stop.wait=Some(("retained fire damage effects",None));return Ok(false);
        }
        let ids = self
            .city_ids
            .as_ref()
            .context("stopped actual City namespace")?
            .clone();
        let parked = ids.parked_pool();
        let budget = ids.graph_budget();
        if self
            .police
            .owner
            .as_ref()
            .is_some_and(|p| !p.can_rebind_source_epoch(old, next))
        {
            self.scene_stop.wait=Some(("police Source epoch borrowers",None));return Ok(false);
        }
        let mut count = 0;
        let mut ready = true;
        let mut actor_wait=None;
        self.visit_scene_stop_cars(&mut |v, retired| {
            anyhow::ensure!(
                v.has_city_owner(&ids) || parked.as_ref().is_some_and(|p| v.has_city_owner(p)),
                "stopped actual car issuer/pool"
            );
            v.car
                .external_stop_preflight(Some(v.id()), u64::from(old), u64::from(next))?;
            if self.parking.live.as_ref().is_some_and(|r| r.linked(v.id()))
                && self.city_motion.as_ref().is_some_and(|(m, _)| {
                    m.vehicle(v.id()).is_some() && m.parked_handback_ready(v.id()).is_err()
                })
            {
                ready = false;actor_wait.get_or_insert(("parked handback borrower",Some(v.id())));
            }
            if v.car.door.is_some_and(|d| d.into_iter().any(|a| a != 0.)) {
                ready = false;actor_wait.get_or_insert(("actual car open doors",Some(v.id())));
            }
            if !retired
                && !self
                    .physics
                    .external_car_stop_ready(u64::from(old), Some(v.id()), &v.car)?
            {
                ready = false;actor_wait.get_or_insert(("actual car Scene stop readback",Some(v.id())));
            }
            count += 1;
            Ok(())
        })?;
        if let Some(reg) = &self.parking.live {
            reg.visit_logical_stop(old, next, &mut |_, _| {
                count += 1;
                Ok(())
            })?;
        }
        if !ready {
            self.scene_stop.wait=actor_wait;return Ok(false);
        }
        let memory = budget.reserve_memory(
            size_of::<Plan>()
                + size_of::<State>()
                + count * size_of::<Entry>()
                + 4 * size_of::<usize>(),
        )?;
        let mut entries = Vec::new();
        entries.try_reserve_exact(count)?;
        self.visit_scene_stop_cars(&mut |v, retired| {
            let reference = if retired {
                None
            } else {
                self.physics
                    .external_car_stop_reference(u64::from(old), Some(v.id()), &v.car)?
            };
            entries.push(Entry {
                id: v.id(),
                proof: v.car.prepare_external_stop(
                    &budget,
                    Some(v.id()),
                    u64::from(old),
                    u64::from(next),
                    reference,
                )?,
            });
            Ok(())
        })?;
        if let Some(reg) = &self.parking.live {
            reg.visit_logical_stop(old, next, &mut |id, car| {
                entries.push(Entry {
                    id,
                    proof: car.prepare_external_stop(
                        &budget,
                        Some(id),
                        u64::from(old),
                        u64::from(next),
                        None,
                    )?,
                });
                Ok(())
            })?;
        }
        entries.sort_unstable_by_key(|e| e.id.encoded());
        anyhow::ensure!(
            entries.windows(2).all(|p| p[0].id != p[1].id),
            "duplicate stopped actual car owner"
        );
        let parking = if let Some(reg) = &self.parking.live {
            let stream = self
                .streaming
                .as_ref()
                .context("stopped parking actual Cache")?;
            let mvp = self
                .mvp
                .as_ref()
                .context("stopped parking actual ground owner")?;
            let world = GroundView::new(&mvp.world, Some(stream));
            match reg.prepare_epoch_stop(
                stream.index(),
                &stream.cache,
                &self
                    .city_motion
                    .as_ref()
                    .context("stopped parking Motion")?
                    .0,
                &world,
                next,
            )? {
                Some(p) => Some(p),
                None => {self.scene_stop.wait=Some(("parked epoch support/import preparation",None));return Ok(false);},
            }
        } else {
            None
        };
        let map = self
            .streaming
            .as_ref()
            .map(|s| s.index())
            .or_else(|| self.mvp.as_ref().map(|m| &m.world.index))
            .context("stopped actual map")?;
        self.scene_stop.prepared = Some(Box::new(Plan {
            old,
            next,
            ids,
            map: Arc::downgrade(map),
            entries,
            parking,
            _memory: memory,
        }));
        Ok(true)
    }
    #[cfg(not(feature = "rapier-physics"))]
    pub(super) fn prepare_scene_stop(&mut self) -> Result<bool> {
        anyhow::ensure!(
            self.player_vehicle.city_id().is_none(),
            "controlled vehicle must return through its owner"
        );
        anyhow::ensure!(
            self.source_hatch
                .as_ref()
                .is_none_or(|s| s.owns(self.scene_epoch, s.id())),
            "stopped Source Hatch picture epoch"
        );
        Ok(true)
    }
    pub(super) fn commit_scene_stop(&mut self) -> Result<()> {
        let next = self
            .scene_epoch
            .checked_add(1)
            .context("stopped Scene epoch exhausted")?;
        match (&self.missions, &mut self.mission_progress) {
            (Some(runtime), Some(progress)) => {
                runtime
                    .preflight_rebind_after_stop(u64::from(self.scene_epoch), u64::from(next))?;
                let _checked = progress.prepare_rebind(runtime)?;
            }
            (None, None) => {}
            _ => anyhow::bail!("stopped mission owner/projection mismatch"),
        }
        let Some(mut p) = self.scene_stop.prepared.take() else {
            // Without city cars only the shade under the player's own remains, of the old scene.
            if let Some(gpu) = &self.gpu {
                gpu.renderer.clear_car_shade();
            }
            return Ok(());
        };
        anyhow::ensure!(
            p.old == self.scene_epoch
                && self
                    .city_ids
                    .as_ref()
                    .is_some_and(|ids| ids.same_pool(&p.ids)),
            "stopped exact scene commit"
        );
        if let Some(t) = &mut self.city_traffic {
            for v in t.vehicles_mut() {
                apply(v, &mut p)?;
            }
        }
        if let Some((m, _)) = &mut self.city_motion {
            for v in m.vehicles_mut() {
                if !self.parking.live.as_ref().is_some_and(|r| r.linked(v.id())) {
                    apply(v, &mut p)?;
                }
            }
        }
        if let Some(c) = &mut self.police.owner {
            for c in c.cars_mut() {
                apply(&mut c.vehicle, &mut p)?;
            }
            for v in &mut c.retired_logical {
                if let native_player_vehicle::Retired::City(v) = v {
                    apply(v.vehicle_mut(), &mut p)?;
                }
            }
            c.rebind_source_epoch(p.old, p.next)?;
        }
        if let Some(m) = &mut self.medical.owner {
            for r in m.rigs_mut() {
                apply(&mut r.vehicle, &mut p)?;
            }
        }
        if let Some(f) = &mut self.fire.owner {
            for r in f.rigs_mut() {
                apply(&mut r.vehicle, &mut p)?;
            }
        }
        if let Some(s) = &mut self.fire.sources {
            for v in s.retired_mut() {
                apply(v, &mut p)?;
            }
        }
        if let Some(stop) = p.parking.take() {
            if let (Some(r), Some(t)) = (&self.parking.live, &mut self.city_traffic) {
                for e in &p.entries {
                    if r.linked(e.id) {
                        t.forget_parked_active_snapshot(e.id);
                    }
                }
            }
            let r = self.parking.live.as_mut().unwrap();
            let (m, bridge) = self.city_motion.as_mut().unwrap();
            for e in &p.entries {
                if r.linked(e.id) && m.vehicle(e.id).is_some() {
                    bridge
                        .handback_parked_picture(m, e.id)
                        .map_err(|e| anyhow::anyhow!("stopped actual parked picture: {e:?}"))?;
                }
            }
            r.apply_epoch_stop(stop, m, |id| {
                p.entries
                    .binary_search_by_key(&id.encoded(), |e| e.id.encoded())
                    .ok()
                    .and_then(|i| p.entries[i].proof.take())
            })?;
            let stream = self.streaming.as_ref().unwrap();
            self.city_traffic.as_mut().unwrap().install_parked_sources(
                &stream.cache,
                stream.index(),
                p.next,
                r.banks(),
            )?;
        }
        self.street_lamps
            .vehicles
            .rebind_accepted_shades(p.old, p.next)?;
        if let (Some(gpu), Some(stream)) = (&self.gpu, &self.streaming) {
            gpu.renderer
                .rebind_car_shade(stream.index(), p.old, p.next)?;
        }
        if let Some(stream)=self.streaming.as_mut() {
            let map=Arc::clone(stream.index());
            if let Some(fx)=&mut stream.light_fx { fx.rebind(&map,p.old,p.next)?; }
        }
        self.parking.cancel_candidate(self.streaming.as_mut());
        self.scene_stop.picture = Some(p);
        Ok(())
    }
    pub(super) fn reset_game_when_ready(&mut self) -> Result<bool> {
        anyhow::ensure!(
            !self.tram_service.active()
                && !self.bus_service.active()
                && !self.funicular.active()
                && !self.ferries.active()
                && !self.boats.active()
                && !self.metro_trip.active(),
            "Leave the vehicle before resetting"
        );
        anyhow::ensure!(
            self.player_vehicle.current_present(),
            "no current vehicle is available to reset"
        );
        if !self.prepare_scene_stop()? {
            self.scene_stop.pending_reset = true;
            return Ok(false);
        }
        if self.police.active() {
            self.scene_stop.wait=Some(("player police transition",None));
            self.scene_stop.pending_reset = true;
            return Ok(false);
        }
        self.stop_missions_for_scene()?;
        self.reset_refuse_policy()?;
        self.commit_scene_stop()?;
        let previous_lamp_point=native_street_lamps::player_point(&self.game);
        self.game.reset();
        self.reset_car_presentation(previous_lamp_point)?;
        self.scene_stop.pending_reset = false;
        self.scene_stop.wait=None;
        Ok(true)
    }
    pub(super) fn finish_stopped_picture(&mut self) -> Result<()> {
        if self.scene_stop.picture.is_none() {
            return Ok(());
        }
        #[cfg(feature = "rapier-physics")]
        if self.options.rapier_r2 {
            let (epoch, seq) = match self.physics.r2_contacts_stamp() {
                Ok(s) => s,
                Err(_) => return Ok(()),
            };
            if epoch != u64::from(self.scene_epoch)
                || seq == 0
                || !self.physics.r2_acknowledged(epoch)?
                || self.city_continuation.is_some()
            {
                return Ok(());
            }
            let mut pending = false;
            self.visit_scene_stop_cars(&mut |v, retired| {
                if !retired {
                    pending |= v.car.requires_external_import();
                }
                Ok(())
            })?;
            if pending {
                return Ok(());
            }
        }
        self.scene_stop.picture = None;
        Ok(())
    }
}
