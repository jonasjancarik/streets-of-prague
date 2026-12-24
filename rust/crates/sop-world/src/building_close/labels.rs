//! Actual address rays and named-junction offers. A mount alone is not a label.
use super::*;

// RayGrid.hits visits x then z cells, then insertion order within each cell.
// An eligible ray starts inside the padded box. The first common cell is
// the componentwise maximum of the two lower bounds, even for rays that
// run backwards across a grid line. Never expand a long ray into buckets.
fn address_order(addresses: &[Address], b: [[f32; 3]; 2]) -> Result<Vec<usize>> {
    let x0 = f64::from(b[0][0]) - 20.;
    let z0 = f64::from(b[0][2]) - 20.;
    let x1 = f64::from(b[1][0]) + 20.;
    let z1 = f64::from(b[1][2]) + 20.;
    let mut order = Vec::new();
    order.try_reserve_exact(addresses.len())?;
    ensure!(order.capacity() == addresses.len(), "address order scratch");
    order.extend(addresses.iter().enumerate().filter_map(|(i,a)| {
        (a.0 >= x0 && a.0 <= x1 && -a.1 >= z0 && -a.1 <= z1).then_some(i)
    }));
    order.sort_unstable_by_key(|&i| {
        let a = &addresses[i];
        let first = |lo:f64, p:f64, q:f64| (lo.max(p.min(q)) / 64.).floor() as i64;
        (first(x0,a.0,a.2), first(z0,-a.1,-a.3), i)
    });
    Ok(order)
}

use crate::{AssetSource, building_stone::CompleteFacade, roads::Street, streaming::TileId};
#[derive(serde::Deserialize)]
pub struct Address(pub f64, pub f64, pub f64, pub f64, pub String, pub String);
mod input;
pub use input::{INPUT_PHASE_BYTES, TILE_INPUT_BYTES};
pub struct Inputs {
    pub addresses: Vec<Address>,
    pub roads: Vec<Street>,
    pub bytes: usize,
    pub peak_bytes: usize,
    pub tile_json_bytes: usize,
    pub road_json_bytes: usize,
    pub digest: [u8; 32],
}
pub struct House {
    /// The quarter, and the district as "Praha N", as the red plate names them.
    pub quarter: Vec<String>,
    pub mount: usize,
    pub cp: String,
    pub co: String,
}
pub struct StreetOffer {
    /// Dedicated paint batches for this plate only, never the underlying wall.
    pub chunks: std::ops::Range<usize>,
    pub(crate) vertices: usize,
    pub caption:Option<String>,
    pub mount: usize,
    pub name: String,
    pub key: String,
    pub distance: f64,
}
pub struct Resolved {
    pub(super) junction_work: usize,
    pub houses: Vec<House>,
    pub streets: Vec<StreetOffer>,
}
impl Inputs {
    pub async fn fetch(source: &impl AssetSource, index: &Arc<MapIndex>, id: TileId) -> Result<Self> {
        let x = f64::from(id.0) * index.tile - index.origin[0];
        let y = f64::from(id.1) * index.tile - index.origin[1];
        input::fetch(source, index, id, Some([[x,y],[x+index.tile,y+index.tile]]), true).await
    }
    pub(super) async fn for_wall(source: &impl AssetSource, index: &Arc<MapIndex>, id: TileId,
        wall: &Wall, geometry: &CompleteFacade) -> Result<Self> {
        let [lo, hi] = wall.bounds;
        let bounds = (!geometry.door_plates().is_empty()).then_some([
            [f64::from(lo[0]), -f64::from(hi[2])],
            [f64::from(hi[0]), -f64::from(lo[2])],
        ]);
        input::fetch(source, index, id, bounds, !geometry.plate_mounts().is_empty()).await
    }
    pub(super) fn order_work(&self) -> usize {
        let n = self.addresses.len();
        n.saturating_mul(2 + 2 * n.max(1).ilog2() as usize)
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
                .saturating_add(self.order_work())
                <= WORK,
            "actual address/junction work admission"
        );
        let mut out = Resolved {
            junction_work: 0,
            houses: Vec::new(),
            streets: Vec::new(),
        };
        let mut free = (0..geometry.door_plates().len()).collect::<Vec<_>>();
        let b = w.bounds;
        let [nx, _, nz] = w.normal.map(f64::from);
        let mx = (f64::from(b[0][0]) + f64::from(b[1][0])) * 0.5;
        let mz = (f64::from(b[0][2]) + f64::from(b[1][2])) * 0.5;
        for ordinal in address_order(&self.addresses, b)? {
            if free.is_empty() { break; }
            let address = &self.addresses[ordinal];
            let x = address.0;
            let z = -address.1;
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
                    quarter: Vec::new(),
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
            // Above a shop it hangs as high as five metres.
            if !(2. ..=5.4).contains(&above) {
                continue;
            }
            if let Some((name, key, distance)) = self.corner(x, -z, nx, -nz, &mut out.junction_work)? {
                out.streets.push(StreetOffer {
                    vertices: 0,
                    chunks: 0..0,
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
    fn corner(&self, x: f64, y: f64, nx: f64, ny: f64, work: &mut usize) -> Result<Option<(String, String, f64)>> {
        let mut nearby = Vec::new();
        context_charge(work, self.roads.len())?;
        nearby.try_reserve_exact(self.roads.len())?;
        ensure!(nearby.capacity() == self.roads.len(), "junction cell scratch");
        for (i, edge) in self.roads.iter().enumerate() {
            ensure!(edge.pts.len() >= 2, "real street junction points");
            let (cell, used) = sop_core::street_names::first_neighbour_cell(
                [x,y], &edge.pts, WORK - *work,
            )?;
            context_charge(work, used)?;
            if let Some(cell) = cell { nearby.push((cell, i)); }
        }
        let count = nearby.len();
        context_charge(work, count * (2 + 2 * count.max(1).ilog2() as usize))?;
        nearby.sort_unstable();
        let mut best = None::<(String, String, f64)>;
        for &(_, ordinal) in &nearby {
            let e = &self.roads[ordinal];
            let name = e.name.as_ref().context("filtered real named road")?;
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
                if along < -1. || along > 17. || d > 26f64.min(17f64.max(width * 0.5 + 13.)) {
                    continue;
                }
                let t = (along / len).clamp(0., 1.);
                if (dx * t - vx) * nx + (dy * t - vy) * ny < 1.
                    || best.as_ref().is_some_and(|b| b.2 <= d)
                {
                    continue;
                }
                context_charge(work, count)?;
                if nearby.iter().any(|&(_, i)| {
                    let other = &self.roads[i];
                    other.name.as_ref().is_some_and(|n| n != name)
                        && (other.u.as_ref() == Some(node) || other.v.as_ref() == Some(node))
                }) {
                    let q = (dy.atan2(dx) / std::f64::consts::FRAC_PI_2 + 0.5).floor() as i32;
                    best = Some((
                        name.clone(),
                        format!("{node}|{name}|{q}|{}", if lateral == 0. { 0 } else { lateral.signum() as i32 }),
                        d,
                    ));
                }
            }
        }
        Ok(best)
    }
}
