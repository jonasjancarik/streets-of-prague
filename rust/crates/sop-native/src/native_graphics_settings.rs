//! Settings > Graphics on the native host: Source settings.ts Display rows
//! (Graphics, Custom's 'Glow round bright lights' and 'AO', Wet streets,
//! Water, Motion blur when driving) over graphics.ts Graphics.setCustom /
//! setReflections and post.ts setMotionBlur.
//!
//! The stored Source keys live in the shared preference owner
//! (sop_app::persistence::graphics); the effect goes through the canonical
//! owners only: `App::set_post_state` (post chain, glow, one-time AO
//! preparation and rollback) and `App::set_reflections` (street and river
//! mirror preparation/release and rollback). An edit is applied first and
//! written only once its owner accepted it; a refusal puts the previous typed
//! state back, writes nothing and says so on the row. Nothing here creates a
//! GPU resource, and nothing in the game, its clock, physics or the player's
//! body changes: the game stays paused under the menu throughout.
use crate::{App, native_audio_preferences::Persistence, native_post_main::PostState};
use anyhow::Result;
use sop_app::persistence::graphics::{AUTO_TIER, CustomEdit, Effective, Reflections};
use sop_app::settings::{Edit, Graphics, Row};
use sop_render::source_scene::ReadySourceTarget;

/// What became of the page's last graphics changes (status and the row note).
/// One retained request plus its admission-time candidate; no per-frame JSON.
pub const INPUT_CPU_BYTES: usize =
    2 * std::mem::size_of::<Effective>() + std::mem::size_of::<Option<&'static str>>();
#[derive(Debug)]
pub struct State {
    inputs: Effective,
    input_error: Option<&'static str>,
    /// The row whose last change an owner refused (kept as before).
    refused: Option<Row>,
    last_error: Option<String>,
    applied: u32,
    refusals: u32,
}
impl Default for State {
    fn default() -> Self {
        Self {
            inputs: AUTO_TIER.settings(),
            input_error: None,
            refused: None,
            last_error: None,
            applied: 0,
            refusals: 0,
        }
    }
}
impl State {
    /// Immutable Source controls for the connected consumers. Unsupported
    /// opaque Custom requests keep the previously admitted controls.
    pub(super) const fn inputs(&self) -> &Effective {
        &self.inputs
    }
    pub(super) fn shadows(&self) -> sop_render::shadow_quality::Quality {
        shadow_request(self.inputs)
    }
    fn read_inputs(&mut self, request: Result<Effective, &'static str>) {
        let request = request.and_then(|inputs| {
            shadow_request(inputs)
                .validate()
                .map(|()| inputs)
                .map_err(|_| "Source shadow request unsupported")
        });
        match request {
            Ok(inputs) => {
                self.inputs = inputs;
                self.input_error = None;
            }
            Err(error) => {
                self.input_error = Some(error);
            }
        }
    }
    fn accepted(&mut self) {
        self.refused = None;
        self.last_error = None;
        self.applied = self.applied.saturating_add(1);
    }
    fn refuse(&mut self, row: Row, error: &anyhow::Error) {
        tracing::warn!(?row, error = %format!("{error:#}"), "graphics setting refused; previous kept");
        self.refused = Some(row);
        self.last_error = Some(format!("{error:#}"));
        self.refusals = self.refusals.saturating_add(1);
    }
    /// Leaving Settings forgets a refusal note (the state itself is kept).
    pub fn closed(&mut self) {
        self.refused = None;
    }
}

fn shadow_request(inputs: Effective) -> sop_render::shadow_quality::Quality {
    sop_render::shadow_quality::Quality {
        sun_size: inputs.shadow_size,
        sun_blur: inputs.shadow_blur as f32,
        sun_every_frame: inputs.sun_every_frame,
        lamp_size: inputs.lamp_map,
        lamp_level: inputs.cars,
        soft: inputs.soft_shadows,
    }
}

