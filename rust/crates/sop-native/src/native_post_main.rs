//! Source postprocessing adapter (src/main.ts POST.* producers) for the native
//! atmosphere profile. Reads the actual Game car/view, Sky.dark, weather wetness
//! and every actual road car; the renderer owns pipelines, targets and
//! resize/recovery. No simulation state is mutated here; GPU resources are only
//! prepared by `set_post_state` when Custom ambient shading is newly asked for.
use crate::{App, GroundView};
use anyhow::{Context, Result, bail};
use sop_core::driving::Car;
use sop_render::{
    source_post::{NearestOthers, PostBox, PostOther, PostScene, PostSettings},
    source_scene::{ReadySourceTarget, SourceExtent, SourceFramePacket},
};

/// The typed settings/input contract agreed with the UI/accessibility owner.
/// Persisted preferences (motion blur, Custom ambient shading) and tier
/// selection are written by that owner through `App::set_post_state`; the
/// render path only reads `settings()`.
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
    /// Developer-panel tunes (ship at 1).
    pub blur_strength: f64,
    pub vignette_strength: f64,
    pub graduated:[f64;2],
    /// Graphics Custom "ambient shading" 0..3 (Source graphics.ts POST.aoValue,
    /// persisted by the UI owner; Source default 0).
    pub ao_level: u8,
    /// `--ao off|on|1|2|3|street` for one run. None follows `ao_level`.
    pub ao_asked: Option<u8>,
}
impl PostState {
    pub fn from_options(post: &str, motion_blur: &str, ao: &str) -> Result<Self> {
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
            vignette_strength: 4.,
            graduated:[0.;2],
            ao_level: 0,
            ao_asked: ao_option(ao)?,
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
            graduated:self.graduated,
            ao_level: self.ao_asked.unwrap_or(self.ao_level),
        }
    }
}
/// Source post.ts `?ao`: off -> 0, 1|2|3 as given, `on` (or bare) -> medium 2.
/// `tier` follows the Custom setting (Source: no query).
pub fn ao_option(ao: &str) -> Result<Option<u8>> {
    Ok(match ao {
        "tier" => None,
        "off" => Some(0),
        "on" => Some(2),
        "1" | "street" => Some(1),
        "2" => Some(2),
        "3" => Some(3),
        other => bail!("unknown --ao {other}"),
    })
}

// Keep the existing AO target resident across camera switches. A zero level
// skips the GTAO pass and selects the ordinary unshaded post pipeline.
fn view_ao(option: &str, level: u8, street: bool) -> u8 {
    if option == "street" && !street { 0 } else { level }
}

fn earlier_loose(scope: Option<&sop_core::city_identity::SourceLooseScope>, a: &Car, b: &Car) -> bool {
    let Some(scope) = scope else { return false };
    matches!((scope.position(a.source_loose()),scope.position(b.source_loose())),
        (Ok(Some(first)),Ok(Some(second))) if first < second)
}

fn post_box(ground: &GroundView<'_>, c: &Car) -> PostBox {
    let d = c.dimensions();
    // Source: world.heightAt(x, y) + H / 2.
    PostBox::from_map(c.x, c.y, sop_core::support::guess(ground, c.x, c.y).1, d.length, d.width, d.height, c.h)
}

