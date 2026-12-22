//! Mapped frontage identities remain pinned through whole-wall publication.
use anyhow::{Result, ensure};
use std::{
    io::Read,
    sync::{Arc, Mutex},
};
/// A print as stored: seven levels of 512 by 128, the sign by day above what of it glows.
pub const BYTES: usize = 349504;
/// The same after `letter`: seven levels of 512 by 64 for the names' part of the art sheet.
pub const LETTERED: usize = BYTES / 2;
/// How the printed sign is made, which decides the body it hangs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Make {
    Painted,
    Lightbox,
    Cut,
    Neon,
}
/// What the geometry needs to know of a mapped name.
#[derive(Clone, Copy, Debug)]
pub struct Name {
    pub slot: u8,
    pub make: Make,
    /// The lettering's box in the print, in texels from its top left.
    pub ink: [f64; 4],
    /// sRGB of the board and of the letters.
    pub board: [u8; 3],
    pub letters: [u8; 3],
    /// Past midnight counts on from 24.
    pub closes: u32,
}
/// Turns a print into the sheet's convention: colour, and in alpha the cut-out below one
/// half and the glow above it. Only a lightbox keeps its board; other names become letters
/// that stand on modelled bodies.
fn letter(rgba: &mut Vec<u8>, slot: u8) -> Name {
    let at = |rgba: &[u8], x: usize, y: usize| -> [u8; 3] {
        let i = (y * 512 + x) * 4;
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    };
    let closes = u32::from(at(rgba, 1, 32)[0]).div_ceil(5).clamp(1, 30);
    let lit = |rgba: &[u8], x: usize, y: usize| at(rgba, x, y + 64)[0];
    let board = at(rgba, 20, 12);
    let lightbox = lit(rgba, 20, 12) > 60;
    let far = |c: [u8; 3]| (0..3).map(|k| c[k].abs_diff(board[k])).max().unwrap_or(0);
    let mut top = 0;
    let mut letters = [255; 3];
    let mut ink = [512usize, 64, 0, 0];
    for y in 6..58 {
        for x in 10..502 {
            let here = if lightbox { far(at(rgba, x, y)) } else { lit(rgba, x, y) };
            if here > top {
                top = here;
                letters = at(rgba, x, y);
            }
            if here > 60 {
                ink = [ink[0].min(x), ink[1].min(y), ink[2].max(x + 1), ink[3].max(y + 1)];
            }
        }
    }
    if ink[2] <= ink[0] {
        ink = [128, 12, 384, 52];
    }
    let make = match top {
        _ if lightbox => Make::Lightbox,
        241.. => Make::Neon,
        171.. => Make::Cut,
        _ => Make::Painted,
    };
    let glow = match make {
        Make::Neon => 1.,
        Make::Cut => 0.8,
        _ => 0.5,
    };
    let (mut read, mut write) = (0, 0);
    for level in 0..7 {
        let (width, height) = (512usize >> level, 64usize >> level);
        let half = width * height * 4;
        for i in (0..half).step_by(4) {
            let shine = rgba[read + half + i];
            let (colour, alpha) = if lightbox {
                ([rgba[read + i], rgba[read + i + 1], rgba[read + i + 2]], 0.5 + 0.5 * glow)
            } else {
                let c = (f32::from(shine) / f32::from(top.max(1))).min(1.);
                (letters, if c < 0.5 { c * 0.5 } else { 0.25 + (c - 0.5) * (0.5 + glow) })
            };
            rgba[write + i..write + i + 3].copy_from_slice(&colour);
            rgba[write + i + 3] = (alpha * 255. + 0.5) as u8;
        }
        read += half * 2;
        write += half;
    }
    rgba.truncate(write);
    rgba.shrink_to_fit();
    Name { slot, make, ink: ink.map(|n| n as f64), board, letters, closes }
}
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
    name: Option<Name>,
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
            name: None,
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
            let slot = print.slot;
            print.name = Some(letter(&mut print.rgba, slot));
            prints.try_reserve_exact(1)?;
            prints.push(print);
        }
        Ok(prints)
    }
}
/// Marks a named restaurant that cooks Vietnamese food, in place of its trade's word.
pub(crate) const NOODLES: i32 = 62;
/// Whether a restaurant cooks Vietnamese food, going by its name: the map's kind of kitchen
/// did not survive into the game's list. Names hold for every catalogue; shop numbers don't.
pub(crate) fn vietnamese(label: &str) -> bool {
    let plain = label.to_lowercase();
    if ["sushi", "ramen", "korea", "korej", "thai"].iter().any(|w| plain.contains(w)) {
        return false;
    }
    let words = plain.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).collect::<Vec<_>>();
    words.iter().any(|w| {
        matches!(*w, "pho" | "phở" | "phỏ" | "bun" | "bún" | "nem" | "hanoi" | "saigon" | "banhmi")
            || w.starts_with("viet")
            || w.ends_with("viet")
            || w.starts_with("asijsk")
    }) || words.windows(2).any(|p| {
        matches!((p[0], p[1]), ("hà", "nội") | ("ha", "noi") | ("sai", "gon") | ("asia", "food"))
            || matches!(p[0], "banh" | "bánh") && matches!(p[1], "mi" | "mì")
    })
}
/// Whether a wall's shop is such a restaurant.
pub(super) fn noodles(code: i32) -> bool {
    code >= 64 && code % 64 == NOODLES
}
/// The trade word, the shop's number on the map (0 for none) and its lettered name.
pub(super) fn resolve(prints: &[Print], code: i32) -> (i32, u32, Option<Name>) {
    if code < 64 {
        return (code, 0, None);
    }
    // Its sign is a restaurant's.
    let word = if noodles(code) { 5 } else { code % 64 };
    (
        if word == 63 { -1 } else { word },
        code as u32 / 64,
        prints.iter().find(|p| p.key == code / 64).and_then(|p| p.name),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn noodle_bars_are_known_by_name() {
        for name in [
            "Van's Pho", "Phở Bu", "PhoViet 68", "banh-mi-ba", "Mr. Bánh Mì", "Vietnamská restaurace moon",
            "Hà Nội", "Sen Viet", "Asia Food", "Pho.cz", "Wanhao - Asijská Restaurace", "Bún Cá Hải Phòng",
        ] {
            assert!(vietnamese(name), "{name}");
        }
        for name in ["Sklizeno", "U Černého vola", "Photo bar", "Nemo", "Viet Thai Sushi", "Bunkr", "Hana"] {
            assert!(!vietnamese(name), "{name}");
        }
        let words = &super::super::tables().words;
        assert!(words[5] == "RESTAURACE" && words.len() <= NOODLES as usize);
        assert!(matches!(resolve(&[], 7757 * 64 + NOODLES), (5, 7757, None)));
        assert!(noodles(7757 * 64 + NOODLES) && !noodles(NOODLES) && !noodles(7757 * 64 + 5));
    }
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
        let (word, shop, name) = resolve(&live, 2 * 64 + 63);
        assert_eq!((word, shop), (-1, 2));
        assert!(name.is_none(), "no print read yet");
    }
    /// A print with a bar for its lettering, as the offline printer lays it out.
    fn print(board: [u8; 3], ink: [u8; 3], panel: u8, glow: u8) -> Vec<u8> {
        let mut out = Vec::new();
        for level in 0..7 {
            let (width, height) = (512usize >> level, 128usize >> level);
            for y in 0..height {
                for x in 0..width {
                    let (x, y) = (x << level, y << level);
                    let bar = (100..400).contains(&x) && (20..44).contains(&(y % 64));
                    let c = match (y < 64, bar) {
                        _ if x < 4 => [115, 0, 0],
                        (true, true) => ink,
                        (true, false) => board,
                        (false, true) => [glow; 3],
                        (false, false) => [panel; 3],
                    };
                    out.extend([c[0], c[1], c[2], 255]);
                }
            }
        }
        out
    }
    #[test]
    fn prints_become_letters_for_the_sheet() {
        for (panel, glow, make) in [
            (0, 140, Make::Painted), (255, 255, Make::Lightbox), (0, 217, Make::Cut), (0, 255, Make::Neon),
        ] {
            let mut rgba = print([20, 60, 40], [240, 200, 90], panel, glow);
            assert_eq!(rgba.len(), BYTES);
            let name = letter(&mut rgba, 9);
            assert_eq!(rgba.len(), LETTERED);
            assert_eq!((name.make, name.slot, name.closes), (make, 9, 23));
            assert_eq!(name.ink, [100., 20., 400., 44.]);
            assert_eq!((name.board, name.letters), ([20, 60, 40], [240, 200, 90]));
            let alpha = |x: usize, y: usize| rgba[(y * 512 + x) * 4 + 3];
            assert!(alpha(200, 30) > 128);
            assert_eq!(alpha(50, 30) > 64, make == Make::Lightbox, "only a lightbox keeps its board");
        }
    }
}
