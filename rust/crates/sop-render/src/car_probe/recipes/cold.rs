//! Compile the immutable one-sample MIRROR recipes before publication. Keep the
//! original family and slot even when some optional kit is absent and the
//! final worker to finish owns the first material.
use super::{Colour, Pipelines};
use crate::{
    Renderer,
    antialiasing::{Pipeline, street_variants},
};
use anyhow::{Context, Result, ensure};

const COUNT: usize = 31;
type Slots<T> = [Option<T>; COUNT];
// Up to four descriptor builds, shared work slots, index tables, transient
// result arrays, and the worker error-scope futures. Refunded at GPU ACK.
pub(super) const SCRATCH: usize = street_variants::LANES
    * crate::antialiasing::probe_scratch_bytes()
    + size_of::<Slots<&Pipeline>>()
    + size_of::<Slots<usize>>()
    + size_of::<[std::sync::OnceLock<Option<Result<Colour>>>; COUNT]>()
    + 2 * size_of::<Slots<Result<Colour>>>()
    + size_of::<Pipelines>()
    + street_variants::LANES * 1024;

struct Batch<T> {
    items: Slots<T>,
    used: usize,
}
impl<T> Batch<T> {
    fn new() -> Self {
        Self {
            items: std::array::from_fn(|_| None),
            used: 0,
        }
    }
    fn add<const N: usize>(&mut self, group: Option<[T; N]>) -> Option<[usize; N]> {
        group.map(|items| {
            items.map(|item| {
                let slot = self.used;
                self.items[slot] = Some(item);
                self.used += 1;
                slot
            })
        })
    }
}
fn take<T, const N: usize>(items: &mut Slots<T>, indices: Option<[usize; N]>) -> Option<[T; N]> {
    indices.map(|array| array.map(|i| items[i].take().expect("unique MIRROR slot")))
}
pub(in crate::car_probe) fn prepare(
    r: &Renderer,
) -> (
    Result<Pipelines>,
    Vec<impl Future<Output = Result<()>> + use<>>,
) {
    let mut batch = Batch::new();
    let world = batch.add(r.source_scene.as_ref().map(|p| [p.probe_world_recipe()]));
    let stone = batch.add(r.native_stone.as_ref().map(|p| p.probe_recipes()));
    let display = batch.add(r.native_display.as_ref().map(|p| p.probe_recipes()));
    let windows = batch.add(r.native_windows.as_ref().map(|p| p.probe_recipes()));
    let masonry = batch.add(r.native_masonry.as_ref().map(|p| p.probe_recipes()));
    let metals = batch.add(r.native_metals.as_ref().map(|p| p.probe_recipes()));
    let finish = batch.add(r.native_finish.as_ref().map(|p| p.probe_recipes()));
    let paint = batch.add(r.native_paint.as_ref().map(|p| p.probe_recipes()));
    let shops = batch.add(r.native_shop_signs.as_ref().map(|p| p.probe_recipes()));
    let trees = batch.add(r.standing_trees.as_ref().map(|p| p.probe_recipes()));
    let lamps = batch.add(r.street_lamps.as_ref().map(|p| p.probe_recipes()));
    let trams = batch.add(r.tram_service.as_ref().map(|p| p.probe_recipes()));
    let cranks = batch.add(r.city_cycles.as_ref().and_then(|p| p.probe_cranks()));
    let signals = batch.add(r.signal_heads.as_ref().map(|p| p.probe_recipes()));
    let (built, checks) = street_variants::prepare::<COUNT, _, _>(
        r,
        |i| {
            batch.items[i].map(|p| {
                let [colour] = super::prepare(&r.device, [p], None)?;
                Ok::<_, anyhow::Error>(colour)
            })
        },
        street_variants::pop,
    );
    let result = (|| -> Result<Pipelines> {
        let mut data: Slots<Colour> = std::array::from_fn(|_| None);
        for (slot, value) in data.iter_mut().zip(built) {
            *slot = value.transpose()?;
        }
        let [world] = take(&mut data, world).context("Source probe scene absent")?;
        let cooked = Pipelines {
            world,
            stone: take(&mut data, stone),
            display: take(&mut data, display),
            windows: take(&mut data, windows),
            masonry: take(&mut data, masonry),
            metals: take(&mut data, metals),
            finish: take(&mut data, finish),
            paint: take(&mut data, paint),
            shops: take(&mut data, shops),
            trees: take(&mut data, trees),
            lamps: take(&mut data, lamps),
            trams: take(&mut data, trams),
            cranks: take(&mut data, cranks),
            signals: take(&mut data, signals),
        };
        ensure!(
            data.iter().all(Option::is_none),
            "unclaimed MIRROR material"
        );
        cooked.check(r)?;
        Ok(cooked)
    })();
    (result, checks)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_probe_keeps_separate_cranks_before_the_twelve_signal_colours() {
        let mut work = Batch::new();
        let colours: [usize; 18] = std::array::from_fn(|i| i);
        let earlier = work.add(Some(colours));
        let crank = work.add(Some([18]));
        let expected = std::array::from_fn::<_,12,_>(|i| 19 + i);
        let signals = work.add(Some(expected));
        assert_eq!(work.used, COUNT);
        assert_eq!(take(&mut work.items, signals), Some(expected));
        assert_eq!(take(&mut work.items, crank), Some([18]));
        assert_eq!(take(&mut work.items, earlier), Some(colours));
        assert!(work.items.into_iter().all(|v| v.is_none()));
    }
    #[test]
    fn absent_families_never_reorder_or_lose_the_twelve_signal_colours() {
        for absent in [false, true] {
            let mut work = Batch::new();
            let world = work.add(Some([1]));
            let stone = work.add((!absent).then_some([2]));
            let windows = work.add(Some([3, 4, 5]));
            let expected: [usize; 12] = std::array::from_fn(|i| 20 + i);
            let signals = work.add(Some(expected));
            assert_eq!(take(&mut work.items, signals), Some(expected));
            assert_eq!(take(&mut work.items, stone), (!absent).then_some([2]));
            assert_eq!(take(&mut work.items, world), Some([1]));
            assert_eq!(take(&mut work.items, windows), Some([3, 4, 5]));
            assert!(work.items.into_iter().all(|v| v.is_none()));
        }
    }
}
