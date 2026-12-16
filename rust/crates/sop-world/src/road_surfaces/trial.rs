//! src/tiles.ts road survey trials. Validate every record before admitting a
//! file. Keep the row-reset signed deltas packed until a tile needs the fit.
use super::{Patch, Prepared, reader};
use crate::{MapIndex, streaming::TileId};
use anyhow::{Context, Result, ensure};
use serde::{
    Deserialize, Deserializer,
    de::{SeqAccess, Visitor},
};
use serde_json::value::RawValue;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    mem::size_of,
};

pub const SURVEY_LIMIT: usize = 112 * 1024 * 1024;
#[derive(Debug)]
pub(super) struct Deltas {
    pub base: f64,
    pub step: f64,
    pub raw: Vec<u8>,
}
impl Deltas {
    pub(super) fn expand(&self, nx: usize, heights: &mut Vec<f64>) -> bool {
        let mut at = 0i16;
        for (i, &pair) in self.raw.as_chunks::<2>().0.iter().enumerate() {
            let d = i16::from_le_bytes(pair);
            at = if i % nx == 0 { d } else { at.wrapping_add(d) };
            let h = self.base + f64::from(at) * self.step;
            if !h.is_finite() {
                return false;
            }
            heights.push(h);
        }
        true
    }
}
#[derive(Deserialize)]
struct Header<'a> {
    version: f64,
    area: String,
    built: String,
    #[serde(borrow, deserialize_with = "records")]
    patches: Vec<&'a RawValue>,
}
fn records<'de: 'a, 'a, D: Deserializer<'de>>(d: D) -> Result<Vec<&'a RawValue>, D::Error> {
    struct Rows;
    impl<'de> Visitor<'de> for Rows {
        type Value = Vec<&'de RawValue>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("bounded survey patches")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut rows = Vec::new();
            while let Some(row) = seq.next_element::<&RawValue>()? {
                if rows.len() >= 4096 || row.get().len() > 512 * 1024 {
                    return Err(serde::de::Error::custom("road survey record budget"));
                }
                rows.push(row);
            }
            Ok(rows)
        }
    }
    d.deserialize_seq(Rows)
}
#[derive(Debug)]
struct Row {
    patch: Patch,
    data: Option<Deltas>,
}
impl Row {
    fn bytes(&self) -> usize {
        self.patch.id.capacity()
            + self.patch.weights.capacity()
            + self.patch.heights.as_ref().map_or(0, |h| 8 * h.capacity())
            + self.data.as_ref().map_or(0, |d| d.raw.capacity())
    }
    fn expanded_bytes(&self) -> usize {
        self.patch.id.len()
            + self.patch.weights.len()
            + if self.data.is_some() || self.patch.heights.is_some() {
                self.patch.weights.len() * 8
            } else {
                0
            }
    }
    fn expand(&self) -> Result<Patch> {
        let mut p = self.patch.clone();
        if let Some(d) = &self.data {
            let mut h = Vec::new();
            h.try_reserve_exact(p.weights.len())?;
            ensure!(d.expand(p.n[0], &mut h), "invalid accepted road survey");
            p.heights = Some(h);
        }
        Ok(p)
    }
}
#[derive(Debug)]
pub struct Survey {
    profile: Option<crate::road_height::Prepared>,
    area: String,
    built: String,
    digest: [u8; 32],
    rows: Vec<Row>,
    tiles: BTreeMap<String, Vec<usize>>,
    bytes: usize,
}
impl Survey {
    pub fn read(raw: &[u8], index: &MapIndex) -> Result<Self> {
        ensure!(raw.len() <= SURVEY_LIMIT, "road survey transport");
        let Header {
            version,
            area,
            built,
            patches,
        } = serde_json::from_slice(raw)?;
        ensure!(
            version == 1. && !built.is_empty() && built == index.built && area == index.area,
            "stale road survey"
        );
        let mut rows = Vec::new();
        rows.try_reserve_exact(patches.len())?;
        let mut bytes = size_of::<Self>()
            + area.capacity()
            + built.capacity()
            + rows.capacity() * size_of::<Row>();
        let mut tiles = BTreeMap::<String, Vec<usize>>::new();
        let mut ids = BTreeSet::new();
        let mut refs = 0;
        for record in patches {
            let p = serde_json::from_str(record.get())?;
            let mut data = None;
            let file =
                reader::read_patches(std::slice::from_ref(&p), &area, &built, Some(&mut data))?
                    .context("invalid road survey patch")?;
            let (mut patch, keys) = file.single();
            ensure!(ids.insert(patch.id.clone()), "duplicate road survey patch");
            if data.is_some() {
                patch.heights = None;
            }
            let row = Row { patch, data };
            bytes += row.bytes();
            refs += keys.len();
            ensure!(refs <= 131072, "road survey reference budget");
            for tile in keys {
                let v = tiles.entry(tile.key).or_default();
                if v.is_empty() {
                    bytes += 1024 + 128;
                }
                ensure!(v.len() < 128, "road survey tile bound");
                let old = v.capacity();
                v.push(rows.len());
                bytes += (v.capacity() - old) * size_of::<usize>();
            }
            ensure!(bytes <= 128 * 1024 * 1024, "road survey map allocation");
            rows.push(row);
        }
        Ok(Self {
            profile: None,
            area,
            built,
            digest: crate::asset_hash::sha256(raw),
            rows,
            tiles,
            bytes,
        })
    }
    pub fn read_profile(raw: &[u8], index: &MapIndex) -> Result<Self> {
        ensure!(raw.len() <= 2 * 1024 * 1024, "profile transport budget");
        let file = crate::road_height::read(
            &serde_json::from_slice(raw)?,
            &index.area,
            Some(&index.built),
        )?
        .context("invalid or stale road profile")?;
        let profile = crate::road_height::Prepared::new(file.profile, index.reference())?;
        let mut tiles = BTreeMap::new();
        let mut bytes = size_of::<Self>() + file.area.capacity() + file.built.capacity();
        for key in file.tiles {
            bytes += 1024 + key.capacity();
            tiles.insert(key, Vec::new());
        }
        Ok(Self {
            profile: Some(profile),
            area: file.area,
            built: file.built,
            rows: Vec::new(),
            tiles,
            digest: crate::asset_hash::sha256(raw),
            bytes,
        })
    }
    pub(crate) fn profile(&self, id: TileId) -> Option<crate::road_height::Prepared> {
        let p = self.profile.as_ref()?;
        self.tiles
            .contains_key(&format!("{}_{}", id.0, id.1))
            .then(|| p.clone())
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
    pub(crate) fn identity(&self) -> [u8; 32] {
        self.digest
    }
    pub(crate) fn append(
        &self,
        index: &MapIndex,
        id: TileId,
        lower: Option<&Prepared<'_>>,
        credit: usize,
        cancelled: &impl Fn() -> bool,
    ) -> Result<Option<Prepared<'static>>> {
        ensure!(
            self.area == index.area && self.built == index.built,
            "stale survey owner"
        );
        let Some(keys) = self.tiles.get(&format!("{}_{}", id.0, id.1)) else {
            return lower.map(|p| p.to_tile_owned(credit)).transpose();
        };
        if keys.is_empty() {
            return lower.map(|p| p.to_tile_owned(credit)).transpose();
        }
        let count = lower.map_or(0, Prepared::count) + keys.len();
        let mut bytes = count * size_of::<Patch>();
        if let Some(p) = lower {
            for i in 0..p.count() {
                let r = p.patch(i);
                bytes += r.id.len() + r.weights.len() + r.heights.as_deref().map_or(0, size_of_val);
            }
        }
        for &i in keys {
            bytes += self.rows[i].expanded_bytes();
        }
        ensure!(
            count <= 128 && bytes <= credit.min(32 * 1024 * 1024),
            "combined road survey input allowance"
        );
        let mut out = Vec::new();
        out.try_reserve_exact(count)?;
        if let Some(p) = lower {
            out.extend((0..p.count()).map(|i| p.patch(i).clone()));
        }
        for &i in keys {
            ensure!(!cancelled(), "road survey cancelled");
            out.push(self.rows[i].expand()?);
        }
        let p = Prepared::new_owned(out, index.reference())?;
        ensure!(p.owned_bytes() <= credit, "road survey tile allocation");
        Ok(Some(p))
    }
}

