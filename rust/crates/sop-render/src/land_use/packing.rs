//! Native ordered land streams. Pack a prefix of one ticket directly into
//! its final mapped vertices and indices. Parts retain individual bounds,
//! visibility, layer and ordinal even when several layers share the buffers.
use super::GpuPart;
use anyhow::{Context, Result, ensure};
use sop_world::{
    land_use::{Part, Prepared, Vertex},
    models::landmarks::upload_budget::FRAME_BYTES,
    streaming::Ticket,
};

struct Run<'a> {
    parts: &'a [Part],
    vertex_bytes: usize,
    bytes: usize,
}

fn prefix(parts: &[Part], budget: usize, max_buffer: u64) -> Result<Run<'_>> {
    let limit = budget.min(FRAME_BYTES);
    let mut count = 0;
    let mut vertex_bytes = 0;
    let mut bytes = 0;
    for part in parts.iter().take(128) {
        let size = part.gpu_bytes();
        ensure!(size <= FRAME_BYTES, "land part exceeds frame bound");
        if size > limit - bytes {
            break;
        }
        let v = part.vertices.len() * size_of::<Vertex>();
        let next_vertices = vertex_bytes + v;
        let next_indices = bytes + size - next_vertices;
        if next_vertices as u64 > max_buffer || next_indices as u64 > max_buffer {
            ensure!(count > 0, "land part exceeds device buffer limit");
            break;
        }
        // Validate against the original local vertex domain before widening
        // the binding. No partial primitives may join the following part.
        crate::Renderer::validate_land_part(part)?;
        ensure!(
            !part.indices.is_empty() && part.indices.len().is_multiple_of(3),
            "land triangle list"
        );
        vertex_bytes = next_vertices;
        bytes += size;
        count += 1;
    }
    Ok(Run { parts: &parts[..count], vertex_bytes, bytes })
}

fn write_indices(parts: &[Part], mut write: impl FnMut(&[u32])) {
    let mut base = 0u32;
    let mut scratch = [0u32; 256];
    for part in parts {
        if base == 0 {
            write(&part.indices);
        } else {
            for src in part.indices.chunks(scratch.len()) {
                let dst = &mut scratch[..src.len()];
                for (to, &index) in dst.iter_mut().zip(src) {
                    // The upload is at most 4 MiB and every index is local.
                    *to = base + index;
                }
                write(dst);
            }
        }
        base += part.vertices.len() as u32;
    }
}

