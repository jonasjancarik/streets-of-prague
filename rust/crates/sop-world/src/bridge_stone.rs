//! Source bridgeStone.ts finish, authenticated by the existing projected bridge guides.
//! Only material coordinates/ranges change; no position, collision face or support.
use crate::{
    MapIndex, MaterialFamily, MaterialRange, Mesh, TileMetadata, bridges::Side,
    street_lamps::bridge::Bridge,
};
use anyhow::{Result, ensure};
use std::sync::Arc;
pub const PREPARATION_BYTES: usize = crate::street_lamps::bridge::PREPARATION_BYTES
    + 4096 * (std::mem::size_of::<Rail>() + std::mem::size_of::<Side>())
    + 64 * 1024;
pub struct Recipe {
    pub bridge: Bridge,
}
impl Recipe {
    pub fn prepare(index: &Arc<MapIndex>, tile: &TileMetadata) -> Result<Option<Self>> {
        // A generic/local-only bridge is still its original concrete slab.
        // Only a geographically placed Source bridge can own this finish.
        if index.bbox_wgs84.is_none()
            || !tile
                .structures
                .iter()
                .any(|s| s.kind == crate::levels::Kind::Bridge)
        {
            return Ok(None);
        }
        let Some(bridge) = Bridge::prepare(index)? else {
            return Ok(None);
        };
        let b = bridge.bounds;
        if tile.r#box[0] > b[2]
            || tile.r#box[2] < b[0]
            || tile.r#box[1] > b[3]
            || tile.r#box[3] < b[1]
        {
            return Ok(None);
        }
        Ok(Some(Self { bridge }))
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Rail(pub [f64; 6]);
fn rounded(v: f64) -> f64 {
    f64::from(v as f32)
}
/// Exact Source cap-centre average, including the independent Float32 endpoints.
pub fn rail(side: &Side, bridge: &Bridge, bounds: [f64; 4]) -> Option<Rail> {
    let center = |p: [f64; 2]| {
        [
            (rounded(p[0]) + rounded(p[0] - side.out[0] * 0.35)) * 0.5,
            (rounded(p[1]) + rounded(p[1] - side.out[1] * 0.35)) * 0.5,
        ]
    };
    let a = center(side.a);
    let b = center(side.b);
    bridge
        .on_charles(
            [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5],
            [b[0] - a[0], b[1] - a[1]],
            bounds,
        )
        .then_some(Rail([
            a[0],
            a[1],
            rounded(side.ha),
            b[0],
            b[1],
            rounded(side.hb),
        ]))
}
/// Original twelve indexed vertices, before canonical winding/nonindex upload.
pub fn side_uv(side: &Side, cap: f64) -> [[[f32; 2]; 4]; 3] {
    let [ox, oy] = side.out;
    let a = side.a;
    let b = side.b;
    let ia = [a[0] - ox * 0.35, a[1] - oy * 0.35];
    let ib = [b[0] - ox * 0.35, b[1] - oy * 0.35];
    let ha = rounded(side.ha);
    let hb = rounded(side.hb);
    let uv = |x: f64, y: f64, h: f64, reference: f64, j: usize| {
        let v = if j >= 8 {
            if j < 10 { 0.9015 } else { 0.989 }
        } else {
            (0.8805 - 0.3455 * (reference + 1. - rounded(h)).max(0.) / 2.2).max(0.035)
        };
        [
            ((rounded(x) * 0.966 - rounded(y) * 0.259) / 5.8) as f32,
            v as f32,
        ]
    };
    [
        [
            uv(a[0], a[1], side.ha - 1.2, ha, 0),
            uv(b[0], b[1], side.hb - 1.2, hb, 1),
            uv(b[0], b[1], side.hb + cap, hb, 2),
            uv(a[0], a[1], side.ha + cap, ha, 3),
        ],
        [
            uv(ib[0], ib[1], side.hb, hb, 4),
            uv(ia[0], ia[1], side.ha, ha, 5),
            uv(ia[0], ia[1], side.ha + cap, ha, 6),
            uv(ib[0], ib[1], side.hb + cap, hb, 7),
        ],
        [
            uv(a[0], a[1], side.ha + cap, ha, 8),
            uv(b[0], b[1], side.hb + cap, hb, 9),
            uv(ib[0], ib[1], side.hb + cap, hb, 10),
            uv(ia[0], ia[1], side.ha + cap, ha, 11),
        ],
    ]
}
/// Tags the SAME completed Source slab layer, including its unchanged top.
pub fn finish(top: &mut Mesh, walls: &mut Mesh, rails: &[Rail]) -> Result<()> {
    if rails.is_empty() {
        return Ok(());
    }
    ensure!(
        top.materials.is_empty() && walls.materials.is_empty(),
        "Charles original slab material provenance"
    );
    for m in [top, walls] {
        if !m.vertices.is_empty() {
            m.materials.try_reserve_exact(1)?;
            m.materials.push(MaterialRange {
                vertices: 0..m.vertices.len(),
                family: MaterialFamily::CharlesStone,
            });
        }
    }
    Ok(())
}

/// Exact accepted side receipts from the same declared slab producer inputs.
/// Never recovers a rail or a level from display triangles.
pub(crate) fn rails(
    world: &crate::bounded::World,
    deck: usize,
    bridge: &Bridge,
) -> Result<Vec<Rail>> {
    let (l, s) = world
        .declared_level(deck)
        .ok_or_else(|| anyhow::anyhow!("Charles declared deck owner"))?;
    let mut segments = 0usize;
    for ring in s.polys.iter().flatten() {
        for pair in ring
            .iter()
            .zip(ring.iter().cycle().skip(1))
            .take(ring.len())
        {
            segments = segments
                .checked_add(
                    ((pair.1[0] - pair.0[0]).hypot(pair.1[1] - pair.0[1]) / 3.).ceil() as usize,
                )
                .ok_or_else(|| anyhow::anyhow!("Charles side count overflow"))?;
            ensure!(segments <= 4096, "Charles exact side receipt bound");
        }
    }
    let height = |x, y| {
        let h = world.declared_level_sample(deck, x, y).unwrap_or(f64::NAN);
        if h.is_nan() {
            world.deck_terrain(x, y)
        } else {
            h
        }
    };
    let sides = crate::bridges::open_sides(
        &s.polys,
        world.bounds,
        &l.mask,
        &height,
        &|x, y| world.deck_terrain(x, y),
        s.deck_surface.as_ref(),
    )?;
    let mut result = Vec::new();
    result.try_reserve_exact(4096)?;
    for side in &sides {
        if let Some(r) = rail(side, bridge, world.bounds) {
            result.push(r);
        }
    }
    Ok(result)
}
pub(crate) fn belongs(
    point: [f64; 2],
    rails: &[Rail],
    mut charge: impl FnMut() -> Result<()>,
) -> Result<bool> {
    for r in rails {
        charge()?;
        let [ax, ay, _, bx, by, _] = r.0;
        let dx = bx - ax;
        let dy = by - ay;
        let t = (((point[0] - ax) * dx + (point[1] - ay) * dy)
            / (dx * dx + dy * dy).max(f64::MIN_POSITIVE))
        .clamp(0., 1.);
        if (ax + t * dx - point[0]).powi(2) + (ay + t * dy - point[1]).powi(2) < 144. {
            return Ok(true);
        }
    }
    Ok(false)
}

pub const SKIN_FILE: &str = "charles-sandstone.webp";
pub const SKIN_MAX_BYTES: usize = 128 * 1024;
pub const SKIN_SHA: [u8; 32] =
    crate::asset_hash::digest(b"85ecfaa99d2fe1afe2adcb1dfb02e46d5eb94d4cc5533ca94244f1eec659d737");
pub struct Skin {
    bytes: Vec<u8>,
}
impl Skin {
    pub fn prepare(bytes: Vec<u8>) -> Result<Self> {
        ensure!(
            bytes.len() == 98886 && crate::asset_hash::sha256(&bytes) == SKIN_SHA,
            "authentic Charles sandstone input"
        );
        Ok(Self { bytes })
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.bytes.capacity() + 16
    }
}