#[test]
fn ordered_survey_composes_after_bridge_and_checks_owner() -> Result<()> {
    let mut index: MapIndex = serde_json::from_value(serde_json::json!({
        "area":"praha","built":"trial","format":2,"size":[10,10],"origin":[0,0],
        "tile":10,"cols":1,"rows":1,"tiles":[[0,0]],"terrain":{"n":3,"step":5.}
    }))?;
    let patch = serde_json::json!({"id":"first","tiles":["0_0"],"box":[0,0,2,2],"n":[3,3],
        "weights":[0,0,0,0,255,0,0,0,0],"heights":{"base":180,"step":0.5,"data":"AQABAAEAAgACAAIAAwADAAMA"}});
    let mut file =
        serde_json::json!({"area":"praha","built":"trial","version":1,"patches":[patch,patch]});
    assert!(Survey::read(&serde_json::to_vec(&file)?, &index).is_err());
    file["patches"][1]["id"] = "second".into();
    let bank = Survey::read(&serde_json::to_vec(&file)?, &index)?;
    let lower = bank
        .append(&index, TileId(0, 0), None, 4096, &|| false)?
        .unwrap();
    let fits = bank
        .append(&index, TileId(0, 0), Some(&lower), 8192, &|| false)?
        .unwrap();
    assert_eq!(fits.count(), 4);
    assert_eq!(fits.patch(1).id, "second");
    assert_eq!(fits.patch(2).id, "first");
    assert_eq!(
        fits.patch(3).heights.as_deref().unwrap(),
        [180.5, 181., 181.5, 181., 182., 183., 181.5, 183., 184.5]
    );
    assert!(
        bank.append(&index, TileId(0, 0), None, 1, &|| false)
            .is_err()
    );
    assert!(
        bank.append(&index, TileId(0, 0), None, 4096, &|| true)
            .is_err()
    );
    index.built.clear();
    assert!(
        bank.append(&index, TileId(0, 0), None, 4096, &|| false)
            .is_err()
    );
    Ok(())
}
