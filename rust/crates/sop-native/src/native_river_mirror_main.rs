//! Source river model mirror adapter (src/main.ts `riverLevel` and the
//! renderRiverMirror call, src/mirror.ts renderRiverMirror) for the native
//! atmosphere profile. Reads the actual camera, the water's bank selection
//! (riverReflection.ts) and whether the water drew last frame; decides
//! Source's draw/reuse cadence; the renderer owns the river owner, the water's
//! sink and their startup/recovery preparation. No simulation state changes.
use crate::App;
use anyhow::{Context, Result};
use sop_render::{
    source_mirror::{Reflections, ViewInput},
    source_river_mirror::{self as river, Drawn, RiverFrame, RiverRequest},
    source_scene::{SourceExtent, SourceFramePacket},
};
use std::{cell::Cell, time::Instant};

/// What this frame's river mirror did (status).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    /// No water drawn this frame, or no owner.
    #[default]
    Off,
    /// main.ts riverLevel is null, or the camera is within .08 of the plane
    /// (RIVER_MIRROR.active = 0: the water shows its sky and banks).
    Inactive,
    /// A new picture for this frame.
    Draw,
    /// renderRiverMirror's cadence keeps the last picture.
    Reuse,
}

/// renderRiverMirror's module state (lastRiver, riverPlane, riverEye,
/// riverAim, RIVER_MIRROR.active/matrix) and the picture serials.
#[derive(Debug, Default)]
pub struct RiverState {
    last: Cell<Option<Drawn>>,
    serial: Cell<u64>,
    epoch: Cell<Option<Instant>>,
    decided: Cell<Decision>,
    draws: Cell<u64>,
    reuses: Cell<u64>,
}
impl RiverState {
    /// Source performance.now() in ms (a monotonic clock, also while paused).
    fn now_ms(&self) -> f64 {
        let epoch = self.epoch.get().unwrap_or_else(|| {
            let now = Instant::now();
            self.epoch.set(Some(now));
            now
        });
        epoch.elapsed().as_secs_f64() * 1000.
    }
    fn next_serial(&self) -> u64 {
        let s = self.serial.get() + 1;
        self.serial.set(s);
        s
    }
}

