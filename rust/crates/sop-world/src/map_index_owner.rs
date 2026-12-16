//! Actual immutable map-source allocations. Shared consumers charge this owner
//! once; tile/physics records must not hide a retained city-wide index pin.
use crate::MapIndex;
use anyhow::{Context, Result};
use std::mem::size_of;
impl MapIndex {
    pub fn retained_bytes(&self) -> Result<usize> {
        let mut bytes = size_of::<Self>();
        let mut add = |n: usize| -> Result<()> {
            bytes = bytes
                .checked_add(n)
                .context("map index retained byte overflow")?;
            Ok(())
        };
        add(self.area.capacity())?;
        add(self.built.capacity())?;
        if let Some(trial) = &self.road_trial {
            add(trial.retained_bytes() + 2 * size_of::<usize>())?;
        }
        if let Some(grid) = &self.transmission {
            add(grid.retained_bytes() + 2 * size_of::<usize>())?;
        }
        if let Some(preview) = &self.bridge_preview {
            add(preview.retained_bytes() + 2 * size_of::<usize>())?;
        }
        if let Some(country)=&self.countryside{add(country.retained_bytes()?.checked_add(2*size_of::<usize>()).context("country shared owner header")?)?;}
        add(self.tiles.capacity() * size_of::<Vec<u32>>())?;
        for tile in &self.tiles {
            add(tile.capacity() * size_of::<u32>())?;
        }
        for keys in [
            self.terrain.structures.as_ref(),
            self.terrain.bare.as_ref(),
            self.tin.as_ref().map(|tin| &tin.tiles),
        ]
        .into_iter()
        .flatten()
        {
            add(keys.capacity() * size_of::<String>())?;
            for key in keys {
                add(key.capacity())?;
            }
        }
        Ok(bytes)
    }
}