impl App {
    /// Live frame: post only where the presented target owns its bloom chain.
    pub(super) fn post_packet(&self, packet: SourceFramePacket, extent: SourceExtent) -> Result<SourceFramePacket> {
        let target = self.gpu.as_ref().and_then(|g| g.source_target.as_ref());
        self.post_packet_for(packet, extent, target)
    }
    /// `target`: the actual target this packet is drawn into (window or capture).
    pub(super) fn post_packet_for(
        &self,
        packet: SourceFramePacket,
        extent: SourceExtent,
        target: Option<&ReadySourceTarget>,
    ) -> Result<SourceFramePacket> {
        let mut settings = self.post.settings();
        settings.ao_level = view_ao(&self.options.ao, settings.ao_level,
            self.game.view != sop_core::play::View::Overhead && !self.photo.active());
        let renderer = self.gpu.as_ref().map(|g| &g.renderer);
        // Ambient shading needs the prepared GTAO owner and this target's AO
        // texture; until `set_post_state`/startup/recovery prepared them the
        // frame is drawn without it, and post_status says so (never faked).
        if settings.ao_level > 0
            && !(renderer.is_some_and(|r| r.source_post_ambient_ready())
                && target.is_some_and(ReadySourceTarget::post_ambient_ready))
        {
            settings.ao_level = 0;
        }
        let ready = target.is_some_and(ReadySourceTarget::post_ready)
            && renderer.is_some_and(|r| r.source_post_ready());
        if !self.options.source_atmosphere || !settings.on() || !ready {
            return Ok(packet);
        }
        let scene = self.post_scene(&settings)?;
        packet.with_post(settings, &scene, self.camera.context("post camera absent")?, extent)
    }
    /// Whether this run prepares post at startup/recovery, and with GTAO.
    pub(super) fn post_preparation(&self, source_atmosphere: bool) -> (bool, bool) {
        let settings = self.post.settings();
        let post = source_atmosphere && (self.options.post != "off" || settings.ao_level > 0);
        (post, post && settings.ao_level > 0)
    }
    /// The UI/settings owner's entry point (integration-notes contract). Levels
    /// 1..3 and off are live uniform/variant choices. Turning ambient shading on
    /// where it was never prepared rebuilds the post owner and the presented
    /// target once, as Source rebuilds its pipeline when POST.ao changes; on
    /// failure the previous owner and target are kept and the error returned.
    #[allow(dead_code, reason = "UI/settings owner entry point; see .codex-attachments/integration-notes.txt")]
    pub(super) fn set_post_state(&mut self, state: PostState) -> Result<()> {
        state.settings().validate()?;
        self.post = state;
        let want = state.settings();
        if !self.options.source_atmosphere || want.ao_level == 0 {
            return Ok(());
        }
        let Some(gpu) = self.gpu.as_mut() else {
            // initialize() prepares from self.post when the device arrives.
            return Ok(());
        };
        if gpu.renderer.source_post_ambient_ready()
            && gpu.source_target.as_ref().is_none_or(ReadySourceTarget::post_ambient_ready)
        {
            return Ok(());
        }
        if self.streaming.is_some()&&gpu.auxiliary_credit.is_some(){
            let resolution=gpu.resolution;
            let extent=gpu.render_extent()?;
            let mut inputs=*self.graphics_settings.inputs();inputs.ao=state.ao_level;inputs.post=state.tier_glow;
            let mut request=self.manual_quality_gpu_request(inputs)?;request.extent=extent;
            return self.publish_manual_quality_gpu(request,resolution,None);
        }
        let samples = gpu.renderer.source_scene().context("post ambient needs the installed Source scene")?.sample_count();
        let ready = self.runtime.block_on(gpu.renderer.prepare_source_post(samples, true))?;
        let previous = gpu.renderer.replace_source_post(ready)?;
        let Some(extent) = gpu.source_target.as_ref().map(ReadySourceTarget::extent) else {
            return Ok(());
        };
        match gpu.replace_source_target(extent,self.streaming.as_ref().map(|s|&s.cache),&self.runtime){
            Ok(())=>Ok(()),Err(error)=>{gpu.renderer.restore_source_post(previous);Err(error.context("Source ambient shading target"))}
        }
    }

