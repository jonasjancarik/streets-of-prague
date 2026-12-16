//! Source bridgeSurfacePreview.ts and stationTracks.ts. Optional inputs are
//! accepted as whole files for one map build. Never splice a valid subset
//! out of a malformed file, or enable station tracks without its bridge file.
use crate::{
    MapIndex, TileMetadata,
    bounded::Polygon,
    road_surfaces,
    static_tram::{DeckRail, StationDeckTracks},
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

pub const FILE_LIMIT: usize = 1024 * 1024;
#[cfg(test)]
mod tests;
type Levels<T> = BTreeMap<String, T>;
type Nodes = Vec<(usize, f64)>;
#[derive(Debug)]
struct Approach {
    pads: [bool; 256],
    ground: Nodes,
    decks: Levels<Nodes>,
}
#[derive(Debug)]
pub struct Preview {
    allocation: std::sync::OnceLock<usize>,
    bridge_digest: [u8; 32],
    station_digest: Option<[u8; 32]>,
    area: String,
    built: String,
    decks: BTreeMap<String, Levels<Vec<Polygon>>>,
    tracks: BTreeMap<String, Vec<DeckRail>>,
    approaches: BTreeMap<String, Approach>,
    spans: BTreeMap<String, Vec<(f64, i32)>>,
    station: Option<BTreeMap<String, StationDeckTracks>>,
    ground: road_surfaces::File,
}
fn document(bytes: &[u8], area: &str, built: &str) -> Option<Value> {
    if built.is_empty() || bytes.len() > FILE_LIMIT {
        return None;
    }
    let value: Value = serde_json::from_slice(bytes).ok()?;
    (value.get("version")?.as_f64() == Some(1.)
        && value.get("area")?.as_str()? == area
        && value.get("built")?.as_str()? == built)
        .then_some(value)
}
fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}
fn tile(key: &str) -> bool {
    key.split_once('_')
        .is_some_and(|(x, y)| digits(x) && digits(y))
}
fn level(key: &str) -> bool {
    !key.starts_with('0') && digits(key)
}
fn table<T>(
    v: &Value,
    key: fn(&str) -> bool,
    parse: impl Fn(&Value) -> Option<T>,
) -> Option<BTreeMap<String, T>> {
    v.as_object()?
        .iter()
        .map(|(k, row)| {
            if !key(k) {
                return None;
            }
            Some((k.clone(), parse(row)?))
        })
        .collect()
}
fn integer(v: &Value, max: f64) -> Option<f64> {
    let n = v.as_f64()?;
    (n.fract() == 0. && n >= 0. && n <= max).then_some(n)
}
fn pair(v: &Value) -> Option<(&Value, &Value)> {
    let [a, b] = v.as_array()?.as_slice() else {
        return None;
    };
    Some((a, b))
}
fn nodes(v: &Value) -> Option<Nodes> {
    v.as_array()?
        .iter()
        .map(|p| {
            let (i, z) = pair(p)?;
            let z = z.as_f64()?;
            // Oversized indices are ignored by Source at application.
            let i = integer(i, f64::MAX)? as usize;
            (100. ..=700.).contains(&z).then_some((i, z))
        })
        .collect()
}
fn approach(v: &Value) -> Option<Approach> {
    let mut pads = [false; 256];
    for p in v.get("pads")?.as_array()? {
        let label = integer(p, 255.)? as usize;
        if label < 2 {
            return None;
        }
        pads[label] = true;
    }
    Some(Approach {
        pads,
        ground: nodes(v.get("ground")?)?,
        decks: table(v.get("decks")?, level, nodes)?,
    })
}
fn span(v: &Value) -> Option<Vec<(f64, i32)>> {
    let mut result = Vec::new();
    let mut last = None;
    for p in v.as_array()? {
        let (x, l) = pair(p)?;
        let x = x.as_f64()?;
        if last.map_or(x != 0., |prev| x <= prev) {
            return None;
        }
        result.push((x, integer(l, i32::MAX as f64)? as i32));
        last = Some(x);
    }
    (result.len() >= 2).then_some(result)
}
fn lines(v: &Value, min: usize) -> Option<Vec<Vec<[f64; 2]>>> {
    let rows = Vec::<Vec<[f64; 2]>>::deserialize(v).ok()?;
    rows.iter().all(|r| r.len() >= min).then_some(rows)
}
fn polygons(v: &Value) -> Option<Vec<Polygon>> {
    v.as_array()?
        .iter()
        .map(|p| lines(p, 3).filter(|r| !r.is_empty()))
        .collect()
}
fn tracks(v: &Value) -> Option<Vec<DeckRail>> {
    v.as_array()?
        .iter()
        .map(|r| {
            let level = integer(r.get("level")?, i32::MAX as f64)? as i32;
            let pts = Vec::<[f64; 2]>::deserialize(r.get("pts")?).ok()?;
            (level > 0 && pts.len() >= 2).then_some(DeckRail { level, pts })
        })
        .collect()
}
fn station(v: &Value) -> Option<StationDeckTracks> {
    Some(StationDeckTracks {
        rails: lines(v.get("rails")?, 2)?,
        platforms: polygons(v.get("platforms")?)?,
        platform_edges: lines(v.get("platformEdges")?, 2)?,
        bridge_tracks: Some(tracks(v.get("bridgeTracks")?)?),
    })
}
impl Preview {
    pub fn read(bytes: &[u8], area: &str, built: &str) -> Option<Self> {
        let mut v = document(bytes, area, built)?;
        let decks = table(v.get("decks")?, tile, |row| {
            table(row, level, |p| polygons(p).filter(|v| !v.is_empty()))
        })?;
        let tracks = table(v.get("tracks")?, tile, tracks)?;
        let approaches = match v.get("approaches") {
            Some(a) => table(a, tile, approach)?,
            None => BTreeMap::new(),
        };
        let spans = match v.get("spans") {
            Some(s) => table(s, |_| true, span)?,
            None => BTreeMap::new(),
        };
        let patches = v
            .get_mut("ground")
            .filter(|p| !p.is_null())
            .map(Value::take)
            .unwrap_or_else(|| Value::Array(Vec::new()));
        v.as_object_mut()?.insert("patches".into(), patches);
        let ground = road_surfaces::read(&v, area, Some(built)).ok()??;
        Some(Self {
            bridge_digest: crate::asset_hash::sha256(bytes),
            allocation: Default::default(),
            station_digest: None,
            area: area.into(),
            built: built.into(),
            decks,
            tracks,
            approaches,
            spans,
            ground,
            station: None,
        })
    }
    pub fn with_station(mut self, bytes: &[u8]) -> Self {
        self.allocation.take();
        self.station = if self.area == "praha" {
            document(bytes, &self.area, &self.built)
                .and_then(|v| table(v.get("tiles")?, tile, station))
        } else {
            None
        };
        self.station_digest = self
            .station
            .as_ref()
            .map(|_| crate::asset_hash::sha256(bytes));
        self
    }
    pub fn station_ready(&self) -> bool {
        self.station.is_some()
    }
    pub(crate) fn identity(&self) -> [u8; 32] {
        let Some(station) = self.station_digest else {
            return self.bridge_digest;
        };
        let mut bytes = [0; 65];
        bytes[0] = 1;
        bytes[1..33].copy_from_slice(&self.bridge_digest);
        bytes[33..].copy_from_slice(&station);
        crate::asset_hash::sha256(&bytes)
    }

