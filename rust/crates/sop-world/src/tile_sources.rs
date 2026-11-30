//! Map-wide evidence for effective source tile inputs. Bridge preview is
//! explicitly disabled by this native profile; affected Hus geometry remains a
//! named gate until the actual polygon difference builder is ported.
use crate::{
    AssetSource,
    bounded::{Polygon, in_ring},
    sound_surface::{self, EffectiveSource, Override, SoundTile},
    streaming::TileId,
};
use anyhow::{Result, ensure};
use serde::Deserialize;

#[derive(Default)]
pub struct TileSources {
    known: bool,
    hus: Vec<Hus>,
}
#[derive(Deserialize)]
struct Landmark {
    name: String,
    tiles: Vec<String>,
    polygons: Vec<Polygon>,
}
struct Hus {
    tiles: Vec<TileId>,
    center: [f64; 2],
}
impl TileSources {
    pub async fn fetch(source: &impl AssetSource) -> Result<Self> {
        Self::decode(source.read_optional("landmarks.json").await?.as_deref())
    }
    /// None is a positively absent optional manifest, never an arbitrary error.
    pub fn decode(bytes: Option<&[u8]>) -> Result<Self> {
        let Some(bytes) = bytes else {
            return Ok(Self {
                known: true,
                hus: Vec::new(),
            });
        };
        ensure!(
            bytes.len() <= 4 * 1024 * 1024,
            "landmark evidence exceeds byte budget"
        );
        let (mut string, mut escape, mut depth, mut containers) = (false, false, 0usize, 0usize);
        for &b in bytes {
            if string {
                if escape {
                    escape = false;
                } else if b == b'\\' {
                    escape = true;
                } else if b == b'"' {
                    string = false;
                }
            } else if b == b'"' {
                string = true;
            } else if b == b'[' || b == b'{' {
                depth += 1;
                containers += 1;
                ensure!(
                    depth <= 32 && containers <= 65536,
                    "landmark evidence exceeds structure budget"
                );
            } else if b == b']' || b == b'}' {
                depth = depth.saturating_sub(1);
            }
        }
        let records: Vec<Landmark> = serde_json::from_slice(bytes)?;
        ensure!(
            records.len() <= 4096,
            "landmark evidence exceeds record budget"
        );
        let mut hus = Vec::new();
        for record in records {
            ensure!(
                record.name.len() <= 4096 && record.tiles.len() <= 4096,
                "landmark evidence exceeds text/reference budget"
            );
            if record.name != "hus" {
                continue;
            }
            ensure!(hus.len() < 16, "Hus evidence exceeds record budget");
            let ring = record
                .polygons
                .first()
                .and_then(|p| p.first())
                .filter(|r| !r.is_empty())
                .ok_or_else(|| anyhow::anyhow!("Hus evidence has no outer ring"))?;
            ensure!(
                ring.len() <= 65536
                    && ring
                        .iter()
                        .flatten()
                        .all(|p| p.is_finite() && p.abs() <= 1e9),
                "invalid Hus evidence ring"
            );
            // Actual geo.centroid sums first, then divides, in source order.
            let mut center = [0., 0.];
            for p in ring {
                center[0] += p[0];
                center[1] += p[1];
            }
            center[0] /= ring.len() as f64;
            center[1] /= ring.len() as f64;
            let tiles = record
                .tiles
                .into_iter()
                .map(|key| {
                    ensure!(key.len() <= 24, "landmark tile key exceeds budget");
                    let (i, j) = key
                        .split_once('_')
                        .ok_or_else(|| anyhow::anyhow!("invalid landmark tile key"))?;
                    let id = TileId(i.parse()?, j.parse()?);
                    ensure!(
                        key == format!("{}_{}", id.0, id.1),
                        "noncanonical landmark tile key"
                    );
                    Ok(id)
                })
                .collect::<Result<_>>()?;
            hus.push(Hus { tiles, center });
        }
        Ok(Self { known: true, hus })
    }
    pub fn known(&self) -> bool {
        self.known
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.hus.capacity() * std::mem::size_of::<Hus>()
            + self
                .hus
                .iter()
                .map(|h| h.tiles.capacity() * std::mem::size_of::<TileId>())
                .sum::<usize>()
    }
    pub fn prepare_sound(
        &self,
        id: TileId,
        tile: SoundTile,
    ) -> Result<sound_surface::PreparedTile> {
        ensure!(self.known, "landmark selection is not ready");
        if let Some(hus) = self.hus.iter().find(|h| h.tiles.contains(&id)) {
            let affected = tile.areas.get("park").is_some_and(|parks| {
                parks.iter().any(|p| {
                    p.iter()
                        .skip(1)
                        .any(|hole| in_ring(hole, hus.center[0], hus.center[1]))
                })
            });
            ensure!(
                !affected,
                "effective Hus lawn polygon difference is not ready"
            );
        }
        Ok(sound_surface::PreparedTile::prepare(
            tile,
            EffectiveSource {
                bridge_preview: Override::CheckedNotAffected,
                hus_memorial: Override::CheckedNotAffected,
            },
        )?)
    }
}
