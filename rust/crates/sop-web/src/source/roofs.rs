//! Bounded roof-only donors. They never become a World/Collision/cache page.
use super::*;
use sop_world::{bounded::roof_projection::RoofProjection, sound_surface::RoofMember};
pub const MAX: usize = 16;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct Key {
    pub tile: TileId,
    pub epoch: u64,
    pub serial: u64,
}
struct Donor {
    key: Key,
    input: [u8; 32],
    source: Weak<TileSources>,
    roof: RoofProjection,
    loan: TemporaryCpu,
}
#[derive(Default)]
pub(crate) struct State {
    wanted: [Option<TileId>; MAX],
    current: [Option<Donor>; MAX],
    epoch: u64,
    serial: u64,
    revision: u64,
    pub wait: Option<&'static str>,
    pub error: Option<String>,
}
impl State {
    pub fn reset(&mut self) -> Result<()> {
        self.epoch = self.epoch.checked_add(1).context("roof epoch overflow")?;
        self.wanted = [None; MAX];
        self.current = std::array::from_fn(|_| None);
        self.revision = self
            .revision
            .checked_add(1)
            .context("roof revision overflow")?;
        self.error = None;
        self.wait = None;
        Ok(())
    }
    pub fn plan(
        &mut self,
        index: &MapIndex,
        coverage: &Coverage,
        eye: [f64; 2],
        requested: bool,
    ) -> Result<()> {
        let wanted = if requested {
            cohort(index, coverage, eye)?
        } else {
            [None; MAX]
        };
        self.wanted = wanted;
        let mut retired = false;
        for d in &mut self.current {
            if d.as_ref()
                .is_some_and(|d| !wanted.contains(&Some(d.key.tile)))
            {
                *d = None;
                retired = true;
            }
        }
        if retired {
            self.revision = self
                .revision
                .checked_add(1)
                .context("roof retirement revision overflow")?;
        }
        Ok(())
    }
    pub fn wanted(&self, tile: TileId) -> bool {
        self.wanted.contains(&Some(tile))
    }
    pub fn current(&self, key: Key) -> bool {
        self.epoch == key.epoch && self.wanted(key.tile)
    }
    pub fn next(
        &mut self,
        index: &Arc<MapIndex>,
        sources: &Arc<TileSources>,
        cache: &Cache<PreparedTile>,
    ) -> Result<Option<Key>> {
        if self.error.is_some() {
            return Ok(None);
        }
        for tile in self.wanted.into_iter().flatten() {
            if super::super::roof::resident_ready(cache, index, tile) {
                continue;
            }
            if self.current.iter().flatten().any(|d| {
                d.key.tile == tile
                    && d.key.epoch == self.epoch
                    && d.roof.owns(index, tile)
                    && d.source.ptr_eq(&Arc::downgrade(sources))
            }) {
                continue;
            }
            self.serial = self
                .serial
                .checked_add(1)
                .context("roof request serial overflow")?;
            return Ok(Some(Key {
                tile,
                epoch: self.epoch,
                serial: self.serial,
            }));
        }
        Ok(None)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One atomic donor publication validates source, identity and prepaid cache ownership"
    )]
    pub fn publish(
        &mut self,
        key: Key,
        index: &Arc<MapIndex>,
        source: &Arc<TileSources>,
        roof: RoofProjection,
        input: [u8; 32],
        mut loan: TemporaryCpu,
        cache: &Cache<PreparedTile>,
    ) -> Result<()> {
        ensure!(
            self.current(key) && roof.owns(index, key.tile),
            "roof projection publication identity"
        );
        ensure!(
            cache.owns_temporary_cpu(&loan),
            "roof projection same Cache loan"
        );
        let bytes = roof.retained_bytes()?;
        ensure!(bytes <= loan.bytes(), "roof projection retained credit");
        loan.shrink_to(bytes)?;
        let slot = self
            .current
            .iter()
            .position(|d| d.as_ref().is_some_and(|d| d.key.tile == key.tile))
            .or_else(|| self.current.iter().position(Option::is_none))
            .context("roof donor complete16 slots")?;
        self.current[slot] = Some(Donor {
            key,
            input,
            source: Arc::downgrade(source),
            roof,
            loan,
        });
        self.revision = self
            .revision
            .checked_add(1)
            .context("roof revision overflow")?;
        self.wait = None;
        Ok(())
    }
    pub fn key(
        &self,
        index: &Arc<MapIndex>,
        sources: &Arc<TileSources>,
        tile: TileId,
    ) -> Option<Key> {
        self.current
            .iter()
            .flatten()
            .find(|d| {
                d.key.epoch == self.epoch
                    && d.key.tile == tile
                    && d.roof.owns(index, tile)
                    && d.source.ptr_eq(&Arc::downgrade(sources))
            })
            .map(|d| d.key)
    }
    pub fn member(
        &self,
        index: &Arc<MapIndex>,
        sources: &Arc<TileSources>,
        tile: TileId,
        x: f64,
        y: f64,
    ) -> RoofMember {
        self.current
            .iter()
            .flatten()
            .find(|d| {
                d.key.epoch == self.epoch
                    && d.key.tile == tile
                    && d.roof.owns(index, tile)
                    && d.source.ptr_eq(&Arc::downgrade(sources))
            })
            .map_or(RoofMember::Missing, |d| RoofMember::Ready(d.roof.at(x, y)))
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn bytes(&self) -> usize {
        self.current.iter().flatten().map(|d| d.loan.bytes()).sum()
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"wanted":self.wanted,"epoch":self.epoch,"revision":self.revision,"wait":self.wait,"error":self.error,"cpu_bytes":self.bytes(),"capacity":MAX,"donors":self.current.iter().flatten().map(|d|serde_json::json!({"key":d.key,"input":d.input,"bytes":d.loan.bytes()})).collect::<Vec<_>>()})
    }
}

pub(crate) fn cohort(
    index: &MapIndex,
    coverage: &Coverage,
    eye: [f64; 2],
) -> Result<[Option<TileId>; MAX]> {
    let mut wanted = [None; MAX];
    let mut len = 0;
    {
        ensure!(
            eye.into_iter().all(f64::is_finite),
            "roof actual finite camera"
        );
        // Exactly the Source snapped 72m/2m sample square, then its genuine
        // home-cell 3x3 roof union. No geometric coverage is clipped to fit.
        let x = (eye[0] / 8.).floor() * 8. - 36.;
        let z = ((-eye[1]) / 8.).floor() * 8. - 36.;
        let home = |x: f64, y: f64| -> Result<TileId> {
            let i = ((x + index.origin[0]) / index.tile).floor();
            let j = ((y + index.origin[1]) / index.tile).floor();
            ensure!(
                [i, j]
                    .into_iter()
                    .all(|n| (f64::from(i32::MIN + 1)..=f64::from(i32::MAX - 1)).contains(&n)),
                "roof finite tile range"
            );
            Ok(TileId(i as i32, j as i32))
        };
        let a = home(x + 1., -z - 71.)?;
        let b = home(x + 71., -z - 1.)?;
        for i in a.0 - 1..=b.0 + 1 {
            for j in a.1 - 1..=b.1 + 1 {
                let tile = TileId(i, j);
                let c = [
                    (f64::from(i) + 0.5) * index.tile - index.origin[0],
                    (f64::from(j) + 0.5) * index.tile - index.origin[1],
                ];
                if coverage.at(c) != Some(tile) {
                    continue;
                }
                ensure!(len < MAX, "complete Source roof union exceeds16 members");
                wanted[len] = Some(tile);
                len += 1;
            }
        }
    }
    Ok(wanted)
}
