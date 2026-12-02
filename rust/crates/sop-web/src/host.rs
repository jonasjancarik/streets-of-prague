//! Browser owns presentation scheduling and inputs; shared Core owns movement.
use crate::browser::FetchAssets;
use anyhow::{Context, Result, bail, ensure};
use sop_app::mvp::Mvp;
use sop_core::{
    driving::Controls,
    play::{Game, View},
    presentation::ModelId,
};
use sop_render::{Renderer, actors::Pose, capabilities::Profile};
use sop_world::models::{ActionSample, BakedSample, PoseEvaluator};
use wasm_bindgen::prelude::*;

fn js_error(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}

/// Initial B1 host with bounded Source-format persistence. Wider native content
/// and browser release gates remain separate; no private Game saves are written.
#[wasm_bindgen]
pub struct WebGame {
    surface: wgpu::Surface<'static>,
    renderer: Renderer,
    config: wgpu::SurfaceConfiguration,
    depth: wgpu::TextureView,
    mvp: Mvp,
    game: Game,
    avatar: PoseEvaluator,
    car: PoseEvaluator,
    accumulator: f64,
    frames: u64,
    steps: u64,
    backend: String,
    unavailable_frames: u8,
    session: crate::session::Session,
}

#[wasm_bindgen]
impl WebGame {
    /// Fetch actual bounded Újezd data and canonical actor assets, then prepare
    /// the same retained renderer used by native. No JavaScript game mirror.
    pub async fn create(
        canvas: web_sys::HtmlCanvasElement,
        data: String,
        assets: String,
        backend: String,
        day: i32,
        seconds: f64,
        season: f64,
    ) -> Result<WebGame, JsValue> {
        let session = crate::session::Session::new(day, seconds, season).map_err(js_error)?;
        Self::prepare(canvas, data, assets, backend, session)
            .await
            .map_err(js_error)
    }

    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), JsValue> {
        self.configure(width, height).map_err(js_error)
    }

    pub fn pause(&mut self, paused: bool) {
        self.game.paused = paused;
        self.accumulator = 0.;
    }

    pub fn interact(&mut self) -> bool {
        if self.game.paused {
            return false;
        }
        self.game.interact(self.mvp.world.as_ref())
    }

    pub fn view(&mut self, view: &str) -> Result<(), JsValue> {
        self.game.view = match view {
            "third" => View::Third,
            "eye" => View::Eye,
            "overhead" => View::Overhead,
            _ => return Err(js_error("unknown camera view")),
        };
        Ok(())
    }

    pub fn orbit(&mut self, yaw: f64, pitch: f64) -> Result<(), JsValue> {
        if !yaw.is_finite() || !pitch.is_finite() {
            return Err(js_error("nonfinite orbit"));
        }
        self.game.orbit(yaw, pitch);
        Ok(())
    }

    /// Same fixed 1/60s Core steps under RAF or accelerated correctness control.
    /// At most eight steps per call; hidden/paused time never becomes catch-up.
    pub fn frame(
        &mut self,
        dt: f64,
        throttle: f64,
        steer: f64,
        brake: bool,
        run: bool,
        strafe: bool,
    ) -> Result<(), JsValue> {
        self.advance(dt, throttle, steer, brake, run, strafe)
            .map_err(js_error)
    }

    pub fn status(&self) -> Result<String, JsValue> {
        self.snapshot().map_err(js_error)
    }

    pub fn export_source(&self, at: f64) -> Result<String, JsValue> {
        self.session
            .capture(&self.mvp, &self.game, at)
            .and_then(|d| Ok(sop_app::persistence::encode(&d)?))
            .map_err(js_error)
    }
    pub fn import_source(&mut self, raw: &str) -> Result<(), JsValue> {
        self.session
            .restore(&self.mvp, &mut self.game, raw)
            .map_err(js_error)?;
        self.accumulator = 0.;
        Ok(())
    }
    pub fn save_slot(&mut self, slot: &str, at: f64) -> Result<String, JsValue> {
        slot_key(slot).map_err(js_error)?;
        let store = storage().map_err(js_error)?;
        let key = sop_app::persistence::key(slot);
        if let Some(old) = store.get_item(&key)?
            && !matches!(
                sop_app::persistence::check(&old, &self.mvp.world.index.area),
                sop_app::persistence::Check::Ok(_)
            )
        {
            return Err(js_error(
                "existing slot is unreadable or belongs to another area; original retained",
            ));
        }
        let data = self
            .session
            .capture(&self.mvp, &self.game, at)
            .map_err(js_error)?;
        let raw = sop_app::persistence::encode(&data).map_err(js_error)?;
        store.set_item(&key, &raw)?; // Quota/permission errors leave the old value intact.
        self.session.baseline = Some(data);
        Ok(raw)
    }
    pub fn load_slot(&mut self, slot: &str) -> Result<(), JsValue> {
        slot_key(slot).map_err(js_error)?;
        let raw = storage()
            .map_err(js_error)?
            .get_item(&sop_app::persistence::key(slot))?
            .ok_or_else(|| js_error("save slot not found"))?;
        self.import_source(&raw)
    }
}

