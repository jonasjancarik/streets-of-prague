//! Ground-cohort projection uploads retain only weak CPU geometry ownership.
use super::*;
use sop_world::facade_shade::RasterProjection as Geometry;
use std::sync::Weak;
pub struct Upload {
    owner: Weak<()>,
    ticket: Ticket,
    kind: Kind,
    geometry: Weak<Geometry>,
    bytes: usize,
}
impl Upload {
    pub fn ticket(&self) -> Ticket {
        self.ticket
    }
    pub fn bytes(&self) -> usize {
        self.bytes
    }
}
pub(crate) struct Overlay {
    pub ticket: Ticket,
    pub geometry: Weak<Geometry>,
    pub kind: Kind,
    // Pages share one vertex allocation; ordered index buffers retain every fan.
    pub parts: Vec<GpuPart>,
    pub(super) projection: Option<super::projection::Gpu>,
    pub bounds: Option<[[f32;3];2]>,
}
impl Overlay {
    fn bytes(&self) -> usize {
        self.projection.as_ref().map_or(0,super::projection::Gpu::bytes) + self.parts.first().map_or(0, |p| p.vertices.size() as usize)
            + self.parts.iter().map(|p| p.indices.size() as usize).sum::<usize>()
    }
}
impl crate::Renderer {
    pub fn static_tram_page_ready(&self, ticket: Ticket) -> bool {
        self.pages
            .get(&ticket)
            .is_some_and(|p| p.ready && p.tram_source)
    }
    pub fn can_install_static_tram_overlay(
        &self,
        ticket: Ticket,
        kind: Kind,
        geometry: &Arc<Geometry>,
    ) -> Result<usize> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        self.static_tram
            .as_ref()
            .context("tram actual picture kit absent")?
            .check(self)?;
        ensure!(
            matches!(kind, Kind::Rail | Kind::Trambed),
            "tram projection kind"
        );
        let plan = super::projection::Plan::new(geometry)?;
        ensure!(
            self.pages
                .get(&ticket)
                .is_some_and(|p| p.ready && p.tram_source),
            "tram projection primary Page unavailable"
        );
        ensure!(
            !self
                .static_tram
                .as_ref()
                .unwrap()
                .overlays
                .iter()
                .any(|o| o.ticket == ticket
                    && o.kind == kind
                    && o.geometry.strong_count() > 0),
            "tram projection already installed"
        );
        Ok(plan.bytes)
    }
    pub fn install_static_tram_overlay(
        &mut self,
        ticket: Ticket,
        kind: Kind,
        geometry: &Arc<Geometry>,
    ) -> Result<Upload> {
        let bytes = self.can_install_static_tram_overlay(ticket, kind, geometry)?;
        let complete_plan=super::projection::Plan::new(geometry)?;
        let patch=&geometry.patches;
        let plan=crate::projection_pages::Plan::new(patch.vertices().len(),patch.indices()).map_err(anyhow::Error::msg)?;
        let mut parts=Vec::new();parts.try_reserve_exact(plan.len())?;
        if plan.len()>0 {
            let vertices=crate::buffer_upload::create(&self.device,"tram exact certified seam vertices",bytemuck::cast_slice(patch.vertices()),wgpu::BufferUsages::VERTEX)?;
            let bounds=patch.bounds().context("tram exact seam bounds")?;
            for range in plan.ranges() {
                let indices=crate::buffer_upload::create(&self.device,"tram exact certified seam index page",bytemuck::cast_slice(&patch.indices()[range.clone()]),wgpu::BufferUsages::INDEX)?;
                parts.push(GpuPart{hold:None,top_only:false,vertices:vertices.clone(),indices,index_format:wgpu::IndexFormat::Uint32,first_index:0,count:range.len() as u32,charles_setts:0,bounds,kind,level:0});
            }
        }
        let projection=super::projection::upload(self,geometry,&complete_plan)?;
        ensure!(bytes==parts.first().map_or(0,|p|p.vertices.size() as usize)+parts.iter().map(|p|p.indices.size() as usize).sum::<usize>()+projection.as_ref().map_or(0,super::projection::Gpu::bytes),"tram actual complete upload invoice");
        self.poll_device_loss()?;
        let ready = self.static_tram.as_mut().unwrap();
        ready.overlays.retain(|p| p.geometry.strong_count() > 0);
        ensure!(ready.overlays.len() < 98, "tram bounded projected tiles");
        if ready.overlays.len() == ready.overlays.capacity() {
            ready.overlays.try_reserve_exact(1)?;
        }
        let weak = Arc::downgrade(geometry);
        ready.overlays.push(Overlay {
            ticket,
            geometry: weak.clone(),
            kind,
            parts,
            projection,
            bounds:complete_plan.bounds,
        });
        Ok(Upload {
            owner: Arc::downgrade(&ready.owner),
            ticket,
            kind,
            geometry: weak,
            bytes,
        })
    }
    pub fn owns_static_tram_upload(&self, upload: &Upload) -> bool {
        self.static_tram
            .as_ref()
            .is_some_and(|p| upload.owner.ptr_eq(&Arc::downgrade(&p.owner)))
    }
    pub fn forget_static_tram(&mut self, upload: &Upload) -> bool {
        let Some(ready) = self
            .static_tram
            .as_mut()
            .filter(|p| upload.owner.ptr_eq(&Arc::downgrade(&p.owner)))
        else {
            return false;
        };
        let Some(i) = ready.overlays.iter().position(|p| {
            p.ticket == upload.ticket
                && p.kind == upload.kind
                && p.geometry.ptr_eq(&upload.geometry)
        }) else {
            return false;
        };
        ready.overlays.remove(i);
        true
    }
    pub fn static_tram_overlay_bytes(&self) -> usize {
        self.static_tram.as_ref().map_or(0, |p| {
            p.overlays.iter().map(Overlay::bytes).sum()
        })
    }
    pub fn static_tram_cpu_bytes(&self) -> usize {
        self.static_tram.as_ref().map_or(0, |p| {
            std::mem::size_of::<Ready>()
                + p.overlays.capacity() * std::mem::size_of::<Overlay>()
                + p.overlays.iter().map(|o| o.parts.capacity() * std::mem::size_of::<GpuPart>()).sum::<usize>()
                + p.pipeline.capacity() * std::mem::size_of::<wgpu::RenderPipeline>()
        })
    }
}
