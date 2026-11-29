mod assets;
use anyhow::{Context, Result};
use clap::Parser;
use sop_app::Scene;
use sop_core::Camera;
use sop_render::Renderer;
use sop_render::capabilities::Profile;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

#[derive(Parser, Debug)]
#[command(about = "Stage 1: one real Prague tile, terrain and IPR buildings")]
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
}
enum Event {
    Loaded(Arc<Scene>),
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
}
impl App {
    fn initialize(&mut self) {
        if self.suspended || self.initializing || self.gpu.is_some() {
            return;
        }
        let (Some(window), Some(scene)) = (&self.window, &self.scene) else {
            return;
        };
        self.initializing = true;
        let window = window.clone();
        let scene = scene.clone();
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
                let renderer =
                    Renderer::new(&instance, Some(&surface), &scene.mesh, profile).await?;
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
        let scene = self.scene.as_ref().context("no scene")?;
        let camera = self.camera.context("no camera")?;
        std::fs::write(
            path.with_extension("json"),
            serde_json::to_vec_pretty(&serde_json::json!({
                "area":scene.index.area,"built":scene.index.built,"tile":[scene.tile.i,scene.tile.j],"box":scene.tile.r#box,
                "terrain_triangles":scene.terrain_triangles,"building_triangles":scene.building_triangles,
                "camera":{"eye":camera.eye,"target":camera.target,"up":camera.up},"size":[width,height],"frames":self.frames,
            "adapter":format!("{:?}",r.adapter.get_info()),"profile":format!("{:?}",r.capabilities.profile),"lifecycle_step":self.smoke_step
            }))?,
        )?;
        tracing::info!(path=%path.display(),width,height,"capture saved");
        Ok(())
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
                    .with_inner_size(PhysicalSize::new(1280, 800)),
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
                self.counter = Instant::now();
                self.counter_frames = 0;
                if self.started.is_none() {
                    self.started = Some(Instant::now());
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
                    window.set_title(&format!("Streets of Prague | {}_{} | {:.0} fps | {} triangles | 1 tile · 2 eye · 3 overhead · WASD · +/- · F12",self.scene.as_ref().unwrap().tile.i,self.scene.as_ref().unwrap().tile.j,fps,gpu.renderer.vertex_count/3));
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
    runtime.spawn(async move {
        let event = match sop_app::load_scene(&assets, i, j).await {
            Ok(scene) => Event::Loaded(Arc::new(scene)),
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