/// The shared Source id to the renderer's (same three Source strings).
fn render_reflections(r: Reflections) -> sop_render::source_mirror::Reflections {
    sop_render::source_mirror::Reflections::parse(r.as_str()).expect("the same Source ids")
}
fn source_reflections(r: sop_render::source_mirror::Reflections) -> Reflections {
    Reflections::parse(r.as_str()).expect("the same Source ids")
}

impl App {
    pub(super) fn lamp_shadow_level(&self) -> u8 {
        self.options
            .lamp_shadows
            .unwrap_or(self.graphics_settings.inputs().cars)
    }
    pub(super) fn effective_shadow_quality(&self) -> sop_render::shadow_quality::Quality {
        let mut q = self.graphics_settings.shadows();
        q.lamp_level = self.lamp_shadow_level();
        q
    }
    /// Startup, before the device: the stored Source graphics choice goes to
    /// the owners, which initialize()/GPU recovery prepare from (Source reads
    /// these keys once at start). `--post`/`--ao` stay one-run overrides; a
    /// `--reflections` asked for this run still wins over the stored choice.
    pub(super) fn apply_graphics_preferences(&mut self) -> Result<()> {
        let prefs = self.audio_preferences.graphics();
        let drawn = prefs.drawn();
        let stored = render_reflections(prefs.reflections);
        let inputs = prefs.effective();
        self.graphics_settings.read_inputs(inputs);
        self.set_post_state(PostState {
            tier_glow: drawn.glow,
            ao_level: drawn.ao,
            ..self.post
        })?;
        // No device yet: the typed preference only (set_reflections would also
        // drop this run's `--reflections`, as a later Settings choice does).
        debug_assert!(self.gpu.is_none());
        self.reflections.preference = stored;
        self.apply_motion_blur();
        Ok(())
    }
    /// A Graphics-page edit (Glow, AO, Wet streets). Some(receipt) once the
    /// owner accepted it and the Source key was written; None when refused.
    pub(super) fn graphics_edit(&mut self, edit: Edit) -> Option<Persistence> {
        match edit {
            Edit::Glow(on) => self.graphics_custom(
                Row::Glow,
                CustomEdit {
                    post: Some(on),
                    ao: None,
                },
            ),
            Edit::Ambient(level) => self.graphics_custom(
                Row::Ambient,
                CustomEdit {
                    post: None,
                    ao: Some(level),
                },
            ),
            Edit::Reflections(r) => self.graphics_reflections(r),
            Edit::Water(on) => {
                let ready = self.options.source_atmosphere
                    && self.gpu.as_ref().is_some_and(|g| {
                        g.water_error.is_none() && g.renderer.mapped_water_ready()
                    });
                if !ready {
                    self.graphics_settings.refuse(
                        Row::Water,
                        &anyhow::anyhow!("actual Source water owner is not ready"),
                    );
                    return None;
                }
                self.graphics_settings.accepted();
                Some(self.audio_preferences.set_water(on))
            }
            Edit::View(_) | Edit::MotionBlur(_) | Edit::Minimap(_) => None,
        }
    }
    /// Source setCustom: Custom is chosen (from the level drawn, or the
    /// Custom kept from before, as Source keeps it) and the change merged in.
    /// What that draws goes to the post owner first.
    fn graphics_custom(&mut self, row: Row, change: CustomEdit) -> Option<Persistence> {
        let drawn = self
            .audio_preferences
            .graphics()
            .with_custom(change)
            .drawn();
        let previous = self.post;
        let wanted = PostState {
            tier_glow: drawn.glow,
            ao_level: drawn.ao,
            ..previous
        };
        if let Err(error) = self.set_post_state(wanted) {
            // The owner kept (or restored) its prepared chain and target; its
            // typed state goes back with them.
            self.post = previous;
            self.graphics_settings.refuse(row, &error);
            return None;
        }
        self.graphics_settings.accepted();
        let receipt = self.audio_preferences.set_graphics_custom(change);
        let request = self.audio_preferences.graphics().effective();
        if request.as_ref().is_ok_and(|inputs| {
            self.gpu.as_ref().is_some_and(|g| {
                g.renderer.shadow_quality() != {
                    let mut q = shadow_request(*inputs);
                    q.lamp_level = self.options.lamp_shadows.unwrap_or(q.lamp_level);
                    q
                }
            })
        }) {
            self.graphics_settings.input_error =
                Some("Source resource change requires a prepared quality transaction");
        } else {
            self.graphics_settings.read_inputs(request);
        }
        self.apply_motion_blur();
        Some(receipt)
    }
    /// Source setReflections through the mirror/river owner.
    fn graphics_reflections(&mut self, r: Reflections) -> Option<Persistence> {
        let previous = self.reflections;
        if let Err(error) = self.set_reflections(render_reflections(r)) {
            self.reflections = previous;
            self.graphics_settings.refuse(Row::WetStreets, &error);
            return None;
        }
        self.graphics_settings.accepted();
        Some(self.audio_preferences.set_reflections(r))
    }
    /// The Graphics page's view: the stored choice and what the owners are
    /// prepared to draw now (cold device, recovery and refusals included).
    pub(super) fn graphics_view(&self) -> Graphics {
        let prefs = self.audio_preferences.graphics();
        let drawn = prefs.drawn();
        let settings = self.post.settings();
        let gpu = self.gpu.as_ref();
        let renderer = gpu.map(|g| &g.renderer);
        let target = gpu.and_then(|g| g.source_target.as_ref());
        let shown = self.reflections.reflections();
        let mirror = !self.reflections.mirror_on()
            || (renderer.is_some_and(|r| r.source_mirror_ready() && r.ground_mirror_ready())
                && target.is_some_and(ReadySourceTarget::mirror_ready));
        let river = shown == sop_render::source_mirror::Reflections::None
            || renderer.is_some_and(|r| r.source_river_mirror_installed());
        Graphics {
            choice: prefs.choice,
            auto_tier: AUTO_TIER,
            glow: drawn.glow,
            ambient: drawn.ao,
            // Source shows graphics.reflections: a `?reflections` asked for
            // this run until a choice here replaces it.
            reflections: source_reflections(shown),
            water: prefs.water(),
            glow_fixed: self.post.asked.is_some(),
            ambient_fixed: self.post.ao_asked.is_some(),
            post_on: settings.on(),
            post_ready: renderer.is_some_and(|r| r.source_post_ready())
                && target.is_some_and(ReadySourceTarget::post_ready),
            ambient_ready: renderer.is_some_and(|r| r.source_post_ambient_ready())
                && target.is_some_and(ReadySourceTarget::post_ambient_ready),
            reflections_ready: mirror && river,
            wet: self.progress.weather.conditions().wet > sop_render::source_mirror::WET,
            refused: self.graphics_settings.refused,
        }
    }
    pub(super) fn graphics_status(&self) -> serde_json::Value {
        let prefs = self.audio_preferences.graphics();
        let s = &self.graphics_settings;
        serde_json::json!({
            "page": self.settings_panel.page(),
            "view": self.graphics_view(),
            "stored": {
                "choice": prefs.choice,
                "tier": prefs.tier(),
                "drawn": prefs.drawn(),
                "custom": prefs.custom(),
                "reflections": prefs.reflections,
                "water": prefs.water,
            },
            "source_inputs": s.inputs,
            "source_input_error": s.input_error,
            "shadow_request":s.shadows(),
            "shadow_resource_sizes":self.gpu.as_ref().and_then(|g|g.renderer.shadow_map_sizes()),
            "shadow_resource_ready":s.input_error.is_none()&&self.gpu.as_ref().is_some_and(|g|g.renderer.shadow_map_sizes().is_some()&&g.renderer.shadow_quality()==self.effective_shadow_quality()),
            "current_shadow_quality":self.gpu.as_ref().map(|g|g.renderer.shadow_quality()),
            "shadow_level_override":self.options.lamp_shadows,
            "shadow_live_filter_swap_ready":false,
            "whole_preset_ready": false,
            "connected_tier_consumers": ["near car reach", "cycle and rider reach", "river mirror extent and cadence"],
            "input_cpu_bytes": INPUT_CPU_BYTES,
            "applied": s.applied,
            "refusals": s.refusals,
            "last_error": s.last_error,
        })
    }
}
