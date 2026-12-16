//! Patch the resident section in place. A reconstructed page starts at revision zero.
use super::{GpuPart, Prepared, Ticket};
use anyhow::{Context, Result, ensure};
use bytemuck::Zeroable;
use sop_world::mapped_fences::{Kind, Leaf, Skin, Vertex};

fn collapse<T: bytemuck::Pod>(
    queue: &wgpu::Queue,
    part: &GpuPart,
    [first, count]: [u32; 2],
    value: T,
) -> Result<()> {
    let end = u64::from(first) + u64::from(count);
    ensure!(
        end * size_of::<T>() as u64 <= part.bytes(),
        "hedge GPU patch extent"
    );
    let block = [value; 64];
    let mut at = u64::from(first);
    while at < end {
        let n = (end - at).min(64);
        queue.write_buffer(
            &part.vertices,
            at * size_of::<T>() as u64,
            bytemuck::cast_slice(&block[..n as usize]),
        );
        at += n;
    }
    Ok(())
}

impl crate::Renderer {
    pub fn sync_fallen_fences(&mut self, ticket: Ticket, bank: &Prepared) -> Result<()> {
        let count = bank.standing.count();
        if count == 0 {
            return Ok(());
        }
        let Some(page) = self
            .pages
            .get_mut(&ticket)
            .filter(|p| p.ready && p.fence_source)
        else {
            return Ok(());
        };
        ensure!(
            page.fence_identity == Some(bank.identity())
                && bank.is_live()
                && ticket.tile == bank.tile,
            "stale fence page"
        );
        let applied = page
            .fences
            .first()
            .context("missing fence page parts")?
            .applied;
        if applied == count {
            return Ok(());
        }
        ensure!(applied < count, "fence generation reversed");
        let base_parts = page.fences.iter().take_while(|p| p.kind < 5).count();
        let mut scratch = [Vertex::zeroed(); 432];
        for (i, s) in bank.sections().iter().enumerate() {
            let Some(side) = bank.standing.since(i, applied) else {
                continue;
            };
            let kind = s.source_kind()?;
            let start = s.first as usize;
            let vs = scratch
                .get_mut(..kind.vertices())
                .context("section vertex count")?;
            vs.copy_from_slice(
                bank.part(kind)
                    .get(start..start + kind.vertices())
                    .context("section vertex range")?,
            );
            s.lay(side, vs)?;
            let span = kind.chunk_vertices();
            let part = page
                .fences
                .iter_mut()
                .filter(|p| p.kind == kind as usize)
                .nth(start / span)
                .context("fence base absent")?;
            let start = start % span;
            ensure!(start + vs.len() <= part.count as usize, "fence GPU extent");
            for v in vs.iter() {
                for (j, p) in v.position.into_iter().enumerate() {
                    part.bounds[0][j] = part.bounds[0][j].min(p);
                    part.bounds[1][j] = part.bounds[1][j].max(p);
                }
            }
            self.queue.write_buffer(
                &part.vertices,
                (start * size_of::<Vertex>()) as u64,
                bytemuck::cast_slice(vs),
            );
            if kind == Kind::Hedge {
                let r = bank.sprays(i).context("hedge spray ownership")?;
                let at = base_parts + 2 * r.patch as usize;
                let [skin, leaves] = page.fences.get(at..at + 2).context("missing hedge parts")?
                else {
                    unreachable!()
                };
                ensure!(skin.kind == 6 && leaves.kind == 7, "hedge patch GPU parts");
                collapse(
                    &self.queue,
                    skin,
                    r.skin,
                    Skin {
                        position: [s.endpoints[0], s.ground, -s.endpoints[1]],
                        normal: [0., 1., 0.],
                        ..Skin::zeroed()
                    },
                )?;
                collapse(
                    &self.queue,
                    leaves,
                    r.leaves,
                    Leaf {
                        centre: [s.endpoints[0], s.ground, -s.endpoints[1]],
                        normal: [0., 1., 0.],
                        ..Leaf::zeroed()
                    },
                )?;
            }
        }
        page.fences[0].applied = count;
        Ok(())
    }
}
