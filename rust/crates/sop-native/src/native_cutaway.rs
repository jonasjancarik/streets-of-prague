//! One accepted Source visual recipe; no terrain/level/physics authority.
use crate::App;
use anyhow::Result;
use sop_core::source_cutaway::{Observation, Picture};
use std::{
    mem::{align_of, size_of},
    sync::{Arc, Weak},
};

#[derive(Default)]
pub(super) struct State {
    map: Weak<sop_world::MapIndex>,
    epoch: u32,
    phase: Option<f64>,
    recipe: sop_core::source_cutaway::State,
}
// App recipe plus the actual new enum/bool fields and bounded padding in four
// retained UI/persistence snapshots. Existing text-row capacity is unchanged.
pub(super) const CPU_BYTES: usize = size_of::<State>()
    + 4 * (2 * size_of::<sop_core::source_cutaway::Mode>()
        + size_of::<bool>()
        + align_of::<sop_app::settings::Snapshot>());
impl App {
    pub(super) fn refresh_cutaway(&mut self) -> Result<()> {
        if !self.options.stream || !self.options.source_atmosphere {
            return Ok(());
        }
        self.cutaway
            .recipe
            .advance(None, self.audio_preferences.tunnel_view(), 0.);
        let Some(stream) = self.streaming.as_ref() else {
            return Ok(());
        };
        let index = stream.index();
        if self
            .mvp
            .as_ref()
            .is_none_or(|m| !Arc::ptr_eq(&m.world.index, index))
        {
            self.cutaway
                .recipe
                .advance(None, self.audio_preferences.tunnel_view(), 0.);
            return Ok(());
        }
        if self.cutaway.epoch != self.scene_epoch
            || self
                .cutaway
                .map
                .upgrade()
                .is_none_or(|old| !Arc::ptr_eq(&old, index))
        {
            self.cutaway = State {
                map: Arc::downgrade(index),
                epoch: self.scene_epoch,
                ..Default::default()
            };
        }
        self.cutaway
            .recipe
            .advance(None, self.audio_preferences.tunnel_view(), 0.);
        if self.light_picture_held()? {
            self.cutaway
                .recipe
                .advance(None, self.audio_preferences.tunnel_view(), 0.);
            return Ok(());
        }
        let phase = self.weather.borrow().time;
        anyhow::ensure!(
            phase.is_finite() && phase >= 0. && self.cutaway.phase.is_none_or(|old| phase >= old),
            "Source cutaway cosmetic phase invalid/regressed"
        );
        let dt = self.cutaway.phase.map_or(0., |old| (phase - old).max(0.));
        let observation = if let Some(frame) = self.metro_trip.frame()? {
            let floor = frame.rail.map_or(frame.ground - sop_core::metro_trip::DEPTH, |v| v.height);
            frame.rail.is_none_or(|v|v.deep).then_some(Observation {
                centre: [frame.picture.x, frame.picture.y],
                floor,
                depth: (frame.ground - floor).max(0.),
                covered: true,
                buried: true,
                metro_radius: Some(sop_core::metro_trip::HOLE),
            })
        } else {
            // main.ts has no tracked body while flying or watching an
            // approaching vehicle. The player centre is still px()/py().
            let air = self.player_air.current().map(|(_, a)| a.point);
            let (point, support) = if self.game.driving {
                ([self.game.car.x, self.game.car.y], &self.game.car_support)
            } else {
                (
                    [self.game.walker.x, self.game.walker.y],
                    &self.game.walker_support,
                )
            };
            let body = (air.is_none() && self.approaching().is_none()).then_some(support);
            stream.cutaway_observation(air.unwrap_or(point), body, air.is_some())?
        };
        self.cutaway
            .recipe
            .advance(observation, self.audio_preferences.tunnel_view(), dt);
        self.cutaway.phase = Some(phase);
        Ok(())
    }
    pub(super) fn inside_view(&self)->bool {
        self.render_life_size() || self.photo.picture().is_some_and(|p|p.detail() && p.height<3.)
    }
    pub(super) fn cut_through_deck(&self)->bool {
        self.cutaway.recipe.cut_through_deck()
    }
    pub(super) fn source_cutaway_picture(&self) -> Picture {
        self.cutaway
            .recipe
            // Source eyesFor returns an Eyes object in BOTH street cameras.
            // Metro remains an explicit exception in State::picture.
            .picture(self.inside_view())
    }
    pub(super) fn tunnels_available(&self) -> bool {
        self.options.stream
            && self.options.source_atmosphere
            && self
                .gpu
                .as_ref()
                .is_some_and(|g| g.renderer.land_use_ready() && g.renderer.native_windows_ready())
    }
    pub(super) fn cutaway_packet(
        &self,
        packet: sop_render::source_scene::SourceFramePacket,
    ) -> Result<sop_render::source_scene::SourceFramePacket> {
        if self.options.source_atmosphere {
            packet.with_cutaway(self.source_cutaway_picture())
        } else {
            Ok(packet)
        }
    }
    pub(super) fn cutaway_status(&self) -> serde_json::Value {
        serde_json::json!({"requested":self.options.stream&&self.options.source_atmosphere,"mode":self.audio_preferences.tunnel_view(),"pending":self.cutaway.recipe.pending(),"radius":self.cutaway.recipe.radius(),"picture":self.source_cutaway_picture(),"epoch":self.cutaway.epoch,"phase":self.cutaway.phase,"cpu_bytes":CPU_BYTES,"new_gpu_bytes":0,"new_queue_bytes":0,"physics_cut":false})
    }
}

impl crate::streaming::Streaming {
    pub(crate) fn cutaway_observation(
        &self,
        point: [f64; 2],
        support: Option<&sop_core::support::Support>,
        air: bool,
    ) -> Result<Option<Observation>> {
        use sop_core::play::Ground;
        let [x, y] = point;
        if !self.ready(x, y) {
            return Ok(None);
        }
        let passage = if air {
            false
        } else {
            match self.passage_at(x, y) {
                Ok(v) => v,
                Err(sop_world::sound_surface::Error::Missing(_)) => return Ok(None),
                Err(e) => return Err(anyhow::anyhow!("Source cutaway passage: {e:?}")),
            }
        };
        if let Some(support) = support {
            return Ok(Observation::tracked(self, point, support, passage, air));
        }
        let floor = sop_core::support::guess(self, x, y).1;
        Ok(floor.is_finite().then_some(Observation {
            centre: point,
            floor,
            depth: 0.,
            covered: passage,
            buried: false,
            metro_radius: None,
        }))
    }
}
