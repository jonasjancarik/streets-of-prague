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
    pub reclaimed_pages: u64,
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
        serde_json::json!({"wanted":self.wanted,"epoch":self.epoch,"revision":self.revision,"wait":self.wait,"error":self.error,"cpu_bytes":self.bytes(),"capacity":MAX,"unpublished_reclaims":self.reclaimed_pages,"donors":self.current.iter().flatten().map(|d|serde_json::json!({"key":d.key,"input":d.input,"bytes":d.loan.bytes()})).collect::<Vec<_>>()})
    }
}

/// Only a never-published CPU packet may yield to the full roof worker.
/// Callers additionally protect actual support, roof/traffic union and uploads.
/// Coarse/Fine pages remain visible even if their current GPU charge is zero.
pub(super) fn unpublished_victim<T>(
    cache: &Cache<T>,
    mut protected: impl FnMut(TileId) -> bool,
) -> Option<Ticket> {
    cache.residents().filter(|r| {
        !r.required() && r.readiness == Readiness::Collision && r.gpu_bytes == 0
            && r.cpu_bytes > 0 && !protected(r.ticket.tile)
    }).max_by_key(|r| (r.priority(), r.ticket.tile)).map(|r| r.ticket)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snow_worker_reclaims_only_unpublished_optional_packet() {
        // Exact R86 Snow ledger; this checks admission/lifetime, not donor fit.
        let mut cache = Cache::<()>::new(Budget { tiles:9, jobs:1,
            cpu_bytes:768*1024*1024, gpu_bytes:512*1024*1024 }).unwrap();
        let rows = [
            (TileId(1,2),25_329_320,6_775_972,false),
            (TileId(1,3),20_286_069,7_055_020,false),
            (TileId(1,4),19_076_066,0,false),
            (TileId(2,1),15_188_822,5_718_892,true),
            (TileId(2,2),18_867_274,7_473_800,false),
            (TileId(2,3),16_691_747,6_489_080,true),
            (TileId(2,4),14_882_958,8_012_580,false),
            (TileId(3,3),1_782_411,401_304,false),
        ];
        let demands = rows.iter().enumerate().map(|(i,&(tile,_,_,required))|
            Demand { cpu_required: false, gpu_requested: true, tile, priority:i as u64, required }).collect::<Vec<_>>();
        cache.reconcile(demands.iter().copied()).unwrap();
        let shared = cache.reserve_temporary_cpu(287_605_471).unwrap();
        let mut accepted = Vec::new();
        for _ in 0..rows.len() {
            let t=cache.requests()[0];
            let &(_,cpu,gpu,_)=rows.iter().find(|r|r.0==t.tile).unwrap();
            assert!(cache.finish(t,Ok(((),cpu))));
            if gpu!=0 { assert!(cache.coarse_ready(t,gpu)); accepted.push(t); }
        }
        let queued=Demand { cpu_required: false, gpu_requested: true, tile:TileId(3,2), priority:100, required:false };
        cache.reconcile(demands.iter().copied().chain([queued])).unwrap();
        assert_eq!(cache.counts().cpu_bytes,419_710_138);
        assert_eq!(cache.cpu_headroom(),385_596_230);
        assert_eq!(JOB-cache.cpu_headroom(),279_738);
        assert!(cache.reserve_temporary_cpu(JOB).is_none());
        let victim=unpublished_victim(&cache,|_|false).unwrap();
        assert_eq!(victim.tile,TileId(1,4));
        // Every real roof/physics/traffic/upload guard uses this same veto.
        assert!(unpublished_victim(&cache,|tile|tile==victim.tile).is_none());
        assert!(cache.reserve_upload(victim,1));
        assert!(unpublished_victim(&cache,|_|false).is_none());
        assert!(cache.reserve_upload(victim,0));
        let required=demands.iter().copied().map(|mut d| { if d.tile==victim.tile { d.required=true; } d });
        cache.reconcile(required.chain([queued])).unwrap();
        assert!(unpublished_victim(&cache,|_|false).is_none());
        cache.reconcile(demands.iter().copied().chain([queued])).unwrap();
        let remaining=cache.residents().filter(|r|r.ticket!=victim)
            .map(|r|Demand { cpu_required: false, gpu_requested: true, tile:r.ticket.tile,priority:r.priority(),required:r.required() }).collect::<Vec<_>>();
        assert_eq!(cache.reconcile(remaining).unwrap(),[victim]);
        let worker=cache.reserve_temporary_cpu(JOB).unwrap();
        assert!(cache.owns_temporary_cpu(&worker));
        assert_eq!(worker.bytes(),RECIPE.bytes());
        assert_eq!(cache.cpu_headroom(),18_796_328);
        for t in accepted { let r=cache.resident(t.tile).unwrap();assert_eq!(r.ticket,t);assert_eq!(r.readiness,Readiness::Coarse); }
        assert_eq!(cache.resident(queued.tile).unwrap().readiness,Readiness::Queued);
        assert!(unpublished_victim(&cache,|_|false).is_none());
        drop(worker);
        // Ordinary planning may request it again, with a genuine fresh ticket.
        cache.reconcile(demands.into_iter().chain([queued])).unwrap();
        let new=cache.resident(victim.tile).unwrap();assert_ne!(new.ticket,victim);
        assert_eq!(new.readiness,Readiness::Queued);assert_eq!(new.cpu_bytes,0);
        assert!(unpublished_victim(&cache,|_|false).is_none());
        let new_ticket=cache.requests()[0];assert_eq!(new_ticket.tile,victim.tile);
        assert!(unpublished_victim(&cache,|_|false).is_none()); // Loading
        assert!(cache.finish(new_ticket,Ok(((),19_076_066))));
        assert!(cache.coarse_ready(new_ticket,0));
        assert!(unpublished_victim(&cache,|_|false).is_none()); // zero-GPU Coarse
        assert!(cache.fine_ready(new_ticket,0));
        assert!(unpublished_victim(&cache,|_|false).is_none()); // zero-GPU Fine
        drop(shared);
    }
}
