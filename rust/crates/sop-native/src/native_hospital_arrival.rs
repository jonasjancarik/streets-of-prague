//! Source comeRound uses the same teleportTo as Metro and custody. Keep
//! the one arrival cursor across asynchronous tile and crowd support holds.
use crate::{
    App, GroundView, native_loose_life,
    native_onfoot_arrival::{self, Arrival},
};
use anyhow::{Context, Result, ensure};
use sop_core::play::Ground;

#[derive(Default)]
pub(super) struct Hospital {
    pub arrival: Option<Arrival>,
    pub hold: Option<&'static str>,
    pub completed: u64,
    pub released: usize,
}

impl App {
    pub(super) fn hospital_prefix(&mut self, target: [f64; 2]) -> Result<()> {
        ensure!(
            self.hospital.arrival.is_none(),
            "duplicate hospital arrival"
        );
        let mut at = Arrival::new(target);
        if let Some(i) = &mut self.police.inspector {
            i.reset_for_teleport();
        }
        at.begin(&mut self.game)?;
        if self.city_crowd.is_some() && self.city_traffic.is_some() && self.city_motion.is_some() {
            self.hospital.arrival = Some(at);
            self.hospital.hold = Some("hospital destination coverage");
        }
        Ok(())
    }

    pub(super) fn hospital_population(&mut self) -> Result<()> {
        let stream = self.streaming.as_ref().context("hospital stream")?;
        let mvp = self.mvp.as_ref().context("hospital scene")?;
        let world = GroundView::new(&mvp.world, Some(stream));
        let at = self.hospital.arrival.as_mut().context("hospital arrival")?;
        if !crate::native_restore_readiness::teleport_ready(&stream.cache,&stream.coverage,at.target,&mut self.city_nearby)? {
            self.hospital.hold=Some("hospital destination tiles");
            return Ok(());
        }
        let field = self
            .source_crowd
            .field
            .as_ref()
            .or_else(|| self.metro_trip.prepared.as_ref().map(|p| &p.footfall));
        let Some(field) = field else {
            if let Some(error) = &self.source_crowd.error {
                anyhow::bail!("hospital Footfall: {error}");
            }
            self.hospital.hold = Some("hospital destination Footfall");
            return Ok(());
        };
        let crowd = self.city_crowd.as_mut().context("hospital crowd")?;
        let traffic = self.city_traffic.as_mut().context("hospital traffic")?;
        let (motion, _) = self.city_motion.as_mut().context("hospital body owner")?;
        if !native_onfoot_arrival::step_with_density(
            at,
            &mut self.hospital.hold,
            field,
            Some(stream),
            stream.index(),
            &mut self.game,
            &stream.navigation,
            &stream.coverage,
            &world,
            crowd,
            traffic,
            &mut || self.random.draw(),
            &mut |traffic, game| {
                let mut base = self.player_vehicle.bodies(game);
                native_loose_life::release_arrival(
                    traffic,
                    &mut self.fire,
                    self.police.owner.as_mut(),
                    &mut self.medical,
                    &mut self.refuse,
                    self.missions.as_ref(),
                    motion,
                    &mut base,
                )
            },
        )? {
            return Ok(());
        }
        if self.overhead_zoom.viewpoint(self.scene_epoch).is_some() {
            let w=&self.game.walker;
            let z=self.game.walker_support.view(&world).height(w.x,w.y);
            self.overhead_zoom.cut_centre(self.scene_epoch,[w.x,w.y],Some(z))?;
        }
        self.hospital.completed = self
            .hospital
            .completed
            .checked_add(1)
            .context("hospital completions")?;
        self.hospital.released = at.traffic_released;
        self.hospital.arrival = None;
        self.hospital.hold = None;
        self.finish_hospital();
        Ok(())
    }
    pub(super) fn finish_hospital(&mut self) {
        if let Some(target) = self.recovery.pending.take() {
            self.game.walker.h = target.exit_heading();
        }
        if let Some(paused) = self.audio_settings.close() {
            self.game.paused = paused;
        }
        if let Some(paused) = self.first_person_settings.close() {
            self.game.paused = paused;
        }
        self.game.camera.fresh = true;
        self.native_follow
            .reset()
            .expect("native camera lifetime available");
        self.eye_camera = Default::default();
        self.camera = None;
        self.sync_audio_state();
    }
}
