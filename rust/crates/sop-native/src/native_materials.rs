//! Cold local production maps have independent CPU and GPU work. Decode on
//! one lane while the device and city pipelines start. No wgpu calls here.
//! A denied overlap loan, remote source or partially retained device rebuild
//! takes the same decoders at point of use. Optional failures stay independent.
use crate::{assets::Assets, profiling::Trace};
use anyhow::Result;
use sop_render::{
    facade_atlas, mapped_water, native_asphalt, native_passages, native_setts, pavement_assets,
};
use sop_render::{mapped_fences, standing_trees};
use sop_world::{models::standing_trees::PreparedTrees, streaming::TemporaryCpu};
use std::{sync::Arc, time::Instant};

pub mod early;
type Loan = Option<Arc<TemporaryCpu>>;
type Pending<T> = Option<Result<Arc<T>>>;

// The atlas is first and drops both full-canvas intermediates before
// any road work. Even the sum of all road preparation envelopes plus
// retained facade RGBA fits the same loan. Setts is a single 1k scan.
pub const OVERLAP: usize = facade_atlas::PREPARATION_BYTES;
const _: () = assert!(
    facade_atlas::BASE_BYTES
        + native_asphalt::assets::PREPARATION_BYTES
        + pavement_assets::PREPARATION_BYTES
        + native_passages::assets::PREPARATION_BYTES as usize
        + 8 * native_setts::assets::BASE_BYTES
        + mapped_water::assets::PREPARATION_BYTES
        + 16 * 1024 * 1024
        < OVERLAP
);

#[derive(Default)]
pub struct Batch {
    pub windows: Pending<facade_atlas::CanonicalFacadeAtlas>,
    pub asphalt: Pending<native_asphalt::assets::Prepared>,
    pub pavement: Pending<pavement_assets::Prepared>,
    pub passages: Pending<native_passages::assets::Prepared>,
    pub setts: Pending<native_setts::assets::Prepared>,
    pub water: Pending<mapped_water::assets::Prepared>,
    // Last field. Keep the reservation until each result has reached the
    // normal retained owner or been discarded with this candidate.
    _loan: Loan,
}

async fn decode<T: Send + Sync + 'static>(
    loan: Loan,
    f: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<Arc<T>> {
    tokio::task::spawn_blocking(move || {
        // If the caller goes away, a running WebP decode still owns its loan.
        let _hold = loan;
        f().map(Arc::new)
    })
    .await?
}

pub async fn windows(a: &Assets, loan: Loan) -> Result<Arc<facade_atlas::CanonicalFacadeAtlas>> {
    let (color, mask) = tokio::try_join!(
        a.read_bounded("facades.webp", 1_537_888),
        a.read_bounded("facades-mask.webp", 321_934)
    )?;
    decode(loan, move || {
        facade_atlas::CanonicalFacadeAtlas::decode_source(&color, &mask)
    })
    .await
}
pub async fn asphalt(a: &Assets, loan: Loan) -> Result<Arc<native_asphalt::assets::Prepared>> {
    use native_asphalt::assets::*;
    let scan = a
        .read_bounded("street-asphalt.webp", SCAN_ENCODED_BYTES)
        .await?;
    decode(loan, move || Prepared::decode(&scan)).await
}
pub async fn pavement(a: &Assets, loan: Loan) -> Result<Arc<pavement_assets::Prepared>> {
    use pavement_assets::*;
    let close = a.read_bounded("street-mosaic.webp", CLOSE_ENCODED).await?;
    let relief = a
        .read_bounded("street-mosaic-relief.webp", RELIEF_ENCODED)
        .await?;
    decode(loan, move || Prepared::decode(&close, &relief)).await
}
pub async fn passages(a: &Assets, loan: Loan) -> Result<Arc<native_passages::assets::Prepared>> {
    let (passage, shops) = tokio::try_join!(
        a.read_bounded("passage-finishes.webp", 256366),
        a.read_bounded("shop-displays.webp", 331738)
    )?;
    decode(loan, move || {
        native_passages::assets::Prepared::decode(&passage, &shops)
    })
    .await
}
pub async fn setts(a: &Assets, loan: Loan) -> Result<Arc<native_setts::assets::Prepared>> {
    use native_setts::assets::*;
    let close = a.read_bounded("street-setts.webp", ENCODED).await?;
    decode(loan, move || Prepared::decode(&close)).await
}
pub async fn water(a: &Assets, loan: Loan) -> Result<Arc<mapped_water::assets::Prepared>> {
    use mapped_water::assets::*;
    let bytes = a.read_bounded("vltava-banks.webp", ENCODED_BYTES).await?;
    decode(loan, move || Prepared::decode(&bytes)).await
}

