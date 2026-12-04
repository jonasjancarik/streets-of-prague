//! Physics residency demand is independent of render visibility and sleeping.
//! The host unions these required tiles before Cache::reconcile; merely keeping
//! an Arc after retirement would not keep its memory charged in the cache.
use sop_world::{
    MapIndex,
    streaming::{Demand, TileId},
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    ForeignMap,
    Invalid,
    Outside([f64; 2]),
    Limit,
}
#[derive(Clone, Copy)]
pub struct Footprint {
    /// Actual current/swept east/north support bounds, including sleeping bodies.
    pub bounds: [f64; 4],
}
pub struct Pins {
    map: Arc<MapIndex>,
    grid:[u32;2],
    available: Vec<u8>,
    tiles: Vec<TileId>,
    next: Vec<TileId>,
    limit: usize,
    bodies: usize,
}
impl Pins {
    pub fn new(map: Arc<MapIndex>, limit: usize, bodies: usize) -> Result<Self, Error> {
        if limit == 0 || limit > 64 || bodies == 0 || bodies > super::actors::contact_capacity::FOOTPRINTS {
            return Err(Error::Limit);
        }
        let grid=map.effective_grid();
        let count = (grid[0] as usize)
            .checked_mul(grid[1] as usize)
            .ok_or(Error::Limit)?;
        if count == 0 || count > 1_048_576 || !map.tile.is_finite() || map.tile <= 0. {
            return Err(Error::Limit);
        }
        let mut available = vec![0; count];
        for tile in map.tile_ids() {
            if tile.0 >= grid[0] || tile.1 >= grid[1] {
                return Err(Error::Invalid);
            }
            available[tile.1 as usize * grid[0] as usize + tile.0 as usize] = 1;
        }
        Ok(Self {
            grid,
            available,
            map,
            tiles: Vec::with_capacity(limit),
            next: Vec::with_capacity(limit),
            limit,
            bodies,
        })
    }
    /// Transactional: a refused new footprint retains the prior support pins.
    /// Do not filter input to awake or visible bodies.
    pub fn prepare(
        &mut self,
        map: &Arc<MapIndex>,
        bodies: impl IntoIterator<Item = Footprint>,
    ) -> Result<(), Error> {
        if !Arc::ptr_eq(map, &self.map) {
            return Err(Error::ForeignMap);
        }
        self.next.clear();
        for (
            n,
            Footprint {
                bounds: [x0, y0, x1, y1],
            },
        ) in bodies.into_iter().enumerate()
        {
            if n >= self.bodies {
                return Err(Error::Limit);
            }
            if ![x0, y0, x1, y1].into_iter().all(f64::is_finite) || x0 > x1 || y0 > y1 {
                return Err(Error::Invalid);
            }
            let a = self.at([x0, y0]).ok_or(Error::Outside([x0, y0]))?;
            let b = self.at([x1, y1]).ok_or(Error::Outside([x1, y1]))?;
            let count = u64::from(b.0 - a.0 + 1) * u64::from(b.1 - a.1 + 1);
            if count > self.limit as u64 {
                return Err(Error::Limit);
            }
            for j in a.1..=b.1 {
                for i in a.0..=b.0 {
                    let id = TileId(i, j);
                    let p = [
                        (f64::from(i) + 0.5) * self.map.tile - self.map.origin[0],
                        (f64::from(j) + 0.5) * self.map.tile - self.map.origin[1],
                    ];
                    if self.at(p) != Some(id) {
                        return Err(Error::Outside(p));
                    }
                    if !self.next.contains(&id) {
                        if self.next.len() == self.limit {
                            return Err(Error::Limit);
                        }
                        self.next.push(id);
                    }
                }
            }
        }
        self.next.sort_unstable();
        std::mem::swap(&mut self.tiles, &mut self.next);
        Ok(())
    }
    pub fn demands(&self) -> impl Iterator<Item = Demand> + '_ {
        self.tiles.iter().map(|&tile| Demand {
            tile,
            required: true,
            priority: 0,
        })
    }
    pub fn requires(&self, tile: TileId) -> bool {
        self.tiles.binary_search(&tile).is_ok()
    }
    pub fn owned_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.available.capacity()
            + (self.tiles.capacity() + self.next.capacity()) * std::mem::size_of::<TileId>()
    }
    pub(super) fn at(&self, p: [f64; 2]) -> Option<TileId> {
        if p.iter().any(|v| !v.is_finite())
            || (0..2).any(|a| {
                p[a] < -self.map.origin[a] || p[a] >= self.map.countryside.as_ref().map_or(self.map.size,|c|c.size())[a] - self.map.origin[a]
            })
        {
            return None;
        }
        let i = ((p[0] + self.map.origin[0]) / self.map.tile).floor() as u32;
        let j = ((p[1] + self.map.origin[1]) / self.map.tile).floor() as u32;
        let bounds=self.map.tile_bounds(TileId(i,j))?;
        (i < self.grid[0]
            && j < self.grid[1]
            && (0..2).all(|a|p[a]>=bounds[a]&&p[a]<bounds[a+2])
            && self.available[j as usize * self.grid[0] as usize + i as usize] != 0)
            .then_some(TileId(i, j))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn map() -> Arc<MapIndex> {
        Arc::new(MapIndex::decode(br#"{"format":2,"area":"physics-pin-fixture","built":"primitive","size":[750,250],"origin":[0,0],"tile":250,"cols":3,"rows":1,"tiles":[[0,0,0],[1,0,0],[2,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap())
    }
    #[test]
    fn sleeping_footprints_keep_support_required_and_refusal_is_atomic() {
        let map = map();
        let mut pins = Pins::new(map.clone(), 2, 2).unwrap();
        // The second footprint belongs to a sleeping body outside current view.
        pins.prepare(
            &map,
            [
                Footprint {
                    bounds: [10., 10., 11., 11.],
                },
                Footprint {
                    bounds: [510., 10., 511., 11.],
                },
            ],
        )
        .unwrap();
        assert!(pins.requires(TileId(2, 0)));
        assert!(pins.demands().all(|d| d.required));
        let prior = pins.demands().map(|d| d.tile).collect::<Vec<_>>();
        assert_eq!(
            pins.prepare(
                &map,
                [Footprint {
                    bounds: [0., 0., 749., 1.]
                }]
            ),
            Err(Error::Limit)
        );
        assert_eq!(pins.demands().map(|d| d.tile).collect::<Vec<_>>(), prior);
        assert_eq!(pins.prepare(&self::map(), []), Err(Error::ForeignMap));
        assert!(matches!(
            pins.prepare(
                &map,
                [Footprint {
                    bounds: [-1., 0., 0., 1.]
                }]
            ),
            Err(Error::Outside(_))
        ));
        assert!(pins.requires(TileId(2, 0)));
    }
}
