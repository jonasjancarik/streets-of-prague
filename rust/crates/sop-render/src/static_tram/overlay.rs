//! Ground-cohort projection uploads retain only weak CPU geometry ownership.
use super::*;
use sop_world::facade_shade::Retained as Geometry;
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
}
impl Overlay {
    fn bytes(&self) -> usize {
        self.parts.first().map_or(0, |p| p.vertices.size() as usize)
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
        let plan = crate::projection_pages::Plan::retained(geometry)
            .map_err(anyhow::Error::msg)?;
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
        let bounds = geometry
            .bounds()
            .context("tram projection has no real coverage")?;
        let vertices = crate::buffer_upload::create_filled(
            &self.device,
            "tram actual visible-ground projection16",
            geometry.vertex_count() * 16,
            wgpu::BufferUsages::VERTEX,
            |bytes| geometry.vertex_words(|i, word| bytes.slice(i * 4..i * 4 + 4).copy_from_slice(&word.to_ne_bytes())).map_err(|e| e.to_string()),
        )?;
        let plan = crate::projection_pages::Plan::retained(geometry)
            .map_err(anyhow::Error::msg)?;
        let mut parts = Vec::new();
        parts.try_reserve_exact(plan.len())?;
        for (page, range) in plan.ranges().enumerate() {
            ensure!(geometry.index_range(page).map_err(anyhow::Error::msg)? == range, "projection page range");
            let indices = crate::buffer_upload::create_filled(
                &self.device,
                "tram actual projected index page",
                range.len() * 4,
                wgpu::BufferUsages::INDEX,
                |bytes| geometry.index_words(page, |i, word| bytes.slice(i * 4..i * 4 + 4).copy_from_slice(&word.to_ne_bytes())).map_err(|e| e.to_string()),
            )?;
            parts.push(GpuPart {
                hold: None,
                top_only: false,
                vertices: vertices.clone(),
                indices,
                index_format: wgpu::IndexFormat::Uint32,
                count: u32::try_from(range.len())?,
                charles_setts: 0,
                bounds,
                kind,
                level: 0,
            });
        }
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