fn slot_key(slot: &str) -> Result<()> {
    ensure!(
        slot == "auto"
            || slot.strip_prefix("hand:").is_some_and(|s| !s.is_empty()
                && s.len() <= 20
                && s.bytes().all(|c| c.is_ascii_digit())),
        "invalid Source slot"
    );
    Ok(())
}
fn storage() -> Result<web_sys::Storage> {
    web_sys::window()
        .context("no browser window")?
        .local_storage()
        .map_err(|e| anyhow::anyhow!("browser storage: {e:?}"))?
        .context("browser storage unavailable")
}

impl WebGame {
    async fn prepare(
        canvas: web_sys::HtmlCanvasElement,
        data: String,
        assets: String,
        backend: String,
        session: crate::session::Session,
    ) -> Result<Self> {
        let backends = match backend.as_str() {
            "webgpu" => wgpu::Backends::BROWSER_WEBGPU,
            "webgl2" => wgpu::Backends::GL,
            _ => bail!("browser backend must be webgpu or webgl2"),
        };
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = backends;
        let instance = wgpu::Instance::new(descriptor);
        let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))?;
        let mvp = sop_app::mvp::load(&FetchAssets(data), &FetchAssets(assets)).await?;
        let chunks = sop_world::chunks::partition(&mvp.world.mesh, 64.)?;
        ensure!(
            chunks.iter().map(|c| c.bytes()).sum::<usize>() <= 256 * 1024 * 1024,
            "bounded browser world exceeds retained GPU budget"
        );
        let mut renderer = Renderer::new(
            &instance,
            Some(&surface),
            &sop_world::Mesh::default(),
            Profile::Portable,
        )
        .await?;
        renderer.prepare_streaming().await?;
        renderer.begin_streaming();
        // The Stage2 host retains one complete bounded scene, not a streaming
        // tile cache. Its page lease lasts exactly as long as this WebGame.
        let first = &mvp.world.index.tiles[0];
        let ticket = sop_world::streaming::Ticket {
            tile: sop_world::streaming::TileId(first[0], first[1]),
            generation: 1,
        };
        for chunk in &chunks {
            renderer.upload_chunk(ticket, chunk)?;
        }
        renderer.commit_tile(ticket);
        renderer.prepare_foreground(&mvp.avatar, &mvp.car).await?;
        let width = canvas.width().clamp(1, 4096);
        let height = canvas.height().clamp(1, 4096);
        let mut config = surface
            .get_default_config(&renderer.adapter, width, height)
            .context("browser canvas has no compatible surface configuration")?;
        // A WebGPU canvas exposes a linear base format. Keep the shared
        // lighting pipeline's sRGB target through an allowed texture view.
        let caps = surface.get_capabilities(&renderer.adapter);
        if caps.formats.contains(&renderer.format) {
            config.format = renderer.format;
        } else {
            let base = renderer.format.remove_srgb_suffix();
            ensure!(
                caps.formats.contains(&base),
                "canvas has no compatible sRGB render view"
            );
            config.format = base;
            config.view_formats = vec![renderer.format];
        }
        surface.configure(&renderer.device, &config);
        let depth = renderer
            .texture(width, height, true)
            .create_view(&Default::default());
        let avatar = mvp.avatar.evaluator();
        let car = mvp.car.evaluator();
        let mut game = Game::default();
        game.refresh_support(mvp.world.as_ref());
        ensure!(
            game.step_ready(mvp.world.as_ref(), 1. / 60.),
            "initial browser collision support absent"
        );
        Ok(Self {
            surface,
            renderer,
            config,
            depth,
            mvp,
            game,
            avatar,
            car,
            accumulator: 0.,
            frames: 0,
            steps: 0,
            backend,
            unavailable_frames: 0,
            session,
        })
    }

    fn configure(&mut self, width: u32, height: u32) -> Result<()> {
        ensure!(
            (1..=4096).contains(&width) && (1..=4096).contains(&height),
            "canvas extent outside bounded host"
        );
        if (width, height) != (self.config.width, self.config.height) {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.renderer.device, &self.config);
            self.depth = self
                .renderer
                .texture(width, height, true)
                .create_view(&Default::default());
        }
        Ok(())
    }

    fn advance(
        &mut self,
        dt: f64,
        throttle: f64,
        steer: f64,
        brake: bool,
        run: bool,
        strafe: bool,
    ) -> Result<()> {
        ensure!(
            dt.is_finite() && (0. ..=8. / 60.).contains(&dt),
            "frame exceeds fixed-step host allowance"
        );
        ensure!(
            throttle.is_finite() && throttle.abs() <= 1. && steer.is_finite() && steer.abs() <= 1.,
            "invalid controls"
        );
        if !self.game.paused {
            self.accumulator += dt;
            while self.accumulator + 1e-12 >= 1. / 60. {
                ensure!(
                    self.game.step_ready(self.mvp.world.as_ref(), 1. / 60.),
                    "movement awaits collision support"
                );
                self.game.tick(
                    self.mvp.world.as_ref(),
                    Controls {
                        throttle,
                        steer,
                        handbrake: brake,
                        run,
                        strafe,
                        ..Default::default()
                    },
                    1. / 60.,
                );
                self.session.advance(1. / 60.);
                self.accumulator = (self.accumulator - 1. / 60.).max(0.);
                self.steps += 1;
            }
        }
        let frame = sop_core::presentation::try_extract(&self.game, self.mvp.world.as_ref())
            .map_err(|e| anyhow::anyhow!("foreground support: {e:?}"))?;
        for actor in frame.actors {
            let a = actor.animation;
            let (slot, bones, sample) = match (actor.model, a.action) {
                (ModelId::Avatar, Some(action)) => (
                    0,
                    [[
                        [1., 0., 0., 0.],
                        [0., 1., 0., 0.],
                        [0., 0., 1., 0.],
                        [0., 0., 0., 1.],
                    ]; 64],
                    self.mvp.avatar.action_sample(ActionSample {
                        clip: action.name.as_str(),
                        time: action.t,
                        from: action.from.map(|c| c.as_str()),
                        from_time: action.ft,
                        weight: action.w,
                    })?,
                ),
                (ModelId::Avatar, None) => (
                    0,
                    *self.mvp.avatar.evaluate(
                        &mut self.avatar,
                        a.elapsed,
                        a.gait_phase,
                        a.walk_blend,
                    )?,
                    BakedSample::default(),
                ),
                (ModelId::Hatchback, _) => (
                    1,
                    *self.mvp.car.evaluate_doors(&mut self.car, a.door_angles)?,
                    BakedSample::default(),
                ),
            };
            self.renderer.pose(
                slot,
                &Pose {
                    model: actor.transform.render_matrix(),
                    bones,
                    sample,
                },
            );
        }
        self.renderer.avatar_visible(frame.actors[0].visible);
        self.renderer
            .original_hatch_visible(frame.actors[1].visible);
        self.renderer.canopy_pose(frame.canopy)?;
        self.renderer.hud(
            &[
                "STREETS OF PRAGUE".into(),
                "WASD MOVE  SHIFT RUN  E ENTER/EXIT".into(),
                "P PAUSE  V CAMERA  F5 SAVE".into(),
                "PHYSICAL".into(),
            ],
            self.config.width,
            self.config.height,
        );
        let camera = self.game.camera(
            self.mvp.world.as_ref(),
            if self.game.paused { 0. } else { dt },
        );
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(output)
            | wgpu::CurrentSurfaceTexture::Suboptimal(output) => {
                let view = output.texture.create_view(&wgpu::TextureViewDescriptor {
                    format: Some(self.renderer.format),
                    ..Default::default()
                });
                self.renderer.draw_frame(
                    &view,
                    &self.depth,
                    camera,
                    self.config.width,
                    self.config.height,
                    None,
                );
                self.renderer.queue.present(output);
                self.frames += 1;
                self.unavailable_frames = 0;
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.unavailable_frames = self.unavailable_frames.saturating_add(1);
                ensure!(
                    self.unavailable_frames <= 8,
                    "browser canvas remained unavailable after reconfiguration"
                );
                self.surface.configure(&self.renderer.device, &self.config)
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {}
            wgpu::CurrentSurfaceTexture::Validation => bail!("browser surface validation failed"),
        }
        Ok(())
    }

    fn snapshot(&self) -> Result<String> {
        Ok(serde_json::to_string(
            &serde_json::json!({"game":self.game,"handling":"physical",
            "backend":self.backend,"frames":self.frames,"fixed_steps":self.steps,
            "width":self.config.width,"height":self.config.height,
            "area":self.mvp.world.index.area,"source_saves_connected":true,"progress":self.session.progress.snapshot()}),
        )?)
    }
}
