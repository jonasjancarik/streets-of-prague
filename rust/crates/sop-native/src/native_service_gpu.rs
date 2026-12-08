//! Actual Medical/Fire/Refuse picture loans. Previous family ceilings were
//! validation guards, not retained Cache credit. No old loan is assumed here.
use anyhow::{Context, Result, ensure};
use sop_render::Renderer;
use sop_world::streaming::{TemporaryCpu, TemporaryGpu};
use std::mem::size_of;

pub struct Quote {
    cpu: usize,
    resident: usize,
    recurring: usize,
    upload: usize,
}
pub struct Credit {
    cpu: TemporaryCpu,
    resident: TemporaryGpu,
    recurring: TemporaryGpu,
    upload: Option<TemporaryGpu>,
    pending_device: Option<wgpu::Device>,
}
impl Quote {
    pub fn trams(r:&Renderer,source:&sop_world::models::tram_service::PreparedTrams)->Result<Self>{
        let q=r.tram_preparation_quote(source)?;
        Ok(Self{cpu:q.cpu_bytes,resident:usize::try_from(q.resident_gpu)?,recurring:usize::try_from(q.recurring_gpu)?,upload:usize::try_from(q.upload_gpu)?})
    }
    pub fn foreground(
        r: &Renderer,
        source: &sop_world::models::avatar::PreparedAvatar,
    ) -> Result<Self> {
        let mut quote = Self::foreground_bytes(r.foreground_avatar_gpu_bytes(source)?.total())?;
        quote.cpu = sop_render::avatar::foreground_cpu_bytes(source);
        Ok(quote)
    }
    pub fn foreground_cold(source: &sop_world::models::avatar::PreparedAvatar) -> Result<Self> {
        let mut quote = Self::foreground_bytes(
            sop_render::avatar::validate_source(source, &wgpu::Limits::default())?.total(),
        )?;
        quote.cpu = sop_render::avatar::foreground_cpu_bytes(source);
        Ok(quote)
    }
    fn foreground_bytes(bytes: u64) -> Result<Self> {
        let resident = usize::try_from(bytes)?;
        Ok(Self {
            cpu: 0,
            resident,
            recurring: size_of::<sop_world::models::avatar::AvatarUniform>(),
            upload: resident,
        })
    }

    fn roles(
        mut self,
        r: &Renderer,
        roles: [&sop_world::models::avatar::PreparedAvatar; 2],
        capacity: usize,
    ) -> Result<Self> {
        for role in roles {
            let bytes = usize::try_from(r.source_role_picture_gpu_bytes(role, capacity)?.total())?;
            self.resident = self
                .resident
                .checked_add(bytes)
                .context("actual service retained role quote")?;
            self.recurring = self
                .recurring
                .checked_add(capacity * sop_render::city_avatars::PACKED_POSE_BYTES)
                .context("actual service recurring role quote")?;
            self.upload = self
                .upload
                .checked_add(bytes + size_of::<sop_world::models::avatar::AvatarUniform>())
                .context("actual service initial role quote")?;
        }
        Ok(self)
    }
    pub fn medical(r: &Renderer, assets: &crate::native_medical_assets::Assets) -> Result<Self> {
        let body = usize::try_from(r.ambulance_gpu_bytes(&assets.body)?.total())?;
        Self {
            cpu: 0,
            resident: body,
            recurring: usize::try_from(r.ambulance_queue_bytes())?,
            upload: body,
        }
        .roles(r, [&assets.medics[0], &assets.medics[1]], 1024)
    }
    pub fn fire(r: &Renderer, assets: &crate::native_fire_assets::Assets) -> Result<Self> {
        let body = usize::try_from(
            r.fire_engine_gpu_bytes(&assets.body)?.total()
                + r.fire_gear_gpu_bytes(&assets.body)
                + r.fire_particles_gpu_bytes(),
        )?;
        Self {
            cpu: 0,
            resident: body,
            recurring: usize::try_from(
                r.fire_engine_queue_bytes()
                    + r.fire_gear_queue_bytes()
                    + r.fire_particles_gpu_bytes(),
            )?,
            upload: body,
        }
        .roles(r, [&assets.fighters[0], &assets.fighters[1]], 1024)
    }
    pub fn refuse(r: &Renderer, assets: &crate::native_refuse_assets::Assets) -> Result<Self> {
        let body = usize::try_from(sop_render::refuse_bins::buffer_bytes())?;
        Self {
            cpu: 0,
            resident: body,
            recurring: usize::try_from(r.refuse_bins_queue_bytes())?,
            upload: body,
        }
        .roles(
            r,
            [&assets.workers[0], &assets.workers[1]],
            sop_core::refuse::FIGURES,
        )
    }
}
impl Credit {
    pub fn reserve(
        funding: &mut crate::streaming::ActorFunding<'_>,
        quote: Quote,
    ) -> Result<Option<Self>> {
        let Some(cpu) = funding
            .cache
            .reserve_temporary_cpu(size_of::<Self>() + quote.cpu)
        else {
            return Ok(None);
        };
        let total = quote
            .resident
            .checked_add(quote.recurring)
            .and_then(|n| n.checked_add(quote.upload))
            .context("actual service current/Queue total")?;
        let Some(mut resident) = funding.reserve(total) else {
            return Ok(None);
        };
        let recurring = resident.split_owned(quote.recurring)?;
        let upload = resident.split_owned(quote.upload)?;
        Ok(Some(Self {
            cpu,
            resident,
            recurring,
            upload: Some(upload),
            pending_device: None,
        }))
    }
    pub fn reserve_cache<T>(cache: &sop_world::streaming::Cache<T>, quote: Quote) -> Result<Self> {
        let cpu = cache
            .reserve_temporary_cpu(size_of::<Self>() + quote.cpu)
            .context("actual foreground credit construction header")?;
        let total = quote
            .resident
            .checked_add(quote.recurring)
            .and_then(|n| n.checked_add(quote.upload))
            .context("actual foreground current/Queue total")?;
        let mut resident = cache
            .reserve_temporary_gpu(total)
            .context("actual foreground current/candidate/Queue GPU credit")?;
        let recurring = resident.split_owned(quote.recurring)?;
        let upload = resident.split_owned(quote.upload)?;
        Ok(Self {
            cpu,
            resident,
            recurring,
            upload: Some(upload),
            pending_device: None,
        })
    }
    pub fn begin(&mut self, device: &wgpu::Device) {
        assert!(
            self.upload.is_some(),
            "actual prepaid preparation candidate"
        );
        self.pending_device = Some(device.clone());
    }
    pub fn acknowledged(&mut self, actual: u64) -> Result<()> {
        ensure!(
            actual <= self.resident.bytes() as u64,
            "actual service picture {actual}B exceeds prepaid current loan {}B",
            self.resident.bytes()
        );
        self.upload = None;
        self.pending_device = None;
        Ok(())
    }
    pub fn bytes(&self) -> (usize, usize, usize, usize) {
        (
            self.cpu.bytes(),
            self.resident.bytes(),
            self.recurring.bytes(),
            self.upload.as_ref().map_or(0, TemporaryGpu::bytes),
        )
    }
}