    pub fn retained_bytes(&self) -> usize {
        *self.allocation.get_or_init(|| self.measure())
    }

    fn measure(&self) -> usize {
        // Upper bound one complete BTree node (including child links) per
        // entry, even for one-key nested tables. Charge vector capacities.
        fn table_bytes<T>(rows: &Levels<T>, heap: impl Fn(&T) -> usize) -> usize {
            rows.iter()
                .map(|(k, v)| 256 + 11 * size_of::<(String, T)>() + k.capacity() + heap(v))
                .sum()
        }
        let nodes = |v: &Nodes| v.capacity() * size_of::<(usize, f64)>();
        let lines = |v: &Vec<Vec<[f64; 2]>>| {
            v.capacity() * size_of::<Vec<[f64; 2]>>()
                + v.iter().map(|l| l.capacity() * 16).sum::<usize>()
        };
        let polys = |v: &Vec<Polygon>| {
            v.capacity() * size_of::<Polygon>() + v.iter().map(lines).sum::<usize>()
        };
        let rails = |v: &Vec<DeckRail>| {
            v.capacity() * size_of::<DeckRail>()
                + v.iter().map(|l| l.pts.capacity() * 16).sum::<usize>()
        };
        size_of::<Self>()
            + self.area.capacity()
            + self.built.capacity()
            + self.ground.allocation_bytes()
            + table_bytes(&self.decks, |v| table_bytes(v, polys))
            + table_bytes(&self.tracks, rails)
            + table_bytes(&self.approaches, |a| {
                nodes(&a.ground) + table_bytes(&a.decks, nodes)
            })
            + table_bytes(&self.spans, |v| v.capacity() * size_of::<(f64, i32)>())
            + self.station.as_ref().map_or(0, |v| {
                table_bytes(v, |s| {
                    lines(&s.rails)
                        + lines(&s.platform_edges)
                        + polys(&s.platforms)
                        + s.bridge_tracks.as_ref().map_or(0, rails)
                })
            })
    }