impl App {
    /// main.ts riverLevel: `waterDrawn && riverBanks.strength > .05 && tier !==
    /// 'low' && reflections !== 'none'` gives `lerp(a.y, b.y, mix) - .35`. The
    /// immutable Source request supplies the actual tier (Custom is Ultra).
    fn river_level(&self) -> Option<f64> {
        let r = &self.gpu.as_ref()?.renderer;
        if !(self.options.source_atmosphere && self.audio_preferences.graphics().water_effective() && r.source_river_mirror_ready()) {
            return None;
        }
        let [a, b, mix, strength] = self.water_banks.borrow().river_bank()?;
        river::level(r.river_water_drawn(), strength, self.graphics_settings.inputs().tier==sop_app::persistence::graphics::Tier::Low, self.reflections.reflections() == Reflections::None, a, b, mix)
    }
    /// Live frame: renderRiverMirror with its cadence.
    pub(super) fn river_packet(&self, packet: SourceFramePacket, extent: SourceExtent) -> Result<SourceFramePacket> {
        self.river_packet_for(packet, extent, false)
    }
    /// `capture`: a picture of its own for that camera and drawing buffer,
    /// never touching the live cadence (the renderer redraws the live one
    /// next frame, as the water's sink then holds the capture's).
    pub(super) fn river_packet_for(&self, packet: SourceFramePacket, extent: SourceExtent, capture: bool) -> Result<SourceFramePacket> {
        let state = &self.river_mirror;
        let decide = |d: Decision| {
            if !capture {
                state.decided.set(d);
                if matches!(d, Decision::Off | Decision::Inactive) {
                    state.last.set(None);
                }
            }
        };
        if packet.river_mirror().is_some() {
            return Ok(packet);
        }
        let ready = self.gpu.as_ref().is_some_and(|g| g.renderer.source_river_mirror_ready());
        if !(self.options.source_atmosphere && ready && packet.mapped_water_drawn()) {
            decide(Decision::Off);
            return Ok(packet);
        }
        let camera = self.camera.context("river mirror actual camera missing")?;
        let level = self.river_level();
        if !river::active(level, camera.eye[1]) {
            decide(Decision::Inactive);
            return Ok(packet);
        }
        let plane = level.context("river plane")?;
        let view = ViewInput { eye: camera.eye, target: camera.target, up: camera.up, fov: camera.fov, near: camera.near };
        let drawing = [extent.width(), extent.height()];
        let medium = self.graphics_settings.inputs().tier == sop_app::persistence::graphics::Tier::Medium;
        if capture {
            let frame = RiverFrame::new_for_aspect(view, drawing, plane, medium,extent.aspect())?;
            return packet.with_river_mirror(RiverRequest::new(frame, state.next_serial(), true)?);
        }
        let aim = river::aim(&view)?;
        let now = state.now_ms();
        let last = state.last.get().filter(|l| l.frame.extent == river::river_extent(drawing, medium));
        if let Some(l) = last.filter(|l| river::reuse(Some(l), now, plane, camera.eye, aim, medium)) {
            decide(Decision::Reuse);
            state.reuses.set(state.reuses.get() + 1);
            return packet.with_river_mirror(RiverRequest::new(l.frame, l.serial, false)?);
        }
        let frame = RiverFrame::new_for_aspect(view, drawing, plane, medium,extent.aspect())?;
        let serial = state.next_serial();
        state.last.set(Some(Drawn { at_ms: now, plane, eye: camera.eye, aim, frame, serial }));
        decide(Decision::Draw);
        state.draws.set(state.draws.get() + 1);
        packet.with_river_mirror(RiverRequest::new(frame, serial, true)?)
    }
    /// Whether startup/recovery prepares the river owner (Source makes its
    /// RIVER_MIRROR target whatever the setting; it draws unless 'none').
    pub(super) fn river_preparation(&self, source_atmosphere: bool) -> bool {
        source_atmosphere && self.reflections.reflections() != Reflections::None
    }
    pub(super) fn river_status(&self) -> serde_json::Value {
        let r = self.gpu.as_ref().map(|g| &g.renderer);
        let state = &self.river_mirror;
        let last = state.last.get();
        serde_json::json!({
            "reflections": self.reflections.reflections().as_str(),
            "wanted": self.river_preparation(self.options.source_atmosphere),
            "owner_ready": r.is_some_and(|r| r.source_river_mirror_installed()),
            "renderer_ready": r.is_some_and(|r| r.source_river_mirror_ready()),
            "renderer": r.and_then(|r| r.source_river_mirror_status()),
            "water_drawn": r.is_some_and(|r| r.river_water_drawn()),
            "bank": self.water_banks.borrow().river_bank(),
            "strength_gate": river::STRENGTH,
            "level": self.river_level(),
            "decided": state.decided.get(),
            "draws": state.draws.get(),
            "reuses": state.reuses.get(),
            "serial": last.map(|l| l.serial),
            "sink_serial": r.and_then(|r| r.river_sink_serial()),
            "extent": last.map(|l| l.frame.extent),
            "plane": last.map(|l| l.plane),
            "cadence_ms": {"min": river::MIN_MS, "reuse": if self.graphics_settings.inputs().tier == sop_app::persistence::graphics::Tier::Medium {river::REUSE_MEDIUM_MS} else {river::REUSE_HIGH_MS}},
            "families": {
                "boats": if r.is_some_and(|r| r.river_boats_status().is_some()) { "ready: hulls (far/street, glass), no occupants or wakes" } else { "absent: boats not prepared" },
                "ferries": if r.is_some_and(|r| r.ferry_service_status().is_some()) { "ready: bodies and pontoon piers, no wakes" } else { "absent: ferries not prepared" },
                "parapet_lamps": "ready: lamps.ts models[ON_PARAPET] far and close (with the lamp packet)",
                "arches": if r.and_then(|r| r.charles_arches_status()).is_some_and(|s| s.ready) { "ready: charles-arches.glb vaults, river camera's own bounds" } else { "absent: Charles arches not installed" },
                "statues": if r.and_then(|r| r.charles_statues_status()).is_some_and(|s| s.ready) { "ready: current-deck Charles statues/cutwaters and ready Nepomuk detail, river camera bounds" } else { "absent: Charles statue bank not installed" },
                "slabs": "ready: surface.ts l.slab = World bridges::slab chunks (render role BridgeSlab: deck, fascia, parapets/balustrades, steel), river camera's own culling",
            },
            "complete_family": false,
        })
    }
}
