use super::*;
use std::mem::size_of;
pub(crate) struct Candidate {
    sampler: wgpu::Sampler,
    binds: Vec<wgpu::BindGroup>,
}
impl crate::Renderer {
    pub(crate) fn landmark_filtering_cpu_bytes(&self) -> Result<usize> {
        let mut count = 0_usize;
        for p in self.pages.values() {
            for model in &p.landmarks {
                ensure!(
                    model.upload.is_none(),
                    "Source filtering waits for landmark upload acknowledgement"
                );
                count = count
                    .checked_add(model.images.len())
                    .context("Source landmark filtering count")?;
            }
        }
        count
            .checked_mul(size_of::<wgpu::BindGroup>())
            .context("Source landmark filtering invoice")
    }
    pub(crate) fn stage_landmark_filtering(
        &self,
        q: crate::texture_filtering::Filtering,
    ) -> Result<Option<Candidate>> {
        let Some(kit) = &self.native_landmarks else {
            return Ok(None);
        };
        let windows = self
            .native_windows
            .as_ref()
            .context("Source landmark filtering roof owner")?;
        let sampler = crate::texture_filtering::repeat(&self.device, q, 4);
        let count = self
            .pages
            .values()
            .flat_map(|p| &p.landmarks)
            .map(|m| m.images.len())
            .sum();
        let mut binds = Vec::new();
        binds.try_reserve_exact(count)?;
        ensure!(
            binds.capacity() == count,
            "Source landmark filtering capacity"
        );
        for image in self
            .pages
            .values()
            .flat_map(|p| &p.landmarks)
            .flat_map(|m| &m.images)
        {
            let view = image.texture.create_view(&Default::default());
            binds.push(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Source landmark filtering candidate"),
                layout: &kit.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: windows.material_frame_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: image.style.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: windows.roof_weather.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry{binding:5,resource:wgpu::BindingResource::TextureView(&kit.detail)},
                ],
            }));
        }
        Ok(Some(Candidate { sampler, binds }))
    }
    pub(crate) fn publish_landmark_filtering(&mut self, candidate: Candidate) {
        // Exclusive Renderer borrow spans preparation and acknowledgement; no page
        // insert/removal can occur between the checked quote and this publication.
        for (image, bind) in self
            .pages
            .values_mut()
            .flat_map(|p| &mut p.landmarks)
            .flat_map(|m| &mut m.images)
            .zip(candidate.binds)
        {
            image.bind = bind;
        }
        if let Some(kit) = &mut self.native_landmarks {
            kit.sampler = candidate.sampler;
        }
    }
}
