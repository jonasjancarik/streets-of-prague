//! Source "Lights reflect" adapter (src/streaks.ts; main.ts calls
//! `streaks.update(camera, [lamps.glows, signals.flares, signals.glows],
//! world.heightAt, viewRadius() + 10, time.value)` once a frame). Reads only
//! what this frame already drew: the lamp bank's glows (lamp heads, then the
//! cars' and the trams' lights, as appended), the signal heads placed for the
//! view, the lit shop windows, the actual camera, weather, lamps' `on` and the ground. The renderer
//! owns the bank; nothing in the simulation is touched.
use crate::{App, Ground};
use anyhow::{Context, Result};
use sop_core::signals::Light as Phase;
use sop_render::source_streaks::{self, Light, StreakFrame};

fn glow(g: &sop_render::street_lamps::Glow) -> Light {
    Light {
        at: [f64::from(g.at[0]), f64::from(g.at[1]), f64::from(g.at[2])],
        size: f64::from(g.at[3]),
        colour: [g.colour[0], g.colour[1], g.colour[2]],
        wide: 0.,
    }
}
/// signals.ts update(): the lowest lamp lit (0 red, 1 amber, 2 green); red
/// and amber together (READY) flare from the amber.
const fn lowest(phase: Phase) -> usize {
    match phase {
        Phase::Green => 2,
        Phase::Amber | Phase::Ready => 1,
        Phase::Red => 0,
    }
}

// The ground mirror captures the scene, but it does not draw the glows.
// On a wet street let the existing light streaks fill in those highlights.
// Keep part of the reflected energy in the mirror image of the lamp or car.
fn streak_weight(reflections: crate::native_mirror_main::ReflectionState, look: bool, street: bool, gloss: bool) -> f32 {
    if !look {
        0.
    } else if reflections.lights_on() {
        1.
    } else if street && gloss && reflections.mirror_on() {
        0.65
    } else {
        0.
    }
}

#[test]
fn wet_street_highlights_complement_the_mirror_only_at_street_level() {
    use crate::native_mirror_main::ReflectionState;
    let mode = |value| ReflectionState::from_option(value).unwrap();
    let mirror = mode("mirror");
    let scale = streak_weight(mirror, true, true, true);
    assert!(scale > 0. && scale < 1.);
    assert_eq!(streak_weight(mirror, true, true, false), 0.);
    assert_eq!(streak_weight(mirror, true, false, true), 0.);
    assert_eq!(streak_weight(mirror, false, true, true), 0.);
    assert_eq!(streak_weight(mode("none"), true, true, true), 0.);
    for street in [true, false] {
        assert_eq!(streak_weight(mode("lights"), true, street, true), 1.);
        assert_eq!(streak_weight(mode("lights"), false, street, true), 0.);
    }
}

impl App {
    fn streak_weight(&self) -> f32 {
        streak_weight(
            self.reflections,
            self.graphics_settings.inputs().look,
            self.game.view != crate::View::Overhead && !self.photo.active(),
            sop_render::source_mirror::wet_gloss(),
        )
    }

    /// Stage this frame's streaks for the camera about to be drawn (the live
    /// frame and the Photo capture alike). A failure leaves nothing staged and
    /// is reported in status; it never stops the frame.
    pub(super) fn refresh_streaks(&mut self) {
        let result = self.stage_streaks();
        if result.is_err()
            && let Some(gpu) = &self.gpu
        {
            gpu.renderer.clear_source_streaks();
        }
        self.streak_error = result.err().map(|e| format!("{e:#}"));
    }
    fn stage_streaks(&mut self) -> Result<()> {
        let Some(gpu) = self.gpu.as_ref() else { return Ok(()) };
        if !self.options.source_atmosphere || !gpu.renderer.source_streaks_ready() {
            return Ok(());
        }
        let Some(camera) = self.camera else {
            gpu.renderer.clear_source_streaks();
            return Ok(());
        };
        let conditions = self.progress.weather.conditions();
        let lamp_on = self.lighting_state.map_or(0., |s| s.dark);
        // The lamps' own view (Source viewRadius() + 10) and frame: the glows
        // read here are the ones that bank drew this frame.
        let view = self
            .street_lamps
            .view
            .filter(|_| self.street_lamps.input.is_some() && self.street_lamps.error.is_none());
        let weight = self.streak_weight();
        let frame = match view {
            Some(_) if source_streaks::gated(weight > 0., conditions.wet, lamp_on) => {
                let mut frame = StreakFrame::new(conditions.wet, conditions.rain, self.weather.borrow().time)?;
                frame.control[3] *= weight;
                Some(frame)
            }
            _ => None,
        };
        let radius = view.map_or(0., |v| v.radius);
        let extent = [gpu.config.width, gpu.config.height];
        let mvp = self.mvp.as_deref();
        let ground = mvp.map(|m| crate::GroundView::new(&m.world, self.streaming.as_ref()));
        // world.heightAt at the light's map point; natively None until ready.
        let height = |x: f64, y: f64| {
            ground.as_ref().filter(|g| g.ready(x, y)).map(|g| sop_core::support::guess(g, x, y).1)
        };
        let lamps = &self.street_lamps;
        let signals = &self.signal_head_instances;
        gpu.renderer.stage_source_streaks(camera, extent, radius, frame, |b| {
            mvp.context("streaks need the actual World")?;
            for g in lamps.glows.iter().chain(&lamps.vehicles.glows).chain(&lamps.trams.glows) {
                b.offer(glow(g), height);
            }
            for w in gpu.renderer.window_lights() {
                b.offer(w, height);
            }
            for s in signals.iter().filter(|s| !s.walk) {
                b.offer(source_streaks::signal_flare(s.root, lowest(s.phase))?, height);
            }
            for s in signals.iter().filter(|s| s.walk) {
                b.offer(source_streaks::crossing_glow(s.root, s.phase == Phase::Green)?, height);
            }
            Ok(())
        })?;
        Ok(())
    }
    pub(super) fn streak_status(&self) -> serde_json::Value {
        let conditions = self.progress.weather.conditions();
        let lamp_on = self.lighting_state.map_or(0., |s| s.dark);
        let weight = self.streak_weight();
        let on = weight > 0.;
        serde_json::json!({
            "lights_on": on,
            "weight": weight,
            "wet": conditions.wet,
            "lamp_on": lamp_on,
            "gate": source_streaks::GATE,
            "gated": source_streaks::gated(on, conditions.wet, lamp_on),
            "renderer_ready": self.gpu.as_ref().is_some_and(|g| g.renderer.source_streaks_ready()),
            "renderer": self.gpu.as_ref().and_then(|g| g.renderer.source_streaks_status()),
            "max": source_streaks::MAX,
            "error": self.streak_error,
        })
    }
}
