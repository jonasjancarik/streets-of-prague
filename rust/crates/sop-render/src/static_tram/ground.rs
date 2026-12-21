//! The ground railway builder emits one part per line per material. Share
//! streams within a single ticket and material, keeping each original culling
//! bound and upload ordinal. Other tram families retain their existing paths.
use super::{GpuPart, Kind, Prepared, Ticket};
use anyhow::{Context, Result, ensure};
use sop_world::static_tram::{Part, Vertex};
use std::sync::Arc;

const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_VERTICES: usize = u16::MAX as usize + 1;

fn eligible(p: &Part) -> bool {
    matches!(p.kind, Kind::GroundBed | Kind::GroundTies | Kind::GroundHead)
        && p.level == 0
        && !p.top_only
        && p.hold.is_none()
        && p.charles_setts == 0
}

struct Run<'a> {
    parts: &'a [Part],
    vertex_bytes: usize,
    bytes: usize,
}

fn prefix(parts: &[Part], limit: usize) -> Result<Run<'_>> {
    let mut count = 0;
    let mut vertices = 0;
    let mut bytes = 0;
    for p in parts.iter().take(128) {
        if !eligible(p)
            || p.kind != parts[0].kind
            || p.order != parts[0].order
            || p.vertices.len() > MAX_VERTICES - vertices
            || p.bytes() > limit - bytes
        {
            break;
        }
        // Robust buffer access must still be confined to this part after
        // widening its vertex binding. Never join partial triangles.
        ensure!(
            !p.indices.is_empty()
                && p.indices.len().is_multiple_of(3)
                && p.indices.iter().all(|&i| usize::from(i) < p.vertices.len()),
            "ground railway local indices"
        );
        vertices += p.vertices.len();
        bytes += p.bytes();
        count += 1;
    }
    Ok(Run {
        parts: &parts[..count],
        vertex_bytes: vertices * size_of::<Vertex>(),
        bytes,
    })
}

// Keep local triangle order and pack the original Uint16 indices contiguously.
// All alignment padding is retained at the end, outside every draw range.
fn write_indices(parts: &[Part], mut write: impl FnMut(&[u16])) {
    let mut base = 0usize;
    let mut scratch = [0u16; 256];
    for part in parts {
        for src in part.indices.chunks(scratch.len()) {
            let dst = &mut scratch[..src.len()];
            for (to, &index) in dst.iter_mut().zip(src) {
                // prefix checked the local domain and the 65,536 vertex bound.
                *to = (base + usize::from(index)) as u16;
            }
            write(dst);
        }
        base += part.vertices.len();
    }
}

impl crate::Renderer {
    pub fn upload_static_tram_batch(
        &mut self,
        ticket: Ticket,
        bank: &Prepared,
        world: &Arc<sop_world::bounded::World>,
        at: usize,
        budget: &mut usize,
    ) -> Result<usize> {
        let first = bank.upload_part(at)?;
        let bytes = if eligible(first) {
            first.bytes()
        } else {
            bank.upload_part_bytes(at)?
        };
        ensure!(bytes <= MAX_BYTES, "static tram upload exceeds frame bound");
        if bytes > *budget {
            return Ok(0);
        }
        if eligible(first) {
            // The public upload ordinal skips projected overlays. Start at its
            // actual source part and stop before any non-ground entry.
            let start = bank.parts.iter().position(|p| std::ptr::eq(p, first))
                .context("ground railway upload ordinal")?;
            let limit = MAX_BYTES.min(*budget).min(self.device.limits().max_buffer_size as usize);
            let run = prefix(&bank.parts[start..], limit)?;
            if run.parts.len() > 1 {
                self.check_tram_upload(ticket, bank, world, at)?;
                self.stage_ground_rails(ticket, &run)?;
                *budget -= run.bytes;
                return Ok(run.parts.len());
            }
        }
        self.upload_static_tram_part(ticket, bank, world, at)?;
        *budget -= bytes;
        Ok(1)
    }

