//! Fixed authentic avatar catalogue assets. Each alias retains the SAME real
//! Cache loan; cloning a GPU handle never manufactures budget headroom.
use super::*;
use sop_world::{
    asset_hash::sha256,
    streaming::{Cache, TemporaryCpu, TemporaryGpu},
};
use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering};

// One outstanding batch per pool. Only the render owner retires the loans.
// A later synchronous service upload can drain the entire queue first. Each
// batch has a distinct signal so a late callback cannot retire newer writes.
struct UploadFence {
    done: Arc<AtomicBool>,
    started: web_time::Instant,
}
impl UploadFence {
    fn new() -> Self {
        Self { done: Arc::new(AtomicBool::new(false)), started: web_time::Instant::now() }
    }
    fn complete(&self) -> Result<bool> {
        let done = self.done.load(Ordering::Acquire);
        ensure!(done || self.started.elapsed().as_secs() < 30, "avatar immutable upload deadline");
        Ok(done)
    }
}

#[cfg(test)]
#[test]
fn stale_avatar_completion_cannot_retire_replacement_writes() {
    let first = UploadFence::new();
    let callback = Arc::clone(&first.done);
    drop(first);
    let next = UploadFence::new();
    callback.store(true, Ordering::Release);
    assert!(!next.complete().unwrap());
    next.done.store(true, Ordering::Release);
    assert!(next.complete().unwrap());
}

const IMAGES: usize = 78; // actual 77 base/uniform chains plus the neutral normal
const MESHES: usize = 14;

