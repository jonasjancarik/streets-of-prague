//! Authenticated actual Source refuse.ts240L bin; no rigid actor or City lease.
use super::ModelIdentity;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use crate::asset_hash::sha256;
use std::{collections::BTreeMap, io::Read, sync::Arc};
pub const MAX_CACHE_BYTES: usize = 64 * 1024;
pub const VERTICES: usize = 216;
pub const STRIDE: usize = 36;
#[derive(Deserialize)]
pub struct Wear {
    pub foot: f64,
    pub grime: f64,
    pub streaks: f64,
    pub dust: f64,
    pub mottle: f64,
}
#[derive(Deserialize)]
pub struct Metadata {
    pub format: String,
    pub three_revision: String,
    pub vertex_stride: usize,
    pub vertices: usize,
    pub draw_capacity: usize,
    pub roughness: f64,
    pub wear: Wear,
    pub colours: Vec<u32>,
    pub bounds: [[f32; 3]; 2],
    pub source_hashes: BTreeMap<String, String>,
}
pub struct PreparedRefuseBins {
    cache: Arc<[u8]>,
    pub metadata: Metadata,
    payload: usize,
    metadata_charge: usize,
    identity: ModelIdentity,
}
impl PreparedRefuseBins {
    pub fn prepare() -> Result<Self> {
        let mut raw = Vec::new();
        raw.try_reserve_exact(MAX_CACHE_BYTES + 1)?;
        flate2::read::GzDecoder::new(
            include_bytes!("../../../../assets/refuse-bins-v1.bin.gz").as_slice(),
        )
        .take((MAX_CACHE_BYTES + 1) as u64)
        .read_to_end(&mut raw)?;
        ensure!(raw.len() <= MAX_CACHE_BYTES, "Refuse bin expansion bound");
        Self::from_bytes(raw.into())
    }
    pub fn from_bytes(cache: Arc<[u8]>) -> Result<Self> {
        ensure!(
            (64..=MAX_CACHE_BYTES).contains(&cache.len()) && &cache[..8] == b"SOPREF01",
            "Source Refuse bin header"
        );
        let word = |i| u32::from_le_bytes(cache[i..i + 4].try_into().unwrap()) as usize;
        ensure!(
            word(8) == 1
                && word(16) == VERTICES
                && word(20) == STRIDE
                && word(24) == VERTICES * STRIDE
                && word(28) == 32,
            "actual Refuse bin recipe"
        );
        let n = word(12);
        let payload = 64usize
            .checked_add(n)
            .context("Refuse bin metadata range")?;
        ensure!(
            n <= 16 * 1024 && payload + VERTICES * STRIDE == cache.len(),
            "complete Refuse bin payload"
        );
        ensure!(sha256(&cache) == [223, 58, 56, 11, 18, 87, 218, 74, 73, 57, 100, 46, 88, 21, 137, 164, 166, 213, 149, 1, 252, 105, 161, 18, 210, 138, 249, 74, 207, 51, 85, 217], "canonical Source Refuse bank");
        let hash = sha256(&cache[64..]);
        ensure!(hash == cache[32..64], "Refuse bin digest");
        let m: Metadata = serde_json::from_slice(&cache[64..payload])?;
        ensure!(
            m.format == "SourceRefuseBin1"
                && m.three_revision == "187"
                && m.vertex_stride == STRIDE
                && m.vertices == VERTICES
                && m.draw_capacity == 32
                && m.roughness == 0.85
                && m.colours == [0x60676a, 0x3b3e41, 0x3a5b45, 0x50575b, 0x6e5236],
            "Source bin material and geometry"
        );
        ensure!(
            [
                m.wear.foot,
                m.wear.grime,
                m.wear.streaks,
                m.wear.dust,
                m.wear.mottle
            ] == [0.35, 0.5, 0.2, 0.3, 0.1]
                && m.source_hashes.len() == 3
                && ["src/refuse.ts", "src/wear.ts", "src/shading.ts"]
                    .into_iter()
                    .all(|n| {
                        m.source_hashes.get(n).is_some_and(|s| {
                            s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
                        })
                    }),
            "authentic Refuse Source/material inputs"
        );
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        for row in cache[payload..].as_chunks::<STRIDE>().0 {
            for (i, b) in row.as_chunks::<4>().0.iter().enumerate() {
                let v = f32::from_le_bytes(*b);
                ensure!(v.is_finite(), "finite Source bin vertex");
                if i < 3 {
                    bounds[0][i] = bounds[0][i].min(v);
                    bounds[1][i] = bounds[1][i].max(v);
                }
            }
        }
        ensure!(bounds == m.bounds, "actual bin geometry bounds");
        let p = Self {
            cache,
            metadata: m,
            payload,
            metadata_charge: n * 16,
            identity: ModelIdentity(Arc::new(())),
        };
        ensure!(
            p.retained_bytes() <= MAX_CACHE_BYTES,
            "retained Source bin invoice"
        );
        Ok(p)
    }
    pub fn vertices(&self) -> &[u8] {
        &self.cache[self.payload..]
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.cache.len() + self.metadata_charge
    }
    pub fn identity(&self) -> ModelIdentity {
        self.identity.clone()
    }
    pub fn owns(&self, id: &ModelIdentity) -> bool {
        self.identity.same_asset(id)
    }
}
