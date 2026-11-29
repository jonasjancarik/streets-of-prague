mod assets;
mod audio;
mod test_server;
use anyhow::{Context, Result};
use clap::Parser;
use glam::{Mat4, Vec3, Vec4};
use sop_app::Scene;
use sop_app::mvp::{Command, Mvp};
use sop_core::Camera;
use sop_core::{
    driving::Controls,
    play::{Game, View},
};
use sop_render::Renderer;
use sop_render::actors::Pose;
use sop_render::capabilities::Profile;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

#[derive(Parser, Debug)]
#[command(about = "Native Újezd third-person walking and Physical driving MVP")]
struct Options {
    #[arg(long, default_value = "../public/data/ujezd_now")]
    data: String,
    #[arg(long, default_value = "2_1")]
    tile: String,
    /// tile, top (normal 100 m overhead), or eye (1.6 m pedestrian)
    #[arg(long, default_value="tile", value_parser=["tile","top","eye"])]
    camera: String,
    /// Map east,north coordinates for the diagnostic camera
    #[arg(long, value_delimiter = ',')]
    at: Vec<f64>,
    /// Compass bearing for the eye-height diagnostic camera (0 north, 90 east)
    #[arg(long, default_value_t = 0.0)]
    heading: f64,
    #[arg(long)]
    capture: Option<PathBuf>,
    /// Exit after this many presented frames (0: interactive)
    #[arg(long, default_value_t = 0)]
    frames: u64,
    /// Exercise resize, minimize/restore, suspend/resume; exit after capture
    #[arg(long)]
    lifecycle_smoke: bool,
    #[arg(long)]
    inspect: bool,
    /// Native direct-draw baseline, or portable layout/limits diagnostic
    #[arg(long, default_value="native", value_parser=["native", "portable"])]
    profile: String,
    /// Run the Stage 1 single-tile diagnostic instead of the playable MVP
    #[arg(long)]
    foundation: bool,
    #[arg(long, default_value = "../public")]
    assets: String,
    #[arg(long)]
    test_port: Option<u16>,
    /// Advance simulation only through the opt-in test API
    #[arg(long)]
    scripted: bool,
    #[arg(long)]
    mute: bool,
    #[arg(long, default_value_t = 1280)]
    width: u32,
    #[arg(long, default_value_t = 800)]
    height: u32,
}
enum Event {
    Loaded(Arc<Scene>),
    LoadedMvp(Arc<Mvp>, Vec<audio::Clip>),
    Command(Command, tokio::sync::oneshot::Sender<serde_json::Value>),
    Ready(u64, Box<Gpu>),
    Failed(Option<u64>, String),
}
struct Gpu {
    renderer: Renderer,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    depth: wgpu::TextureView,
}
impl Gpu {
    fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&self.renderer.device, &self.config);
        self.depth = self
            .renderer
            .texture(size.width, size.height, true)
            .create_view(&Default::default());
        tracing::info!(width = size.width, height = size.height, "surface resized");
    }
}
struct App {
    options: Options,
    runtime: tokio::runtime::Runtime,
    proxy: EventLoopProxy<Event>,
    display: winit::event_loop::OwnedDisplayHandle,
    window: Option<Arc<Window>>,
    scene: Option<Arc<Scene>>,
    mvp: Option<Arc<Mvp>>,
    game: Game,
    input: Controls,
    keys: std::collections::HashSet<KeyCode>,
    last_frame: Instant,
    sound: Option<audio::Sound>,
    mouse_down: bool,
    mouse_position: Option<(f64, f64)>,
    gpu: Option<Box<Gpu>>,
    initializing: bool,
    generation: u64,
    suspended: bool,
    occluded: bool,
    camera: Option<Camera>,
    frames: u64,
    counter: Instant,
    counter_frames: u64,
    started: Option<Instant>,
    smoke_step: u32,
    capture_done: bool,
    failure: Option<String>,
    launched: Instant,
    ready_ms: Option<f64>,
    frame_times: Vec<f64>,
}
impl App {
    fn initialize(&mut self) {
        if self.suspended || self.initializing || self.gpu.is_some() {
            return;
        }
        let Some(window) = &self.window else {
            return;
        };
        if self.scene.is_none() && self.mvp.is_none() {
            return;
        }
        self.initializing = true;
        let window = window.clone();
        let scene = self.scene.clone();
        let mvp = self.mvp.clone();
        let proxy = self.proxy.clone();
        let generation = self.generation;
        let profile = if self.options.profile == "native" {
            Profile::Native
        } else {
            Profile::Portable
        };
        // winit window handles must be accessed on the event-loop thread.
        let mut descriptor =
            wgpu::InstanceDescriptor::new_with_display_handle(Box::new(self.display.clone()));
        descriptor.flags = wgpu::InstanceFlags::debugging();
        let instance = wgpu::Instance::new(descriptor);
        let size = window.inner_size();
        let surface = match instance.create_surface(window) {
            Ok(surface) => surface,
            Err(error) => {
                let _ = proxy.send_event(Event::Failed(
                    Some(generation),
                    format!("create window surface: {error}"),
                ));
                return;
            }
        };
        self.runtime.spawn(async move {
            let result: Result<Gpu> = async {
                let mesh = if let Some(mvp) = &mvp {
                    &mvp.world.mesh
                } else {
                    &scene.as_ref().context("no scene")?.mesh
                };
                let mut renderer = Renderer::new(&instance, Some(&surface), mesh, profile).await?;
                if let Some(mvp) = &mvp {
                    renderer.prepare_foreground(&mvp.avatar, &mvp.car).await?;
                }
                let mut config = surface
                    .get_default_config(&renderer.adapter, size.width.max(1), size.height.max(1))
                    .context("surface capabilities")?;
                config.format = renderer.format;
                config.present_mode = wgpu::PresentMode::AutoVsync;
                surface.configure(&renderer.device, &config);
                let depth = renderer
                    .texture(config.width, config.height, true)
                    .create_view(&Default::default());
                Ok(Gpu {
                    renderer,
                    surface,
                    config,
                    depth,
                })
            }
            .await;
            let event = match result {
                Ok(gpu) => Event::Ready(generation, Box::new(gpu)),
                Err(e) => Event::Failed(Some(generation), format!("{e:#}")),
            };
            let _ = proxy.send_event(event);
        });
    }
    fn set_camera(&mut self, mode: &str) {
        if let Some(scene) = &self.scene {
            let mut camera = scene.camera(mode == "eye");
            if self.options.at.len() == 2 {
                let [x, y] = [self.options.at[0], self.options.at[1]];
                let b = scene.tile.r#box;
                let h = scene.grid.sample(x - b[0], y - b[1]);
                let delta = [
                    x - camera.target[0],
                    h - camera.target[1],
                    -y - camera.target[2],
                ];
                if mode == "eye" {
                    camera = Camera {
                        eye: [x, h + 1.6, -y],
                        target: [x + 40.0, h + 1.6, -y - 25.0],
                        up: [0.0, 1.0, 0.0],
                        fov: 55.,
                    };
                } else {
                    for (k, d) in delta.iter().enumerate() {
                        camera.eye[k] += d;
                        camera.target[k] += d;
                    }
                }
            }
            if mode == "top" {
                camera.eye = [
                    camera.target[0],
                    camera.target[1] + 100.0,
                    camera.target[2] + 0.001,
                ];
                camera.up = [0.0, 0.0, -1.0];
            }
            if mode == "eye" {
                let bearing = self.options.heading.to_radians();
                camera.target = [
                    camera.eye[0] + bearing.sin() * 40.0,
                    camera.eye[1],
                    camera.eye[2] - bearing.cos() * 40.0,
                ];
            }
            self.camera = Some(camera);
        }
    }
    fn capture(&self, path: &Path) -> Result<()> {
        let gpu = self.gpu.as_ref().context("GPU not ready")?;
        let r = &gpu.renderer;
        let (width, height) = (gpu.config.width, gpu.config.height);
        let texture = r.texture(width, height, false);
        let depth = r.texture(width, height, true);
        r.draw(
            &texture.create_view(&Default::default()),
            &depth.create_view(&Default::default()),
            self.camera.context("no camera")?,
            width,
            height,
        );
        let stride = (width * 4).div_ceil(256) * 256;
        let buffer = r.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("capture readback"),
            size: stride as u64 * height as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = r.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: Default::default(),
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        r.queue.submit([encoder.finish()]);
        let (send, recv) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = send.send(result);
            });
        r.device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(10)),
            })
            .context("capture GPU wait")?;
        recv.recv().context("capture callback")??;
        let mapped = buffer.slice(..).get_mapped_range()?;
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for row in mapped.chunks(stride as usize) {
            pixels.extend_from_slice(&row[..width as usize * 4]);
        }
        if matches!(
            r.format,
            wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Bgra8Unorm
        ) {
            for p in pixels.as_chunks_mut::<4>().0 {
                p.swap(0, 2);
            }
        }
        drop(mapped);
        buffer.unmap();
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        let mut encoder = png::Encoder::new(
            std::io::BufWriter::new(std::fs::File::create(path)?),
            width,
            height,
        );
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&pixels)?;
        let camera = self.camera.context("no camera")?;
        let mut record = if let Some(mvp) = &self.mvp {
            serde_json::json!({"area":mvp.world.index.area,"built":mvp.world.index.built,"tiles":mvp.world.tiles.len(),"terrain_triangles":mvp.world.terrain_triangles,"building_triangles":mvp.world.building_triangles,"surface_triangles":mvp.world.surface_triangles,"game":self.game})
        } else {
            let scene = self.scene.as_ref().context("no scene")?;
            serde_json::json!({"area":scene.index.area,"built":scene.index.built,"tile":[scene.tile.i,scene.tile.j],"box":scene.tile.r#box,"terrain_triangles":scene.terrain_triangles,"building_triangles":scene.building_triangles})
        };
        record["camera"] = serde_json::json!({"eye":camera.eye,"target":camera.target,"up":camera.up,"fov":camera.fov});
        record["size"] = serde_json::json!([width, height]);
        record["frames"] = self.frames.into();
        record["adapter"] = format!("{:?}", r.adapter.get_info()).into();
        record["profile"] = format!("{:?}", r.capabilities.profile).into();
        record["lifecycle_step"] = self.smoke_step.into();
        std::fs::write(
            path.with_extension("json"),
            serde_json::to_vec_pretty(&record)?,
        )?;
        tracing::info!(path=%path.display(),width,height,"capture saved");
        Ok(())
    }
    fn refresh(&mut self, dt: f64) {
        let Some(mvp) = &self.mvp else {
            return;
        };
        if self.game.car.physical.is_none() {
            self.game.car.velocity(
                Controls {
                    handbrake: true,
                    ..Default::default()
                },
                &mvp.world,
                1. / 240.,
            );
        }
        self.camera = Some(self.game.camera(&mvp.world, dt));
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        let g = &self.game;
        let w = &g.walker;
        let model = Mat4::from_translation(Vec3::new(
            w.x as f32,
            mvp.world.ground(w.x, w.y) as f32,
            -w.y as f32,
        )) * Mat4::from_rotation_y(w.h as f32);
        gpu.renderer.pose(
            0,
            &Pose {
                model: model.to_cols_array_2d(),
                bones: mvp
                    .avatar
                    .bones(g.elapsed, w.phase, w.speed.abs().min(1.) as f32),
            },
        );
        let c = &g.car;
        let axis = |a: [f64; 3]| Vec4::new(a[0] as f32, a[2] as f32, -a[1] as f32, 0.);
        let model = Mat4::from_cols(
            axis(c.axes[0]),
            axis(c.axes[2]),
            -axis(c.axes[1]),
            Vec4::new(
                c.origin[0] as f32,
                c.origin[2] as f32,
                -c.origin[1] as f32,
                1.,
            ),
        );
        gpu.renderer.pose(
            1,
            &Pose {
                model: model.to_cols_array_2d(),
                bones: mvp.car.bones(0., 0., 0.),
            },
        );
        gpu.renderer.avatar_visible(!g.driving);
        gpu.renderer.hud(
            &[
                format!(
                    "UJEZD - {}  {}",
                    if g.paused {
                        "PAUSED"
                    } else if g.driving {
                        "PHYSICAL"
                    } else {
                        "WALK"
                    },
                    if g.driving {
                        format!("{:03.0} KM/H", c.speed() * 3.6)
                    } else {
                        String::new()
                    }
                ),
                "WASD MOVE   SHIFT RUN   SPACE HANDBRAKE".into(),
                format!(
                    "E {}   P PAUSE   R RESET",
                    if g.driving { "EXIT CAR" } else { "ENTER CAR" }
                ),
                "RIGHT MOUSE ORBIT   C CENTRE   1 TPV  2 TOP  3 EYE".into(),
            ],
            gpu.config.width,
            gpu.config.height,
        );
    }
    fn command(&mut self, command: Command, event_loop: &ActiveEventLoop) -> serde_json::Value {
        if matches!(command, Command::Shutdown) {
            event_loop.exit();
            return serde_json::json!({"ok":true});
        }
        if matches!(command, Command::Metrics) {
            let mut sorted = self.frame_times.clone();
            sorted.sort_by(f64::total_cmp);
            let at = |q: f64| {
                sorted
                    .get(((sorted.len().saturating_sub(1)) as f64 * q).ceil() as usize)
                    .copied()
                    .unwrap_or(0.)
            };
            return serde_json::json!({"ready_ms":self.ready_ms,"size":self.gpu.as_ref().map(|g|[g.config.width,g.config.height]),"p95_ms":at(0.95),"p99_ms":at(0.99),"max_ms":sorted.last(),"over_50_ms":sorted.iter().filter(|&&t|t>50.).count(),"raw_frame_ms":self.frame_times});
        }
        let Some(mvp) = &self.mvp else {
            return serde_json::json!({"ready":false});
        };
        let mut error = None;
        let mut camera_dt = 0.;
        match command {
            Command::Input { input } => {
                if input.throttle.abs() <= 1. && input.steer.abs() <= 1. {
                    self.input = input;
                } else {
                    error = Some("controls must be in -1..1".to_string());
                }
            }
            Command::Step { dt, input } => {
                if !self.options.scripted {
                    error = Some("step requires --scripted".into());
                } else if dt.is_finite()
                    && dt > 0.
                    && dt <= 0.05
                    && input.throttle.abs() <= 1.
                    && input.steer.abs() <= 1.
                {
                    self.input = input;
                    self.game.tick(&mvp.world, input, dt);
                    camera_dt = dt;
                } else {
                    error = Some("invalid step or controls".into());
                }
            }
            Command::Interact => {
                if !self.game.interact(&mvp.world) {
                    error = Some("interaction blocked, too far away or moving".into());
                }
            }
            Command::Pause { value } => self.game.paused = value.unwrap_or(!self.game.paused),
            Command::Reset => {
                self.game.reset();
                self.input = Controls::default();
            }
            Command::View { view } => {
                self.game.view = view;
                self.game.camera.fresh = true;
            }
            Command::Orbit { yaw, pitch } => {
                if yaw.is_finite() && pitch.is_finite() {
                    self.game.orbit(yaw, pitch);
                } else {
                    error = Some("nonfinite camera".into());
                }
            }
            Command::Place { x, y, h, driving } => {
                if h.is_finite() && !mvp.world.blocked(x, y) {
                    self.game.reset();
                    self.game.driving = driving;
                    if driving {
                        self.game.car = sop_core::driving::Car::new(x, y, h);
                    } else {
                        self.game.walker.x = x;
                        self.game.walker.y = y;
                        self.game.walker.h = h;
                    }
                } else {
                    error = Some("placement is outside safe ground".into());
                }
            }
            Command::Capture { path } => {
                self.refresh(0.);
                if let Err(e) = self.capture(Path::new(&path)) {
                    error = Some(format!("{e:#}"));
                }
            }
            Command::Status | Command::Shutdown | Command::Metrics => {}
        }
        if let Some(error) = error {
            return serde_json::json!({"error":error});
        }
        self.refresh(camera_dt);
        let mvp = self.mvp.as_ref().unwrap();
        let (x, y) = if self.game.driving {
            (self.game.car.x, self.game.car.y)
        } else {
            (self.game.walker.x, self.game.walker.y)
        };
        serde_json::json!({"ready":self.gpu.is_some(),"handling":"physical","game":self.game,"ground":mvp.world.ground(x,y),"blocked":mvp.world.blocked(x,y),"camera_blocked":self.camera.map(|c|mvp.world.blocked(c.eye[0],-c.eye[2])),"camera":self.camera.map(|c|serde_json::json!({"eye":c.eye,"target":c.target,"fov":c.fov})),"frames":self.frames})
    }
    fn fail(&mut self, event_loop: &ActiveEventLoop, message: String) {
        tracing::error!(%message);
        self.failure = Some(message);
        event_loop.exit();
    }
}
impl ApplicationHandler<Event> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.suspended = false;
        if self.window.is_none() {
            match event_loop.create_window(
                Window::default_attributes()
                    .with_title("Streets of Prague — loading tile")
                    .with_inner_size(PhysicalSize::new(self.options.width, self.options.height)),
            ) {
                Ok(window) => self.window = Some(Arc::new(window)),
                Err(e) => {
                    self.fail(event_loop, e.to_string());
                    return;
                }
            }
        }
        self.initialize();
    }
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.suspended = true;
        self.generation += 1;
        self.initializing = false;
        self.gpu = None;
        tracing::info!("suspended: surface released");
    }
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        match event {
            Event::Command(command, reply) => {
                let value = self.command(command, event_loop);
                let _ = reply.send(value);
            }
            Event::LoadedMvp(mvp, clips) => {
                self.game.tick(&mvp.world, Controls::default(), 1. / 60.);
                self.mvp = Some(mvp);
                if !self.options.mute {
                    match audio::Sound::open(clips) {
                        Ok(sound) => self.sound = Some(sound),
                        Err(error) => tracing::warn!(%error,"audio output unavailable"),
                    }
                }
                self.initialize();
            }
            Event::Loaded(scene) => {
                self.scene = Some(scene);
                let mode = self.options.camera.clone();
                self.set_camera(&mode);
                self.initialize();
            }
            Event::Ready(generation, mut gpu) => {
                if generation != self.generation || self.suspended {
                    return;
                }
                self.initializing = false;
                if let Some(window) = &self.window {
                    gpu.resize(window.inner_size());
                    window.request_redraw();
                }
                self.gpu = Some(gpu);
                self.last_frame = Instant::now();
                self.refresh(0.);
                self.counter = Instant::now();
                self.counter_frames = 0;
                if self.started.is_none() {
                    self.started = Some(Instant::now());
                    self.ready_ms = Some(self.launched.elapsed().as_secs_f64() * 1000.);
                }
            }
            Event::Failed(generation, message) => {
                if generation.is_none_or(|generation| generation == self.generation) {
                    self.fail(event_loop, message);
                }
            }
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gpu) = &mut self.gpu {
                    gpu.resize(size);
                }
            }
            WindowEvent::Occluded(value) => {
                self.occluded = value;
                tracing::info!(value, "window occlusion");
            }
            WindowEvent::Focused(false) => {
                self.keys.clear();
                self.input = Controls::default();
                self.mouse_down = false;
                self.last_frame = Instant::now();
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Right,
                ..
            } => {
                self.mouse_down = state == ElementState::Pressed;
            }
            WindowEvent::CursorMoved { position, .. } => {
                if self.mouse_down
                    && let Some((x, y)) = self.mouse_position
                {
                    self.game.orbit(
                        self.game.orbit_yaw - (position.x - x) * 0.005,
                        self.game.orbit_pitch - (position.y - y) * 0.003,
                    );
                }
                self.mouse_position = Some((position.x, position.y));
            }
            WindowEvent::KeyboardInput { event, .. } if self.mvp.is_some() => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    if event.state == ElementState::Pressed {
                        self.keys.insert(key);
                    } else {
                        self.keys.remove(&key);
                    }
                    self.input = Controls {
                        throttle: (self.keys.contains(&KeyCode::KeyW)
                            || self.keys.contains(&KeyCode::ArrowUp))
                            as u8 as f64
                            - (self.keys.contains(&KeyCode::KeyS)
                                || self.keys.contains(&KeyCode::ArrowDown))
                                as u8 as f64,
                        steer: (self.keys.contains(&KeyCode::KeyA)
                            || self.keys.contains(&KeyCode::ArrowLeft))
                            as u8 as f64
                            - (self.keys.contains(&KeyCode::KeyD)
                                || self.keys.contains(&KeyCode::ArrowRight))
                                as u8 as f64,
                        handbrake: self.keys.contains(&KeyCode::Space),
                        run: self.keys.contains(&KeyCode::ShiftLeft),
                    };
                    if event.state == ElementState::Pressed && !event.repeat {
                        match key {
                            KeyCode::Escape => event_loop.exit(),
                            KeyCode::KeyE => {
                                if let Some(mvp) = &self.mvp {
                                    self.game.interact(&mvp.world);
                                }
                            }
                            KeyCode::KeyP => self.game.paused = !self.game.paused,
                            KeyCode::KeyR => self.game.reset(),
                            KeyCode::Digit1 => self.game.view = View::Third,
                            KeyCode::Digit2 => self.game.view = View::Overhead,
                            KeyCode::Digit3 => self.game.view = View::Eye,
                            KeyCode::KeyQ => self.game.orbit_yaw += 0.4,
                            KeyCode::KeyC => {
                                self.game.orbit_yaw = 0.;
                                self.game.orbit_pitch = 0.;
                            }
                            KeyCode::F12 => {
                                self.refresh(0.);
                                if let Err(error) =
                                    self.capture(Path::new("../screenshots/rust-stage2.png"))
                                {
                                    tracing::error!(%error);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    match key {
                        KeyCode::Escape => event_loop.exit(),
                        KeyCode::Digit1 => self.set_camera("tile"),
                        KeyCode::Digit2 => self.set_camera("eye"),
                        KeyCode::Digit3 => self.set_camera("top"),
                        KeyCode::F12 => {
                            if let Err(e) =
                                self.capture(Path::new("../screenshots/rust-phase1.png"))
                            {
                                self.fail(event_loop, format!("{e:#}"));
                            }
                        }
                        _ => {
                            if let Some(c) = &mut self.camera {
                                let delta = match key {
                                    KeyCode::KeyW => [0.0, 0.0, -5.0],
                                    KeyCode::KeyS => [0.0, 0.0, 5.0],
                                    KeyCode::KeyA => [-5.0, 0.0, 0.0],
                                    KeyCode::KeyD => [5.0, 0.0, 0.0],
                                    _ => [0.0; 3],
                                };
                                for (k, d) in delta.iter().enumerate() {
                                    c.eye[k] += d;
                                    c.target[k] += d;
                                }
                                if key == KeyCode::Equal || key == KeyCode::Minus {
                                    let scale = if key == KeyCode::Equal { 0.85 } else { 1.15 };
                                    for k in 0..3 {
                                        c.eye[k] = c.target[k] + (c.eye[k] - c.target[k]) * scale;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = (now - self.last_frame).as_secs_f64();
                self.last_frame = now;
                if self.started.is_some()
                    && self.gpu.is_some()
                    && !self.occluded
                    && !self.suspended
                    && self.frame_times.len() < 216_000
                {
                    self.frame_times.push(dt * 1000.);
                }
                if self.mvp.is_some() {
                    if !self.options.scripted
                        && !self.suspended
                        && !self.occluded
                        && let Some(mvp) = &self.mvp
                    {
                        self.game.tick(&mvp.world, self.input, dt);
                    }
                    self.refresh(if self.options.scripted {
                        0.
                    } else {
                        dt.min(0.05)
                    });
                    if let Some(sound) = &self.sound {
                        sound.update(&self.game, self.input);
                    }
                }
                let Some(window) = &self.window else {
                    return;
                };
                let size = window.inner_size();
                if self.suspended
                    || self.occluded
                    || window.is_minimized() == Some(true)
                    || size.width == 0
                    || size.height == 0
                {
                    return;
                }
                let (Some(gpu), Some(camera)) = (&mut self.gpu, self.camera) else {
                    return;
                };
                match gpu.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(frame)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                        gpu.renderer.draw(
                            &frame.texture.create_view(&Default::default()),
                            &gpu.depth,
                            camera,
                            gpu.config.width,
                            gpu.config.height,
                        );
                        gpu.renderer.queue.present(frame);
                        self.frames += 1;
                        self.counter_frames += 1;
                    }
                    wgpu::CurrentSurfaceTexture::Outdated => gpu.resize(size),
                    wgpu::CurrentSurfaceTexture::Lost => {
                        self.generation += 1;
                        self.gpu = None;
                        self.initialize();
                        return;
                    }
                    wgpu::CurrentSurfaceTexture::Timeout
                    | wgpu::CurrentSurfaceTexture::Occluded => return,
                    wgpu::CurrentSurfaceTexture::Validation => {
                        self.fail(event_loop, "surface validation error".into());
                        return;
                    }
                }
                if self.counter.elapsed() >= Duration::from_secs(1) {
                    let fps = self.counter_frames as f64 / self.counter.elapsed().as_secs_f64();
                    window.set_title(&format!(
                        "Streets of Prague | {} | {:.0} km/h | {:.0} fps | {} triangles",
                        if self.game.driving {
                            "Physical driving"
                        } else {
                            "Walking"
                        },
                        self.game.car.speed() * 3.6,
                        fps,
                        gpu.renderer.vertex_count / 3
                    ));
                    tracing::info!(
                        frames = self.frames,
                        fps,
                        triangles = gpu.renderer.vertex_count / 3,
                        "frame counters"
                    );
                    self.counter = Instant::now();
                    self.counter_frames = 0;
                }
                let done = if self.options.lifecycle_smoke {
                    self.smoke_step >= 5
                } else {
                    self.options.frames > 0 && self.frames >= self.options.frames
                };
                if !self.capture_done
                    && (done
                        || (self.options.capture.is_some()
                            && self.options.frames == 0
                            && !self.options.lifecycle_smoke))
                {
                    if let Some(path) = &self.options.capture
                        && let Err(e) = self.capture(path)
                    {
                        self.fail(event_loop, format!("{e:#}"));
                        return;
                    }
                    self.capture_done = true;
                    if done {
                        event_loop.exit();
                    }
                }
            }
            _ => {}
        }
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.options.lifecycle_smoke
            && let Some(start) = self.started
        {
            let elapsed = start.elapsed().as_millis();
            match self.smoke_step {
                0 if elapsed > 500 => {
                    if let Some(w) = &self.window {
                        let _ = w.request_inner_size(PhysicalSize::new(960, 540));
                    }
                    self.smoke_step = 1;
                }
                1 if elapsed > 1000 => {
                    if let Some(w) = &self.window {
                        w.set_minimized(true);
                    }
                    self.smoke_step = 2;
                    tracing::info!("smoke: minimized");
                }
                2 if elapsed > 1500 => {
                    if let Some(w) = &self.window {
                        w.set_minimized(false);
                    }
                    self.smoke_step = 3;
                    tracing::info!("smoke: restored");
                }
                3 if elapsed > 2000 => {
                    self.suspended(event_loop);
                    self.smoke_step = 4;
                }
                4 if elapsed > 2200 => {
                    self.resumed(event_loop);
                    self.smoke_step = 5;
                }
                _ => {}
            }
        }
        let rendering = !self.suspended
            && !self.occluded
            && self.gpu.is_some()
            && self.window.as_ref().is_some_and(|w| {
                w.is_minimized() != Some(true)
                    && w.inner_size().width > 0
                    && w.inner_size().height > 0
            });
        if rendering {
            self.window.as_ref().unwrap().request_redraw();
            // FIFO presentation paces rendering; an extra timer would add latency.
            event_loop.set_control_flow(ControlFlow::Poll);
        } else if self.options.lifecycle_smoke {
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + Duration::from_millis(16),
            ));
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}
fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                "sop_native=info,sop_app=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn".into()
            }),
        )
        .init();
    let options = Options::parse();
    let (i, j) = options.tile.split_once('_').context("--tile must be i_j")?;
    let (i, j) = (i.parse::<u32>()?, j.parse::<u32>()?);
    anyhow::ensure!(
        (options.at.is_empty() || options.at.len() == 2)
            && options.at.iter().all(|v| v.is_finite())
            && options.heading.is_finite(),
        "--at must contain two finite coordinates: east,north; --heading must be finite"
    );
    let assets = assets::Assets::new(&options.data)?;
    let runtime = tokio::runtime::Runtime::new()?;
    if options.inspect {
        let scene = runtime.block_on(sop_app::load_scene(&assets, i, j))?;
        println!(
            "{} {}_{}: {} terrain, {} building triangles; box {:?}",
            scene.index.area,
            i,
            j,
            scene.terrain_triangles,
            scene.building_triangles,
            scene.tile.r#box
        );
        return Ok(());
    }
    let event_loop = EventLoop::<Event>::with_user_event().build()?;
    let proxy = event_loop.create_proxy();
    let loader_proxy = proxy.clone();
    if let Some(port) = options.test_port {
        let proxy = proxy.clone();
        runtime.spawn(async move {
            if let Err(error) = test_server::serve(port, proxy.clone()).await {
                let _ = proxy.send_event(Event::Failed(None, format!("test API: {error:#}")));
            }
        });
    }
    let model_assets = assets::Assets::new(&options.assets)?;
    let foundation = options.foundation;
    let mute = options.mute;
    runtime.spawn(async move {
        let result: Result<Event> = async {
            if foundation {
                Ok(Event::Loaded(Arc::new(
                    sop_app::load_scene(&assets, i, j).await?,
                )))
            } else {
                let mvp = sop_app::mvp::load(&assets, &model_assets).await?;
                let clips = if mute {
                    Vec::new()
                } else {
                    audio::clips(&model_assets).await?
                };
                Ok(Event::LoadedMvp(Arc::new(mvp), clips))
            }
        }
        .await;
        let event = match result {
            Ok(event) => event,
            Err(e) => Event::Failed(None, format!("{e:#}")),
        };
        let _ = loader_proxy.send_event(event);
    });
    let mut app = App {
        options,
        runtime,
        display: event_loop.owned_display_handle(),
        proxy,
        window: None,
        scene: None,
        mvp: None,
        game: Game::default(),
        input: Controls::default(),
        keys: std::collections::HashSet::new(),
        last_frame: Instant::now(),
        sound: None,
        mouse_down: false,
        mouse_position: None,
        gpu: None,
        initializing: false,
        generation: 0,
        suspended: false,
        occluded: false,
        camera: None,
        frames: 0,
        counter: Instant::now(),
        counter_frames: 0,
        started: None,
        smoke_step: 0,
        capture_done: false,
        failure: None,
        launched: Instant::now(),
        ready_ms: None,
        frame_times: Vec::new(),
    };
    event_loop.run_app(&mut app)?;
    if let Some(error) = app.failure {
        anyhow::bail!(error);
    }
    Ok(())
}

#[cfg(test)]
mod audio_probe {
    use rodio::Source;
    #[test]
    fn native_pcm_decoder_preserves_rate_and_samples() {
        let samples = [0_i16, 8192, -8192, 0];
        let mut wav = Vec::from(&b"RIFF"[..]);
        wav.extend(44_u32.to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16_u32.to_le_bytes());
        wav.extend(1_u16.to_le_bytes());
        wav.extend(1_u16.to_le_bytes());
        wav.extend(8000_u32.to_le_bytes());
        wav.extend(16000_u32.to_le_bytes());
        wav.extend(2_u16.to_le_bytes());
        wav.extend(16_u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend(8_u32.to_le_bytes());
        for sample in samples {
            wav.extend(sample.to_le_bytes());
        }
        let decoder = rodio::Decoder::try_from(std::io::Cursor::new(wav)).unwrap();
        assert_eq!(decoder.channels().get(), 1);
        assert_eq!(decoder.sample_rate().get(), 8000);
        assert_eq!(decoder.collect::<Vec<_>>(), [0.0, 0.25, -0.25, 0.0]);
    }
}
