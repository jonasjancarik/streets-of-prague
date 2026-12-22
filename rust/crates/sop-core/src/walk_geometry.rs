//! Experimental offline records only. No graph identity, placement or support readiness.
//! One little-endian record per edge. Compare the entire input prefix before reading
//! derived fields. Counts and allocations come exclusively from bounded current inputs.
use crate::network::{Point, Polyline};

pub type Tile = [i32; 2];
pub const MAX_RECORD: usize = 256 * 1024;
const VERSION: &[u8] = b"SOPW\x01";

/// Stable FNV-1a for local change detection and accidental damage, not authentication.
pub fn fingerprint(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}

#[derive(Clone, Copy)]
pub struct Grid {
    pub origin: Point,
    pub tile: f64,
}

pub struct Source<'a> {
    pub id: &'a str,
    pub pts: &'a [Point],
    pub width: f64,
    pub grid: Grid,
}

impl<'a> Source<'a> {
    /// Cover the full path, including the side probes, road half-width and
    /// spawn_cursor's two metre margin. A missing tile must cause fallback.
    pub fn tiles(&self) -> Option<Vec<Tile>> {
        let Grid { origin, tile } = self.grid;
        if !(2..=4096).contains(&self.pts.len()) || !(1..=512).contains(&self.id.len())
            || !self.width.is_finite() || self.width <= 0. || !tile.is_finite() || tile <= 0.
        {
            return None;
        }
        let margin = 2. + 14_f64.max(self.width / 2.);
        let mut lo = [i32::MAX; 2];
        let mut hi = [i32::MIN; 2];
        for p in self.pts {
            for i in 0..2 {
                let a = ((p[i] - margin + origin[i]) / tile).floor();
                let b = ((p[i] + margin + origin[i]) / tile).floor();
                if !(a >= i32::MIN as f64 && b <= i32::MAX as f64) {
                    return None;
                }
                lo[i] = lo[i].min(a as i32);
                hi[i] = hi[i].max(b as i32);
            }
        }
        let span = |i: usize| hi[i].abs_diff(lo[i]).checked_add(1);
        if span(0)?.checked_mul(span(1)?)? > 256 {
            return None;
        }
        let mut tiles = Vec::new();
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                tiles.push([x, y]);
            }
        }
        Some(tiles)
    }

    /// Supply fresh whole-file fingerprints, including every source copy in the envelope.
    pub fn key(&self, mut revision: impl FnMut(Tile) -> Option<u64>) -> Option<Key<'a>> {
        let tiles = self.tiles()?;
        let mut prefix = VERSION.to_vec();
        prefix.extend((self.id.len() as u32).to_le_bytes());
        prefix.extend(self.id.as_bytes());
        for v in [self.grid.origin[0], self.grid.origin[1], self.grid.tile, self.width] {
            prefix.extend(v.to_le_bytes());
        }
        prefix.extend((self.pts.len() as u32).to_le_bytes());
        for v in self.pts.iter().flatten() {
            prefix.extend(v.to_le_bytes());
        }
        prefix.extend((tiles.len() as u32).to_le_bytes());
        for &t in &tiles {
            prefix.extend(t[0].to_le_bytes());
            prefix.extend(t[1].to_le_bytes());
            prefix.extend(revision(t)?.to_le_bytes());
        }
        Some(Key { prefix, tiles, pts: self.pts })
    }
}

pub struct Key<'a> {
    prefix: Vec<u8>,
    tiles: Vec<Tile>,
    pub(crate) pts: &'a [Point],
}

pub struct Samples {
    pub length: f64,
    /// Both arrays use Polyline indexing, including the leading zero angle.
    pub cum: Vec<f64>,
    pub angs: Vec<f64>,
}

impl Key<'_> {
    pub fn dependencies(&self) -> &[Tile] {
        &self.tiles
    }

    pub fn build(&self) -> Option<Vec<u8>> {
        let path = Polyline::new(self.pts.to_vec()).ok()?;
        let mut bytes = self.prefix.clone();
        bytes.extend(path.length().to_le_bytes());
        for x in path.cum().iter().chain(path.angs()) {
            bytes.extend(x.to_le_bytes());
        }
        let checksum = fingerprint(&bytes);
        bytes.extend(checksum.to_le_bytes());
        Some(bytes)
    }

    /// None means use the ordinary builder. Never accept a partial record.
    pub fn decode(&self, bytes: &[u8]) -> Option<Samples> {
        let n = self.pts.len();
        if bytes.len() > MAX_RECORD || bytes.len() != self.prefix.len() + 16 * (n + 1)
            || !bytes.starts_with(&self.prefix)
        {
            return None;
        }
        let (body, tail) = bytes.split_at(bytes.len() - 8);
        if fingerprint(body).to_le_bytes() != tail {
            return None;
        }
        let mut values = body[self.prefix.len()..].chunks_exact(8)
            .map(|v| f64::from_le_bytes(v.try_into().unwrap()));
        let length = values.next()?;
        let cum: Vec<_> = values.by_ref().take(n).collect();
        let angs: Vec<_> = values.collect();
        if !length.is_finite() || cum[0].to_bits() != 0 || angs[0].to_bits() != 0
            || cum[n - 1].to_bits() != length.to_bits()
            || cum.windows(2).any(|p| !p[1].is_finite() || p[1] < p[0])
            || angs.iter().any(|a| !a.is_finite() || a.abs() > std::f64::consts::PI)
        {
            return None;
        }
        Some(Samples { length, cum, angs })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_record_and_local_invalidation() {
        let mut edge = Source {
            id: "a", width: 3., pts: &[[20., 50.], [20., 50.], [90., 50.]],
            grid: Grid { origin: [0.; 2], tile: 100. },
        };
        let key = edge.key(|_| Some(1)).unwrap();
        assert_eq!(key.dependencies(), &[[0, 0], [1, 0]]);
        let mut bytes = key.build().unwrap();
        assert_eq!(key.decode(&bytes).unwrap().cum, [0., 0., 70.]);
        let path = key.decode_path(&bytes).unwrap();
        let original = Polyline::new(edge.pts.to_vec()).unwrap();
        for station in [-1., 0., 0.01, 35., 70., 71.] {
            let at = |p: &Polyline| {
                let v = p.at(station);
                [v.x, v.y, v.ang].map(f64::to_bits)
            };
            assert_eq!(at(&path), at(&original));
        }
        for i in 0..bytes.len() {
            assert!(key.decode_path(&bytes[..i]).is_none());
        }
        for x in 0..3 {
            let changed = edge.key(|t| Some(if t == [x, 0] { 2 } else { 1 })).unwrap();
            assert_eq!(changed.decode_path(&bytes).is_some(), x == 2);
        }
        assert!(edge.key(|_| None).is_none());
        let i = bytes.len() - 9;
        bytes[i] ^= 1;
        assert!(key.decode(&bytes).is_none());
        bytes[i] ^= 1;
        edge.width = 4.;
        assert!(edge.key(|_| Some(1)).unwrap().decode(&bytes).is_none());
        bytes.push(0);
        assert!(key.decode(&bytes).is_none());
    }
}