impl Drop for Credit {
    fn drop(&mut self) {
        if self.upload.is_some()
            && let Some(device) = &self.pending_device
        {
            device.destroy();
        }
    }
}

pub(super) struct CacheHandoff {
    owner: Option<sop_render::RendererOwner>,
    current: [Option<Transfer>; 4],
    candidate: [Option<Transfer>; 4],
    foreground: [Option<Transfer>; 2],
}
struct Transfer {
    cpu: Option<TemporaryCpu>,
    resident: Option<TemporaryGpu>,
    recurring: Option<TemporaryGpu>,
    upload: Option<TemporaryGpu>,
}
impl Transfer {
    fn prepare<T>(cache: &sop_world::streaming::Cache<T>, old: &Credit) -> Result<Self> {
        let gpu = |old: &TemporaryGpu| -> Result<Option<TemporaryGpu>> {
            if cache.owns_temporary_gpu(old) {
                Ok(None)
            } else {
                Ok(Some(
                    cache
                        .reserve_temporary_gpu(old.bytes())
                        .context("incoming Cache actual service GPU")?,
                ))
            }
        };
        Ok(Self {
            cpu: if cache.owns_temporary_cpu(&old.cpu) {
                None
            } else {
                Some(
                    cache
                        .reserve_temporary_cpu(old.cpu.bytes())
                        .context("incoming Cache actual service credit header")?,
                )
            },
            resident: gpu(&old.resident)?,
            recurring: gpu(&old.recurring)?,
            upload: old.upload.as_ref().map(gpu).transpose()?.flatten(),
        })
    }
    fn publish(self, old: &mut Credit) {
        if let Some(value) = self.cpu {
            old.cpu = value;
        }
        if let Some(value) = self.resident {
            old.resident = value;
        }
        if let Some(value) = self.recurring {
            old.recurring = value;
        }
        if let Some(value) = self.upload {
            old.upload = Some(value);
        }
    }
}
impl CacheHandoff {
    pub(super) fn prepare<T>(
        cache: &sop_world::streaming::Cache<T>,
        gpu: Option<&crate::Gpu>,
    ) -> Result<Self> {
        let mut current = std::array::from_fn(|_| None);
        let mut candidate = std::array::from_fn(|_| None);
        if let Some(gpu) = gpu {
            for (next, old) in current.iter_mut().zip(&gpu.service_credit) {
                *next = old
                    .as_ref()
                    .map(|old| Transfer::prepare(cache, old))
                    .transpose()?;
            }
            for (next, old) in candidate.iter_mut().zip(&gpu.service_candidate_credit) {
                *next = old
                    .as_ref()
                    .map(|old| Transfer::prepare(cache, old))
                    .transpose()?;
            }
        }
        let mut foreground = std::array::from_fn(|_| None);
        if let Some(gpu) = gpu {
            for (next, old) in foreground
                .iter_mut()
                .zip([&gpu.foreground_credit, &gpu.foreground_candidate_credit])
            {
                *next = old
                    .as_ref()
                    .map(|old| Transfer::prepare(cache, old))
                    .transpose()?;
            }
        }
        Ok(Self {
            foreground,
            current,
            candidate,
            owner: gpu.map(|gpu| gpu.renderer.owner_stamp()),
        })
    }
    pub(super) fn validates(&self, gpu: Option<&crate::Gpu>) -> bool {
        match gpu {
            None => self.owner.is_none(),
            Some(gpu) => {
                self.owner
                    .as_ref()
                    .is_some_and(|owner| owner.current(&gpu.renderer))
                    && self
                        .foreground
                        .iter()
                        .zip([&gpu.foreground_credit, &gpu.foreground_candidate_credit])
                        .all(|(next, old)| next.is_some() == old.is_some())
                    && self
                        .current
                        .iter()
                        .zip(&gpu.service_credit)
                        .all(|(next, old)| next.is_some() == old.is_some())
                    && self
                        .candidate
                        .iter()
                        .zip(&gpu.service_candidate_credit)
                        .all(|(next, old)| next.is_some() == old.is_some())
            }
        }
    }
    pub(super) fn publish(self, gpu: Option<&mut crate::Gpu>) {
        if let Some(gpu) = gpu {
            assert!(
                self.owner
                    .as_ref()
                    .is_some_and(|owner| owner.current(&gpu.renderer)),
                "same actual service Cache publication device"
            );
            for (next, old) in self.foreground.into_iter().zip([
                &mut gpu.foreground_credit,
                &mut gpu.foreground_candidate_credit,
            ]) {
                if let Some(next) = next {
                    next.publish(old.as_mut().expect("same synchronous foreground owner"));
                }
            }
            for (next, old) in self.current.into_iter().zip(&mut gpu.service_credit) {
                if let Some(next) = next {
                    next.publish(
                        old.as_mut()
                            .expect("same synchronous service current owner"),
                    );
                }
            }
            for (next, old) in self
                .candidate
                .into_iter()
                .zip(&mut gpu.service_candidate_credit)
            {
                if let Some(next) = next {
                    next.publish(old.as_mut().expect("same synchronous service queued owner"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_foreground_current_candidate_credit_refusal_and_cache_handoff() {
        use sop_world::streaming::{Budget, Cache};
        let pose = size_of::<sop_world::models::avatar::AvatarUniform>();
        let total = 2 * 64 + pose;
        let cache = Cache::<()>::new(Budget {
            cpu_bytes: 16 * size_of::<Credit>(),
            gpu_bytes: total + 64 + pose,
            ..Default::default()
        })
        .unwrap();
        let mut current =
            Credit::reserve_cache(&cache, Quote::foreground_bytes(64).unwrap()).unwrap();
        assert_eq!(cache.counts().external_gpu_bytes, total);
        current.acknowledged(64).unwrap();
        assert_eq!(cache.counts().external_gpu_bytes, 64 + pose);
        let candidate =
            Credit::reserve_cache(&cache, Quote::foreground_bytes(64).unwrap()).unwrap();
        let accepted = cache.counts().external_gpu_bytes;
        assert!(Credit::reserve_cache(&cache, Quote::foreground_bytes(1).unwrap()).is_err());
        assert_eq!(
            cache.counts().external_gpu_bytes,
            accepted,
            "refusal never refunds accepted/current/candidate obligations"
        );
        drop(candidate);
        assert_eq!(cache.counts().external_gpu_bytes, 64 + pose);
        let incoming = Cache::<()>::new(Budget {
            cpu_bytes: 16 * size_of::<Credit>(),
            gpu_bytes: 64 + pose,
            ..Default::default()
        })
        .unwrap();
        let transfer = Transfer::prepare(&incoming, &current).unwrap();
        assert_eq!(cache.counts().external_gpu_bytes, 64 + pose);
        assert_eq!(incoming.counts().external_gpu_bytes, 64 + pose);
        transfer.publish(&mut current);
        assert_eq!(cache.counts().external_gpu_bytes, 0);
        drop(current);
        assert_eq!(incoming.counts().external_gpu_bytes, 0);
    }
}