    fn stage_ground_rails(&mut self, ticket: Ticket, run: &Run<'_>) -> Result<()> {
        self.poll_device_loss()?;
        let vertices = crate::buffer_upload::create_filled(
            &self.device,
            "ground railway positions",
            run.vertex_bytes,
            wgpu::BufferUsages::VERTEX,
            |dst| {
                let mut start = 0;
                for part in run.parts {
                    let src = bytemuck::cast_slice(&part.vertices);
                    dst.slice(start..start + src.len()).copy_from_slice(src);
                    start += src.len();
                }
                Ok(())
            },
        )?;
        self.device_loss.check_owner(&self.lighting_owner)?;
        let indices = crate::buffer_upload::create_filled(
            &self.device,
            "ground railway indices",
            run.bytes - run.vertex_bytes,
            wgpu::BufferUsages::INDEX,
            |dst| {
                let mut start = 0;
                write_indices(run.parts, |src| {
                    let src = bytemuck::cast_slice(src);
                    dst.slice(start..start + src.len()).copy_from_slice(src);
                    start += src.len();
                });
                Ok(())
            },
        )?;
        self.poll_device_loss()?;
        // No page mutation until both buffers are complete. expect_tile_static_tram
        // reserved the whole ordinal vector under PAGE_PART_ALLOWANCE.
        let page = self.pages.get_mut(&ticket).context("ground railway retired page")?;
        ensure!(
            page.trams.capacity() - page.trams.len() >= run.parts.len(),
            "ground railway page reservation"
        );
        let mut first_index = 0;
        for part in run.parts {
            let count = part.indices.len() as u32;
            page.trams.push(GpuPart {
                vertices: vertices.clone(),
                indices: indices.clone(),
                index_format: wgpu::IndexFormat::Uint16,
                first_index,
                count,
                bounds: part.bounds,
                kind: part.kind,
                level: 0,
                hold: None,
                top_only: false,
                charles_setts: 0,
            });
            first_index += count;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(n: usize) -> Part {
        Part {
            vertices: vec![Vertex { position: [-0., 1., 2.], coordinate: 0. }; n],
            indices: vec![2, 0, 1],
            hold: None,
            bounds: [[-1.; 3], [1.; 3]],
            kind: Kind::GroundTies,
            charles_setts: 0,
            level: 0,
            order: -930,
            top_only: false,
        }
    }

    #[test]
    fn exact_byte_limit_preserves_padding_and_local_triangle_order() -> Result<()> {
        let mut rails = [part(3), part(4), part(3)];
        rails[1].indices = vec![3, 0, 2];
        let exact = rails[0].bytes() + rails[1].bytes();
        assert_eq!(prefix(&rails, exact - 1)?.parts.len(), 1);
        let run = prefix(&rails, exact)?;
        assert_eq!(run.parts.len(), 2);
        assert_eq!(run.bytes, exact);
        assert_eq!(run.vertex_bytes, 7 * 16);
        assert_eq!(run.bytes - run.vertex_bytes, 16);
        let mut packed = Vec::new();
        write_indices(run.parts, |src| packed.extend_from_slice(src));
        assert_eq!(packed, [2, 0, 1, 6, 3, 5]);
        rails[0].indices[0] = 3;
        assert!(prefix(&rails, exact).is_err());
        Ok(())
    }

    #[test]
    fn u16_ceiling_material_and_deck_boundaries_split_runs() -> Result<()> {
        let mut rails = [part(MAX_VERTICES - 3), part(3), part(3)];
        let run = prefix(&rails, MAX_BYTES)?;
        assert_eq!(run.parts.len(), 2);
        let mut packed = Vec::new();
        write_indices(run.parts, |src| packed.extend_from_slice(src));
        assert_eq!(packed[3], u16::MAX);
        rails[1].kind = Kind::GroundHead;
        assert_eq!(prefix(&rails, MAX_BYTES)?.parts.len(), 1);
        rails[1].kind = Kind::GroundTies;
        rails[1].level = 1;
        assert_eq!(prefix(&rails, MAX_BYTES)?.parts.len(), 1);
        rails[1].level = 0;
        rails[1].hold = Some(vec![[0.; 3]; 3]);
        assert_eq!(prefix(&rails, MAX_BYTES)?.parts.len(), 1);
        Ok(())
    }
}
