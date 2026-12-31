//! Only retry backend setup. Scene uploads and loading pages run once, on the winning device.
use super::{App, Event, EventLoopProxy, PhysicalSize, Profile, Renderer};
use anyhow::{Context, Result};
use wgpu::{Backends, Instance, Surface, SurfaceConfiguration};

type Candidate = (Instance, Option<Surface<'static>>);
pub type Reply = tokio::sync::oneshot::Sender<Result<Candidate>>;

pub fn plan(request: &str, windows: bool) -> (Option<Backends>, bool) {
    match request {
        "dx12" => (Some(Backends::DX12), false),
        "vulkan" => (Some(Backends::VULKAN), false),
        "auto" if windows => (Some(Backends::VULKAN), true),
        _ => (None, false),
    }
}

impl App {
    // winit window handles must be accessed on the event-loop thread.
    pub(super) fn gpu_surface(
        &self,
        backend: Option<Backends>,
        dx_wait: bool,
    ) -> Result<Candidate> {
        let window = self
            .window
            .as_ref()
            .context("viewport unavailable")?
            .window()
            .cloned();
        let mut descriptor =
            wgpu::InstanceDescriptor::new_with_display_handle(Box::new(self.display.clone()));
        descriptor.flags = sop_render::native_device_flags(self.options.debug_shaders);
        if let Some(backend) = backend {
            descriptor.backends = backend;
        }
        if !dx_wait {
            descriptor.backend_options.dx12.latency_waitable_object =
                wgpu::Dx12UseFrameLatencyWaitableObject::None;
        }
        let instance = Instance::new(descriptor);
        let surface = window
            .map(|w| instance.create_surface(w))
            .transpose()
            .context("create window surface")?;
        Ok((instance, surface))
    }
}

pub struct Setup {
    pub profile: Profile,
    pub size: PhysicalSize<u32>,
    pub immediate: bool,
    pub mailbox: bool,
    pub source_lighting: bool,
    pub dx_wait: bool,
    #[cfg(windows)]
    pub dlss_nr: bool,
}

type Ready = (
    Box<Renderer>,
    Option<Surface<'static>>,
    SurfaceConfiguration,
);

impl Setup {
    pub async fn open(
        &self,
        first: Result<Candidate>,
        fallback: bool,
        proxy: &EventLoopProxy<Event>,
        generation: u64,
        mesh: &sop_world::Mesh,
    ) -> Result<Ready> {
        // Keep the large renderer future and its result off the worker stack.
        // The caller already carries the whole scene initialization state.
        let error = match Box::pin(self.try_open(first, mesh)).await {
            Err(error) if fallback => error,
            result => return result,
        };
        tracing::warn!(reason = %format!("{error:#}"), "Vulkan initialization failed, retrying with DX12");
        let (reply, receive) = tokio::sync::oneshot::channel();
        proxy
            .send_event(Event::Dx12Surface(generation, self.dx_wait, reply))
            .map_err(|_| anyhow::anyhow!("event loop closed during GPU setup"))?;
        let candidate = receive.await.context("GPU setup cancelled")?;
        Box::pin(self.try_open(candidate, mesh))
            .await
            .with_context(|| {
                format!("Vulkan initialization failed ({error:#}), DX12 fallback failed")
            })
    }

    async fn try_open(
        &self,
        candidate: Result<Candidate>,
        mesh: &sop_world::Mesh,
    ) -> Result<Ready> {
        let (instance, surface) = candidate?;
        #[cfg(windows)]
        let renderer = Renderer::new_with_nr_device(
            &instance,
            surface.as_ref(),
            mesh,
            self.profile,
            self.dlss_nr,
        )
        .await?;
        #[cfg(not(windows))]
        let renderer = Renderer::new(&instance, surface.as_ref(), mesh, self.profile).await?;
        let Self {
            size,
            immediate,
            mailbox,
            source_lighting,
            ..
        } = *self;
        let mut config = match surface.as_ref() {
            Some(w) => w
                .get_default_config(&renderer.adapter, size.width.max(1), size.height.max(1))
                .context("surface capabilities")?,
            None => super::native_viewport::surface_config(size, renderer.format),
        };
        config.format = renderer.format;
        if immediate {
            anyhow::ensure!(
                surface
                    .as_ref()
                    .context("immediate mode requires a window")?
                    .get_capabilities(&renderer.adapter)
                    .present_modes
                    .contains(&wgpu::PresentMode::Immediate),
                "immediate presentation unsupported; no silent FIFO fallback"
            );
        }
        if mailbox {
            anyhow::ensure!(
                surface
                    .as_ref()
                    .context("mailbox mode requires a window")?
                    .get_capabilities(&renderer.adapter)
                    .present_modes
                    .contains(&wgpu::PresentMode::Mailbox),
                "mailbox presentation unsupported"
            );
        }
        config.present_mode = if mailbox {
            wgpu::PresentMode::Mailbox
        } else if immediate {
            wgpu::PresentMode::Immediate
        } else {
            wgpu::PresentMode::Fifo
        };
        if source_lighting {
            let view_format = config.format.remove_srgb_suffix();
            anyhow::ensure!(
                matches!(
                    view_format,
                    wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
                ),
                "source surface UNORM view unsupported"
            );
            if view_format != config.format && !config.view_formats.contains(&view_format) {
                config.view_formats.push(view_format);
            }
        }
        Ok((Box::new(renderer), surface, config))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_windows_auto_retries() {
        assert_eq!(plan("auto", true), (Some(Backends::VULKAN), true));
        assert_eq!(plan("auto", false), (None, false));
        for windows in [false, true] {
            assert_eq!(plan("vulkan", windows), (Some(Backends::VULKAN), false));
            assert_eq!(plan("dx12", windows), (Some(Backends::DX12), false));
        }
    }
}