impl Batch {
    pub async fn cold(a: Assets, credit: TemporaryCpu, trace: Arc<Trace>) -> Self {
        let loan = Some(Arc::new(credit));
        let start = Instant::now();
        let windows = Some(windows(&a, loan.clone()).await);
        trace.span("cpu_facade_atlas", start, None);
        let start = Instant::now();
        let result = Self {
            windows,
            asphalt: Some(asphalt(&a, loan.clone()).await),
            pavement: Some(pavement(&a, loan.clone()).await),
            passages: Some(passages(&a, loan.clone()).await),
            setts: Some(setts(&a, loan.clone()).await),
            water: Some(water(&a, loan.clone()).await),
            _loan: loan,
        };
        trace.span("cpu_street_materials", start, None);
        result
    }
}

// The facade and road temporaries have gone away. Reuse the tail of their
// existing reservation for the bounded fence atlases (16 MiB of chains),
// tree models and photos, including WebP scratch. No new cache admission.
const STREET_WORK: usize = 64 * 1024 * 1024;
#[derive(Default)]
pub struct Streets {
    pub fences: Pending<mapped_fences::assets::Prepared>,
    pub trees: Pending<PreparedTrees>,
    pub pixels: Pending<standing_trees::assets::Prepared>,
    _loan: Loan,
}
pub async fn fences(a: &Assets, loan: Loan) -> Result<Arc<mapped_fences::assets::Prepared>> {
    use mapped_fences::assets::*;
    let mut files = Vec::new();
    for (name, bytes, _, _) in FILES {
        files.push(a.read_bounded(name, bytes).await?);
    }
    decode(loan, move || {
        Prepared::decode([&files[0], &files[1], &files[2]])
    })
    .await
}
pub async fn pixels(a: &Assets, loan: Loan) -> Result<Arc<standing_trees::assets::Prepared>> {
    let leaves = a.read_bounded("street-trees.webp", 370190).await?;
    let bark = a.read_bounded("bark.webp", 113642).await?;
    decode(loan, move || {
        standing_trees::assets::Prepared::decode(&leaves, &bark)
    })
    .await
}

impl Batch {
    fn street_loan(&self) -> Loan {
        let loan = self._loan.as_ref()?;
        let mut left = loan.bytes();
        macro_rules! bill {
            ($field:ident,$method:ident) => {
                if let Some(Ok(asset)) = &self.$field {
                    left = left.checked_sub(asset.$method())?;
                }
            };
        }
        bill!(windows, retained_cpu_bytes);
        bill!(asphalt, retained_bytes);
        bill!(pavement, retained_bytes);
        bill!(passages, retained_bytes);
        bill!(setts, retained_bytes);
        bill!(water, retained_bytes);
        (left >= STREET_WORK).then(|| loan.clone())
    }
    pub fn streets(
        &self,
        a: Assets,
        trace: Arc<Trace>,
    ) -> Option<tokio::task::JoinHandle<Streets>> {
        let loan = Some(self.street_loan()?);
        Some(tokio::spawn(async move {
            let start = Instant::now();
            let result = Streets {
                fences: Some(fences(&a, loan.clone()).await),
                trees: Some(decode(loan.clone(), PreparedTrees::prepare).await),
                pixels: Some(pixels(&a, loan.clone()).await),
                _loan: loan,
            };
            trace.span("cpu_street_banks", start, None);
            result
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::{Budget, Cache};

    #[test]
    #[ignore = "requires the production WebP banks"]
    fn production_batch_owns_one_loan_until_consumed() -> Result<()> {
        let cache = Cache::<()>::new(Budget {
            cpu_bytes: OVERLAP,
            ..Default::default()
        })?;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
        let loan = cache.reserve_temporary_cpu(OVERLAP).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let mut batch = runtime.block_on(Batch::cold(
            Assets::Local(root.clone()),
            loan,
            Arc::new(Trace::new(false)),
        ));
        assert!(cache.reserve_temporary_cpu(1).is_none());
        let work = runtime.block_on(async {
            batch
                .streets(Assets::Local(root), Arc::new(Trace::new(false)))
                .unwrap()
        });
        assert!(batch.windows.take().unwrap()?.retained_cpu_bytes() >= facade_atlas::BASE_BYTES);
        batch.asphalt.take().unwrap()?;
        batch.pavement.take().unwrap()?;
        batch.passages.take().unwrap()?;
        batch.setts.take().unwrap()?;
        batch.water.take().unwrap()?;
        drop(batch);
        assert!(cache.reserve_temporary_cpu(1).is_none());
        let mut streets = runtime.block_on(work)?;
        let bytes = streets.fences.take().unwrap()?.retained_bytes()
            + streets.trees.take().unwrap()?.retained_bytes()
            + streets.pixels.take().unwrap()?.retained_bytes();
        assert!(bytes < STREET_WORK / 2);
        drop(streets);
        assert!(cache.reserve_temporary_cpu(OVERLAP).is_some());
        Ok(())
    }
}
