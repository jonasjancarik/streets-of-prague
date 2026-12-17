//! The immediately preceding parking job can supply immutable typed inputs.
//! No World, dynamic occupancy, graph lease, Car or random state is reused.
use super::{Metadata, NEIGHBORS, Raw, TemporaryCpu};
use sop_world::{MapIndex, streaming::Cache};
use std::{mem::size_of, sync::Arc};

pub(crate) struct Previous {
    rows: Vec<Metadata>,
    credit: TemporaryCpu,
}
impl Previous {
    pub(super) fn retain<T>(cache: &Cache<T>, rows: Vec<Metadata>) -> Option<Self> {
        if rows.is_empty() || rows.capacity() > NEIGHBORS {
            return None;
        }
        let bytes = rows.iter().try_fold(
            size_of::<Self>() + rows.capacity() * size_of::<Metadata>(),
            |sum, row| sum.checked_add(row.retained_bytes()),
        )?;
        let credit = cache.reserve_temporary_cpu(bytes)?;
        Some(Self { rows, credit })
    }
    pub(super) fn take(
        &mut self,
        map: &Arc<MapIndex>,
        raw: &Raw,
        permit: &TemporaryCpu,
        available: usize,
    ) -> Option<Metadata> {
        if !self.credit.same_cache_as(permit) {
            return None;
        }
        let i = self
            .rows
            .iter()
            .position(|row| row.receipt.tile() == raw.tile && row.receipt.owns_index(map))?;
        let row = &self.rows[i];
        if row.retained_bytes() > available
            || row.receipt.json_sha256() != sop_world::asset_hash::sha256(&raw.bytes)
        {
            return None;
        }
        Some(self.rows.swap_remove(i))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Assets, AtomicBool, GraphBudget, Home, Result, Start, Work};
    use super::*;
    #[test]
    fn adjacent_real_homes_keep_car_order_and_draws_and_refuse_changed_bytes() {
        use sop_world::{
            AssetSource,
            streaming::{Budget, Cache, Demand, TileId},
            tile_job::TileBytes,
            tile_sources::TileSources,
        };
        use std::{
            future::Future,
            task::{Context as TaskContext, Poll, Waker},
        };
        struct Files(std::path::PathBuf);
        impl AssetSource for Files {
            async fn read(&self, p: &str) -> Result<Vec<u8>> {
                Ok(std::fs::read(self.0.join(p))?)
            }
            async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
                match std::fs::read(self.0.join(p)) {
                    Ok(v) => Ok(Some(v)),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                    Err(e) => Err(e.into()),
                }
            }
        }
        fn ready<F: Future>(f: F) -> F::Output {
            let mut f = std::pin::pin!(f);
            match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
                Poll::Ready(v) => v,
                Poll::Pending => panic!("immediate real file fixture"),
            }
        }
        let public = std::env::var_os("SOP_NATIVE_PUBLIC")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public")
            });
        let files = Files(public.join("data/ujezd_now"));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
        let mut cache = Cache::new(Budget {
            tiles: 49,
            jobs: 2,
            cpu_bytes: 768 * 1024 * 1024,
            gpu_bytes: 512 * 1024 * 1024,
        })
        .unwrap();
        let tiles = [TileId(2, 1), TileId(2, 2)];
        cache
            .reconcile(tiles.map(|tile| Demand {
                tile,
                priority: 0,
                required: false,
                cpu_required: true,
                gpu_requested: false,
            }))
            .unwrap();
        for ticket in cache.requests() {
            let tile = ready(TileBytes::fetch(&files, &index, ticket.tile))
                .unwrap()
                .with_source_ground()
                .with_standing_request(sop_world::standing_trees::Request::Requested)
                .build_with_sources(index.clone(), Some(sources.clone()))
                .unwrap();
            let bytes = tile.cpu_budget_bytes;
            assert!(cache.finish(ticket, Ok((tile, bytes))));
        }
        let graph = GraphBudget::new(sop_core::network::GraphLimits::default());

        let before = cache.counts().cpu_bytes;
        let make = |id: TileId| {
            let resident = cache.resident(id).unwrap();
            let tile = resident.payload.as_ref().unwrap();
            let permit = Arc::new(cache.reserve_temporary_cpu(256 * 1024 * 1024).unwrap());
            let home = Home::pin(
                &index,
                resident.ticket,
                tile,
                Home::pin_bytes(tile).unwrap(),
            )
            .unwrap();
            let mut work = Work::new(Start {
                terraces:Default::default(),
                epoch: 2,
                serial: 901,
                home,
                index: index.clone(),
                source: Assets::new(&files.0.to_string_lossy()).unwrap(),
                snapshot: crate::native_parking_context::Snapshot {
                    candidate_epoch: None,
                    posts: Vec::new(),
                    stamp: 0,
                },
                night: false,
                graph: graph.clone(),
                cancel: Arc::new(AtomicBool::new(false)),
                permit,
            })
            .unwrap();
            for i in id.0 - 1..=id.0 + 1 {
                for j in id.1 - 1..=id.1 + 1 {
                    let tile = TileId(i, j);
                    if index.contains_tile(tile) {
                        let bytes = ready(files.read(&format!("tiles/{i}_{j}.json"))).unwrap();
                        work.raw.push(Raw { tile, bytes });
                    }
                }
            }
            work.buses = ready(files.read_optional("buses.json")).unwrap();
            work
        };
        let mut a = make(tiles[0]);
        a.prepare().unwrap();
        let mut paid = Previous::retain(&cache, std::mem::take(&mut a.decoded)).unwrap();
        drop(a);
        let mut b = make(tiles[1]);
        let common = b.raw.iter().find(|r| r.tile == tiles[0]).unwrap();
        let changed = Raw {
            tile: common.tile,
            bytes: [common.bytes.as_slice(), b" "].concat(),
        };
        let other = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let foreign = Cache::<()>::new(Budget::default())
            .unwrap()
            .reserve_temporary_cpu(1)
            .unwrap();
        assert!(paid.take(&index, &changed, &b.permit, b.bytes()).is_none());
        assert!(paid.take(&other, common, &b.permit, b.bytes()).is_none());
        assert!(paid.take(&index, common, &foreign, b.bytes()).is_none());
        assert!(paid.take(&index, common, &b.permit, 0).is_none());
        let reused: Vec<_> = paid
            .rows
            .iter()
            .filter(|m| b.raw.iter().any(|r| r.tile == m.receipt.tile()))
            .map(|m| (m.receipt.tile(), m.receipt.inputs() as *const _))
            .collect();
        assert!(!reused.is_empty());
        b.previous = Some(paid);
        // Exercise the real typed-credit boundary. Even when all the raw
        // bytes fit, the worker still owes the complete cold parser quote.
        let initial = Work::initial_credit(b.home.bytes(), std::mem::size_of::<crate::native_parking_context::Snapshot>()).unwrap();
        b.permit = Arc::new(cache.reserve_temporary_cpu(initial).unwrap());
        let mut result = b.run();
        let inputs = result.take_retry_inputs().expect("paid inputs survive the credit request");
        let super::super::ResultKind::MoreCredit { mut work, bytes } = result else { panic!("expected typed credit") };
        assert!(work.previous.is_none() && work.decoded.is_empty());
        work.add_credit(cache.reserve_temporary_cpu(bytes - initial).unwrap(), bytes).unwrap();
        work.previous = Some(inputs);
        let mut b = work;
        let check = |w: &mut Work| {
            let started = std::time::Instant::now();
            let (out, _) = w.prepare().unwrap();
            eprintln!(
                "parking {:?} {} cars {} draws {:?}",
                w.key.tile,
                out.counts.accepted,
                out.counts.draws,
                started.elapsed()
            );
            assert!(out.counts.accepted > 0);
            let cars = out
                .cars
                .cars
                .iter()
                .map(|p| {
                    serde_json::to_vec(&(
                        &p.car,
                        p.paint,
                        p.ground,
                        p.pavement.as_ref().map(|(e, s)| (&e.raw().id, *s)),
                    ))
                    .unwrap()
                })
                .collect::<Vec<_>>();
            (
                cars,
                out.cars.draws,
                out.cars.zoned,
                out.cars.wanted.to_bits(),
            )
        };
        let hot = check(&mut b);
        assert_eq!(
            b.decoded
                .iter()
                .map(|m| m.receipt.tile())
                .collect::<Vec<_>>(),
            b.raw.iter().map(|r| r.tile).collect::<Vec<_>>()
        );
        for (tile, p) in reused {
            let row = b.decoded.iter().find(|m| m.receipt.tile() == tile).unwrap();
            assert!(std::ptr::eq(p, row.receipt.inputs()));
        }
        assert_eq!(hot, check(&mut b));
        drop(b);
        assert_eq!(hot, check(&mut make(tiles[1])));
        assert_eq!(cache.counts().cpu_bytes, before);
    }
}
