//! Only the gather runs in the native worker pool. Keep the last complete
//! texture paired with its own origin while walking between nearby cells.
use super::{Cell, Key, volume};
use std::sync::{Mutex, mpsc};

pub(super) type Pixels = Vec<[u16; 4]>;
type Work = Box<dyn FnOnce() + Send>;

pub(crate) struct Cache {
    pub(super) key: Key,
    // Updates have exclusive access, although the renderer is shared during
    // pipeline preparation. As in street_visibility, polling needs no lock.
    pending: Option<Mutex<mpsc::Receiver<(Key, Pixels)>>>,
}

pub(super) fn gather(cells: &[Cell], key: &Key) -> Pixels {
    let start = web_time::Instant::now();
    let result = volume::gather(cells, key);
    tracing::debug!(target:"sop_render",us=start.elapsed().as_micros() as u64,"probe_gi_update");
    result
}

impl Cache {
    pub(super) fn new(key: Key) -> Self {
        Self { key, pending: None }
    }

    /// The first frame, F9, travel, and device resets need a fresh solution.
    /// Only a neighbouring atlas in the same scene can cover a short wait.
    pub(super) fn can_cover(&self, next: &Key) -> bool {
        self.key.probe_gi
            && next.probe_gi
            && self.key.scene.0 == next.scene.0
            && self.key.center.distance_squared(next.center) <= 12. * 12.
            && (self.key.floor - next.floor).abs() <= 4.
    }

    /// At most one gather may be pending. Drop stale results, including those
    /// made for an earlier revision of the same streamed street.
    pub(super) fn update(
        &mut self,
        next: Key,
        raster: impl FnOnce() -> Vec<Cell>,
        submit: impl FnOnce(Work),
    ) -> Option<Pixels> {
        if let Some(rx) = &mut self.pending {
            match rx.get_mut().expect("exclusive probe update").try_recv() {
                Ok((done, pixels)) if done == next => {
                    self.pending = None;
                    return Some(pixels);
                }
                Err(mpsc::TryRecvError::Empty) => return None,
                _ => {}
            }
        }
        let cells = raster();
        let (tx, rx) = mpsc::sync_channel(1);
        self.pending = Some(Mutex::new(rx));
        submit(Box::new(move || {
            let _ = tx.send((next, gather(&cells, &next)));
        }));
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::street_lamps::local_light::{GRID, Vec3};

    #[test]
    fn in_flight_gather_never_moves_the_accepted_anchor_or_publishes_stale_tiles() {
        let key = |x, epoch, revision, gi| {
            Key::new([x, 1.7, 0.], (epoch, revision), Vec3::Y, Vec3::ONE, gi)
        };
        let raster = || vec![Cell::default(); GRID * GRID];
        let first = key(0., 1, 0, true);
        let next = key(6., 1, 0, true);
        let revised = key(6., 1, 1, true);
        let mut cache = Cache::new(first);
        assert!(cache.can_cover(&next));
        assert!(!cache.can_cover(&key(18., 1, 0, true)));
        assert!(!cache.can_cover(&key(6., 2, 0, true)));
        assert!(!cache.can_cover(&key(6., 1, 0, false)));
        let mut job = None;
        assert!(cache.update(next, raster, |f| job = Some(f)).is_none());
        assert!(
            cache
                .update(revised, || panic!("duplicate raster"), |_| panic!())
                .is_none()
        );
        assert!(cache.key == first);
        job.take().unwrap()();
        assert!(cache.update(revised, raster, |f| f()).is_none());
        assert!(cache.key == first);
        let pixels = cache.update(revised, || panic!(), |_| panic!()).unwrap();
        assert_eq!(pixels, volume::gather(&raster(), &revised));
        assert!(cache.pending.is_none());
    }
}
