//! Browser GPU lifetime, rebuilt without replacing simulation or Source saves.
use anyhow::{Context, Result, bail, ensure};
use sop_app::mvp::Mvp;
use sop_render::{Renderer, capabilities::Profile};
pub(super) struct BrowserGpu {
    pub surface: wgpu::Surface<'static>,
    pub renderer: Renderer,
    pub config: wgpu::SurfaceConfiguration,
    pub depth: wgpu::TextureView,
}
impl BrowserGpu {
    pub async fn prepare(
        canvas: web_sys::HtmlCanvasElement,
        mvp: &Mvp,
        backend: &str,
    ) -> Result<Self> {
        let backends = match backend {
            "webgpu" => wgpu::Backends::BROWSER_WEBGPU,
            "webgl2" => wgpu::Backends::GL,
            _ => bail!("browser backend must be webgpu or webgl2"),
        };
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = backends;
        let instance = wgpu::Instance::new(descriptor);
        let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))?;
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

        Ok(Self {
            surface,
            renderer,
            config,
            depth,
        })
    }
    pub fn resize(&mut self, width: u32, height: u32) -> Result<()> {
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
}
