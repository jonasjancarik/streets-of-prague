//! Source wet-street "Full mirror" adapter (src/graphics.ts reflections,
//! src/main.ts camGround/renderMirror, src/mirror.ts) for the native
//! atmosphere profile. Reads the actual camera, weather wetness and the active
//! ground under the view; the renderer owns the mirror owner, every target's
//! mirror textures and their resize/capture/recovery preparation. No
//! simulation state is mutated here.
use crate::App;
use anyhow::{Context, Result, bail};
use crate::Ground;
use sop_render::{
    source_mirror::Reflections,
    source_scene::{ReadySourceTarget, SourceExtent, SourceFramePacket},
};
use std::{cell::Cell, time::Instant};

/// The typed setting agreed with the UI/settings owner (integration notes).
/// `preference` is Source's saved `reflections` (Settings > Graphics > Wet
/// streets, default `lights`), written through `App::set_reflections`;
/// `asked` is the one-run `--reflections` (Source `?reflections=`).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct ReflectionState {
    pub preference: Reflections,
    pub asked: Option<Reflections>,
}
impl ReflectionState {
    pub fn from_option(reflections: &str) -> Result<Self> {
        let asked = match reflections {
            "tier" => None,
            other => Some(Reflections::parse(other).with_context(|| format!("unknown --reflections {other}"))?),
        };
        Ok(Self { preference: Reflections::default(), asked })
    }
    pub fn reflections(&self) -> Reflections {
        self.asked.unwrap_or(self.preference)
    }
    /// graphics.ts: MIRROR_ON = look && reflections === 'mirror'. The native
    /// atmosphere profile renders the High tier, whose `look` is on.
    pub fn mirror_on(&self) -> bool {
        self.reflections().mirror_on(true)
    }
    /// graphics.ts: STREAKS_ON = look && reflections === 'lights' (the default).
    pub fn lights_on(&self) -> bool {
        self.reflections().lights_on(true)
    }
}

/// main.ts camGround: the ground under the view, followed smoothly
/// (`camGround += (below - camGround) * min(1, dt * 3)`), so the mirror plane
/// doesn't bob over kerbs. Unknown until the ground there is ready.
#[derive(Debug, Default)]
pub struct MirrorGround {
    value: Cell<Option<f64>>,
    at: Cell<Option<Instant>>,
}
impl MirrorGround {
    /// Jumps further than this (a teleport, a cut to a distant view) snap.
    const SNAP: f64 = 30.;
    fn follow(&self, below: Option<f64>, paused: bool) -> Option<f64> {
        let now = Instant::now();
        let dt = self.at.replace(Some(now)).map_or(0., |then| now.duration_since(then).as_secs_f64().min(0.1));
        let Some(below) = below.filter(|v| v.is_finite()) else {
            self.value.set(None);
            return None;
        };
        let next = match self.value.get() {
            Some(g) if (below - g).abs() <= Self::SNAP => {
                if paused { g } else { g + (below - g) * (dt * 3.).min(1.) }
            }
            _ => below,
        };
        self.value.set(Some(next));
        Some(next)
    }
    pub fn plane(&self) -> Option<f64> {
        self.value.get()
    }
}