impl crate::Renderer {
    pub fn upload_land_use_batch(
        &mut self,
        ticket: Ticket,
        bank: &Prepared,
        at: usize,
        budget: &mut usize,
    ) -> Result<usize> {
        self.check_land_upload(ticket, bank, at)?;
        ensure!(at < bank.parts.len(), "land upload cursor");
        let run = prefix(&bank.parts[at..], *budget, self.device.limits().max_buffer_size)?;
        if run.parts.is_empty() {
            return Ok(0);
        }
        self.poll_device_loss()?;
        let vertices = crate::buffer_upload::create_filled(
            &self.device,
            "ordered land vertices",
            run.vertex_bytes,
            wgpu::BufferUsages::VERTEX,
            |dst| {
                let mut start = 0;
                for part in run.parts {
                    let bytes = bytemuck::cast_slice(&part.vertices);
                    dst.slice(start..start + bytes.len()).copy_from_slice(bytes);
                    start += bytes.len();
                }
                Ok(())
            },
        )?;
        self.device_loss.check_owner(&self.lighting_owner)?;
        let indices = crate::buffer_upload::create_filled(
            &self.device,
            "ordered land indices",
            run.bytes - run.vertex_bytes,
            wgpu::BufferUsages::INDEX,
            |dst| {
                let mut start = 0;
                write_indices(run.parts, |src| {
                    let bytes = bytemuck::cast_slice(src);
                    dst.slice(start..start + bytes.len()).copy_from_slice(bytes);
                    start += bytes.len();
                });
                Ok(())
            },
        )?;
        self.poll_device_loss()?;
        // The entire ordinal vector was reserved in expect_tile_land_use.
        // Leave the page and frame budget untouched on any failure above.
        let page = self.pages.get_mut(&ticket).context("land page retired")?;
        let mut first_index = 0;
        for part in run.parts {
            let count = part.indices.len() as u32;
            page.land.push(GpuPart {
                vertices: vertices.clone(),
                indices: indices.clone(),
                first_index,
                count,
                turns: super::part_turns(part),
                bounds: part.bounds,
                layer: part.layer,
                visibility: part.visibility,
            });
            first_index += count;
        }
        *budget -= run.bytes;
        Ok(run.parts.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::land_use::TUNNEL_DEPTH;

    fn triangle(layer: u16) -> Part {
        Part {
            vertices: [-0., 1., 2.].map(|x| Vertex { position: [x, 0., 1.], lay: x }).to_vec(),
            indices: vec![2, 0, 1],
            layer,
            bounds: [[0.; 3], [2.; 3]],
            visibility: sop_world::Visibility {
                above_only: layer == TUNNEL_DEPTH,
                ..Default::default()
            },
        }
    }

    #[test]
    fn exact_budget_preserves_local_indices_layer_order_and_tunnel_tail() -> Result<()> {
        let parts = [triangle(1), triangle(1), triangle(3), triangle(TUNNEL_DEPTH)];
        let bytes = parts[0].gpu_bytes();
        assert_eq!(prefix(&parts, bytes - 1, u64::MAX)?.parts.len(), 0);
        assert_eq!(prefix(&parts, 2 * bytes - 1, u64::MAX)?.parts.len(), 1);
        assert_eq!(prefix(&parts, 2 * bytes, u64::MAX)?.parts.len(), 2);
        assert_eq!(prefix(&parts, 4 * bytes, 95)?.parts.len(), 1);
        assert_eq!(prefix(&parts, 4 * bytes, 96)?.parts.len(), 2);
        let run = prefix(&parts, 4 * bytes, u64::MAX)?;
        assert_eq!(run.bytes, 4 * bytes);
        assert_eq!(run.vertex_bytes, 4 * 3 * 16);
        let mut indices = Vec::new();
        write_indices(run.parts, |chunk| indices.extend_from_slice(chunk));
        assert_eq!(indices, [2, 0, 1, 5, 3, 4, 8, 6, 7, 11, 9, 10]);
        assert_eq!(run.parts[3].layer, TUNNEL_DEPTH);
        assert_eq!(run.bytes, run.vertex_bytes + indices.len() * 4);
        Ok(())
    }

    #[test]
    fn rejects_foreign_indices_nonfinite_vertices_and_invalid_depth() {
        let mut parts = [triangle(0), triangle(TUNNEL_DEPTH)];
        parts[0].indices[1] = 3;
        assert!(prefix(&parts, FRAME_BYTES, u64::MAX).is_err());
        parts[0] = triangle(0);
        parts[1].vertices[1].lay = f32::NAN;
        assert!(prefix(&parts, FRAME_BYTES, u64::MAX).is_err());
        parts[1] = triangle(TUNNEL_DEPTH);
        parts[1].visibility.above_only = false;
        assert!(prefix(&parts, FRAME_BYTES, u64::MAX).is_err());
    }

    #[test]
    fn visible_ranges_split_at_culls_and_new_uploads() {
        let rows = [false, true, true, false, true, true, false, true, true];
        let indices: Vec<_> = (0..rows.len()).collect();
        let mut parts = indices.iter().peekable();
        let mut visits = [0; 9];
        let mut draws = Vec::new();
        while let Some((&start, &end)) = super::super::visible_run(
            &mut parts,
            |&i| {
                visits[i] += 1;
                rows[i]
            },
            |_, &next| next != 5,
        ) {
            draws.push(start..end + 1);
        }
        assert_eq!(draws, [1..3, 4..5, 5..6, 7..9]);
        assert_eq!(visits, [1; 9]);
    }
}