struct Loans {
    cpu: TemporaryCpu,
    header: Option<TemporaryCpu>,
    gpu: TemporaryGpu,
}
pub(super) struct Resident {
    loans: std::sync::Mutex<Loans>,
}
#[derive(Clone)]
pub(super) struct Image {
    pub texture: wgpu::Texture,
    pub _credit: Option<Arc<Resident>>,
}
impl std::ops::Deref for Image {
    type Target = wgpu::Texture;
    fn deref(&self) -> &Self::Target {
        &self.texture
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct ImageKey {
    sha: [u8; 32],
    normal: bool,
    width: u32,
    height: u32,
    levels: u32,
    bytes: usize,
}
impl ImageKey {
    fn source(image: &sop_world::models::avatar::AvatarImage) -> Self {
        Self {
            sha: sha256(&image.encoded),
            normal: image.info.space == TextureSpace::LinearNormal,
            width: image.info.width,
            height: image.info.height,
            levels: image.info.levels,
            bytes: image.info.rgba_bytes,
        }
    }
    fn neutral() -> Self {
        Self {
            sha: sha256(&[128, 128, 255, 255]),
            normal: true,
            width: 1,
            height: 1,
            levels: 1,
            bytes: 4,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct MeshKey {
    choice: usize,
    parts: [[u8; 32]; 6],
}
fn mesh_key(source: &PreparedAvatar) -> MeshKey {
    MeshKey {
        choice: source.source.choice.index(),
        parts: [
            sha256(bytemuck::cast_slice(&source.source.vertices)),
            sha256(bytemuck::cast_slice(&source.source.surface)),
            sha256(bytemuck::cast_slice(&source.source.indices)),
            sha256(bytemuck::cast_slice(&source.phone.vertices)),
            sha256(bytemuck::cast_slice(&source.phone.surface)),
            sha256(bytemuck::cast_slice(&source.phone.indices)),
        ],
    }
}
struct ImageRow {
    key: ImageKey,
    image: Image,
    upload: Option<TemporaryGpu>,
}
struct MeshRow {
    key: MeshKey,
    body: Streams,
    phone: Streams,
    upload: Option<TemporaryGpu>,
}
pub(crate) struct Pool {
    renderer: Arc<()>,
    scene: Option<city::SceneOwner>,
    device: wgpu::Device,
    images: Vec<ImageRow>,
    meshes: Vec<MeshRow>,
    pending: Option<UploadFence>,
    // All handles/entries and their per-resource references drop first.
    _memory: TemporaryCpu,
}
impl Pool {
    fn new<T>(renderer: &Renderer, cache: &Cache<T>) -> Result<Self> {
        let bytes =
            size_of::<Self>() + size_of::<[usize; 8]>() // signal allocation and callback capture
            + IMAGES * size_of::<ImageRow>() + MESHES * size_of::<MeshRow>();
        let memory = cache
            .reserve_temporary_cpu(bytes)
            .context("avatar immutable catalogue headers")?;
        let mut images = Vec::new();
        images.try_reserve_exact(IMAGES)?;
        let mut meshes = Vec::new();
        meshes.try_reserve_exact(MESHES)?;
        ensure!(
            images.capacity() == IMAGES && meshes.capacity() == MESHES,
            "actual avatar immutable header capacity"
        );
        Ok(Self {
            renderer: Arc::clone(&renderer.hatch_owner),
            scene: renderer.source_scene.as_ref().map(city::SceneOwner::new),
            device: renderer.device.clone(),
            images,
            meshes,
            pending: None,
            _memory: memory,
        })
    }
    pub(super) fn check(&self, renderer: &Renderer) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.renderer, &renderer.hatch_owner),
            "foreign avatar immutable device"
        );
        match (&self.scene, &renderer.source_scene) {
            (Some(a), Some(b)) => a.check_immutable(b),
            (None, None) => Ok(()),
            _ => anyhow::bail!("avatar immutable Source scene changed"),
        }
    }
    fn resident<T>(
        cache: &Cache<T>,
        bytes: usize,
        reserve: &mut impl FnMut(usize) -> Option<TemporaryGpu>,
    ) -> Result<Option<(Arc<Resident>, TemporaryGpu)>> {
        let Some(cpu) = cache.reserve_temporary_cpu(size_of::<Resident>() + 2 * size_of::<usize>())
        else {
            return Ok(None);
        };
        let Some(mut gpu) = reserve(
            bytes
                .checked_mul(2)
                .context("avatar immutable current/Queue overflow")?,
        ) else {
            return Ok(None);
        };
        let upload = gpu.split_owned(bytes)?;
        Ok(Some((
            Arc::new(Resident {
                loans: std::sync::Mutex::new(Loans {
                    cpu,
                    header: None,
                    gpu,
                }),
            }),
            upload,
        )))
    }
    fn image(&self, key: ImageKey) -> Option<Image> {
        self.images
            .iter()
            .find(|row| row.key == key)
            .map(|row| row.image.clone())
    }
    fn mesh(&self, key: MeshKey) -> Option<(Streams, Streams)> {
        self.meshes
            .iter()
            .find(|row| row.key == key)
            .map(|row| (row.body.clone(), row.phone.clone()))
    }
    fn add_image<T>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cache: &Cache<T>,
        key: ImageKey,
        texture: &Texture,
        reserve: &mut impl FnMut(usize) -> Option<TemporaryGpu>,
    ) -> Result<bool> {
        if self.image(key).is_some() {
            return Ok(true);
        }
        ensure!(
            self.images.len() < IMAGES,
            "actual avatar image catalogue exceeded"
        );
        let Some((credit, upload)) = Self::resident(cache, key.bytes, reserve)? else {
            return Ok(false);
        };
        let image = Image {
            texture: upload_texture(device, queue, texture),
            _credit: Some(credit),
        };
        self.images.push(ImageRow {
            key,
            image,
            upload: Some(upload),
        });
        Ok(true)
    }
    fn prepare<T>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cache: &Cache<T>,
        source: &PreparedAvatar,
        reserve: &mut impl FnMut(usize) -> Option<TemporaryGpu>,
    ) -> Result<bool> {
        ensure!(
            source.source.choice.index() < MESHES,
            "actual immutable donor catalogue"
        );
        ensure!(
            source.textures.len() == source.source.images.len(),
            "actual avatar decoded upload source"
        );
        let key = mesh_key(source);
        if self.mesh(key).is_none() {
            ensure!(
                self.meshes.len() < MESHES,
                "actual avatar geometry catalogue exceeded"
            );
            let bytes = source.source.vertices.len() * size_of::<ActorVertex>()
                + source.source.surface.len() * size_of::<AvatarSurfaceVertex>()
                + source.source.indices.len() * 4
                + source.phone.vertices.len() * size_of::<ActorVertex>()
                + source.phone.surface.len() * size_of::<AvatarSurfaceVertex>()
                + source.phone.indices.len() * 4;
            let Some((credit, upload)) = Self::resident(cache, bytes, reserve)? else {
                return Ok(false);
            };
            let mut body = Streams::new(
                device,
                &source.source.vertices,
                &source.source.surface,
                &source.source.indices,
            );
            let mut phone = Streams::new(
                device,
                &source.phone.vertices,
                &source.phone.surface,
                &source.phone.indices,
            );
            body.credit = Some(Arc::clone(&credit));
            phone.credit = Some(credit);
            self.meshes.push(MeshRow {
                key,
                body,
                phone,
                upload: Some(upload),
            });
        }
        for (image, texture) in source.source.images.iter().zip(&source.textures) {
            if !self.add_image(
                device,
                queue,
                cache,
                ImageKey::source(image),
                texture,
                reserve,
            )? {
                return Ok(false);
            }
        }
        let flat = Texture {
            space: TextureSpace::LinearNormal,
            levels: vec![sop_world::models::avatar::texture::Mip {
                width: 1,
                height: 1,
                rgba: vec![128, 128, 255, 255],
            }],
        };
        self.add_image(device, queue, cache, ImageKey::neutral(), &flat, reserve)
    }
    fn queued(&self) -> bool {
        self.images.iter().any(|row| row.upload.is_some())
            || self.meshes.iter().any(|row| row.upload.is_some())
    }
    fn acknowledged(&mut self) {
        self.pending = None;
        for row in &mut self.images {
            row.upload = None;
        }
        for row in &mut self.meshes {
            row.upload = None;
        }
    }
    pub(crate) fn gpu_bytes(&self) -> usize {
        self.images.iter().map(|row| row.key.bytes).sum::<usize>()
            + self
                .meshes
                .iter()
                .map(|row| row.body.raw_bytes() + row.phone.raw_bytes())
                .sum::<u64>() as usize
    }
    pub(super) fn complete(&self, source: &PreparedAvatar) -> bool {
        let mesh = mesh_key(source);
        let ready = |key| self.images.iter().any(|row| row.key == key && row.upload.is_none());
        self.meshes.iter().any(|row| row.key == mesh && row.upload.is_none())
            && ready(ImageKey::neutral())
            && source.source.images.iter().all(|image| ready(ImageKey::source(image)))
    }
    pub(super) fn resource_bytes(&self, source: &PreparedAvatar) -> Result<(u64, u64)> {
        let (body, phone) = self
            .mesh(mesh_key(source))
            .context("actual shared foreground mesh")?;
        ensure!(
            self.complete(source),
            "actual shared foreground image owner"
        );
        Ok((
            body.raw_bytes() + phone.raw_bytes(),
            source
                .source
                .images
                .iter()
                .map(|image| image.info.rgba_bytes as u64)
                .sum::<u64>()
                + 4,
        ))
    }
    pub(super) fn assets(&self, source: &PreparedAvatar) -> Result<(Streams, Streams, Vec<Image>)> {
        let (body, phone) = self
            .mesh(mesh_key(source))
            .context("actual immutable donor geometry pending")?;
        let mut images = Vec::with_capacity(source.source.images.len() + 1);
        for image in &source.source.images {
            images.push(
                self.image(ImageKey::source(image))
                    .context("actual immutable avatar image pending")?,
            );
        }
        images.push(
            self.image(ImageKey::neutral())
                .context("actual immutable neutral normal pending")?,
        );
        Ok((body, phone, images))
    }
}
impl Renderer {
    /// Move the actual acknowledged legacy M013 credit only AFTER every
    /// fallible preflight/header reservation. No accepted resource is replaced.
    pub fn adopt_source_civilian_immutable<T>(
        &mut self,
        cache: &Cache<T>,
        source: &PreparedAvatar,
        take: impl FnOnce() -> (TemporaryCpu, TemporaryGpu),
    ) -> Result<()> {
        let root = self
            .city_avatars
            .as_ref()
            .context("actual accepted M013 bank absent")?;
        root.check_immutable_adoption(self,source)?;
        if self.avatar_immutable.is_none() {
            self.avatar_immutable = Some(Pool::new(self, cache)?);
        }
        self.avatar_immutable.as_ref().unwrap().check(self)?;
        let pool = self.avatar_immutable.as_ref().unwrap();
        ensure!(
            pool.mesh(mesh_key(source)).is_none()
                && source
                    .source
                    .images
                    .iter()
                    .all(|im| pool.image(ImageKey::source(im)).is_none()),
            "M013 immutable already owned; original bank credit retained"
        );
        ensure!(
            pool.meshes.len() < MESHES
                && pool.images.len() + source.source.images.len() < IMAGES,
            "actual immutable adoption catalogue room"
        );
        let header = cache
            .reserve_temporary_cpu(size_of::<Resident>() + 2 * size_of::<usize>())
            .context("actual adopted avatar credit header")?;
        // Everything below is an infallible move/clone into prepaid capacities.
        let (cpu, gpu) = take();
        let credit = Arc::new(Resident {
            loans: std::sync::Mutex::new(Loans {
                cpu,
                header: Some(header),
                gpu,
            }),
        });
        let root = self.city_avatars.as_mut().expect("validated accepted M013");
        let pool = self.avatar_immutable.as_mut().expect("prepaid immutable pool");
        let (body,phone)=root.adopt_immutable_credit(credit,|i,image|{
            let key=source.source.images.get(i).map_or_else(ImageKey::neutral,ImageKey::source);
            if pool.image(key).is_none(){pool.images.push(ImageRow{key,image:image.clone(),upload:None});}
        });
        pool.meshes.push(MeshRow{key:mesh_key(source),body,phone,upload:None});
        Ok(())
    }
    /// Called even before asking for more funding. Otherwise a partly
    /// uploaded bank could wait on the very staging credit it already owns.
    pub fn poll_background_avatar_upload(&mut self) -> Result<bool> {
        let Some(pool) = &self.avatar_immutable else { return Ok(true) };
        let Some(fence) = &pool.pending else { return Ok(true) };
        pool.check(self)?;
        self.poll_device_loss()?;
        if !fence.complete()? {
            return Ok(false);
        }
        self.poll_device_loss()?;
        self.avatar_immutable.as_mut().unwrap().acknowledged();
        Ok(true)
    }

