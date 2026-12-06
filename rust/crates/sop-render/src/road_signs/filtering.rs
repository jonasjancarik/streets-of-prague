use super::*;
pub(crate) struct Candidate {
    sampler: wgpu::Sampler,
    atlases: Vec<(Arc<Atlas>, Arc<Atlas>)>,
}
impl Ready {
    pub(crate) fn filtering_cpu_bytes(&self) -> Result<usize> {
        let mut bytes = 0_usize;
        for (i, a) in self.atlases().enumerate() {
            if self.atlases().take(i).any(|b| Arc::ptr_eq(a, b)) {
                continue;
            }
            bytes = bytes
                .checked_add(
                    size_of::<(Arc<Atlas>, Arc<Atlas>)>()
                        + size_of::<Atlas>()
                        + 2 * size_of::<usize>(),
                )
                .and_then(|b| b.checked_add(a.ids.len() * 4))
                .context("Source sign filtering invoice overflow")?;
        }
        Ok(bytes)
    }
    // As with the existing atlas publication, Wasm GPU handles are confined to
    // this browser thread. No Send/Sync assertion or cross-thread sharing.
    #[cfg_attr(target_arch = "wasm32", allow(clippy::arc_with_non_send_sync))]
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
    ) -> Result<Candidate> {
        let sampler = crate::texture_filtering::clamp(d, q, 8);
        let count = self
            .atlases()
            .enumerate()
            .filter(|(i, a)| !self.atlases().take(*i).any(|b| Arc::ptr_eq(a, b)))
            .count();
        let mut atlases = Vec::new();
        atlases.try_reserve_exact(count)?;
        ensure!(
            atlases.capacity() == count,
            "Source sign filtering map capacity"
        );
        for (i, a) in self.atlases().enumerate() {
            if self.atlases().take(i).any(|b| Arc::ptr_eq(a, b)) {
                continue;
            }
            let base = a._base.create_view(&Default::default());
            let emissive = a._emissive.create_view(&Default::default());
            let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Source sign filtering candidate"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&base),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self.material.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&emissive),
                    },
                ],
            });
            let mut ids = Vec::new();
            ids.try_reserve_exact(a.ids.len())?;
            ensure!(
                ids.capacity() == a.ids.len(),
                "Source sign filtering identity capacity"
            );
            ids.extend_from_slice(&a.ids);
            let next = Arc::new(Atlas {
                source: a.source,
                ids,
                _base: a._base.clone(),
                _emissive: a._emissive.clone(),
                bind,
                bytes: a.bytes,
            });
            atlases.push((a.clone(), next));
        }
        Ok(Candidate { sampler, atlases })
    }
    pub(crate) fn publish_filtering(&mut self, candidate: Candidate) {
        let replace = |a: &mut Arc<Atlas>| {
            for (old, next) in &candidate.atlases {
                if Arc::ptr_eq(a, old) {
                    *a = next.clone();
                    break;
                }
            }
        };
        if let Some(a) = &mut self.traffic {
            replace(a);
        }
        for page in &mut self.pages {
            replace(&mut page.traffic_art);
            for mesh in page.meshes.iter_mut().flatten() {
                replace(&mut mesh.atlas);
            }
        }
        for actor in &mut self.actors {
            replace(&mut actor.atlas);
        }
        for a in &mut self.pending {
            replace(a);
        }
        self.sampler = candidate.sampler;
    }
}
