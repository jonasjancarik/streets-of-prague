//! Actual address rays and named-junction offers. A mount alone is not a label.
use super::*;
use crate::{AssetSource, building_stone::CompleteFacade, roads::Street, streaming::TileId};
#[derive(serde::Deserialize)]
pub struct Address(pub f64, pub f64, pub f64, pub f64, pub String, pub String);
pub struct Inputs {
    pub addresses: Vec<Address>,
    pub roads: Vec<Street>,
    pub bytes: usize,
    pub digest: [u8; 32],
}
pub struct House {
    pub mount: usize,
    pub cp: String,
    pub co: String,
}
pub struct StreetOffer {
    pub caption:Option<String>,
    pub mount: usize,
    pub name: String,
    pub key: String,
    pub distance: f64,
}
pub struct Resolved {
    pub houses: Vec<House>,
    pub streets: Vec<StreetOffer>,
}
impl Inputs {
    pub async fn fetch(
        source: &impl AssetSource,
        index: &Arc<MapIndex>,
        id: TileId,
    ) -> Result<Self> {
        #[derive(serde::Deserialize)]
        struct Manifest {
            cell: f64,
            cells: Vec<String>,
        }
        #[derive(serde::Deserialize)]
        struct Roads {
            drive: Vec<Street>,
            walk: Vec<Street>,
        }
        let mut hashes = Vec::new();
        let raw = source.read("addresses.json").await?;
        ensure!(raw.len() <= 64 * 1024, "address manifest byte bound");
        hashes.extend(crate::asset_hash::sha256(&raw));
        let manifest: Manifest = serde_json::from_slice(&raw)?;
        ensure!(
            manifest.cell.is_finite() && manifest.cell >= 100. && manifest.cells.len() <= 4096,
            "actual address cell envelope"
        );
        drop(raw);
        let x = f64::from(id.0) * index.tile - index.origin[0];
        let y = f64::from(id.1) * index.tile - index.origin[1];
        let mut addresses = Vec::new();
        let mut roads = Vec::new();
        for cx in ((x - 20.) / manifest.cell).floor() as i32
            ..=((x + index.tile + 20.) / manifest.cell).floor() as i32
        {
            for cy in ((y - 20.) / manifest.cell).floor() as i32
                ..=((y + index.tile + 20.) / manifest.cell).floor() as i32
            {
                let key = format!("{cx}_{cy}");
                if !manifest.cells.contains(&key) {
                    continue;
                }
                let raw = source.read(&format!("addresses/{key}.json")).await?;
                ensure!(raw.len() <= 512 * 1024, "actual address cell byte bound");
                hashes.extend(crate::asset_hash::sha256(&raw));
                let next: Vec<Address> = serde_json::from_slice(&raw)?;
                ensure!(
                    addresses.len() + next.len() <= 32768,
                    "actual address row envelope"
                );
                addresses.extend(next);
            }
        }
        for tile in index.local_tile_ids(id) {
            let (i, j) = (tile.0, tile.1);
            if (i64::from(i) - i64::from(id.0)).abs() > 1
                || (i64::from(j) - i64::from(id.1)).abs() > 1
            {
                continue;
            }
            let raw = source.read(&format!("tiles/{i}_{j}.json")).await?;
            ensure!(
                raw.len() <= 256 * 1024,
                "close real junction metadata bytes"
            );
            drop(crate::TileMetadata::decode(&raw, index, i, j)?);
            hashes.extend(crate::asset_hash::sha256(&raw));
            let r: Roads = serde_json::from_slice(&raw)?;
            for edge in r.drive.into_iter().chain(r.walk) {
                if edge.name.as_ref().is_none_or(String::is_empty)
                    || edge.bridge
                    || edge.tunnel
                    || edge.level.is_some_and(|l| l != 0)
                    || edge.hw == "steps"
                    || roads.iter().any(|e: &Street| e.id == edge.id)
                {
                    continue;
                }
                ensure!(roads.len() < 8192, "actual junction edge envelope");
                roads.push(edge);
            }
        }
        let bytes = size_of::<Self>()
            + addresses.capacity() * size_of::<Address>()
            + addresses
                .iter()
                .map(|a| a.4.capacity() + a.5.capacity())
                .sum::<usize>()
            + roads.capacity() * size_of::<Street>()
            + roads
                .iter()
                .map(|r| {
                    r.id.capacity()
                        + r.hw.capacity()
                        + r.pts.capacity() * 16
                        + r.name.as_ref().map_or(0, String::capacity)
                        + r.u.as_ref().map_or(0, String::capacity)
                        + r.v.as_ref().map_or(0, String::capacity)
                        + r.levels
                            .as_ref()
                            .map_or(0, |p| p.capacity() * size_of::<(f64, i32)>())
                        + r.deck.as_ref().map_or(0, |p| p.capacity() * 32)
                        + r.surface.as_ref().map_or(0, String::capacity)
                })
                .sum::<usize>();
        ensure!(
            bytes <= 8 * 1024 * 1024,
            "actual labels retained input envelope"
        );
        ensure!(
            addresses
                .iter()
                .all(|a| [a.0, a.1, a.2, a.3].into_iter().all(f64::is_finite)
                    && a.4.len() <= 32
                    && a.5.len() <= 32),
            "address actual data validity"
        );
        Ok(Self {
            addresses,
            roads,
            bytes,
            digest: crate::asset_hash::sha256(&hashes),
        })
    }
    pub fn resolve(
        &self,
        w: &Wall,
        geometry: &CompleteFacade,
        ground: impl Fn(f64, f64) -> f64,
    ) -> Result<Resolved> {
        ensure!(
            self.addresses
                .len()
                .saturating_mul(geometry.door_plates().len() + 1)
                + self
                    .roads
                    .len()
                    .saturating_mul(self.roads.len())
                    .saturating_mul(2)
                    .saturating_mul(geometry.plate_mounts().len())
                <= WORK,
            "actual address/junction work admission"
        );
        let mut out = Resolved {
            houses: Vec::new(),
            streets: Vec::new(),
        };
        let mut free = (0..geometry.door_plates().len()).collect::<Vec<_>>();
        let b = w.bounds;
        let [nx, _, nz] = w.normal.map(f64::from);
        let mx = (f64::from(b[0][0]) + f64::from(b[1][0])) * 0.5;
        let mz = (f64::from(b[0][2]) + f64::from(b[1][2])) * 0.5;
        for address in &self.addresses {
            let x = address.0;
            let z = -address.1;
            if x < f64::from(b[0][0]) - 20.
                || x > f64::from(b[1][0]) + 20.
                || z < f64::from(b[0][2]) - 20.
                || z > f64::from(b[1][2]) + 20.
            {
                continue;
            }
            let dx = address.2 - x;
            let dz = -address.3 - z;
            let length = dx.hypot(dz);
            if length <= 0. {
                continue;
            }
            let dx = dx / length;
            let dz = dz / length;
            let facing = dx * nx + dz * nz;
            if facing > -0.65 {
                continue;
            }
            let reach = ((mx - x) * nx + (mz - z) * nz) / facing;
            if reach < 2. || reach > length + 3. || length - reach > 30. {
                continue;
            }
            let x = x + dx * reach;
            let z = z + dz * reach;
            if x < f64::from(b[0][0]) - 0.15
                || x > f64::from(b[1][0]) + 0.15
                || z < f64::from(b[0][2]) - 0.15
                || z > f64::from(b[1][2]) + 0.15
                || (address.4.is_empty() && address.5.is_empty())
                || out
                    .houses
                    .iter()
                    .any(|h| h.cp == address.4 && h.co == address.5)
            {
                continue;
            }
            let mut best = None;
            let mut near = 12.;
            for (i, &mount) in free.iter().enumerate() {
                let at = geometry.door_plates()[mount];
                let d = (f64::from(at[0]) - x).hypot(f64::from(at[2]) - z);
                if d < near {
                    best = Some((i, mount));
                    near = d;
                }
            }
            if let Some((i, mount)) = best {
                free.remove(i);
                out.houses.push(House {
                    mount,
                    cp: address.4.clone(),
                    co: address.5.clone(),
                });
            }
        }
        for (mount, p) in geometry.plate_mounts().iter().enumerate() {
            let [x, h, z] = p.map(f64::from);
            let above = h - ground(x + nx * 0.5, -z - nz * 0.5);
            if !above.is_finite() {
                anyhow::bail!("actual street plate terrain unavailable");
            }
            if !(2. ..=4.).contains(&above) {
                continue;
            }
            if let Some((name, key, distance)) = self.corner(x, -z, nx, -nz)? {
                out.streets.push(StreetOffer {
                    caption:None,
                    mount,
                    name,
                    key,
                    distance,
                });
            }
        }
        Ok(out)
    }
    fn corner(&self, x: f64, y: f64, nx: f64, ny: f64) -> Result<Option<(String, String, f64)>> {
        let mut best = None::<(String, String, f64)>;
        for e in &self.roads {
            let name = e.name.as_ref().context("filtered real named road")?;
            ensure!(
                e.pts.len() >= 2 && e.pts.iter().flatten().all(|p| p.is_finite()),
                "real street junction points"
            );
            for start in [true, false] {
                let (node, first, next) = if start {
                    (&e.u, e.pts[0], e.pts[1])
                } else {
                    (&e.v, e.pts[e.pts.len() - 1], e.pts[e.pts.len() - 2])
                };
                let node = node.as_ref().context("real street junction node absent")?;
                let dx = next[0] - first[0];
                let dy = next[1] - first[1];
                let len = dx.hypot(dy);
                if len < 0.1 || (dx * nx + dy * ny).abs() > 0.48 * len {
                    continue;
                }
                let vx = x - first[0];
                let vy = y - first[1];
                let along = (vx * dx + vy * dy) / len;
                let lateral = (dx * vy - dy * vx) / len;
                let d = vx.hypot(vy);
                let width = e.width.context("real street junction width absent")?;
                if along < -1. || along > 12. || d > 20f64.min(12f64.max(width * 0.5 + 9.)) {
                    continue;
                }
                let t = (along / len).clamp(0., 1.);
                if (dx * t - vx) * nx + (dy * t - vy) * ny < 1.
                    || best.as_ref().is_some_and(|b| b.2 <= d)
                {
                    continue;
                }
                if self.roads.iter().any(|other| {
                    other.name.as_ref().is_some_and(|n| n != name)
                        && (other.u.as_ref() == Some(node) || other.v.as_ref() == Some(node))
                }) {
                    let q = (dy.atan2(dx) / std::f64::consts::FRAC_PI_2 + 0.5).floor();
                    best = Some((
                        name.clone(),
                        format!("{node}|{name}|{q}|{}", lateral.signum()),
                        d,
                    ));
                }
            }
        }
        Ok(best)
    }
}
