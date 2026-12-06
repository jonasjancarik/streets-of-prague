//! Actual fixed14 catalogue preparation. One donor per existing presentation
//! preparation boundary; no actor, clock, random draw or animation is created.
use anyhow::{Context, Result, ensure};
use sop_render::{Renderer, RendererOwner};
use sop_world::{
    models::avatar::{
        AvatarAppearance, AvatarChoice, MAX_FOREGROUND_AVATAR_CPU_BYTES, PreparedAvatar,
    },
    streaming::{TemporaryCpu, TemporaryGpu},
};
use std::{mem::size_of, sync::Arc};

pub use crate::native_avatar_donor_data::Prepared;
struct Upload {
    choice: usize,
    picture: Option<PreparedAvatar>,
    // The full decoded/clone/IO preparation remains owned on a GPU wait.
    memory: Option<TemporaryCpu>,
    retained: bool,
}
pub struct Warm {
    sources: [Option<Arc<PreparedAvatar>>; 14],
    original: Arc<crate::native_avatar_donor_data::Original>,
    memory: [Option<TemporaryCpu>; 14],
    base: Option<Arc<Prepared>>,
    upload: Option<Box<Upload>>,
    wait: Option<&'static str>,
    pending_gpu: Option<usize>,
    _header: TemporaryCpu,
}
pub struct GpuCredit {
    owner: RendererOwner,
    banks: Vec<BankCredit>,
    failed: Option<BankCredit>,
    _header: TemporaryCpu,
}
struct BankCredit {
    _cpu: TemporaryCpu,
    gpu: TemporaryGpu,
    upload: Option<TemporaryGpu>,
}
impl GpuCredit {
    pub fn new(
        funding: &mut crate::streaming::ActorFunding<'_>,
        renderer: &mut Renderer,
    ) -> Result<Self> {
        let bytes = size_of::<Self>()
            + 13 * size_of::<BankCredit>()
            + sop_render::city_avatars::DONOR_HEADER_BYTES
            + sop_render::city_avatars::DONOR_UPDATE_CPU_BYTES;
        let memory = funding
            .cache
            .reserve_temporary_cpu(bytes)
            .context("actual civilian donor GPU coordinator headers")?;
        let mut banks = Vec::new();
        banks.try_reserve_exact(13)?;
        ensure!(banks.capacity() == 13, "actual donor bank credit headers");
        renderer.prepare_source_civilian_donor_headers()?;
        Ok(Self {
            owner: renderer.owner_stamp(),
            banks,
            failed: None,
            _header: memory,
        })
    }
    pub fn current(&self, renderer: &Renderer) -> bool {
        self.owner.current(renderer)
    }
}
impl Warm {
    pub fn new(
        funding: &mut crate::streaming::ActorFunding<'_>,
        original: Arc<crate::native_avatar_donor_data::Original>,
        base: Option<Arc<Prepared>>,
    ) -> Result<Box<Self>> {
        let bytes = size_of::<Self>() + size_of::<Prepared>() + 4 * size_of::<usize>();
        let header = funding
            .cache
            .reserve_temporary_cpu(bytes)
            .context("actual complete donor CPU owner/header")?;
        let memory = std::array::from_fn(|_| None);
        let sources = if let Some(base) = &base {
            base.sources.clone().map(Some)
        } else {
            let mut sources = std::array::from_fn(|_| None);
            sources[9] = Some(Arc::clone(&original.prepared));
            sources
        };
        Ok(Box::new(Self {
            sources,
            original,
            memory,
            base,
            upload: None,
            wait: None,
            pending_gpu: None,
            _header: header,
        }))
    }
    pub fn pending_gpu(&self) -> Option<usize> {
        self.pending_gpu
    }
    pub fn complete(&self, renderer: &Renderer) -> bool {
        self.sources.iter().all(|p| {
            p.as_ref()
                .is_some_and(|p| renderer.source_civilian_donor_ready_for(&p.source))
        })
    }
    pub async fn advance(
        &mut self,
        assets: &crate::assets::Assets,
        funding: &mut crate::streaming::ActorFunding<'_>,
        renderer: &mut Renderer,
        gpu: &mut GpuCredit,
    ) -> Result<bool> {
        ensure!(
            gpu.current(renderer),
            "same actual donor device preparation owner"
        );
        ensure!(
            gpu.failed.is_none(),
            "failed donor GPU preparation remains owned until actual device retirement"
        );
        if !funding.background_ready(self.pending_gpu) {
            self.wait = Some("required actor GPU preparation before donor warming");
            return Ok(false);
        }
        self.wait = None;
        let Some(choice) = (0..14).find(|i| {
            self.sources[*i]
                .as_ref()
                .is_none_or(|p| !renderer.source_civilian_donor_ready_for(&p.source))
        }) else {
            return Ok(true);
        };
        ensure!(
            choice != 9,
            "actual initial M013 bank retained before donor extension"
        );
        if self
            .upload
            .as_ref()
            .is_none_or(|upload| upload.choice != choice)
        {
            let Some(memory) = funding
                .cache
                .reserve_temporary_cpu(MAX_FOREGROUND_AVATAR_CPU_BYTES)
            else {
                self.wait = Some("actual donor decode CPU credit");
                return Ok(false);
            };
            let (picture, retained) = if let Some(source) = &self.sources[choice] {
                (source.rebuild_upload()?, true)
            } else {
                let choice = AvatarChoice::new(choice as u8)?;
                let glb = assets
                    .read_bounded(&format!("rocketbox/{}.glb", choice.id()), 8 * 1024 * 1024)
                    .await?;
                let motion = assets
                    .read_bounded("rocketbox/clips.bin", 8 * 1024 * 1024)
                    .await?;
                let actions = assets
                    .read_bounded("rocketbox/actions.bin", 8 * 1024 * 1024)
                    .await?;
                (
                    PreparedAvatar::prepare(
                        choice,
                        &glb,
                        &motion,
                        &actions,
                        AvatarAppearance {
                            look: None,
                            outfit: -1,
                        },
                    )?,
                    false,
                )
            };
            ensure!(
                picture.retained_bytes() + size_of::<Upload>() + 2 * size_of::<usize>()
                    <= memory.bytes(),
                "actual donor decoded construction bound"
            );
            self.upload = Some(Box::new(Upload {
                choice,
                picture: Some(picture),
                memory: Some(memory),
                retained,
            }));
        }
        let upload = self.upload.as_ref().expect("funded actual donor upload");
        let picture = upload
            .picture
            .as_ref()
            .expect("actual funded decoded donor");
        let cache = funding.cache;
        if !renderer
            .prepare_source_avatar_immutable(cache, picture, &mut |bytes| {
                funding.reserve_background(bytes, &mut self.pending_gpu)
            })
            .await?
        {
            self.wait = Some("actual immutable donor GPU credit");
            return Ok(false);
        }
        let bytes = usize::try_from(renderer.source_role_picture_gpu_bytes(picture, 1)?.total())?;
        let Some(cpu) = cache.reserve_temporary_cpu(
            Renderer::civilian_donor_cpu_bytes(picture)? + size_of::<BankCredit>(),
        ) else {
            self.wait = Some("actual donor packet CPU credit");
            return Ok(false);
        };
        let Some(mut resident) = funding.reserve_background(
            bytes
                .checked_mul(2)
                .and_then(|n| n.checked_add(size_of::<sop_world::models::avatar::AvatarUniform>()))
                .context("actual donor current/Queue overflow")?,
            &mut self.pending_gpu,
        ) else {
            self.wait = Some("actual donor bank GPU credit");
            return Ok(false);
        };
        let queued =
            resident.split_owned(bytes + size_of::<sop_world::models::avatar::AvatarUniform>())?;
        gpu.failed = Some(BankCredit {
            _cpu: cpu,
            gpu: resident,
            upload: Some(queued),
        });
        let ready = renderer.prepare_source_civilian_donor(picture).await?;
        let actual = usize::try_from(ready.retained_bytes())?;
        let mut credit = gpu
            .failed
            .take()
            .expect("actual completed donor GPU preparation");
        // The helper acknowledged all preparation writes and dropped the
        // transient one-pose bank before this real retained-loan contraction.
        let mut unused = credit.gpu.split_owned(0)?;
        credit.gpu.prepare_transfer(&mut unused, actual)?.publish();
        credit.upload = None;
        renderer.install_source_civilian_donor(&picture.source, ready)?;
        ensure!(
            gpu.banks.len() < 13,
            "same actual thirteen donor bank credits"
        );
        gpu.banks.push(credit);
        let mut upload = self.upload.take().expect("completed actual upload");
        upload
            .picture
            .as_mut()
            .expect("actual completed donor")
            .release_upload_pixels();
        if !upload.retained {
            let picture = upload
                .picture
                .take()
                .expect("actual completed donor source");
            let mut memory = upload
                .memory
                .take()
                .expect("actual completed donor preparation credit");
            drop(upload); // actual constructor Box/header dies before contraction
            memory.shrink_to(picture.retained_bytes() + 2 * size_of::<usize>())?;
            self.sources[choice] = Some(Arc::new(picture));
            self.memory[choice] = Some(memory);
        }
        Ok(self.complete(renderer))
    }
    pub fn finish(self: Box<Self>) -> Result<Arc<Prepared>> {
        ensure!(
            self.upload.is_none() && self.sources.iter().all(Option::is_some),
            "complete actual donor CPU handoff"
        );
        if let Some(base) = &self.base {
            return Ok(Arc::clone(base));
        }
        let Self {
            sources,
            original,
            memory,
            _header,
            ..
        } = *self;
        Ok(Arc::new(Prepared {
            sources: sources.map(|p| p.expect("verified complete donor")),
            original,
            memory: std::sync::Mutex::new(crate::native_avatar_donor_data::Memory {
                rows: memory,
                header: _header,
            }),
        }))
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"loaded":self.sources.iter().flatten().count(),"catalogue":14,"pending_donor":self.upload.as_ref().map(|p|p.choice),"wait":self.wait,"decoded_credit":self.upload.as_ref().map(|p|p.memory.as_ref().map(|p|p.bytes()))})
    }
}

