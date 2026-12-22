//! One edit-only candidate over existing material owners. No pixel allocation,
//! new BGL/pipeline, binding registry or per-frame work.
use super::Filtering;
use crate::Renderer;
use anyhow::{Context, Result, ensure};
use std::{mem::size_of, sync::Arc, time::Duration};
pub const RETAINED_CPU_BYTES: usize = size_of::<Filtering>() + size_of::<u64>();
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Invoice {
    pub cpu_bytes: usize,
    pub gpu_payload_bytes: u64,
    pub queue_payload_bytes: u64,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Status {
    pub scale: f64,
    pub authored4: u16,
    pub authored8: u16,
    pub revision: u64,
    pub browser_live_supported: bool,
}
#[derive(Default)]
struct PreparedFiltering {
    asphalt: Option<wgpu::BindGroup>,
    pavement: Option<wgpu::BindGroup>,
    setts: Option<wgpu::BindGroup>,
    land: Option<Vec<wgpu::BindGroup>>,
    stone: Option<(wgpu::BindGroup, wgpu::Sampler)>,
    display: Option<[wgpu::BindGroup; 2]>,
    windows: Option<[wgpu::BindGroup; 2]>,
    masonry: Option<wgpu::BindGroup>,
    shops: Option<wgpu::BindGroup>,
    trees: Option<wgpu::BindGroup>,
    vegetation: Option<wgpu::BindGroup>,
    ironwork:Option<wgpu::BindGroup>,
    fences: Option<Vec<wgpu::BindGroup>>,
    charles: Option<[wgpu::BindGroup; 2]>,
    passages: Option<[wgpu::BindGroup; 26]>,
    stop: Option<(wgpu::BindGroup, wgpu::Sampler)>,
    metro: Option<(wgpu::BindGroup, wgpu::Sampler)>,
    tunnel: Option<([wgpu::BindGroup; 2], wgpu::Sampler)>,
    banners: Option<([wgpu::BindGroup;3], wgpu::Sampler)>,
    hatch: Option<(wgpu::BindGroup, Option<wgpu::BindGroup>, wgpu::Sampler)>,
    near: Option<wgpu::BindGroup>,
    police: Option<wgpu::BindGroup>,
    sedan: Option<wgpu::BindGroup>,
    coupe: Option<wgpu::BindGroup>,
    bus: Option<wgpu::BindGroup>,
    tram: Option<wgpu::BindGroup>,
    fire: Option<wgpu::BindGroup>,
    ambulance: Option<wgpu::BindGroup>,
    landmarks: Option<crate::native_landmarks::filtering::Candidate>,
    signs: Option<crate::road_signs::filtering::Candidate>,
}
/// Same installed family owners, staged without changing any accepted binding.
/// The aggregate Native preset can hold this until its other owners are ready.
pub struct Candidate {
    owner:Arc<()>,
    generation:u64,
    revision:u64,
    previous:Filtering,
    wanted:Filtering,
    bindings:PreparedFiltering,
}
impl Candidate {
    pub(crate) fn check(&self,r:&Renderer)->Result<()>{
        r.device_loss.poll_and_check(&r.device,&r.lighting_owner)?;
        ensure!(Arc::ptr_eq(&self.owner,&r.lighting_owner)&&self.generation==r.source_generation
            &&self.revision==r.texture_filtering_revision&&self.previous==r.texture_filtering,"stale Source image filtering candidate; current kept");
        Ok(())
    }
    pub(crate) fn publish(self,r:&mut Renderer){
        r.publish_texture_filtering(self.bindings);r.texture_filtering=self.wanted;r.texture_filtering_revision+=1;
    }
}
// Largest local image-material stage: shared plaster/stock/noise + atlas/mask.
// Vec/Arc allocations are quoted separately from their typed headers here.
const SCRATCH: usize = size_of::<(
    [wgpu::TextureView; 5],
    [wgpu::Sampler; 6],
    [wgpu::BindGroupEntry<'static>; 13],
    wgpu::BindGroupDescriptor<'static>,
    wgpu::BindGroupLayout,
    wgpu::SamplerDescriptor<'static>,
)>();
impl Renderer {
    pub fn texture_filtering(&self) -> Filtering {
        self.texture_filtering
    }
    pub fn texture_filtering_status(&self) -> Status {
        let q = self.texture_filtering;
        Status {
            scale: q.scale(),
            authored4: q.authored(4),
            authored8: q.authored(8),
            revision: self.texture_filtering_revision,
            browser_live_supported: false,
        }
    }
    /// Cold/recovery only, before any authored image kit is installed. Public
    /// legacy preparation APIs retain the exact default authored scale1.
    pub fn configure_texture_filtering(&mut self, q: Filtering) -> Result<()> {
        ensure!(
            self.source_generation == 0,
            "filtering cold configuration after source preparation"
        );
        // No hypothetical image kit may gate the legacy colour-only host.
        // Actual image preparation still validates its real device/descriptor.
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        self.texture_filtering = q;
        Ok(())
    }
    fn validate_texture_filtering(&self, q: Filtering) -> Result<()> {
        ensure!(
            q.authored(8) <= 1
                || self
                    .adapter
                    .get_downlevel_capabilities()
                    .flags
                    .contains(wgpu::DownlevelFlags::ANISOTROPIC_FILTERING),
            "adapter cannot preserve requested Source image filtering"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)
    }
    pub fn texture_filtering_invoice(&self, q: Filtering) -> Result<Invoice> {
        ensure!(
            !cfg!(target_arch = "wasm32"),
            "browser live filtering admission pending"
        );
        self.validate_texture_filtering(q)?;
        if q == self.texture_filtering {
            return Ok(Invoice {
                cpu_bytes: 0,
                gpu_payload_bytes: 0,
                queue_payload_bytes: 0,
            });
        }
        ensure!(
            self.texture_filtering_revision < u64::MAX,
            "Source filtering revision exhausted"
        );
        let mut bytes = size_of::<Candidate>()
            .checked_add(SCRATCH)
            .context("filtering fixed CPU invoice")?;
        for count in [
            self.land_use
                .as_ref()
                .map_or(0, |x| x.filtering_bind_count()),
            self.mapped_fences
                .as_ref()
                .map_or(0, |x| x.filtering_bind_count()),
        ] {
            bytes = bytes
                .checked_add(
                    count
                        .checked_mul(size_of::<wgpu::BindGroup>())
                        .context("filtering binding invoice")?,
                )
                .context("filtering binding invoice")?;
        }
        bytes = bytes
            .checked_add(self.landmark_filtering_cpu_bytes()?)
            .context("filtering landmark invoice")?;
        if let Some(signs) = &self.road_signs {
            bytes = bytes
                .checked_add(signs.filtering_cpu_bytes()?)
                .context("filtering sign invoice")?;
        }
        Ok(Invoice {
            cpu_bytes: bytes,
            gpu_payload_bytes: 0,
            queue_payload_bytes: 0,
        })
    }
    /// The caller holds this same Cache loan throughout preparation/acknowledgement.
    /// No candidate is drawn/submitted, so an acknowledgement error can drop it
    /// without releasing any uploaded payload or the accepted current resources.
    pub async fn replace_texture_filtering(
        &mut self,
        q: Filtering,
        cache: &sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,
        credit: &sop_world::streaming::TemporaryCpu,
    ) -> Result<Invoice> {
        let invoice = self.texture_filtering_invoice(q)?;
        if let Some(ready)=self.prepare_texture_filtering(q,cache,credit).await?{ready.check(self)?;ready.publish(self);}
        Ok(invoice)
    }
    /// Preparation/ACK only: no current binding or preference changes. Pixel
    /// owners and the caller's exact same-Cache candidate invoice stay live.
    pub async fn prepare_texture_filtering(
        &self,
        q:Filtering,
        cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,
        credit:&sop_world::streaming::TemporaryCpu,
    )->Result<Option<Candidate>>{
        let invoice = self.texture_filtering_invoice(q)?;
        ensure!(
            cache.owns_temporary_cpu(credit) && credit.bytes() >= invoice.cpu_bytes,
            "same-cache complete filtering candidate CPU credit"
        );
        if q == self.texture_filtering {
            return Ok(None);
        }
        let generation = self.source_generation;
        let owner = self.lighting_owner.clone();
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let ready = self.stage_texture_filtering(q);
        let submission = self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        let ack = crate::gpu_ready::wait(
            &self.device,
            &self.queue,
            submission,
            &self.device_loss,
            &owner,
            Duration::from_secs(30),
            "Source image filtering acknowledgement",
        )
        .await;
        let validation = validation.await;
        let oom = oom.await;
        ack?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "Source filtering preparation {validation:?} {oom:?}"
        );
        let ready = ready?;
        ensure!(
            generation == self.source_generation
                && std::sync::Arc::ptr_eq(&owner, &self.lighting_owner),
            "Source filtering renderer owner changed"
        );
        Ok(Some(Candidate{owner,generation,revision:self.texture_filtering_revision,previous:self.texture_filtering,wanted:q,bindings:ready}))
    }
    fn stage_texture_filtering(&self, q: Filtering) -> Result<PreparedFiltering> {
        let d = &self.device;
        let mut next = PreparedFiltering::default();
        if let Some(x) = &self.native_asphalt {
            next.asphalt = Some(x.stage_filtering(d, q));
        }
        let ground = self.native_asphalt.as_ref();
        if let Some(x) = &self.native_pavement {
            next.pavement =
                Some(x.stage_filtering(d, q, ground.context("filtering pavement ground owner")?));
        }
        if let Some(x) = &self.native_setts {
            next.setts =
                Some(x.stage_filtering(d, q, ground.context("filtering setts ground owner")?));
        }
        if let Some(x) = &self.land_use {
            next.land = Some(x.stage_filtering(
                d,
                q,
                ground.context("filtering land-use ground owner")?,
            )?);
        }
        if let Some(x) = &self.charles_stone {
            let setts = next
                .setts
                .as_ref()
                .context("filtering Charles setts owner")?
                .clone();
            next.charles = Some(x.stage_filtering(
                d,
                q,
                ground.context("filtering Charles ground owner")?,
                setts,
            ));
        }
        if let Some(x) = &self.native_stone {
            next.stone = Some(x.stage_filtering(d, q));
        }
        let stone = self.native_stone.as_ref();
        let display = self.native_display.as_ref();
        let windows = self.native_windows.as_ref();
        if let Some(x) = display {
            next.display =
                Some(x.stage_filtering(d, q, stone.context("filtering display stone owner")?));
        }
        if let Some(x) = windows {
            next.windows = Some(x.stage_filtering(
                d,
                q,
                stone.context("filtering window stone owner")?,
                display.context("filtering window stock owner")?,
            ));
        }
        if let Some(x) = &self.native_masonry {
            next.masonry = Some(x.stage_filtering(
                d,
                q,
                stone.context("filtering masonry stone owner")?,
                display.context("filtering masonry stock owner")?,
                windows.context("filtering masonry window owner")?,
            ));
        }
        if let Some(x) = &self.native_shop_signs {
            next.shops = Some(x.stage_filtering(
                d,
                q,
                stone.context("filtering shop stone owner")?,
                display.context("filtering shop stock owner")?,
                windows.context("filtering shop window owner")?,
            ));
        }
        if let Some(x) = &self.standing_trees {
            next.trees = Some(x.stage_filtering(d, q));
        }
        if let Some(x)=&self.street_ironwork{next.ironwork=Some(x.stage_filtering(d,q));}
        if let Some(x) = &self.street_vegetation {
            next.vegetation = Some(x.stage_filtering(d, q));
        }
        if let Some(x) = &self.native_passages {
            next.passages = Some(x.stage_filtering(d, q));
        }
        if let Some(x) = &self.stop_signs {
            next.stop = Some(x.stage_filtering(d, q));
        }
        if let Some(x) = &self.metro_markers {
            next.metro = Some(x.stage_filtering(d, q));
        }
        if let Some(x) = &self.tunnel_materials {
            next.tunnel = Some(x.stage_filtering(d, q));
        }
        if let Some(x) = &self.street_lamps {
            next.banners = Some(x.stage_filtering(d, q));
        }
        if let Some(x) = &self.bus_service {
            next.bus = Some(x.stage_filtering(d, q));
        }
        if let Some(x) = &self.tram_service {
            next.tram = Some(x.stage_filtering(d, q));
        }
        if let Some(x) = &self.fire_service {
            next.fire = Some(x.stage_filtering(d, q));
        }
        if let Some(x) = &self.ambulance_service {
            next.ambulance = Some(x.stage_filtering(d, q));
        }
        if let Some(x) = &self.mapped_fences {
            next.fences = Some(x.stage_filtering(d, q)?);
        }
        if let Some(x) = &self.hatch {
            next.hatch = Some(x.stage_filtering(d, q));
        }
        if self.near_city_cars.is_some()
            || self.police_cars.is_some()
            || self.formed_sedan.is_some()
            || self.formed_coupe.is_some()
        {
            let sampler = &next
                .hatch
                .as_ref()
                .context("filtering shared registration owner")?
                .2;
            let environment = self.car_environment()?;
            if let Some(x) = &self.near_city_cars {
                next.near = Some(x.stage_filtering(d, sampler, environment));
            }
            if let Some(x) = &self.police_cars {
                next.police = Some(x.stage_filtering(d, sampler, environment));
            }
            if let Some(x) = &self.formed_sedan {
                next.sedan = Some(x.ready.stage_filtering(d, q, sampler, environment));
            }
            if let Some(x) = &self.formed_coupe {
                next.coupe = Some(x.ready.stage_filtering(d, sampler, environment));
            }
        }
        next.landmarks = self.stage_landmark_filtering(q)?;
        if let Some(x) = &self.road_signs {
            next.signs = Some(x.stage_filtering(d, q)?);
        }
        ensure!(
            self.mapped_water.is_none() || next.asphalt.is_some(),
            "filtering water ground owner"
        );
        ensure!(
            self.static_tram.is_none() || (next.asphalt.is_some() && next.pavement.is_some()),
            "filtering deck ground owners"
        );
        Ok(next)
    }
    fn publish_texture_filtering(&mut self, next: PreparedFiltering) {
        // Preflight/stage/acknowledgement keep an exclusive Renderer borrow.
        // These are the exact accepted clones, not freshly rebuilt pipelines.
        if let (Some(w), Some(bind)) = (&mut self.mapped_water, &next.asphalt) {
            w.publish_filtering(bind.clone());
        }
        if let (Some(t), Some(a), Some(p)) = (&mut self.static_tram, &next.asphalt, &next.pavement)
        {
            t.publish_filtering(a.clone(), p.clone());
        }
        if let (Some(x), Some(value)) = (&mut self.native_asphalt, next.asphalt) {
            x.publish_filtering(value);
        }
        if let (Some(x), Some(value)) = (&mut self.native_setts, next.setts) {
            x.publish_filtering(value);
        }
        if let (Some(x), Some(value)) = (&mut self.standing_trees, next.trees) {
            x.publish_filtering(value);
        }
        if let(Some(x),Some(value))=(&mut self.street_ironwork,next.ironwork){x.publish_filtering(value);}
        if let (Some(x), Some(value)) = (&mut self.street_vegetation, next.vegetation) {
            x.publish_filtering(value);
        }
        if let (Some(x), Some(value)) = (&mut self.mapped_fences, next.fences) {
            x.publish_filtering(value);
        }
        if let (Some(x), Some(value)) = (&mut self.native_passages, next.passages) {
            x.publish_filtering(value);
        }
        if let (Some(x), Some(value)) = (&mut self.stop_signs, next.stop) {
            x.publish_filtering(value);
        }
        if let (Some(x), Some(value)) = (&mut self.metro_markers, next.metro) {
            x.publish_filtering(value);
        }
        if let (Some(x), Some(value)) = (&mut self.tunnel_materials, next.tunnel) {
            x.publish_filtering(value);
        }
        if let (Some(x), Some(value)) = (&mut self.street_lamps, next.banners) {
            x.publish_filtering(value);
        }
        if let (Some(x), Some(value)) = (&mut self.bus_service, next.bus) {
            x.publish_filtering(value);
        }
        if let (Some(x), Some(value)) = (&mut self.tram_service, next.tram) {
            x.publish_filtering(value);
        }
        if let (Some(x), Some(value)) = (&mut self.fire_service, next.fire) {
            x.publish_filtering(value);
        }
        if let (Some(x), Some(value)) = (&mut self.ambulance_service, next.ambulance) {
            x.publish_filtering(value);
        }
        if let (Some(x), Some(v)) = (&mut self.native_pavement, next.pavement) {
            x.publish_filtering(v);
        }
        if let (Some(x), Some(v)) = (&mut self.land_use, next.land) {
            x.publish_filtering(v);
        }
        if let (Some(x), Some(v)) = (&mut self.native_stone, next.stone) {
            x.publish_filtering(v);
        }
        if let (Some(x), Some(v)) = (&mut self.native_display, next.display) {
            x.publish_filtering(v);
        }
        if let (Some(x), Some(v)) = (&mut self.native_windows, next.windows) {
            x.publish_filtering(v);
        }
        if let (Some(x), Some(v)) = (&mut self.native_masonry, next.masonry) {
            x.publish_filtering(v);
        }
        if let (Some(x), Some(v)) = (&mut self.native_shop_signs, next.shops) {
            x.publish_filtering(v);
        }
        if let (Some(x), Some(v)) = (&mut self.charles_stone, next.charles) {
            x.publish_filtering(v);
        }
        if let (Some(x), Some(v)) = (&mut self.hatch, next.hatch) {
            x.publish_filtering(v);
        }
        if let (Some(x), Some(v)) = (&mut self.near_city_cars, next.near) {
            x.publish_filtering(v);
        }
        if let (Some(x), Some(v)) = (&mut self.police_cars, next.police) {
            x.publish_filtering(v);
        }
        if let (Some(x), Some(v)) = (&mut self.formed_sedan, next.sedan) {
            x.ready.publish_filtering(v);
        }
        if let (Some(x), Some(v)) = (&mut self.formed_coupe, next.coupe) {
            x.ready.publish_filtering(v);
        }
        if let Some(v) = next.landmarks {
            self.publish_landmark_filtering(v);
        }
        if let (Some(x), Some(v)) = (&mut self.road_signs, next.signs) {
            x.publish_filtering(v);
        }
    }
}
