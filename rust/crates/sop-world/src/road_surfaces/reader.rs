use super::{Patch, Prepared};
use anyhow::{Result, ensure};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug)]
pub struct Tile {
    pub key: String,
    pub patches: Vec<usize>,
}
#[derive(Debug)]
pub struct File {
    patches: Vec<Patch>,
    /// Source Map insertion order; each list retains file patch order.
    tiles: Vec<Tile>,
    lookup: BTreeMap<String, usize>,
}
impl File {
    pub(crate) fn allocation_bytes(&self) -> usize {
        self.patches.capacity()*size_of::<Patch>() + self.tiles.capacity()*size_of::<Tile>()
            + self.patches.iter().map(|p| p.id.capacity()+p.weights.capacity()
                + p.heights.as_ref().map_or(0, |h|h.capacity()*8)).sum::<usize>()
            + self.tiles.iter().map(|t|t.key.capacity()+t.patches.capacity()*size_of::<usize>()).sum::<usize>()
            + self.lookup.keys().map(|key|key.capacity()+256+11*size_of::<(String,usize)>()).sum::<usize>()
    }
    pub(super) fn single(mut self) -> (Patch,Vec<Tile>) {
        debug_assert_eq!(self.patches.len(),1);
        (self.patches.pop().expect("single validated patch"),self.tiles)
    }
    pub fn patches(&self) -> &[Patch] {
        &self.patches
    }
    pub fn tiles(&self) -> &[Tile] {
        &self.tiles
    }
    pub fn indices(&self, key: &str) -> Option<&[usize]> {
        self.lookup
            .get(key)
            .map(|&i| self.tiles[i].patches.as_slice())
    }
    /// Borrow shared patches through the source-ordered tile list, without
    /// cloning geometry or allocating an intermediate patch vector.
    pub fn prepare_tile(&self, key: &str, reference: f64) -> Result<Option<Prepared<'_>>> {
        self.indices(key)
            .map(|a| Prepared::indexed(&self.patches, Some(a), reference))
            .transpose()
    }
}
fn finite<const N: usize>(value: Option<&Value>) -> Option<[f64; N]> {
    let a = value?.as_array()?;
    if a.len() != N {
        return None;
    }
    let mut out = [0.; N];
    for (o, v) in out.iter_mut().zip(a) {
        *o = v.as_f64().filter(|v| v.is_finite())?;
    }
    Some(out)
}
fn dims(p: &Value) -> Option<[usize; 2]> {
    let n = finite::<2>(p.get("n"))?;
    n.iter()
        .all(|v| v.fract() == 0. && (2. ..=128.).contains(v))
        .then_some([n[0] as usize, n[1] as usize])
}
fn tile_key(s: &str) -> bool {
    s.split_once('_').is_some_and(|(a, b)| {
        !a.is_empty() && !b.is_empty() && a.bytes().chain(b.bytes()).all(|b| b.is_ascii_digit())
    })
}
fn whitespace(b: u8) -> bool {
    matches!(b, 9 | 10 | 12 | 13 | 32)
}
/// WHATWG forgiving-base64 decode used by atob: ASCII whitespace and missing
/// padding are accepted; trailing nonzero pad bits are discarded, not rejected.
fn bytes(text: &str, expected: usize) -> Result<Option<Vec<u8>>> {
    ensure!(text.len() <= 256 * 1024, "road surface packed-text budget");
    let mut chars = text.bytes().filter(|&b| !whitespace(b));
    let mut len = chars.clone().count();
    if len % 4 == 0 {
        if chars.clone().next_back() == Some(b'=') {
            chars.next_back();
            len -= 1;
        }
        if chars.clone().next_back() == Some(b'=') {
            chars.next_back();
            len -= 1;
        }
    }
    if len % 4 == 1 || len * 6 / 8 != expected {
        return Ok(None);
    }
    let mut out = Vec::new();
    out.try_reserve_exact(expected)?;
    let mut acc = 0u32;
    let mut bits = 0;
    for b in chars {
        let value = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Ok(None),
        };
        acc = (acc << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Ok(Some(out))
}

/// Source shape/build acceptance. Resource refusal is Err, distinct from an
/// invalid/stale source file (None). The borrowed JSON input has its own decoder
/// budget; this function preflights all additional retained and scratch storage.
pub fn read(value: &Value, area: &str, built: Option<&str>) -> Result<Option<File>> {
    let Some(built) = built.filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if value.get("version").and_then(Value::as_f64) != Some(1.)
        || value.get("area").and_then(Value::as_str) != Some(area)
        || value.get("built").and_then(Value::as_str) != Some(built)
    {
        return Ok(None);
    }
    let Some(patches) = value.get("patches").and_then(Value::as_array) else {
        return Ok(None);
    };
    read_patches(patches, area, built, None)
}

pub(super) fn read_patches(patches:&[Value], area:&str, built:&str, mut packed: Option<&mut Option<super::trial::Deltas>>) -> Result<Option<File>> {
    ensure!(
        patches.len() <= 4096,
        "road surface file patch-count budget"
    );
    ensure!(
        area.len() <= 4096 && built.len() <= 128,
        "road surface metadata budget"
    );
    let mut refs = 0usize;
    let mut admission = patches.len() * (std::mem::size_of::<Patch>() + 1024);
    for p in patches {
        let Some(id) = p.get("id").and_then(Value::as_str) else {
            return Ok(None);
        };
        let Some([nx, ny]) = dims(p) else {
            return Ok(None);
        };
        let Some(tiles) = p.get("tiles").and_then(Value::as_array) else {
            return Ok(None);
        };
        if tiles.is_empty() {
            return Ok(None);
        }
        ensure!(
            id.len() <= 4096 && tiles.len() <= 65536,
            "road surface id/reference budget"
        );
        refs = refs
            .checked_add(tiles.len())
            .ok_or_else(|| anyhow::anyhow!("road surface reference overflow"))?;
        ensure!(refs <= 131072, "road surface total reference budget");
        admission += id.len() + nx * ny * 11;
        for tile in tiles {
            let Some(key) = tile.as_str() else {
                return Ok(None);
            };
            if !tile_key(key) {
                return Ok(None);
            }
            ensure!(key.len() <= 128, "road surface tile-key budget");
            // Includes source-order Vec capacity, duplicate key strings, BTree
            // nodes and per-patch duplicate-check nodes, and Vec growth overlap.
            admission += 4096 + 2 * key.len();
        }
        ensure!(
            admission <= 64 * 1024 * 1024,
            "road surface reader byte budget"
        );
    }
    let mut out = File {
        patches: Vec::new(),
        tiles: Vec::new(),
        lookup: BTreeMap::new(),
    };
    out.patches.try_reserve_exact(patches.len())?;
    out.tiles.try_reserve_exact(refs)?;
    let mut ids = BTreeSet::new();
    for p in patches {
        let id = p["id"].as_str().unwrap();
        if !ids.insert(id) {
            return Ok(None);
        }
        let [nx, ny] = dims(p).unwrap();
        let Some(box_) = finite::<4>(p.get("box")) else {
            return Ok(None);
        };
        if !box_.iter().all(|v| v.fract() == 0.)
            || box_[2] - box_[0] != (nx - 1) as f64
            || box_[3] - box_[1] != (ny - 1) as f64
        {
            return Ok(None);
        }
        let weights = if let Some(text) = p.get("weights").and_then(Value::as_str) {
            let Some(w) = bytes(text, nx * ny)? else {
                return Ok(None);
            };
            w
        } else {
            let Some(a) = p.get("weights").and_then(Value::as_array) else {
                return Ok(None);
            };
            if a.len() != nx * ny {
                return Ok(None);
            }
            let mut w = Vec::new();
            w.try_reserve_exact(a.len())?;
            for v in a {
                let Some(v) = v
                    .as_f64()
                    .filter(|v| v.fract() == 0. && (0. ..=255.).contains(v))
                else {
                    return Ok(None);
                };
                w.push(v as u8);
            }
            w
        };
        if weights.iter().enumerate().any(|(i, &w)| {
            w != 0 && (i < nx || i >= nx * (ny - 1) || i % nx == 0 || i % nx == nx - 1)
        }) {
            return Ok(None);
        }
        let (heights, z, lower_only) = if let Some(h) = p.get("heights") {
            if p.get("z").is_some() {
                return Ok(None);
            }
            let lower = match p.get("lowerOnly") {
                None => None,
                Some(Value::Bool(true)) => Some(true),
                _ => return Ok(None),
            };
            let mut heights = Vec::new();
            heights.try_reserve_exact(nx * ny)?;
            if let Some(a) = h.as_array() {
                if a.len() != nx * ny {
                    return Ok(None);
                }
                for v in a {
                    let Some(v) = v.as_f64().filter(|v| v.is_finite()) else {
                        return Ok(None);
                    };
                    heights.push(v);
                }
            } else {
                let Some(base) = h
                    .get("base")
                    .and_then(Value::as_f64)
                    .filter(|v| v.is_finite())
                else {
                    return Ok(None);
                };
                let Some(step) = h
                    .get("step")
                    .and_then(Value::as_f64)
                    .filter(|v| v.is_finite() && *v > 0.)
                else {
                    return Ok(None);
                };
                let Some(text) = h.get("data").and_then(Value::as_str) else {
                    return Ok(None);
                };
                let Some(raw) = bytes(text, nx * ny * 2)? else {
                    return Ok(None);
                };
                let data=super::trial::Deltas {base,step,raw};
                if !data.expand(nx, &mut heights){return Ok(None);}
                if let Some(slot)=packed.as_deref_mut(){*slot=Some(data);}
            }
            (Some(heights), None, lower)
        } else {
            let Some(z) = finite::<6>(p.get("z")) else {
                return Ok(None);
            };
            (None, Some(z), None)
        };
        let mut seen = BTreeSet::new();
        for key in p["tiles"].as_array().unwrap() {
            let key = key.as_str().unwrap();
            if !seen.insert(key) {
                return Ok(None);
            }
            let index = if let Some(&i) = out.lookup.get(key) {
                i
            } else {
                let i = out.tiles.len();
                out.lookup.insert(key.to_owned(), i);
                out.tiles.push(Tile {
                    key: key.to_owned(),
                    patches: Vec::new(),
                });
                i
            };
            out.tiles[index].patches.push(out.patches.len());
        }
        out.patches.push(Patch {
            id: id.to_owned(),
            r#box: box_,
            n: [nx, ny],
            weights,
            heights,
            z,
            lower_only,
        });
    }
    Ok(Some(out))
}
