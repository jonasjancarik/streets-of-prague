//! Source textureQuality.ts scaling. Immutable preparation/publication input only.
//! No texture pixels, preference state, clock or effect registry.
mod transaction;
use anyhow::{Result, ensure};
pub use transaction::{Candidate, Invoice, RETAINED_CPU_BYTES, Status};
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Filtering {
    scale: f64,
}
impl Default for Filtering {
    fn default() -> Self {
        Self { scale: 1. }
    }
}
impl Filtering {
    pub fn from_source(scale: f64) -> Result<Self> {
        ensure!(
            scale.is_finite(),
            "Source texture filtering scale must be finite"
        );
        Ok(Self { scale })
    }
    pub const fn scale(self) -> f64 {
        self.scale
    }
    /// Original want<=1 remains untouched; zero/negative means isotropic, never
    /// nearest filtering. Source rounds the positive authored scale then clamps.
    pub fn authored(self, want: u16) -> u16 {
        if want <= 1 {
            return want;
        }
        if self.scale <= 0. {
            return 1;
        }
        (f64::from(want) * self.scale).round().clamp(1., 16.) as u16
    }
    pub(crate) fn sampler<'a>(
        self,
        mut source: wgpu::SamplerDescriptor<'a>,
    ) -> wgpu::SamplerDescriptor<'a> {
        // Comparison samplers belong to the unchanged shadow/depth owner.
        if source.compare.is_none() {
            source.anisotropy_clamp = self.authored(source.anisotropy_clamp);
        }
        source
    }
}

/// These Source scans use repeat/trilinear filtering; GRIT/noise want1 remains1.
pub(crate) fn repeat(device: &wgpu::Device, q: Filtering, want: u16) -> wgpu::Sampler {
    device.create_sampler(&q.sampler(wgpu::SamplerDescriptor {
        label: Some("Source material filtering"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: want,
        ..Default::default()
    }))
}

/// The already shared eight-slot stone/display material, staged only on an edit.
/// No retained recipe, pixels or new binding layout is introduced.
pub(crate) struct BaseMaterial {
    views: [wgpu::TextureView; 3],
    samplers: [wgpu::Sampler; 3],
    noise: wgpu::Sampler,
}
impl BaseMaterial {
    pub(crate) fn new(
        d: &wgpu::Device,
        q: Filtering,
        stone: &crate::native_stone::ReadyNativeStone,
        display: &crate::native_display::ReadyNativeDisplay,
    ) -> Self {
        let [stock, strips] = display.views();
        Self {
            views: [stone.plaster_view(), stock, strips],
            samplers: [
                d.create_sampler(&q.sampler(crate::building_plaster_mips::material_sampler())),
                d.create_sampler(&q.sampler(crate::native_display::sampler(false))),
                d.create_sampler(&crate::native_display::sampler(true)),
            ],
            noise: stone.filtering_noise().clone(),
        }
    }
    pub(crate) fn entries<'a>(
        &'a self,
        frame: wgpu::BindingResource<'a>,
    ) -> [wgpu::BindGroupEntry<'a>; 8] {
        [
            wgpu::BindGroupEntry {
                binding: 0,
                resource: frame,
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&self.views[0]),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(&self.samplers[0]),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(&self.noise),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&self.views[1]),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::Sampler(&self.samplers[1]),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::TextureView(&self.views[2]),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::Sampler(&self.samplers[2]),
            },
        ]
    }
}

pub(crate) fn clamp(d: &wgpu::Device, q: Filtering, want: u16) -> wgpu::Sampler {
    d.create_sampler(&q.sampler(wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: want,
        ..Default::default()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authored_source_filtering_preserves_isotropic_and_comparison_contracts() {
        let values = [0., 0.5, 1., 2., 16.];
        let expected = [[1, 1], [2, 4], [4, 8], [8, 16], [16, 16]];
        for (scale, expected) in values.into_iter().zip(expected) {
            let q = Filtering::from_source(scale).unwrap();
            assert_eq!([q.authored(4), q.authored(8)], expected);
            assert_eq!(q.authored(0), 0);
            assert_eq!(q.authored(1), 1);
        }
        assert_eq!(Filtering::from_source(0.5).unwrap().authored(3), 2);
        assert_eq!(Filtering::from_source(-5.).unwrap().authored(8), 1);
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(Filtering::from_source(invalid).is_err());
        }
        let source = wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::MirrorRepeat,
            anisotropy_clamp: 8,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        };
        let result = Filtering::from_source(16.).unwrap().sampler(source.clone());
        assert_eq!(result, source);
        let source = wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 1,
            ..Default::default()
        };
        assert_eq!(
            Filtering::from_source(16.).unwrap().sampler(source.clone()),
            source
        );
    }
}
