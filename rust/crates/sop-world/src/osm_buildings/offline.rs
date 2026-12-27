//! Offline geometry adapters for the passage producer. Reuse the runtime
//! clipping planes and barycentric interpolation for surveyed IPR parents.
use super::{Work, passages::Section};
use crate::{
    HeightGrid, MapIndex, Mesh, TileMetadata,
    bounded::{Tile, TileSurfaces, World},
    levels,
    tin::Tin,
};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::sync::Arc;

pub struct Ground(World);
impl Ground {
    pub fn new(
        index: Arc<MapIndex>,
        raw: &[u8],
        id: [i32; 2],
        grid: HeightGrid,
        mut tin: Option<Tin>,
        levels: Option<&[u8]>,
    ) -> Result<Self> {
        let mut tile = TileMetadata::decode(raw, &index, id[0], id[1])?;
        let mut grids = levels
            .map(|b| {
                levels::decode(
                    b,
                    &index.terrain,
                    tile.structures.len(),
                    index.reference(),
                    [tile.r#box[0], tile.r#box[1]],
                )
            })
            .transpose()?
            .unwrap_or_default();
        if let Some(t) = &mut tin
            && let Some(s) = crate::terrain_fit::Survey::decode(raw)?
        {
            s.apply(t, &mut tile, &mut grids)?;
        }
        let walk = crate::bridge_walk::deck_for_tile(&tile)
            .map_err(|e| anyhow::anyhow!("deck landing: {e:?}"))?;
        let levels = grids
            .into_iter()
            .zip(&mut tile.structures)
            .map(|(grid, s)| {
                if let Some(ramp) = walk
                    .as_ref()
                    .and_then(|w| w.deck_ramp(s.level, &grid, index.reference()))
                    .or_else(|| crate::path_bridges::motol(&tile.path_bridges, s.level))
                {
                    s.ramps.push(ramp);
                }
                levels::Level::new(grid, s, tile.r#box)
            })
            .collect::<Result<_>>()?;
        let surfaces = TileSurfaces {
            tin,
            levels,
            ..Default::default()
        };
        Ok(Self(World::streamed_tile_with_surfaces(
            index,
            Tile {
                metadata: tile,
                grid,
            },
            Mesh::default(),
            0,
            0,
            surfaces,
        )?))
    }
    pub fn height(&self, x: f64, y: f64) -> f64 {
        self.0.capture_height(x, y)
    }
}
#[derive(Deserialize)]
#[serde(transparent)]
pub struct Opening(Section);
impl Opening {
    pub fn cut(sections: &[Self], tri: [[f64; 3]; 3]) -> Result<Option<Vec<[f64; 5]>>> {
        let mut work = Work {
            sections: &[],
            available: 16 << 20,
            held: 0,
            peak: 0,
            work: 0,
            max_work: 10_000_000,
            cancel: &|| false,
        };
        let original: Vec<_> = tri
            .iter()
            .enumerate()
            .map(|(i, &[x, y, z])| [x, y, z, f64::from(i == 1), f64::from(i == 2)])
            .collect();
        let mut pieces = vec![original.clone()];
        for s in sections {
            if tri.iter().all(|p| p[0] < s.0.min_x)
                || tri.iter().all(|p| p[0] > s.0.max_x)
                || tri.iter().all(|p| p[1] < s.0.min_y)
                || tri.iter().all(|p| p[1] > s.0.max_y)
            {
                continue;
            }
            let mut next = vec![];
            for poly in pieces {
                s.0.subtract(poly, &mut next, &mut work)?;
                ensure!(next.len() <= 16384, "too many passage fragments");
            }
            pieces = next;
            if pieces.is_empty() {
                break;
            }
        }
        if pieces.len() == 1 && pieces[0] == original {
            return Ok(None);
        }
        let mut out = vec![];
        for p in pieces {
            for i in 2..p.len() {
                out.extend([p[0], p[i - 1], p[i]]);
            }
        }
        Ok(Some(out))
    }
}
