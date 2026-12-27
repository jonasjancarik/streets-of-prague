//! Same-device compatible resource transaction. No model/pipeline recreation.
use super::{Quality,Resources,Inputs};
use crate::{Renderer, shared_atmosphere::shadow_bind};
use anyhow::{Context, Result, ensure};
use std::{sync::Arc, time::Duration};
/// Distinguishes an uncertain Queue lifetime from a rejected acknowledged
/// candidate. Hosts must retire the actual device before refunding this loan.
#[derive(Debug)]
struct Unacknowledged(anyhow::Error);
impl std::fmt::Display for Unacknowledged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "shadow Queue acknowledgement: {:#}", self.0)
    }
}
impl std::error::Error for Unacknowledged {
    fn source(&self)->Option<&(dyn std::error::Error+'static)>{Some(self.0.as_ref())}
}
pub fn unacknowledged(error: &anyhow::Error) -> bool {
    error.downcast_ref::<Unacknowledged>().is_some()
}
pub struct Prepared {
    owner: Arc<()>,
    atmosphere: Arc<()>,
    previous: Quality,
    wanted: Quality,
    previous_inputs:Inputs,
    wanted_inputs:Inputs,
    sun: Option<wgpu::Texture>,
    lamps: Option<[wgpu::Texture; 4]>,
    close:Option<wgpu::Texture>,
    bind: wgpu::BindGroup,
    shadow_bind: wgpu::BindGroup,
    tram_bind:Option<wgpu::BindGroup>,
    #[cfg(not(target_arch="wasm32"))]
    probe_bind:Option<wgpu::BindGroup>,
    filter:Option<super::filter::Candidate>,
    pub allocated_bytes: u64,
}
pub(crate) struct Retired {
    #[cfg(not(target_arch="wasm32"))]
    _probe_bind:Option<wgpu::BindGroup>,
    _sun: Option<wgpu::Texture>,
    _close:Option<wgpu::Texture>,
    _lamps: Option<[wgpu::Texture; 4]>,
    _bind: wgpu::BindGroup,
    _shadow_bind: wgpu::BindGroup,
    _tram_bind:Option<wgpu::BindGroup>,
}
pub struct Publication<'a> {
    renderer: &'a mut Renderer,
    ready: Prepared,
}
impl Publication<'_> {
    /// Prechecked, synchronous and infallible. Previous queue work was acknowledged
    /// during prepare; all old texture/bind handles drop before its GPU loan frees.
    pub fn publish(self) {drop(self.retaining());}
    fn retaining(self)->Retired {
        let r = self.renderer;
        let ready = self.ready;
        #[cfg(not(target_arch="wasm32"))]
        let old_probe=ready.probe_bind.map(|bind|std::mem::replace(&mut *r.car_probe.as_ref().unwrap().shared.lock().unwrap(),bind));
        if let Some(filter)=ready.filter{filter.publish(r);}
        let a = r.shared_atmosphere.as_mut().unwrap();
        let retired = Retired {
            #[cfg(not(target_arch="wasm32"))]
            _probe_bind:old_probe,
            _close:ready.close.map(|t|a.lamps.close.replace_texture(t)),
            _sun: ready
                .sun
                .map(|t| std::mem::replace(&mut a.sun_shadows.texture, t)),
            _lamps: ready
                .lamps
                .map(|t| std::mem::replace(&mut a.lamps.textures, t)),
            _bind: std::mem::replace(&mut a.bind, ready.bind),
            _shadow_bind: std::mem::replace(&mut a.shadow_bind, ready.shadow_bind),
            _tram_bind: std::mem::replace(&mut a.tram_bind, ready.tram_bind),
        };
        a.sun_shadows.size = a.sun_shadows.texture.width();
        a.sun_shadows.blur = ready.wanted.sun_blur;
        a.sun_shadows.every_frame = ready.wanted.sun_every_frame;
        *a.sun_shadows.last.lock().unwrap() = None;
        a.sun_shadows
            .coverage
            .store(false, std::sync::atomic::Ordering::Relaxed);
        a.lamps.size = a.lamps.textures[0].width();
        a.lamps.bounce = None;
        a.lamps.emission = None;
        a.lamps.window_view = None;
        if a.lamps.textures[2].mip_level_count() < 2 {
            a.lamps.clear_window_lighting();
        }
        r.shadow_quality = ready.wanted;
        r.shadow_inputs = ready.wanted_inputs;
        retired
    }
}
const _: () = assert!(std::mem::size_of::<Prepared>() + std::mem::size_of::<Retired>() < 16 * 1024);
impl Renderer {
    pub fn shadow_filter_swap_ready(&self)->bool {
        super::filter::quote(self,!self.shadow_quality.soft).is_ok()
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn shadow_retirement_bytes(&self,q:Quality)->Result<usize>{
        let a=self.shared_atmosphere.as_ref().context("actual retained shadow maps absent")?;
        let depth=|t:&wgpu::Texture|u64::from(t.width())*u64::from(t.height())*u64::from(t.depth_or_array_layers())*4;
        let bytes=if q.sun_size!=a.sun_shadows.size{depth(&a.sun_shadows.texture)}else{0}
            +if q.lamp_size!=a.lamps.size{a.lamps.textures.iter().map(|t|depth(t)*2).sum::<u64>()+crate::street_lamps::lighting_reserve(a.lamps.size)}else{0}
            +if a.lamps.close.allocated()!=(q.lamp_level>=3){depth(&a.lamps.close.texture)}else{0};
        Ok(usize::try_from(bytes)?)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn retain_owned_shadow_maps(&mut self,ready:Prepared)->Retired{Publication{renderer:self,ready}.retaining()}
    pub fn shadow_replacement_bytes(&self,q:Quality)->Result<u64>{
        self.shadow_resource_replacement_bytes(Resources{quality:q,inputs:self.shadow_inputs})
    }
    pub fn shadow_resource_replacement_bytes(&self,resources:Resources)->Result<u64>{
        let q=resources.quality;
        q.validate()?;
        super::filter::resource_quote(self,q.soft)?;
        ensure!(q.sun_size<=self.device.limits().max_texture_dimension_2d&&q.lamp_size<=self.device.limits().max_texture_dimension_2d&&(q.lamp_level<3||6144<=self.device.limits().max_texture_dimension_2d),"requested Source shadow size exceeds the accepted device; current kept");
        let a = self
            .shared_atmosphere
            .as_ref()
            .context("Source atmosphere owner unavailable")?;
        ensure!(
            !resources.close() || a.lamps.close.available,
            "Source posed lamp maps unavailable"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        ensure!(a.sun_shadows.size==self.shadow_resources().sun_size()&&a.lamps.size==self.shadow_resources().lamp_size(),"shadow resources differ from actual installed maps");
        Ok(self.shadow_resources().replacement_bytes(resources))
    }

    /// Caller must own the same-cache old+candidate GPU credit before this method.
    pub fn shadow_replacement_cpu_bytes(&self,q:Quality)->Result<usize>{
        q.validate()?;
        let bytes=std::mem::size_of::<Prepared>()+std::mem::size_of::<Retired>()+std::mem::size_of::<RawMaps>()+std::mem::size_of::<MapBindings>();
        let bytes=bytes+super::filter::resource_quote(self,q.soft)?;
        // Native already holds this frame inside SHADER_CPU_BYTES. The browser
        // now stages this same map transaction too, so its temporary descriptors
        // are quoted before the first view/bind allocation.
        #[cfg(target_arch="wasm32")]
        let bytes=bytes+std::mem::size_of::<[wgpu::BindGroupEntry<'static>;20]>()+std::mem::size_of::<[wgpu::TextureView;8]>()
            +if super::portable::needed(&self.device){std::mem::size_of::<[wgpu::BindGroupEntry<'static>;19]>()}else{0};
        Ok(bytes)
    }
    pub async fn prepare_shadow_maps<T>(&self, q: Quality,cache:&sop_world::streaming::Cache<T>,cpu:&sop_world::streaming::TemporaryCpu) -> Result<Prepared> {
        self.prepare_shadow_maps_with_filter(Resources{quality:q,inputs:self.shadow_inputs},cache,cpu,true).await
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn quality_shadow_maps_cpu_bytes(&self,q:Quality)->Result<usize>{
        self.shadow_replacement_cpu_bytes(q)?.checked_sub(super::filter::resource_quote(self,q.soft)?).context("shadow map-only CPU invoice")
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) async fn prepare_quality_shadow_maps<T>(&self,q:Quality,cache:&sop_world::streaming::Cache<T>,cpu:&sop_world::streaming::TemporaryCpu)->Result<Prepared>{
        self.prepare_shadow_maps_with_filter(Resources{quality:q,inputs:self.shadow_inputs},cache,cpu,false).await
    }
    /// First active input uses this same transaction. Both loans must already
    /// belong to this Cache; uncertainty retains them until device retirement.
    pub async fn prepare_shadow_resources<T>(&self,resources:Resources,cache:&sop_world::streaming::Cache<T>,cpu:&sop_world::streaming::TemporaryCpu,gpu:&sop_world::streaming::TemporaryGpu)->Result<Prepared>{
        self.shadow_resource_replacement_bytes(resources)?;
        resources.check_gpu_credit(self.shadow_resources(),cache,gpu)?;
        self.prepare_shadow_maps_with_filter(resources,cache,cpu,true).await
    }
    async fn prepare_shadow_maps_with_filter<T>(&self,resources:Resources,cache:&sop_world::streaming::Cache<T>,cpu:&sop_world::streaming::TemporaryCpu,with_filter:bool)->Result<Prepared>{
        // Direct map/filter edits still require the real capture fence BEFORE
        // allocating maps. Whole Quality owns a paid request and checks the
        // same fence before its all-family AA preparation/publication.
        let q=resources.quality;
        if with_filter {super::filter::quote(self,q.soft)?;}
        let bytes=self.shadow_replacement_cpu_bytes(q)?-if with_filter{0}else{super::filter::resource_quote(self,q.soft)?};
        ensure!(cache.owns_temporary_cpu(cpu)&&cpu.bytes()>=bytes,"same-cache complete shadow candidate CPU quote");
        let allocated_bytes = self.shadow_resource_replacement_bytes(resources)?;
        let a = self.shared_atmosphere.as_ref().unwrap();
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let filter=if with_filter{super::filter::Candidate::prepare(self,q.soft)}else{Ok(None)};
        let RawMaps{sun,lamps,close:close_texture,..}=RawMaps::for_resources(&self.device,self.shadow_resources(),resources,a.lamps.close.allocated(),a.lamps.close.available)?;
        let binds=self.bind_map_views(&sun,&lamps,&close_texture);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        clear_maps(&mut encoder,&sun,&lamps,&close_texture);
        let submission = self.queue.submit([encoder.finish()]);
        let validation = validation.pop();
        let oom = oom.pop();
        let ack = crate::gpu_ready::wait(
            &self.device,
            &self.queue,
            submission,
            &self.device_loss,
            &self.lighting_owner,
            Duration::from_secs(20),
            "Source staged shadow maps",
        )
        .await;
        ack.map_err(|error| anyhow::Error::new(Unacknowledged(error)))?;
        let validation = validation.await;
        let oom = oom.await;
        ensure!(
            validation.is_none() && oom.is_none(),
            "Source staged shadow maps refused: {validation:?} {oom:?}"
        );
        let MapBindings{bind,shadow_bind,tram_bind,#[cfg(not(target_arch="wasm32"))]probe_bind}=binds?;
        Ok(Prepared {
            owner: self.lighting_owner.clone(),
            atmosphere: a.token.clone(),
            previous: self.shadow_quality,
            wanted: q,
            previous_inputs:self.shadow_inputs,
            wanted_inputs:resources.inputs,
            sun,
            lamps,
            close:close_texture,
            bind,
            shadow_bind,
            tram_bind,
            #[cfg(not(target_arch="wasm32"))]
            probe_bind,
            filter:filter?,
            allocated_bytes,
        })
    }
    pub fn shadow_publication(&mut self, ready: Prepared) -> Result<Publication<'_>> {
        self.check_shadow_maps(&ready)?;
        Ok(Publication { renderer:self, ready })
    }
    pub(crate) fn check_shadow_maps(&self,ready:&Prepared)->Result<()> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        ensure!(
            Arc::ptr_eq(&ready.owner, &self.lighting_owner)
                && self
                    .shared_atmosphere
                    .as_ref()
                    .is_some_and(|a| Arc::ptr_eq(&a.token, &ready.atmosphere))
                && ready.previous == self.shadow_quality && ready.previous_inputs==self.shadow_inputs,
            "Source shadow candidate owner/filter retired"
        );
        if let Some(filter)=&ready.filter{filter.check(self)?;}
        Ok(())
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn publish_checked_shadow_maps(&mut self,ready:Prepared){
        Publication{renderer:self,ready}.publish();
    }
}

/// New map attachments only. Current lighting/cloud/atlas textures never escape
/// to the worker; final bindings are built from the checked live owners.
pub(crate) struct RawMaps {
    #[cfg(not(target_arch="wasm32"))]
    pub previous:Quality,
    #[cfg(not(target_arch="wasm32"))]
    pub wanted:Quality,
    pub sun:Option<wgpu::Texture>,pub lamps:Option<[wgpu::Texture;4]>,pub close:Option<wgpu::Texture>
}
impl RawMaps {
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn allocated_bytes(&self)->u64{
        self.sun.as_ref().map_or(0,|t|u64::from(t.width())*u64::from(t.height())*4)
            +self.close.as_ref().map_or(0,|t|u64::from(t.width())*u64::from(t.height())*u64::from(t.depth_or_array_layers())*4)
            +self.lamps.as_ref().map_or(0,|ts|ts.iter().map(|t|u64::from(t.width())*u64::from(t.height())*8).sum::<u64>()+crate::street_lamps::lighting_reserve(ts[0].width()))
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn clear(&self,encoder:&mut wgpu::CommandEncoder){clear_maps(encoder,&self.sun,&self.lamps,&self.close);}

    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn new(device:&wgpu::Device,previous:Quality,q:Quality,close_allocated:bool,close_available:bool)->Result<Self>{
        Self::for_resources(device,Resources::active(previous),Resources::active(q),close_allocated,close_available)
    }
    fn for_resources(device:&wgpu::Device,previous:Resources,wanted:Resources,close_allocated:bool,close_available:bool)->Result<Self>{
        let q=wanted.quality;q.validate()?;
        let size=wanted.sun_size();
        let sun = (size != previous.sun_size()).then(|| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Source staged directional map"),
                size: wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        });
        let lamps = (wanted.lamp_size() != previous.lamp_size()).then(|| {
            std::array::from_fn(|i| {
                device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("Source staged low/high/open/near maps"),
                    size: wgpu::Extent3d {
                        width: wanted.lamp_extent(i)[0],
                        height: wanted.lamp_extent(i)[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: crate::street_lamps::levels(i,wanted.lamp_size()),
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: crate::street_lamps::map_usage(i),
                    view_formats: &[],
                })
            })
        });
        let close_texture=if close_allocated!=wanted.close(){Some(crate::source_scene::lamp_posed::Maps::prepare_texture_device(device,wanted.close(),close_available)?)}else{None};
        Ok(Self{#[cfg(not(target_arch="wasm32"))]previous:previous.quality,#[cfg(not(target_arch="wasm32"))]wanted:q,sun,lamps,close:close_texture})
    }
}

fn clear_maps(encoder:&mut wgpu::CommandEncoder,sun:&Option<wgpu::Texture>,lamps:&Option<[wgpu::Texture;4]>,close_texture:&Option<wgpu::Texture>){
        for t in sun.iter().chain(close_texture.iter()) {
            let view = t.create_view(&Default::default());
            let _p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Source staged sun clear"),
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
        }
        if let Some(ts) = &lamps {
            for t in ts {
                let view = t.create_view(&wgpu::TextureViewDescriptor {mip_level_count:Some(1),..Default::default()});
                let _p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Source staged lamps clear"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
            }
        }
}

struct MapBindings{bind:wgpu::BindGroup,shadow_bind:wgpu::BindGroup,tram_bind:Option<wgpu::BindGroup>,#[cfg(not(target_arch="wasm32"))]probe_bind:Option<wgpu::BindGroup>}
impl Renderer {
    fn bind_map_views(&self,sun:&Option<wgpu::Texture>,lamps:&Option<[wgpu::Texture;4]>,close_texture:&Option<wgpu::Texture>)->Result<MapBindings>{
        let a=self.shared_atmosphere.as_ref().context("current Source atmosphere absent")?;
        let sun_view = sun
            .as_ref()
            .unwrap_or(&a.sun_shadows.texture)
            .create_view(&Default::default());
        let fallback = a.sun_shadows.fallback.create_view(&Default::default());
        let close = close_texture.as_ref().unwrap_or(&a.lamps.close.texture).create_view(&Default::default());
        let build = || -> Result<_> {
            Ok((
                shadow_bind(
                    self,
                    &a.layout,
                    &a.uniform,
                    &a._textures[0],
                    &a._textures[1],
                    &a.lamps,
                    &a.sun_shadows,
                    lamps.as_ref().unwrap_or(&a.lamps.textures),
                    a._point_sampler.as_ref(),
                    &sun_view,
                    &close,None,None,false,
                )?,
                shadow_bind(
                    self,
                    &a.layout,
                    &a.uniform,
                    &a._textures[0],
                    &a._textures[1],
                    &a.lamps,
                    &a.sun_shadows,
                    lamps.as_ref().unwrap_or(&a.lamps.textures),
                    a._point_sampler.as_ref(),
                    &fallback,
                    &fallback,None,None,false,
                )?,
            ))
        };
        let (bind,shadow_group) = build()?;
        #[cfg(not(target_arch="wasm32"))]
        let probe_bind=self.car_probe.as_ref().map(|p|shadow_bind(self,&a.layout,&a.uniform,&a._textures[0],&a._textures[1],&a.lamps,&a.sun_shadows,lamps.as_ref().unwrap_or(&a.lamps.textures),a._point_sampler.as_ref(),&sun_view,&close,Some(&p.lamp),Some(&p.sun),false)).transpose();
        let tram_bind=a.tram_layout.as_ref().map(|layout|shadow_bind(self,layout,&a.uniform,&a._textures[0],&a._textures[1],&a.lamps,&a.sun_shadows,lamps.as_ref().unwrap_or(&a.lamps.textures),a._point_sampler.as_ref(),&sun_view,&close,None,None,true)).transpose();
        Ok(MapBindings{bind,shadow_bind:shadow_group,tram_bind:tram_bind?,#[cfg(not(target_arch="wasm32"))]probe_bind:probe_bind?})
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn finish_quality_maps(&self,raw:RawMaps)->Result<Prepared>{
        ensure!(self.shadow_quality==raw.previous,"Source maps changed during owned preparation");
        let a=self.shared_atmosphere.as_ref().context("current Source atmosphere absent")?;
        let b=self.bind_map_views(&raw.sun,&raw.lamps,&raw.close)?;
        let allocated_bytes=raw.allocated_bytes();
        Ok(Prepared{owner:self.lighting_owner.clone(),atmosphere:a.token.clone(),previous:raw.previous,wanted:raw.wanted,previous_inputs:self.shadow_inputs,wanted_inputs:self.shadow_inputs,sun:raw.sun,lamps:raw.lamps,close:raw.close,bind:b.bind,shadow_bind:b.shadow_bind,tram_bind:b.tram_bind,probe_bind:b.probe_bind,filter:None,allocated_bytes})
    }
}
