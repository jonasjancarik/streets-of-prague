//! A country worker builds a new generator per tile read. Retain the four
//! adjacent Terrarium pages across jobs for this archive and elevation source.
use anyhow::{Result, ensure};
use sop_world::streaming::{Cache, TemporaryCpu};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::sync::Mutex;

type Key = (u8, u32, u32);
struct Page {
    key: Key,
    heights: Vec<f32>,
}

pub(super) struct Pages {
    slots: [Mutex<Option<Page>>; 4],
    _credit: TemporaryCpu,
}

impl Pages {
    const SAMPLES: usize = 256 * 256;
    const BYTES: usize =
        size_of::<Self>() + 2 * size_of::<usize>() + 4 * Self::SAMPLES * size_of::<f32>();

    pub(super) fn reserve<T>(cache: &Cache<T>) -> Option<Arc<Self>> {
        // Leave the largest single production worker room to start. A small
        // profile can continue with the normal generator-local cache alone.
        let worker = sop_world::tile_job::physics_budget::WorkerBudget::Maximum.bytes();
        if cache.cpu_headroom() < worker + Self::BYTES {
            return None;
        }
        let credit = cache.reserve_temporary_cpu(Self::BYTES)?;
        Some(Arc::new(Self {
            slots: std::array::from_fn(|_| Mutex::new(None)),
            _credit: credit,
        }))
    }

    pub(super) async fn read(
        &self,
        key: Key,
        cancelled: &AtomicBool,
        load: impl Future<Output = Result<Option<Vec<f32>>>>,
    ) -> Result<Option<Vec<f32>>> {
        // Adjacent pages can load concurrently. Only one caller fetches a
        // shared page. The job still owns its own decoded sample allocation.
        let (_, x, y) = key;
        let slot = (x & 1) | ((y & 1) << 1);
        let mut current = self.slots[slot as usize].lock().await;
        ensure!(
            !cancelled.load(Ordering::Acquire),
            "country elevation cancelled"
        );
        if let Some(page) = current.as_ref().filter(|p| p.key == key) {
            return Ok(Some(page.heights.clone()));
        }
        let Some(heights) = load.await? else {
            return Ok(None);
        };
        ensure!(
            !cancelled.load(Ordering::Acquire),
            "country elevation cancelled"
        );
        ensure!(
            heights.len() == Self::SAMPLES,
            "country elevation sample count"
        );
        // Preserve the last good page on refusal or cancellation. Evict
        // before copying so both old and new storage never share one lease.
        *current = None;
        *current = Some(Page {
            key,
            heights: heights.clone(),
        });
        Ok(Some(heights))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::Budget;
    #[tokio::test]
    async fn concurrent_country_reads_reuse_only_complete_paid_pages() -> Result<()> {
        let cache = Cache::<()>::new(Budget {
            cpu_bytes: 512 * 1024 * 1024,
            ..Default::default()
        })?;
        let initial = cache.cpu_headroom();
        let pages = Pages::reserve(&cache).unwrap();
        assert_eq!(initial - cache.cpu_headroom(), Pages::BYTES);
        let cancelled = AtomicBool::new(false);
        let key = (12, 2211, 1387);
        let load = async {
            tokio::task::yield_now().await;
            Ok(Some(vec![5.; Pages::SAMPLES]))
        };
        let (a, b) = tokio::join!(biased;
            pages.read(key,&cancelled,load),
            pages.read(key,&cancelled,async {panic!("duplicate fetch")}));
        let mut a = a?.unwrap();
        let b = b?.unwrap();
        assert_eq!(a, b);
        a[0] = 0.;
        let other = (12, 2213, 1387);
        assert!(
            pages
                .read(other, &cancelled, async { Ok(None) })
                .await?
                .is_none()
        );
        assert!(
            pages
                .read(other, &cancelled, async { Ok(Some(vec![1.])) })
                .await
                .is_err()
        );
        assert!(
            pages
                .read(other, &cancelled, async {
                    cancelled.store(true, Ordering::Release);
                    Ok(Some(vec![3.; Pages::SAMPLES]))
                })
                .await
                .is_err()
        );
        assert!(
            pages
                .read(key, &cancelled, async { panic!() })
                .await
                .is_err()
        );
        cancelled.store(false, Ordering::Release);
        assert_eq!(
            pages
                .read(key, &cancelled, async { panic!() })
                .await?
                .unwrap(),
            b
        );
        assert_eq!(
            pages
                .read(other, &cancelled, async {
                    Ok(Some(vec![6.; Pages::SAMPLES]))
                })
                .await?
                .unwrap()[0],
            6.
        );
        drop(pages);
        assert_eq!(cache.cpu_headroom(), initial);
        let hold = cache.reserve_temporary_cpu(150 * 1024 * 1024).unwrap();
        assert!(Pages::reserve(&cache).is_none());
        drop(hold);
        Ok(())
    }
}
