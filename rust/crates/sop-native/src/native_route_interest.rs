//! Bounded metadata interest, separate from collision/render/movement readiness.
//! One immutable Coverage per planner lifetime; replace the planner with the map.
use sop_world::streaming::{Coverage, NearbyTiles, TileId};
use std::mem::size_of;

pub const MAX_TILES: usize = 128;
pub const MAX_SAMPLES: usize = 1_025;
pub const SAMPLE_SPACING: f64 = 125.;
pub const RADIUS: f64 = 500.;

#[derive(Clone, Copy, Debug)]
pub struct Interest {
    pub epoch: u64,
    pub from: [f64; 2],
    pub goal: [f64; 2],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Error {
    NonFinite,
    OutsideCoverage,
    SampleLimit,
    TileLimit,
    CoverageQuery,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "route metadata interest: {self:?}")
    }
}
impl std::error::Error for Error {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    epoch: u64,
    from: TileId,
    goal: TileId,
    pick: Option<[u64; 2]>,
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Status {
    pub epoch: Option<u64>,
    pub tiles: usize,
    /// Samples visited during the last rebuild attempt (not per-frame work).
    pub samples: usize,
    /// Nearby queries during the last rebuild attempt.
    pub queries: usize,
    /// Lifetime rebuild attempts, including bounded refusals.
    pub rebuilds: u64,
    pub error: Option<Error>,
    pub cpu_bytes: usize,
}

pub struct Planner {
    key: Option<Key>,
    wanted: Vec<TileId>,
    len: usize,
    staging: Vec<TileId>,
    slots: Vec<u16>,
    nearby: NearbyTiles,
    samples: usize,
    queries: usize,
    rebuilds: u64,
    error: Option<Error>,
}
impl Planner {
    pub fn new() -> Result<Self, Error> {
        Self::with_limit(MAX_TILES)
    }
    pub const fn storage_bytes(limit: usize) -> usize {
        2 * limit * (size_of::<TileId>() + size_of::<u16>())
            + MAX_TILES * size_of::<(f64, TileId)>()
    }
    pub fn with_limit(limit: usize) -> Result<Self, Error> {
        if !(MAX_TILES..=1024).contains(&limit) || !limit.is_power_of_two() {
            return Err(Error::TileLimit);
        }
        let nearby = NearbyTiles::new(MAX_TILES).map_err(|_| Error::CoverageQuery)?;
        if nearby.retained_bytes() > size_of::<NearbyTiles>() + MAX_TILES * size_of::<(f64, TileId)>() {
            return Err(Error::CoverageQuery);
        }
        Ok(Self {
            key: None,
            wanted: rows(limit, TileId(0,0))?,
            len: 0,
            staging: rows(limit, TileId(0,0))?,
            slots: rows(2 * limit, 0)?,
            nearby,
            samples: 0,
            queries: 0,
            rebuilds: 0,
            error: None,
        })
    }
    pub fn tiles(&self) -> &[TileId] {
        &self.wanted[..self.len]
    }
    pub fn epoch(&self) -> Option<u64> {
        self.key.filter(|_| self.error.is_none()).map(|k| k.epoch)
    }
    pub fn status(&self) -> Status {
        Status {
            epoch: self.epoch(),
            tiles: self.len,
            samples: self.samples,
            queries: self.queries,
            rebuilds: self.rebuilds,
            error: self.error,
            cpu_bytes: size_of::<Self>() + Self::storage_bytes(self.staging.len()),
        }
    }
    /// True iff the published ordered wanted slice changed. A new accepted epoch
    /// is visible via epoch() even when its tiles equal the previous slice.
    /// Errors invalidate the old slice; a failed keyed attempt is cached too.
    pub fn reconcile(
        &mut self,
        coverage: &Coverage,
        interest: Option<Interest>,
    ) -> Result<bool, Error> {
        self.reconcile_goal(coverage, interest, false)
    }