struct BankTransfer {
    cpu: Option<TemporaryCpu>,
    gpu: Option<TemporaryGpu>,
    upload: Option<TemporaryGpu>,
}
impl BankTransfer {
    fn prepare<T>(cache: &sop_world::streaming::Cache<T>, old: &BankCredit) -> Result<Self> {
        Ok(Self {
            cpu: (!cache.owns_temporary_cpu(&old._cpu))
                .then(|| {
                    cache
                        .reserve_temporary_cpu(old._cpu.bytes())
                        .context("incoming Cache actual donor coordinator")
                })
                .transpose()?,
            gpu: (!cache.owns_temporary_gpu(&old.gpu))
                .then(|| {
                    cache
                        .reserve_temporary_gpu(old.gpu.bytes())
                        .context("incoming Cache actual donor bank")
                })
                .transpose()?,
            upload: old
                .upload
                .as_ref()
                .filter(|old| !cache.owns_temporary_gpu(old))
                .map(|old| {
                    cache
                        .reserve_temporary_gpu(old.bytes())
                        .context("incoming Cache pending donor Queue")
                })
                .transpose()?,
        })
    }
    fn publish(self, old: &mut BankCredit) {
        if let Some(value) = self.cpu {
            old._cpu = value;
        }
        if let Some(value) = self.gpu {
            old.gpu = value;
        }
        if let Some(value) = self.upload {
            old.upload = Some(value);
        }
    }
}
pub(super) struct CacheHandoff {
    renderer: Option<RendererOwner>,
    count: usize,
    banks: [Option<BankTransfer>; 13],
    failed: Option<BankTransfer>,
    gpu_header: Option<TemporaryCpu>,
    cpu: [Option<crate::native_avatar_donor_data::CacheHandoff>; 2],
    pool: Option<sop_render::avatar::AvatarCacheHandoff>,
    legacy_m013: Option<crate::native_gpu_retirement::CityPeopleTransfer>,
    originals: [Option<crate::native_avatar_donor_data::OriginalTransfer>; 2],
}
impl CacheHandoff {
    pub(super) fn prepare<T>(
        cache: &sop_world::streaming::Cache<T>,
        app: &crate::App,
    ) -> Result<Self> {
        // No decoder/constructor can be detached across the old/new Cache
        // boundary. Accepted templates and model handles remain untouched.
        ensure!(
            app.avatar_donor_warm.is_none(),
            "actual donor preparation must finish/cancel before Cache publication"
        );
        let mut cpu = std::array::from_fn(|_| None);
        let civilian = app
            .crowd_visuals
            .as_ref()
            .and_then(|view| view.donors.as_ref());
        let cycles = app
            .cycle_visuals
            .as_ref()
            .and_then(|view| view.donor_models());
        if let Some(owner) = civilian {
            cpu[0] = Some(owner.prepare_cache_handoff(cache)?);
        }
        if let Some(owner) = cycles
            && civilian.is_none_or(|first| !Arc::ptr_eq(first, owner))
        {
            cpu[1] = Some(owner.prepare_cache_handoff(cache)?);
        }
        let mut banks = std::array::from_fn(|_| None);
        let (mut owner, mut count, mut failed, mut header) = (None, 0, None, None);
        let pool = app
            .gpu
            .as_ref()
            .map(|gpu| gpu.renderer.prepare_source_avatar_cache_handoff(cache))
            .transpose()?
            .flatten();
        if let Some(old) = app.gpu.as_ref().and_then(|gpu| gpu.donor_credit.as_ref()) {
            owner = Some(old.owner.clone());
            count = old.banks.len();
            for (next, old) in banks.iter_mut().zip(&old.banks) {
                *next = Some(BankTransfer::prepare(cache, old)?);
            }
            failed = old
                .failed
                .as_ref()
                .map(|old| BankTransfer::prepare(cache, old))
                .transpose()?;
            if !cache.owns_temporary_cpu(&old._header) {
                header = Some(
                    cache
                        .reserve_temporary_cpu(old._header.bytes())
                        .context("incoming Cache actual donor GPU headers")?,
                );
            }
        }
        let mut originals = std::array::from_fn(|_| None);
        let a = app
            .crowd_visuals
            .as_ref()
            .and_then(|view| view.original.as_ref());
        let b = app
            .cycle_visuals
            .as_ref()
            .and_then(|view| view.original_template());
        if let Some(owner) = a {
            originals[0] = Some(owner.prepare_handoff(cache)?);
        }
        if let Some(owner) = b
            && a.is_none_or(|old| !Arc::ptr_eq(old, owner))
        {
            originals[1] = Some(owner.prepare_handoff(cache)?);
        }
        let legacy_m013 = app
            .gpu
            .as_ref()
            .and_then(|gpu| gpu.city_people_credit.as_ref())
            .map(|old| crate::native_gpu_retirement::CityPeopleTransfer::prepare(cache, old))
            .transpose()?;
        Ok(Self {
            renderer: owner,
            count,
            banks,
            failed,
            gpu_header: header,
            cpu,
            pool,
            legacy_m013,
            originals,
        })
    }
    pub(super) fn validates(&self, app: &crate::App) -> bool {
        match &app.gpu {
            None => self.renderer.is_none() && self.pool.is_none(),
            Some(gpu) => {
                gpu.city_people_credit.is_some() == self.legacy_m013.is_some()
                    && gpu
                        .renderer
                        .validates_source_avatar_cache_handoff(&self.pool)
                    && match (&self.renderer, &gpu.donor_credit) {
                        (None, None) => true,
                        (Some(owner), Some(old)) => {
                            owner.current(&gpu.renderer)
                                && old.banks.len() == self.count
                                && old.failed.is_some() == self.failed.is_some()
                        }
                        _ => false,
                    }
            }
        }
    }
    pub(super) fn publish(self, app: &mut crate::App) {
        assert!(
            self.validates(app),
            "same synchronous avatar Cache owner before any publication"
        );
        for owner in self.originals.into_iter().flatten() {
            owner.publish();
        }
        for owner in self.cpu.into_iter().flatten() {
            owner.publish();
        }
        if let Some(gpu) = &mut app.gpu {
            if let Some(legacy) = self.legacy_m013 {
                legacy.publish(
                    gpu.city_people_credit
                        .as_mut()
                        .expect("same synchronous civilian Cache owner"),
                );
            }
            gpu.renderer.publish_source_avatar_cache_handoff(self.pool);
            if let Some(old) = &mut gpu.donor_credit {
                assert!(
                    self.renderer
                        .as_ref()
                        .is_some_and(|owner| owner.current(&gpu.renderer))
                        && old.banks.len() == self.count,
                    "same synchronous donor Cache publication"
                );
                for (next, old) in self.banks.into_iter().zip(&mut old.banks) {
                    if let Some(next) = next {
                        next.publish(old);
                    }
                }
                if let Some(next) = self.failed {
                    next.publish(
                        old.failed
                            .as_mut()
                            .expect("same actual failed donor candidate"),
                    );
                }
                if let Some(header) = self.gpu_header {
                    old._header = header;
                }
            }
        }
    }
}
