//! Two consumers of the native city's viewport. An instrumented run has
//! the same camera, projections, pointer targets, LODs and activation
//! radii, but no OS window, swap chain, framebuffer draws or present.
use std::sync::Arc;
use winit::{
    dpi::PhysicalSize,
    window::{CursorIcon, Fullscreen, Window},
};

pub(super) enum Viewport {
    Desktop(Arc<Window>),
    Headless(PhysicalSize<u32>),
}

impl Viewport {
    pub fn window(&self) -> Option<&Arc<Window>> {
        match self {
            Self::Desktop(w) => Some(w),
            Self::Headless(_) => None,
        }
    }

    pub fn inner_size(&self) -> PhysicalSize<u32> {
        match self {
            Self::Desktop(w) => w.inner_size(),
            Self::Headless(size) => *size,
        }
    }

    pub fn scale_factor(&self) -> f64 {
        self.window().map_or(1., |w| w.scale_factor())
    }

    pub fn is_minimized(&self) -> Option<bool> {
        self.window().map_or(Some(false), |w| w.is_minimized())
    }

    pub fn fullscreen(&self) -> Option<Fullscreen> {
        self.window().and_then(|w| w.fullscreen())
    }

    pub fn request_redraw(&self) {
        // The silent event pump services world work in about_to_wait.
        if let Some(w) = self.window() {
            w.request_redraw();
        }
    }

    pub fn set_cursor(&self, cursor: CursorIcon) {
        if let Some(w) = self.window() {
            w.set_cursor(cursor);
        }
    }

    pub fn set_ime_allowed(&self, allowed: bool) {
        if let Some(w) = self.window() {
            w.set_ime_allowed(allowed);
        }
    }
}

// This is the ordinary target description passed to streaming, cache
// accounting and UI layout. There is no Surface to configure or present.
pub(super) fn surface_config(
    size: PhysicalSize<u32>,
    format: wgpu::TextureFormat,
) -> wgpu::SurfaceConfiguration {
    wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        color_space: wgpu::SurfaceColorSpace::Srgb,
        width: size.width.max(1),
        height: size.height.max(1),
        present_mode: wgpu::PresentMode::Fifo,
        desired_maximum_frame_latency: 2,
        alpha_mode: wgpu::CompositeAlphaMode::Opaque,
        view_formats: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projections_and_targets_share_physical_dimensions_without_a_window() {
        let size = PhysicalSize::new(1280, 800);
        let v = Viewport::Headless(size);
        assert!(v.window().is_none());
        assert_eq!(v.inner_size(), size);
        assert_eq!(v.scale_factor(), 1.);
        assert_eq!(v.is_minimized(), Some(false));
        assert!(v.fullscreen().is_none());
        let target = surface_config(v.inner_size(), wgpu::TextureFormat::Rgba8UnormSrgb);
        assert_eq!((target.width, target.height), (1280, 800));
        assert_eq!(target.desired_maximum_frame_latency, 2);
    }
}
