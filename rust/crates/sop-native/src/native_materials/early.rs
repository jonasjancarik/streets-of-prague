//! Independent of the large facade atlas. Decode sequentially so only one
//! WebP scratch allocation overlaps the already finished images.
use super::{Assets, Loan, Pending, Result, TemporaryCpu, Trace, decode};
use sop_render::{
    building_plaster_base::{self as plaster, CanonicalPlasterBase},
    display_textures::{self as display, CanonicalDisplayTextures},
    native_display::ShopTextures,
    street_vegetation::assets as grass,
};
use std::{sync::Arc, time::Instant};

pub const BYTES: usize = 96 * 1024 * 1024;
const _: () = assert!(
    display::CANONICAL_DECODE_REGRESSION_BYTES <= BYTES
        && display::BASE_BYTES + plaster::CANONICAL_DECODE_REGRESSION_BUDGET < BYTES
        && display::BASE_BYTES + plaster::BASE_BYTES + grass::COLD_CPU_BYTES < BYTES
);

#[derive(Default)]
pub struct Early {
    pub displays: Pending<CanonicalDisplayTextures>,
    pub stone: Pending<CanonicalPlasterBase>,
    pub vegetation: Pending<grass::Prepared>,
    _loan: Loan,
}

/// An optional local companion to the executable. Load it in place of
/// decoding the two large art sheets, only on devices that use BC3.
pub async fn shop_textures() -> Option<ShopTextures> {
    let path = std::env::current_exe().ok()?.with_file_name(ShopTextures::FILE);
    let result = crate::assets::cache_bytes(&path, ShopTextures::BYTES)
        .await
        .and_then(ShopTextures::decode);
    match result {
        Ok(textures) => {
            tracing::info!(bytes = ShopTextures::BYTES, "using prebuilt shop textures");
            Some(textures)
        }
        Err(e) if crate::assets::missing(&e, false) => None,
        Err(e) => {
            tracing::warn!(%e, "using embedded shop artwork");
            None
        }
    }
}

pub async fn displays(a: &Assets, loan: Loan, limit: u32) -> Result<Arc<CanonicalDisplayTextures>> {
    let (shops, strips) = tokio::try_join!(
        a.read_bounded("shop-displays.webp", 896386),
        a.read_bounded("reflections.webp", 199752)
    )?;
    decode(loan, move || {
        CanonicalDisplayTextures::decode(&shops, &strips, limit)
    })
    .await
}
pub async fn stone(a: &Assets, loan: Loan, limit: u32) -> Result<Arc<CanonicalPlasterBase>> {
    let raw = a
        .read_bounded("street-plaster.webp", plaster::ENCODED_BYTES)
        .await?;
    decode(loan, move || CanonicalPlasterBase::decode(&raw, limit)).await
}
async fn vegetation(a: &Assets, loan: Loan) -> Result<Arc<grass::Prepared>> {
    let raw = a.read_bounded(grass::FILE, grass::ENCODED).await?;
    decode(loan, move || grass::Prepared::decode(&raw)).await
}
pub async fn cold(a: Assets, credit: TemporaryCpu, trace: Arc<Trace>) -> Early {
    let start = Instant::now();
    let loan = Some(Arc::new(credit));
    // Decode against the exact asset dimensions. The consumer must still
    // check the real adapter limit before taking either texture.
    let result = Early {
        displays: Some(displays(&a, loan.clone(), 5120).await),
        stone: Some(stone(&a, loan.clone(), plaster::WIDTH).await),
        vegetation: Some(vegetation(&a, loan.clone()).await),
        _loan: loan,
    };
    trace.span("cpu_early_materials", start, None);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::{Budget, Cache};

    #[test]
    fn production_and_missing_images_release_overlap() -> Result<()> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let cache = Cache::<()>::new(Budget {
            cpu_bytes: BYTES,
            ..Default::default()
        })?;
        for valid in [true, false] {
            let start = Instant::now();
            let a = Assets::Local(if valid {
                root.clone()
            } else {
                root.join("missing-bank")
            });
            let mut work = runtime.block_on(cold(
                a,
                cache.reserve_temporary_cpu(BYTES).unwrap(),
                Arc::new(Trace::new(false)),
            ));
            assert!(cache.reserve_temporary_cpu(1).is_none());
            if valid {
                let bytes = work.displays.take().unwrap()?.retained_cpu_bytes()
                    + work.stone.take().unwrap()?.retained_cpu_bytes()
                    + work.vegetation.take().unwrap()?.retained_bytes();
                eprintln!("early images {:?}, {bytes} retained", start.elapsed());
                assert!(bytes < BYTES - plaster::CANONICAL_DECODE_REGRESSION_BUDGET);
            } else {
                assert!(work.displays.take().unwrap().is_err());
                assert!(work.stone.take().unwrap().is_err());
                assert!(work.vegetation.take().unwrap().is_err());
            }
            drop(work);
            assert!(cache.reserve_temporary_cpu(BYTES).is_some());
        }
        Ok(())
    }
}
