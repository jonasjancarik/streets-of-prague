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
    available: Vec<u8>,
    tiles: Vec<TileId>,
    next: Vec<TileId>,
    limit: usize,
    bodies: usize,
}
impl Pins {
    pub fn new(map: Arc<MapIndex>, limit: usize, bodies: usize) -> Result<Self, Error> {
        if limit == 0 || limit > 64 || bodies == 0 || bodies > super::NATIVE_R2_PROP_CAPACITY + 5 + super::actors::PROXY_CAPACITY {
            return Err(Error::Limit);
        }
        // Keep only the actual built city's dense membership. Countryside
        // membership is authenticated by the SAME map owner, never an eager
        // allocation of its full geographical extent.
        let count = (map.cols as usize)
            .checked_mul(map.rows as usize)
            .ok_or(Error::Limit)?;
        if (count == 0 && !(map.is_source_anywhere()&&map.countryside.as_ref().is_some_and(|c|c.dynamic_source().is_some()))) || count > 1_048_576 || !map.tile.is_finite() || map.tile <= 0. {
            return Err(Error::Limit);
        }
        let mut available = vec![0; count];
        for tile in &map.tiles {
            if tile.len()<2||tile[0] >= map.cols || tile[1] >= map.rows {
                return Err(Error::Invalid);
            }
            available[tile[1] as usize * map.cols as usize + tile[0] as usize] = 1;
        }
        Ok(Self {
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
            let count = a.cells_through(b).ok_or(Error::Limit)?;
            if count > self.limit as u64 {
                return Err(Error::Limit);
            }
            for j in a.1..=b.1 {
                for i in a.0..=b.0 {
                    let id = TileId(i, j);
                    let p = self.tile_interior(id).ok_or(Error::Outside([x0, y0]))?;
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
        self.tiles.iter().map(|&tile| Demand { cpu_required: false, gpu_requested: true,
            tile,
            required: true,
            priority: 0,
        })
    }
    pub fn requires(&self, tile: TileId) -> bool {
        self.tiles.binary_search(&tile).is_ok()
    }
    pub(super) fn body_capacity(&self)->usize{self.bodies}
    pub fn owned_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.available.capacity()
            + (self.tiles.capacity() + self.next.capacity()) * std::mem::size_of::<TileId>()
    }
    // The final surveyed strip can end before the nominal tile midpoint.
    // Membership is still authenticated by at() against the actual map.
    pub(super) fn tile_interior(&self, id: TileId) -> Option<[f64; 2]> {
        let [x, y, u, v] = self.map.tile_bounds(id)?;
        Some([(x + u) * 0.5, (y + v) * 0.5])
    }
    pub(super) fn at(&self, p: [f64; 2]) -> Option<TileId> {
        if p.iter().any(|v| !v.is_finite()) {
            return None;
        }
        let grid=std::array::from_fn::<_,2,_>(|a|((p[a]+self.map.origin[a])/self.map.tile).floor());
        if grid.iter().any(|v|*v<f64::from(i32::MIN)||*v>f64::from(i32::MAX)){return None;}
        let [i,j]=grid.map(|v|v as i32);let id=TileId(i,j);let bounds=self.map.tile_bounds(id)?;
        let city=i>=0&&j>=0&&i64::from(i)<i64::from(self.map.cols)&&i64::from(j)<i64::from(self.map.rows)
            &&self.available[j as usize*self.map.cols as usize+i as usize]!=0;
        ((city||self.map.countryside.as_ref().is_some_and(|c|c.contains_tile(id)))
            && (0..2).all(|a|p[a]>=bounds[a]&&p[a]<bounds[a+2]))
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
    fn narrow_survey_strip_retains_only_actual_support() {
        let map = Arc::new(MapIndex::decode(br#"{"format":2,"area":"physics-pin-fixture","built":"primitive","size":[280,250],"origin":[0,0],"tile":250,"cols":2,"rows":1,"tiles":[[0,0,0],[1,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap());
        let mut pins = Pins::new(map.clone(), 2, 2).unwrap();
        pins.prepare(&map, [Footprint { bounds: [248., 20., 266., 38.] }]).unwrap();
        assert!(pins.requires(TileId(1, 0)));
        assert!(matches!(pins.prepare(&map, [Footprint { bounds: [266., 20., 280., 38.] }]), Err(Error::Outside(_))));
        assert!(pins.requires(TileId(0, 0)));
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
    #[test]
    #[ignore="requires SOP_COUNTRY_DATA/CACHE genuine signed Source corridor"]
    fn actual_signed_country_sleeping_support_is_sparse_and_cancel_safe() {
        let data=std::path::PathBuf::from(std::env::var_os("SOP_COUNTRY_DATA").unwrap());
        let cache=std::path::PathBuf::from(std::env::var_os("SOP_COUNTRY_CACHE").unwrap());
        let raw=std::fs::read(data.join("index.json")).unwrap();let mut map=MapIndex::decode(&raw).unwrap();
        let extent=sop_world::countryside::Extent::prepare(&std::fs::read(cache.join("manifest.json")).unwrap(),&raw,&map).unwrap();
        let negative=extent.recipe().records.iter().find(|t|t.tile[0]<0).unwrap().clone();map.countryside=Some(Arc::new(extent));
        let map=Arc::new(map);let mut pins=Pins::new(map.clone(),4,2).unwrap();
        assert_eq!(pins.available.len(),map.cols as usize*map.rows as usize);
        let b=negative.r#box;let p=[(b[0]+b[2])*0.5,(b[1]+b[3])*0.5];let id=TileId(negative.tile[0],negative.tile[1]);
        pins.prepare(&map,[Footprint{bounds:[p[0],p[1],p[0]+1.,p[1]+1.]}]).unwrap();assert!(pins.requires(id));
        let bytes=pins.owned_bytes();let prior=pins.demands().map(|d|d.tile).collect::<Vec<_>>();
        assert!(pins.prepare(&map,[Footprint{bounds:[-1e9,-1e9,-1e9+1.,-1e9+1.]}]).is_err());
        assert_eq!(pins.demands().map(|d|d.tile).collect::<Vec<_>>(),prior);assert_eq!(pins.owned_bytes(),bytes);
        assert_eq!(pins.prepare(&Arc::new((*map).clone()),[]),Err(Error::ForeignMap));
        pins.prepare(&map,[]).unwrap();assert!(!pins.requires(id));
    }

}