    pub(crate) fn street_bytes(
        &self,
        index: &MapIndex,
        drive: &[crate::roads::Street],
        walk: &[crate::roads::Street],
    ) -> Result<usize> {
        ensure!(
            index.area == self.area && index.built == self.built,
            "stale bridge streets"
        );
        drive.iter().chain(walk).try_fold(0usize, |n, edge| {
            let extra = self
                .spans
                .get(&edge.id)
                .map_or(0, |span| size_of_val(span.as_slice()));
            n.checked_add(extra).context("bridge span storage")
        })
    }

    pub(crate) fn patch_streets(
        &self,
        drive: &mut [crate::roads::Street],
        walk: &mut [crate::roads::Street],
    ) {
        for e in drive.iter_mut().chain(walk) {
            if let Some(span) = self.spans.get(&e.id) {
                e.bridge = true;
                e.level = Some(span[0].1);
                e.levels = Some(span.clone());
            }
        }
    }

    pub(crate) fn patch_relief(
        &self,
        index: &MapIndex,
        i: i32,
        j: i32,
        height: &mut [u8],
    ) -> Result<()> {
        ensure!(
            index.area == self.area && index.built == self.built,
            "stale bridge relief"
        );
        if let Some(a) = self.approaches.get(&format!("{i}_{j}")) {
            let n = index.terrain.n;
            a.patch(
                n.checked_mul(n).context("bridge relief grid")?,
                &[],
                Some(height),
                None,
            );
        }
        Ok(())
    }

    pub(crate) fn patch_grid(
        &self,
        index: &MapIndex,
        t: &TileMetadata,
        height: Option<&mut [u8]>,
        levels: Option<&mut [u8]>,
    ) -> Result<()> {
        ensure!(
            index.area == self.area && index.built == self.built,
            "stale bridge lattice"
        );
        if let Some(a) = self.approaches.get(&format!("{}_{}", t.i, t.j)) {
            let n = index.terrain.n;
            a.patch(
                n.checked_mul(n).context("bridge preview grid")?,
                &t.structures,
                height,
                levels,
            );
        }
        Ok(())
    }

