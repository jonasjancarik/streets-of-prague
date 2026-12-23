//! Cold immutable index buffers. Exact original parent links are the authority.
use super::*;
use crate::facade_route::{FacadeChunk, FacadeFamily};
pub struct Mask {
    pub shell: usize,
    pub indices: Vec<u32>,
}
pub fn masked_indices(
    source: &Arc<Source>,
    base: &[FacadeChunk],
    walls: &[u32],
) -> Result<Vec<Mask>> {
    ensure!(walls.len() <= MAX_SOURCE_WALLS, "Source high-interest wall cap");
    let shell = base
        .iter()
        .filter(|c| matches!(c.family,FacadeFamily::Shell|FacadeFamily::OsmBuilding))
        .collect::<Vec<_>>();
    let mut out = Vec::new();
    out.try_reserve_exact(shell.len())?;
    let mut selected = Vec::new();
    selected.try_reserve_exact(walls.len())?;
    for &id in walls {
        ensure!(!selected.contains(&id), "duplicate close wall publication");
        selected.push(id);
        let w = source
            .walls
            .iter()
            .find(|w| w.id == id)
            .context("close original group absent")?;
        ensure!(
            !w.links.is_empty(),
            "close exact coarse-parent links absent"
        );
        for link in &w.links {
            let chunk = shell
                .get(link.chunk)
                .context("close source chunk changed")?;
            ensure!(
                link.first.is_multiple_of(3)
                    && link.count.is_multiple_of(3)
                    && link.count > 0
                    && link.first + link.count <= chunk.geometry.indices.len(),
                "close exact parent index range"
            );
        }
    }
    let bytes = shell
        .iter()
        .map(|c| c.geometry.indices.len() * 4)
        .sum::<usize>();
    ensure!(
        bytes <= 8 * 1024 * 1024,
        "close static index preparation bound"
    );
    for (i, c) in shell.iter().enumerate() {
        let mut indices = Vec::new();
        indices.try_reserve_exact(c.geometry.indices.len())?;
        indices.extend_from_slice(&c.geometry.indices);
        for &id in walls {
            let w = source.walls.iter().find(|w| w.id == id).unwrap();
            for link in w.links.iter().filter(|l| l.chunk == i) {
                for t in indices[link.first..link.first + link.count]
                    .as_chunks_mut::<3>()
                    .0
                {
                    *t = [t[0]; 3];
                }
            }
        }
        out.push(Mask { shell: i, indices });
    }
    Ok(out)
}