impl App {
    /// Live frame: the mirror only where the presented target owns its textures.
    pub(super) fn mirror_packet(&self, packet: SourceFramePacket, extent: SourceExtent) -> Result<SourceFramePacket> {
        let target = self.gpu.as_ref().and_then(|g| g.source_target.as_ref());
        self.mirror_packet_for(packet, extent, target)
    }
    /// Source renderMirror's gate: Full mirror chosen, the ground wet
    /// (`weather.now.wet > 0.02`), and natively the prepared owner, this
    /// target's textures and a ready ground under the view.
    pub(super) fn mirror_packet_for(
        &self,
        packet: SourceFramePacket,
        extent: SourceExtent,
        target: Option<&ReadySourceTarget>,
    ) -> Result<SourceFramePacket> {
        let wet = self.progress.weather.conditions().wet;
        if !self.options.source_atmosphere || packet.mirror().is_some() || !sop_render::source_mirror::drawn(self.graphics_settings.inputs().look&&self.reflections.mirror_on(), wet) {
            return Ok(packet);
        }
        let renderer = self.gpu.as_ref().map(|g| &g.renderer);
        if !(renderer.is_some_and(|r| r.source_mirror_ready() && r.ground_mirror_ready()) && target.is_some_and(ReadySourceTarget::mirror_ready)) {
            return Ok(packet);
        }
        let Some(camera) = self.camera else { return Ok(packet) };
        let Some(plane) = self.mirror_plane(camera) else { return Ok(packet) };
        packet.with_mirror(camera, extent, plane)
    }
    /// The ground under what the camera looks at (Source camPos), through the
    /// body the player is on (car or walker support; plain ground in flight).
    fn mirror_plane(&self, camera: sop_core::Camera) -> Option<f64> {
        let below = self.mvp.as_ref().and_then(|mvp| {
            let ground = crate::GroundView::new(&mvp.world, self.streaming.as_ref());
            let (x, y) = (camera.target[0], -camera.target[2]);
            if !ground.ready(x, y) {
                return None;
            }
            Some(if self.player_air.active() { ground.height(x, y) } else { self.game.active_ground(&ground).height(x, y) })
        });
        self.mirror_ground.follow(below, self.game.paused)
    }
    /// Whether startup/recovery prepares the mirror owner (with the ground).
    pub(super) fn mirror_preparation(&self, source_atmosphere: bool) -> bool {
        source_atmosphere && self.reflections.mirror_on()
    }
    /// The UI/settings owner's entry point (integration-notes contract).
    /// Choosing Full mirror prepares the owner and rebuilds the presented
    /// target once (Source allocates its mirror target on first use); leaving
    /// it releases both. On failure the previous owner/target are kept.
    /// Also prepares the river mirror owner (any setting but 'none', as Source
    /// draws renderRiverMirror with 'lights' and 'mirror') or releases it; a
    /// failure of either puts both back.
    #[allow(dead_code, reason = "UI/settings owner entry point; see .codex-attachments/integration-notes.txt")]
    pub(super) fn set_reflections(&mut self, reflections: Reflections) -> Result<()> {
        let previous = self.reflections;
        let mut auxiliary=if self.options.source_atmosphere&&let(Some(stream),Some(gpu))=(&self.streaming,&self.gpu){
            let current=gpu.auxiliary_credit.as_ref().context("current Source post/river retained credit")?;
            anyhow::ensure!(current.owns(&stream.cache)&&current.bytes()==gpu.renderer.retained_manual_auxiliary_gpu_bytes()?,"actual Source post/river owner invoice changed");
            let samples=gpu.renderer.source_scene().context("Source reflections scene")?.sample_count();
            let wanted=reflections!=Reflections::None;
            let retained=sop_render::manual_quality::auxiliary_quote(samples,gpu.renderer.source_post_ready(),gpu.renderer.source_post_ambient_ready(),wanted)?;
            let bytes=if wanted&&!gpu.renderer.source_river_mirror_installed(){sop_render::source_river_mirror::owner_texture_bytes(samples)?+sop_render::source_river_mirror::CAMERA_BYTES}else{0};
            let credit=crate::native_graphics_settings::AuxiliaryCredit::reserve(&stream.cache,usize::try_from(bytes)?,0)?;
            Some((retained,credit))
        }else{None};
        let old_river = match self.set_river_owner(reflections) {
            Ok(old) => old,
            Err(error) => {
                self.reflections = previous;
                return Err(error);
            }
        };
        let result = self.set_mirror_owner(reflections, previous);
        if let Err(error)=result{
            if let(Some(old),Some(gpu))=(old_river,self.gpu.as_mut()){gpu.renderer.restore_source_river_mirror(old);}
            return Err(error);
        }
        // The returned old owner is the final strong reference to its camera
        // and attachments. Drop it BEFORE shrinking/transferring its real bill.
        drop(old_river);
        if let(Some((retained,credit)),Some(gpu))=(&mut auxiliary,&mut self.gpu){
            gpu.auxiliary_credit.as_mut().unwrap().transfer(&mut credit.gpu,*retained)
                .expect("same-cache exact retained delta prepaid before Source reflection mutation").publish();
        }
        Ok(())
    }
    /// The river owner for `reflections`: Some(previous owner) when changed.
    #[allow(dead_code, reason = "reached through the UI/settings entry point set_reflections")]
    fn set_river_owner(&mut self, reflections: Reflections) -> Result<Option<Option<sop_render::source_river_mirror::ReadyRiver>>> {
        if !self.options.source_atmosphere {
            return Ok(None);
        }
        let Some(gpu) = self.gpu.as_mut() else { return Ok(None) };
        let want = reflections != Reflections::None;
        if want == gpu.renderer.source_river_mirror_installed() {
            return Ok(None);
        }
        if !want {
            return Ok(Some(gpu.renderer.deactivate_source_river_mirror()));
        }
        let samples = gpu.renderer.source_scene().context("river mirror needs the installed Source scene")?.sample_count();
        let ready = self.runtime.block_on(gpu.renderer.prepare_source_river_mirror(samples)).context("Source river mirror owner")?;
        Ok(Some(gpu.renderer.replace_source_river_mirror(ready)?))
    }
    #[allow(dead_code, reason = "reached through the UI/settings entry point set_reflections")]
    fn set_mirror_owner(&mut self, reflections: Reflections, previous: ReflectionState) -> Result<()> {
        self.reflections.preference = reflections;
        self.reflections.asked = None;
        if !self.options.source_atmosphere {
            return Ok(());
        }
        let Some(gpu) = self.gpu.as_mut() else {
            // initialize() prepares from self.reflections when the device arrives.
            return Ok(());
        };
        let want = self.reflections.mirror_on();
        let target_has = gpu.source_target.as_ref().is_some_and(ReadySourceTarget::mirror_ready);
        if want == gpu.renderer.source_mirror_ready() && gpu.source_target.as_ref().is_none_or(|_| target_has == want) {
            return Ok(());
        }
        let samples = gpu.renderer.source_scene().context("mirror needs the installed Source scene")?.sample_count();
        let old = if want {
            if !gpu.renderer.ground_mirror_ready() {
                self.reflections = previous;
                bail!("Full mirror needs the Source ground materials");
            }
            match self.runtime.block_on(gpu.renderer.prepare_source_mirror(samples)) {
                Ok(ready) => gpu.renderer.replace_source_mirror(ready)?,
                Err(error) => {
                    self.reflections = previous;
                    return Err(error.context("Source mirror owner"));
                }
            }
        } else {
            gpu.renderer.deactivate_source_mirror()
        };
        let Some(extent) = gpu.source_target.as_ref().map(ReadySourceTarget::extent) else {
            return Ok(());
        };
        match gpu.replace_source_target(extent,self.streaming.as_ref().map(|s|&s.cache),&self.runtime){
            Ok(())=>Ok(()),Err(error)=>{gpu.renderer.restore_source_mirror(old);self.reflections=previous;Err(error.context("Source mirror target"))}
        }
    }
    pub(super) fn mirror_status(&self) -> serde_json::Value {
        let gpu = self.gpu.as_ref();
        let target = gpu.and_then(|g| g.source_target.as_ref());
        let wet = self.progress.weather.conditions().wet;
        let on = self.reflections.mirror_on();
        let renderer = gpu.is_some_and(|g| g.renderer.source_mirror_ready());
        let ground = gpu.is_some_and(|g| g.renderer.ground_mirror_ready());
        let target_ready = target.is_some_and(ReadySourceTarget::mirror_ready);
        let plane = self.mirror_ground.plane();
        serde_json::json!({
            "state": self.reflections,
            "reflections": self.reflections.reflections().as_str(),
            "mirror_on": on,
            "wet": wet,
            "wet_gate": sop_render::source_mirror::WET,
            "ground_hook": ground,
            "renderer_ready": renderer,
            "renderer": gpu.and_then(|g| g.renderer.source_mirror_status()),
            "target_ready": target_ready,
            "target_extent": target.and_then(ReadySourceTarget::mirror_extent),
            "target_bytes": target.map(ReadySourceTarget::mirror_texture_bytes),
            "plane": plane,
            "drawn": sop_render::source_mirror::drawn(on, wet) && renderer && ground && target_ready && plane.is_some(),
            "lights_reflect": "shared_lighting.streaks (Source streaks.ts, drawn only while 'lights' is chosen)",
        })
    }
}