    /// The civilian extension owns its decoded source across redraws. Submit
    /// even a partial batch and revisit the same source after acknowledgement.
    pub fn prepare_background_avatar_immutable<T>(
        &mut self,
        cache: &Cache<T>,
        source: &PreparedAvatar,
        reserve: &mut impl FnMut(usize) -> Option<TemporaryGpu>,
    ) -> Result<bool> {
        if self.avatar_immutable.is_none() {
            self.avatar_immutable = Some(Pool::new(self, cache)?);
        }
        self.avatar_immutable.as_ref().unwrap().check(self)?;
        let pool = self.avatar_immutable.as_mut().unwrap();
        if pool.pending.is_some() {
            return Ok(false);
        }
        if pool.complete(source) {
            return Ok(true);
        }
        let ready = pool.prepare(&self.device, &self.queue, cache, source, reserve)?;
        if !pool.queued() {
            return Ok(ready);
        }
        let fence = UploadFence::new();
        let signal = Arc::clone(&fence.done);
        pool.pending = Some(fence);
        self.queue.submit([]);
        self.queue.on_submitted_work_done(move || signal.store(true, Ordering::Release));
        Ok(false)
    }

    pub async fn prepare_source_avatar_immutable<T>(
        &mut self,
        cache: &Cache<T>,
        source: &PreparedAvatar,
        reserve: &mut impl FnMut(usize) -> Option<TemporaryGpu>,
    ) -> Result<bool> {
        if self.avatar_immutable.is_none() {
            self.avatar_immutable = Some(Pool::new(self, cache)?);
        }
        self.avatar_immutable.as_ref().unwrap().check(self)?;
        let ready = self.avatar_immutable.as_mut().unwrap().prepare(
            &self.device,
            &self.queue,
            cache,
            source,
            reserve,
        )?;
        self.wait_source_preparation().await?;
        self.avatar_immutable.as_mut().unwrap().acknowledged();
        Ok(ready)
    }
    /// Only actual already-owned resources are excluded. This method refuses
    /// before a bank quote if any required immutable resource is still absent.
    pub(crate) fn avatar_immutable_bytes(&self, source: &PreparedAvatar) -> Result<(u64, u64)> {
        let Some(pool) = &self.avatar_immutable else {
            return Ok((0, 0));
        };
        pool.check(self)?;
        if !pool.complete(source) {
            return Ok((0, 0));
        }
        let (body, phone) = pool
            .mesh(mesh_key(source))
            .context("actual immutable donor geometry pending")?;
        let mut bytes = 4u64;
        ensure!(
            pool.image(ImageKey::neutral()).is_some(),
            "actual neutral normal pending"
        );
        for image in &source.source.images {
            ensure!(
                pool.image(ImageKey::source(image)).is_some(),
                "actual immutable image pending"
            );
            bytes += image.info.rgba_bytes as u64;
        }
        Ok((body.raw_bytes() + phone.raw_bytes(), bytes))
    }
    pub fn source_avatar_immutable_gpu_bytes(&self) -> usize {
        self.avatar_immutable.as_ref().map_or(0, Pool::gpu_bytes)
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        // A cancelled/failed preparation may still own actual writes. Pool
        // itself retires only with its Renderer; cancel that real device before
        // dropping any current/Queue shares, including the shared recurring fence.
        // No independently reusable pool reset exists: this is Renderer/device retirement.
        self.device.destroy();
    }
}
struct LoanRow {
    owner: Arc<Resident>,
    next: Loans,
}
pub struct CacheHandoff {
    owner: Arc<()>,
    revision: (usize, usize),
    rows: Vec<LoanRow>,
    image_queue: Vec<Option<TemporaryGpu>>,
    mesh_queue: Vec<Option<TemporaryGpu>>,
    pool_header: Option<TemporaryCpu>,
    _workspace: TemporaryCpu,
}
impl Renderer {
    pub fn prepare_source_avatar_cache_handoff<T>(
        &self,
        cache: &Cache<T>,
    ) -> Result<Option<CacheHandoff>> {
        let Some(pool) = &self.avatar_immutable else {
            return Ok(None);
        };
        pool.check(self)?;
        let bytes = size_of::<CacheHandoff>()
            + (IMAGES + MESHES) * size_of::<LoanRow>()
            + (IMAGES + MESHES) * size_of::<Option<TemporaryGpu>>();
        let workspace = cache
            .reserve_temporary_cpu(bytes)
            .context("incoming Cache avatar transfer records")?;
        let mut rows: Vec<LoanRow> = Vec::new();
        rows.try_reserve_exact(IMAGES + MESHES)?;
        let owners = pool
            .images
            .iter()
            .filter_map(|row| row.image._credit.as_ref())
            .chain(
                pool.meshes
                    .iter()
                    .filter_map(|row| row.body.credit.as_ref()),
            );
        for owner in owners {
            if rows.iter().any(|row| Arc::ptr_eq(&row.owner, owner)) {
                continue;
            }
            let old = owner.loans.lock().expect("avatar resource credit lock");
            if cache.owns_temporary_cpu(&old.cpu) && cache.owns_temporary_gpu(&old.gpu) {
                continue;
            }
            let cpu = cache
                .reserve_temporary_cpu(old.cpu.bytes())
                .context("incoming Cache actual avatar retained CPU")?;
            let header = old
                .header
                .as_ref()
                .map(|old| {
                    cache
                        .reserve_temporary_cpu(old.bytes())
                        .context("incoming Cache adopted avatar credit header")
                })
                .transpose()?;
            let gpu = cache
                .reserve_temporary_gpu(old.gpu.bytes())
                .context("incoming Cache actual avatar retained GPU")?;
            rows.push(LoanRow {
                owner: Arc::clone(owner),
                next: Loans { cpu, header, gpu },
            });
        }
        let queue = |old: &Option<TemporaryGpu>| -> Result<Option<TemporaryGpu>> {
            old.as_ref()
                .filter(|old| !cache.owns_temporary_gpu(old))
                .map(|old| {
                    cache
                        .reserve_temporary_gpu(old.bytes())
                        .context("incoming Cache actual queued avatar upload")
                })
                .transpose()
        };
        let mut image_queue = Vec::new();
        image_queue.try_reserve_exact(IMAGES)?;
        for row in &pool.images {
            image_queue.push(queue(&row.upload)?);
        }
        let mut mesh_queue = Vec::new();
        mesh_queue.try_reserve_exact(MESHES)?;
        for row in &pool.meshes {
            mesh_queue.push(queue(&row.upload)?);
        }
        let header = if cache.owns_temporary_cpu(&pool._memory) {
            None
        } else {
            Some(
                cache
                    .reserve_temporary_cpu(pool._memory.bytes())
                    .context("incoming Cache actual avatar catalogue headers")?,
            )
        };
        Ok(Some(CacheHandoff {
            owner: Arc::clone(&pool.renderer),
            revision: (pool.images.len(), pool.meshes.len()),
            rows,
            image_queue,
            mesh_queue,
            pool_header: header,
            _workspace: workspace,
        }))
    }
    pub fn validates_source_avatar_cache_handoff(&self, handoff: &Option<CacheHandoff>) -> bool {
        match (&self.avatar_immutable, handoff) {
            (None, None) => true,
            (Some(_), None) => false,
            (None, Some(_)) => false,
            (Some(pool), Some(handoff)) => {
                Arc::ptr_eq(&handoff.owner, &pool.renderer)
                    && handoff.revision == (pool.images.len(), pool.meshes.len())
                    && pool.check(self).is_ok()
            }
        }
    }
    pub fn publish_source_avatar_cache_handoff(&mut self, handoff: Option<CacheHandoff>) {
        let Some(handoff) = handoff else {
            return;
        };
        let pool = self
            .avatar_immutable
            .as_mut()
            .expect("same synchronous avatar resource handoff");
        assert!(
            Arc::ptr_eq(&handoff.owner, &pool.renderer)
                && handoff.revision == (pool.images.len(), pool.meshes.len()),
            "avatar resource set changed inside synchronous Cache publication"
        );
        for row in handoff.rows {
            *row.owner.loans.lock().expect("avatar resource credit lock") = row.next;
        }
        for (row, next) in pool.images.iter_mut().zip(handoff.image_queue) {
            if let Some(next) = next {
                row.upload = Some(next);
            }
        }
        for (row, next) in pool.meshes.iter_mut().zip(handoff.mesh_queue) {
            if let Some(next) = next {
                row.upload = Some(next);
            }
        }
        if let Some(header) = handoff.pool_header {
            pool._memory = header;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_uniform_alias_keys_share_only_identical_catalogue_resources() {
        use sop_world::models::avatar::{AvatarAppearance, AvatarChoice};
        let root =
            std::env::var_os("SOP_TEST_ASSETS").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public")).join("rocketbox");
        let read = |name: &str| std::fs::read(root.join(name)).unwrap();
        let glb = read("female-adult-05.glb");
        let motion = read("clips.bin");
        let actions = read("actions.bin");
        let base = PreparedAvatar::prepare(
            AvatarChoice::new(2).unwrap(),
            &glb,
            &motion,
            &actions,
            AvatarAppearance {
                look: None,
                outfit: -1,
            },
        )
        .unwrap();
        let role = PreparedAvatar::prepare_police_member(
            1,
            &glb,
            &read("police-female-adult-05.ktx2"),
            &motion,
            &actions,
        )
        .unwrap();
        assert!(
            mesh_key(&base) == mesh_key(&role),
            "actual shared geometry/phone/UV identity must match all bytes"
        );
        let mut common = 0;
        let mut replacement = 0;
        for image in &role.source.images {
            if base
                .source
                .images
                .iter()
                .any(|base| ImageKey::source(base) == ImageKey::source(image))
            {
                common += 1;
            } else {
                replacement += 1;
            }
        }
        assert!(common > 0);
        assert_eq!(
            replacement, 1,
            "uniform replaces only the actual body-colour chain"
        );
        let original = ImageKey::source(&base.source.images[0]);
        let mut changed = original;
        changed.normal = !changed.normal;
        assert!(original != changed);
        changed = original;
        changed.sha[0] ^= 1;
        assert!(original != changed);
        changed = original;
        changed.levels += 1;
        assert!(original != changed);
        assert_eq!(IMAGES, 77 + 1);
        assert_eq!(MESHES, 14);
    }
}