    /// Source main.ts camera section: POST.blur/car/box/going/others, then
    /// POST.night = sky.dark and POST.wet = weather.now.wet before drawing.
    /// Paused frames keep the same car state, so the held picture is unchanged.
    fn post_scene(&self, settings: &PostSettings) -> Result<PostScene> {
        let night = self.lighting_state.as_ref().map_or(0., |s| s.dark);
        let wet = self.progress.weather.conditions().wet;
        // Source POST.blur needs `inCar`; the player's aircraft is `inHeli`,
        // never `inCar`, so flight stays sharp even if a stale car flag lingers.
        if !self.game.driving || self.player_air.active() {
            return Ok(PostScene::still(night, wet));
        }
        let me = &self.game.car;
        let speed = me.speed();
        let blur = settings.blur_share(true, self.render_detail(), speed);
        let mvp = self.mvp.as_ref().context("post ground owner absent")?;
        let ground = GroundView::new(&mvp.world, self.streaming.as_ref());
        let player = post_box(&ground, me);
        let others = if blur > 0.001 {
            self.post_others(me).others().map(|row| row.map(|c| PostOther {
                body: post_box(&ground, c),
                going: [c.vx, 0., -c.vy],
            }))
        } else {
            Default::default()
        };
        Ok(PostScene::driving(night, wet, blur, player, speed, others))
    }
    /// allCars() starts with loose. The original Hatch and Motion share
    /// that array in Source, even when a takeover splits the host owners.
    fn post_others<'a>(&'a self, me: &Car) -> NearestOthers<&'a Car> {
        let mine = self.player_vehicle.city_id().map(|id| id.encoded());
        let mut near = NearestOthers::default();
        let scope = std::cell::OnceCell::new();
        let mut offer = |key: Option<u64>, c: &'a Car, loose: bool| {
            if std::ptr::eq(c, me) || (key.is_some() && key == mine) {
                return;
            }
            near.offer_ordered(key, [c.x - me.x, c.y - me.y], [c.vx, c.vy], c, |previous| {
                loose && earlier_loose(scope.get_or_init(||
                    self.city_ids.as_ref()?.source_loose_scope().ok()).as_ref(), c, previous)
            });
        };
        if let Some(parked) = self.player_vehicle.parked() {
            offer(None, &parked.car, true);
        }
        if let Some((motion, _)) = &self.city_motion {
            for loose in motion.loose() {
                let v = loose.vehicle();
                offer(Some(v.id().encoded()), &v.car, true);
            }
        }
        if let Some(traffic) = &self.city_traffic {
            for agent in traffic.agents() {
                let v = agent.vehicle();
                offer(Some(v.id().encoded()), &v.car, false);
            }
        }
        if let Some(police) = &self.police.owner {
            for chase in police.cars() {
                offer(Some(chase.vehicle.id().encoded()), &chase.vehicle.car, false);
            }
        }
        if let Some(fire) = &self.fire.owner {
            for rig in fire.rigs() {
                offer(Some(rig.vehicle.id().encoded()), &rig.vehicle.car, false);
            }
        }
        if let Some(medical) = &self.medical.owner {
            for rig in medical.rigs() {
                offer(Some(rig.vehicle.id().encoded()), &rig.vehicle.car, false);
            }
        }
        near
    }
    pub(super) fn post_status(&self) -> serde_json::Value {
        let gpu = self.gpu.as_ref();
        let target = gpu.and_then(|g| g.source_target.as_ref());
        let settings = self.post.settings();
        let level = view_ao(&self.options.ao, settings.ao_level,
            self.game.view != sop_core::play::View::Overhead && !self.photo.active());
        let renderer_ambient = gpu.is_some_and(|g| g.renderer.source_post_ambient_ready());
        let target_ambient = target.is_some_and(ReadySourceTarget::post_ambient_ready);
        serde_json::json!({
            "state": self.post,
            "settings": settings,
            "renderer": gpu.and_then(|g| g.renderer.source_post_status()),
            "target_ready": target.map(ReadySourceTarget::post_ready),
            "target_bytes": target.map(ReadySourceTarget::post_texture_bytes),
            "uniform_bytes": sop_render::source_post::buffer_bytes(),
            "ambient": {
                "wanted_level": settings.ao_level,
                "renderer_ready": renderer_ambient,
                "target_ready": target_ambient,
                "view_level": level,
                "drawn": level > 0 && renderer_ambient && target_ambient,
                "extent": target.map(|t| sop_render::source_post::ao_extent([t.extent().width(), t.extent().height()])),
                "target_bytes": target.filter(|t| t.post_ambient_ready())
                    .map(|t| sop_render::source_post::ambient_target_bytes([t.extent().width(), t.extent().height()])),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{city_identity::CityIds,network::GraphBudget,vehicle::{self,FourWheelClass}};

    #[test]
    fn street_ambient_keeps_the_target_and_skips_overhead_shading() {
        let level = ao_option("street").unwrap().unwrap();
        assert_eq!(view_ao("street", level, true), 1);
        assert_eq!(view_ao("street", level, false), 0);
        assert_eq!(view_ao("tier", 3, false), 3);
        assert_eq!(view_ao("off", 0, true), 0);
    }

    #[test]
    fn loose_ties_follow_splices_and_only_final_bodies_request_support() {
        let budget = GraphBudget::new(Default::default());
        let ids = CityIds::new(&budget,16).unwrap();
        let scope = ids.source_loose_scope().unwrap();
        let mut cars: Vec<_> = (0..10).map(|_| {
            let profile = vehicle::profile(FourWheelClass::Hatch,None).unwrap();
            let mut car = Car::from_profile(profile,0.,0.,0.).unwrap();
            car.append_source_loose(&ids).unwrap();
            car
        }).collect();
        let sample = |cars: &[Car]| {
            let mut near = NearestOthers::default();
            for (index,car) in cars.iter().enumerate().rev() {
                let x = index.max(2) as f64;
                near.offer_ordered(Some(index as u64), [x,0.], [2.,0.], car,
                    |old| earlier_loose(Some(&scope),car,old));
            }
            // Traffic follows loose on a tie, even with no loose ordinal.
            near.offer_ordered(Some(11),[3.,0.],[2.,0.],&cars[9], |_| false);
            let mut sampled = 0;
            let order = near.others().map(|row| {
                sampled += 1;
                cars.iter().position(|v| std::ptr::eq(v,row.unwrap())).unwrap()
            });
            assert_eq!(sampled,4);
            order
        };
        assert_eq!(sample(&cars),[0,1,2,3]);
        cars[0].remove_source_loose();
        cars[0].reappend_source_loose().unwrap();
        assert_eq!(sample(&cars),[1,2,0,3]);
    }
}
