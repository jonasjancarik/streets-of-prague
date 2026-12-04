//! Source postprocessing adapter (src/main.ts POST.* producers) for the native
//! atmosphere profile. Reads the actual Game car/view, Sky.dark, weather wetness
//! and city traffic; the renderer owns pipelines, targets and resize/recovery.
//! No simulation state is mutated and no GPU resource is created here.
use crate::{App, Ground, GroundView, View};
use anyhow::{Context, Result, bail};
use sop_core::driving::Car;
use sop_render::{
    source_post::{NearestOthers, PostBox, PostOther, PostScene, PostSettings},
    source_scene::{SourceExtent, SourceFramePacket},
};

/// The typed settings/input contract agreed with the UI/accessibility owner.
/// Persisted preferences (motion blur) and tier selection are written by that
/// owner through these fields; the render path only reads `settings()`.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct PostState {
    /// One-run override (`--post on|off`, Source `?post=on|off`); None follows the tier.
    pub asked: Option<bool>,
    /// The graphics tier wants the glow (graphics.ts `post`: High/Ultra). The
    /// native atmosphere profile currently renders the High tier.
    pub tier_glow: bool,
    /// Settings "Motion blur when driving" (Source localStorage `motionBlur`).
    pub motion_blur_preference: bool,
    /// `--motion-blur off|full` (Source `?motionblur=off|full`) for one run.
    pub blur_asked_off: bool,
    pub blur_full: bool,
    /// Developer-panel tunes (ship at 1) and Custom ambient shading level.
    pub blur_strength: f64,
    pub vignette_strength: f64,
    pub ao_level: u8,
}
impl PostState {
    pub fn from_options(post: &str, motion_blur: &str) -> Result<Self> {
        let asked = match post {
            "tier" => None,
            "on" => Some(true),
            "off" => Some(false),
            other => bail!("unknown --post {other}"),
        };
        let (blur_asked_off, blur_full) = match motion_blur {
            "on" => (false, false),
            "off" => (true, false),
            "full" => (false, true),
            other => bail!("unknown --motion-blur {other}"),
        };
        Ok(Self {
            asked,
            tier_glow: true,
            motion_blur_preference: true,
            blur_asked_off,
            blur_full,
            blur_strength: 1.,
            vignette_strength: 1.,
            ao_level: 0,
        })
    }
    /// Source POST.glow / motionBlurOn() / motionBlurFull / tunes / aoLevel.
    pub fn settings(&self) -> PostSettings {
        PostSettings {
            glow: self.asked.unwrap_or(self.tier_glow),
            motion_blur: self.motion_blur_preference && !self.blur_asked_off,
            blur_full: self.blur_full,
            blur_strength: self.blur_strength,
            vignette_strength: self.vignette_strength,
            ao_level: self.ao_level,
        }
    }
}

fn post_box(ground: &GroundView<'_>, c: &Car) -> PostBox {
    let d = c.dimensions();
    // Source: world.heightAt(x, y) + H / 2.
    PostBox::from_map(c.x, c.y, ground.height(c.x, c.y), d.length, d.width, d.height, c.h)
}

impl App {
    /// Live frame: post only where the presented target owns its bloom chain.
    pub(super) fn post_packet(&self, packet: SourceFramePacket, extent: SourceExtent) -> Result<SourceFramePacket> {
        let target_ready = self
            .gpu
            .as_ref()
            .and_then(|g| g.source_target.as_ref())
            .is_some_and(|t| t.post_ready());
        self.post_packet_for(packet, extent, target_ready)
    }
    pub(super) fn post_packet_for(
        &self,
        packet: SourceFramePacket,
        extent: SourceExtent,
        target_ready: bool,
    ) -> Result<SourceFramePacket> {
        let settings = self.post.settings();
        let ready = target_ready && self.gpu.as_ref().is_some_and(|g| g.renderer.source_post_ready());
        if !self.options.source_atmosphere || !settings.on() || !ready {
            return Ok(packet);
        }
        let scene = self.post_scene(&settings)?;
        packet.with_post(settings, &scene, self.camera.context("post camera absent")?, extent)
    }
    /// Source main.ts camera section: POST.blur/car/box/going/others, then
    /// POST.night = sky.dark and POST.wet = weather.now.wet before drawing.
    /// Paused frames keep the same car state, so the held picture is unchanged.
    fn post_scene(&self, settings: &PostSettings) -> Result<PostScene> {
        let night = self.lighting_state.as_ref().map_or(0., |s| s.dark);
        let wet = self.progress.weather.conditions().wet;
        if !self.game.driving {
            return Ok(PostScene::still(night, wet));
        }
        let me = &self.game.car;
        let speed = me.speed();
        let blur = settings.blur_share(true, self.game.view != View::Overhead, speed);
        let mvp = self.mvp.as_ref().context("post ground owner absent")?;
        let ground = GroundView::new(&mvp.world, self.streaming.as_ref());
        let mut near = NearestOthers::default();
        if blur > 0.001
            && let Some(traffic) = &self.city_traffic
        {
            for agent in traffic.agents() {
                let c = &agent.vehicle().car;
                if std::ptr::eq(c, me) {
                    continue;
                }
                near.offer(c.x - me.x, c.y - me.y, c.vx, c.vy, || PostOther {
                    body: post_box(&ground, c),
                    going: [c.vx, 0., -c.vy],
                });
            }
        }
        Ok(PostScene::driving(night, wet, blur, post_box(&ground, me), speed, near.others()))
    }
    pub(super) fn post_status(&self) -> serde_json::Value {
        let gpu = self.gpu.as_ref();
        serde_json::json!({
            "state": self.post,
            "settings": self.post.settings(),
            "renderer": gpu.and_then(|g| g.renderer.source_post_status()),
            "target_ready": gpu.and_then(|g| g.source_target.as_ref()).map(|t| t.post_ready()),
            "target_bytes": gpu.and_then(|g| g.source_target.as_ref()).map(|t| t.post_texture_bytes()),
            "uniform_bytes": sop_render::source_post::buffer_bytes(),
        })
    }
}
