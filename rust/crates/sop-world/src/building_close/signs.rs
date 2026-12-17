//! Mapped frontage identities remain pinned through whole-wall publication.
use anyhow::{Result, ensure};
use std::{
    io::Read,
    sync::{Arc, Mutex},
};
pub const BYTES: usize = 349504;
#[derive(Default, Copy, Clone)]
struct Entry {
    key: i32,
    users: u32,
    last: u64,
}
struct Slots {
    clock: u64,
    entries: [Entry; 58],
}
#[derive(Clone)]
pub struct Pool(Arc<Mutex<Slots>>);
impl Default for Pool {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Slots {
            clock: 0,
            entries: [Entry::default(); 58],
        })))
    }
}
pub const POOL_BYTES: usize = size_of::<Mutex<Slots>>() + 64;
pub struct Print {
    pool: Pool,
    key: i32,
    slot: u8,
    rgba: Vec<u8>,
}
impl Print {
    pub fn slot(&self) -> u8 {
        self.slot
    }
    pub fn pixels(&self) -> &[u8] {
        &self.rgba
    }
}
impl Drop for Print {
    fn drop(&mut self) {
        let mut slots = self.pool.0.lock().unwrap_or_else(|e| e.into_inner());
        slots.clock = slots.clock.saturating_add(1);
        let last = slots.clock;
        let entry = &mut slots.entries[self.slot as usize - 6];
        entry.users -= 1;
        entry.last = last;
    }
}
/// A drawn page can outlive the selected wall while its replacement waits for
/// physics or GPU credit. Keep its slots pinned without retaining the pixels.
pub struct PagePins {
    pool: Pool,
    mask: u64,
}
impl Drop for PagePins {
    fn drop(&mut self) {
        let mut slots = self.pool.0.lock().unwrap_or_else(|e| e.into_inner());
        slots.clock = slots.clock.saturating_add(1);
        let last = slots.clock;
        for (i, e) in slots.entries.iter_mut().enumerate() {
            if self.mask & (1 << i) != 0 {
                e.users -= 1;
                e.last = last;
            }
        }
    }
}
impl Pool {
    pub fn pin_page<'a>(&self, prints: impl Iterator<Item = &'a Print>) -> Option<PagePins> {
        let mut mask = 0u64;
        for p in prints {
            assert!(Arc::ptr_eq(&p.pool.0, &self.0));
            mask |= 1 << (p.slot - 6);
        }
        if mask == 0 {
            return None;
        }
        let mut slots = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for (i, e) in slots.entries.iter_mut().enumerate() {
            if mask & (1 << i) != 0 {
                e.users += 1;
            }
        }
        Some(PagePins {
            pool: self.clone(),
            mask,
        })
    }

    fn acquire(&self, key: i32) -> Option<Print> {
        let mut slots = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let i = slots
            .entries
            .iter()
            .position(|e| e.key == key)
            .or_else(|| {
                slots
                    .entries
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.users == 0)
                    .min_by_key(|(_, e)| e.last)
                    .map(|(i, _)| i)
            })?;
        let e = &mut slots.entries[i];
        e.key = key;
        e.users += 1;
        Some(Print {
            pool: self.clone(),
            key,
            slot: i as u8 + 6,
            rgba: Vec::new(),
        })
    }
    pub(super) async fn wall(
        &self,
        wall: &super::Wall,
        assets: &impl crate::AssetSource,
        limit: usize,
        cancelled: &impl Fn() -> bool,
    ) -> Result<Vec<Print>> {
        let mut prints = Vec::<Print>::new();
        for &[_, _, word] in &wall.shops {
            let key = word as i32 / 64;
            if key == 0 || prints.iter().any(|p| p.key == key) {
                continue;
            }
            let Some(mut print) = self.acquire(key) else {
                continue;
            };
            ensure!(
                !cancelled()
                    && (prints.len() + 1) * (BYTES + size_of::<Print>()) + 1024 * 1024 <= limit,
                "sign preparation credit or cancellation"
            );
            let bytes = assets
                .read(&format!("native-frontage-art/{key}.bin"))
                .await?;
            ensure!(
                (33..=512 * 1024).contains(&bytes.len()),
                "shop print length"
            );
            let mut reader = flate2::read::ZlibDecoder::new(&bytes[32..]);
            print.rgba.try_reserve_exact(BYTES)?;
            print.rgba.resize(BYTES, 0);
            reader.read_exact(&mut print.rgba)?;
            ensure!(
                reader.read(&mut [0])? == 0
                    && reader.total_in() == (bytes.len() - 32) as u64
                    && crate::asset_hash::sha256(&print.rgba) == bytes[..32],
                "shop print digest or mip length"
            );
            prints.try_reserve_exact(1)?;
            prints.push(print);
        }
        Ok(prints)
    }
}
pub(super) fn resolve(prints: &[Print], code: i32) -> (i32, i32) {
    if code < 64 {
        return (code, 0);
    }
    let word = code % 64;
    (
        if word == 63 { -1 } else { word },
        prints
            .iter()
            .find(|p| p.key == code / 64)
            .map_or(0, |p| i32::from(p.slot)),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slots_pin_names_and_reuse_only_idle() {
        let pool = Pool::default();
        let mut live = (1..=58)
            .map(|i| pool.acquire(i).unwrap())
            .collect::<Vec<_>>();
        let first = pool.acquire(1).unwrap();
        assert_eq!(first.slot(), 6);
        live.remove(0);
        assert!(pool.acquire(59).is_none());
        let page = pool.pin_page(std::iter::once(&first));
        drop(first);
        assert!(pool.acquire(59).is_none());
        drop(page);
        assert_eq!(pool.acquire(59).unwrap().slot(), 6);
        assert_eq!(resolve(&live, 2 * 64 + 63), (-1, 7));
    }
}