    /// Called on private, unpacked worker inputs before constructing either
    /// navigation or geometry. Both buffers are already owned by this tile.
    /// Returned survey fits precede ordinary road trials in tiles.ts.
    pub fn apply<'a>(
        &'a self,
        index: &MapIndex,
        t: &mut TileMetadata,
        height: Option<&mut [u8]>,
        levels: Option<&mut [u8]>,
        credit: usize,
    ) -> Result<Option<road_surfaces::Prepared<'a>>> {
        let mut left = credit;
        self.apply_metered(index, t, height, levels, &mut left)
    }
    pub(crate) fn apply_metered<'a>(
        &'a self,
        index: &MapIndex,
        t: &mut TileMetadata,
        height: Option<&mut [u8]>,
        levels: Option<&mut [u8]>,
        left: &mut usize,
    ) -> Result<Option<road_surfaces::Prepared<'a>>> {
        ensure!(
            index.area == self.area && index.built == self.built,
            "stale bridge preview"
        );
        let key = format!("{}_{}", t.i, t.j);
        let decks = self.decks.get(&key);
        let tracks = self.tracks.get(&key);
        let station = self.station.as_ref().and_then(|s| s.get(&key));
        let approach = self.approaches.get(&key);
        let lookup = |l: i32| decks?.get(&l.to_string());
        // Count each copy even for repeated street ids or structure levels.
        let mut bill = |n: usize| -> Result<()> {
            *left = left.checked_sub(n).context("bridge preview tile credit")?;
            Ok(())
        };
        let lines = |r: &[Vec<[f64; 2]>]| {
            r.iter()
                .map(|line| size_of_val(line) + size_of_val(line.as_slice()))
                .sum::<usize>()
        };
        let polygons = |p: &[Polygon]| {
            p.iter()
                .map(|poly| size_of_val(poly) + lines(poly))
                .sum::<usize>()
        };
        let rails = |r: &[DeckRail]| {
            r.iter()
                .map(|line| size_of_val(line) + size_of_val(line.pts.as_slice()))
                .sum::<usize>()
        };
        if let Some(rows) = tracks {
            bill(rails(rows))?;
        }
        if let Some(s) = station {
            bill(
                lines(&s.rails)
                    + lines(&s.platform_edges)
                    + polygons(&s.platforms)
                    + rails(s.bridge_tracks.as_deref().unwrap_or_default()),
            )?;
        }
        for s in &t.structures {
            if let Some(p) = lookup(s.level) {
                bill(polygons(p))?;
            }
        }
        bill(self.street_bytes(index, &t.drive, &t.walk)?)?;
        let fits = self.ground.prepare_tile(&key, index.reference())?;
        let n = index.terrain.n;
        let size = n.checked_mul(n).context("bridge preview grid")?;
        if let Some(rows) = tracks {
            t.bridge_tracks = Some(rows.clone());
        }
        if let Some(s) = station {
            t.station = Some(s.clone());
        }
        for s in &mut t.structures {
            if let Some(p) = lookup(s.level) {
                s.polys = p.clone();
            }
        }
        self.patch_streets(&mut t.drive, &mut t.walk);
        if let Some(a) = approach {
            if let Some(rows) = &mut t.terraces {
                rows.retain(|p| !a.pads[p.label as usize]);
            }
            if size > 0 {
                a.patch(size, &t.structures, height, levels);
            }
        }
        Ok(fits)
    }
}
impl Approach {
    fn patch(
        &self,
        size: usize,
        structures: &[crate::bounded::Structure],
        height: Option<&mut [u8]>,
        levels: Option<&mut [u8]>,
    ) {
        if let Some(h) = height.filter(|b| size.checked_mul(3) == Some(b.len())) {
            let (values, labels) = h.split_at_mut(2 * size);
            for &(i, z) in &self.ground {
                if i < size && self.pads[labels[i] as usize] {
                    set(values, i, z, 10.);
                    labels[i] = 0;
                }
            }
        }
        if let Some(l) = levels.filter(|b| {
            size.checked_mul(structures.len())
                .and_then(|n| n.checked_mul(2))
                == Some(b.len())
        }) {
            for (slot, s) in structures.iter().enumerate() {
                if let Some(nodes) = self.decks.get(&s.level.to_string()) {
                    for &(i, z) in nodes {
                        if i < size {
                            set(l, slot * size + i, z, 100.);
                        }
                    }
                }
            }
        }
    }
}
fn set(values: &mut [u8], i: usize, z: f64, scale: f64) {
    let h = ((z - 100.) * scale).round() as u16;
    values[2 * i..2 * i + 2].copy_from_slice(&h.to_le_bytes());
}