    /// The paused map waits for the streets around a particular tap.
    /// Two taps in the same tile can have different 500 m neighbourhoods.
    /// Keep tile-based reuse for continuously moving actors and job targets.
    pub fn reconcile_goal(
        &mut self,
        coverage: &Coverage,
        interest: Option<Interest>,
        pending_pick: bool,
    ) -> Result<bool, Error> {
        let Some(interest) = interest else {
            let changed = self.len != 0;
            self.key = None;
            self.len = 0;
            self.samples = 0;
            self.queries = 0;
            self.error = None;
            return Ok(changed);
        };
        let key = (|| {
            if !interest
                .from
                .iter()
                .chain(&interest.goal)
                .all(|p| p.is_finite())
            {
                return Err(Error::NonFinite);
            }
            Ok(Key {
                epoch: interest.epoch,
                from: coverage.at(interest.from).ok_or(Error::OutsideCoverage)?,
                goal: coverage.at(interest.goal).ok_or(Error::OutsideCoverage)?,
                pick: pending_pick.then(|| interest.goal.map(f64::to_bits)),
            })
        })();
        let key = match key {
            Ok(key) => key,
            Err(error) => {
                self.key = None;
                self.len = 0;
                self.samples = 0;
                self.queries = 0;
                self.error = Some(error);
                return Err(error);
            }
        };
        if self.key == Some(key) {
            return self.error.map_or(Ok(false), Err);
        }
        self.key = Some(key);
        self.samples = 0;
        self.queries = 0;
        self.rebuilds = self.rebuilds.saturating_add(1);
        match self.prepare(coverage, interest) {
            Ok(len) => {
                let changed = self.tiles() != &self.staging[..len];
                std::mem::swap(&mut self.wanted, &mut self.staging);
                self.len = len;
                self.error = None;
                Ok(changed)
            }
            Err(error) => {
                self.len = 0;
                self.error = Some(error);
                Err(error)
            }
        }
    }
    fn prepare(&mut self, coverage: &Coverage, interest: Interest) -> Result<usize, Error> {
        let dx = interest.goal[0] - interest.from[0];
        let dy = interest.goal[1] - interest.from[1];
        let distance = dx.hypot(dy);
        if !distance.is_finite() {
            return Err(Error::NonFinite);
        }
        let intervals = (distance / SAMPLE_SPACING).ceil();
        if intervals > (MAX_SAMPLES - 1) as f64 {
            return Err(Error::SampleLimit);
        }
        let intervals = intervals as usize;
        self.slots.fill(0);
        let mut len = 0;
        for i in 0..=intervals {
            // Endpoints retain their exact actual coordinates, not rounded lerp.
            let point = if i == 0 {
                interest.from
            } else if i == intervals {
                interest.goal
            } else {
                let t = i as f64 / intervals as f64;
                [interest.from[0] + dx * t, interest.from[1] + dy * t]
            };
            self.samples += 1;
            coverage.at(point).ok_or(Error::OutsideCoverage)?;
            self.queries += 1;
            coverage
                .around(point, RADIUS, &mut self.nearby)
                .map_err(|_| Error::CoverageQuery)?;
            // First occurrence wins: segment order, then source around order.
            // Half-full at most, including negative countryside coordinates.
            // Compare complete IDs and never iterate in hash order.
            for &(_, tile) in self.nearby.entries() {
                insert(&mut self.staging,&mut self.slots,&mut len,tile)?;
            }
        }
        Ok(len)
    }
}

fn rows<T: Copy>(count: usize, empty: T) -> Result<Vec<T>, Error> {
    let mut rows = Vec::new();
    rows.try_reserve_exact(count).map_err(|_|Error::TileLimit)?;
    if rows.capacity()!=count { return Err(Error::TileLimit); }
    rows.resize(count, empty);
    Ok(rows)
}

fn insert(out:&mut [TileId],slots:&mut [u16],len:&mut usize,tile:TileId)->Result<(),Error>{
    // Power-of-two table, never more than half full. Slots are 1-based.
    let mask=slots.len()-1;
    let mut slot=((tile.0 as usize).wrapping_mul(0x9e37) ^ tile.1 as usize) & mask;
    loop {
        let entry=slots[slot];
        if entry==0 {
            if *len==out.len(){return Err(Error::TileLimit);}
            out[*len]=tile;
            *len+=1;
            slots[slot]=*len as u16;
            return Ok(());
        }
        if out[usize::from(entry)-1]==tile {return Ok(());}
        slot=(slot+1)&mask;
    }
}

/// Scratch only. Navigation owns the accepted set until the complete next
/// request is validated and its graph tables have been admitted.
pub(crate) struct Union {
    tiles:Vec<TileId>,
    slots:Vec<u16>,
}
impl Union {
    fn slot_count(n:usize)->Result<usize,Error>{
        if !(1..=usize::from(u16::MAX)).contains(&n){return Err(Error::TileLimit);}
        Ok(2*n.next_power_of_two())
    }
    pub(crate) fn storage_bytes(n:usize)->Result<usize,Error>{
        Ok(Self::slot_count(n)?*size_of::<u16>()+n*size_of::<TileId>())
    }
    pub(crate) fn new(n:usize)->Result<Self,Error>{
        let slots=rows(Self::slot_count(n)?,0)?;
        Ok(Self{tiles:rows(n,TileId(0,0))?,slots})
    }
    pub(crate) fn collect(&mut self,groups:[&[TileId];3])->Result<&[TileId],Error>{
        self.collect_tiles(groups.into_iter().flatten().copied())
    }
    pub(crate) fn collect_tiles(&mut self,tiles:impl Iterator<Item=TileId>)->Result<&[TileId],Error>{
        self.slots.fill(0);
        let mut len=0;
        for tile in tiles {
            insert(&mut self.tiles,&mut self.slots,&mut len,tile)?;
        }
        Ok(&self.tiles[..len])
    }
}
#[cfg(test)]
#[test]
fn combined_requests_preserve_order_across_aliases_and_retry() {
    let path:Vec<_>=(0..1024).map(|i|TileId(i,-2)).collect();
    let mission:Vec<_>=(0..1024).map(|i|TileId(-i-1,2)).collect();
    let mut extra=vec![path[1],mission[0],TileId(-1,-2)];
    let mut union=Union::new(2049).unwrap();
    let bytes=union.tiles.capacity()*size_of::<TileId>()+union.slots.capacity()*size_of::<u16>();
    assert_eq!(Union::storage_bytes(2049).unwrap(),bytes);
    let all=union.collect([&path,&mission,&extra]).unwrap();
    assert_eq!(all.len(),2049);
    assert_eq!(all[..1024],path);
    assert_eq!(all[1024..2048],mission);
    assert_eq!(all[2048],extra[2]);
    extra.push(TileId(9,8));
    assert_eq!(union.collect([&path,&mission,&extra]),Err(Error::TileLimit));
    assert_eq!(union.collect([&[],&extra,&extra]).unwrap(),extra);
    assert!(Union::storage_bytes(usize::MAX).is_err());
}
