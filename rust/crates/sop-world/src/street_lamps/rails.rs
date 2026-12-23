//! Cold Source clipDecks/finishBridgeStone lamp query. The canonical boundary
//! sidecar changes no native render, support or collision producer.
use super::bridge::Bridge;
mod survey;
mod staged;
use crate::{
    asset_hash::sha256,
    bounded::{Polygon, World},
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
const RAW: &[u8] = include_bytes!("../../../../assets/charles-lamp-boundaries-v1.json");
const DEC19: &[u8] = include_bytes!("../../../../assets/charles-lamp-boundaries-dec19-2026.json");
const DEC19_HASH: [u8; 32] = crate::asset_hash::digest(b"6b52556859c8e2a0f32da227ef0cddf7b565a7bbd2408248f0b385f95b367a3b");
const DEC23: &[u8] = include_bytes!("../../../../assets/charles-lamp-boundaries-dec23-2026.json");
const DEC23_HASH: [u8; 32] = crate::asset_hash::digest(b"93c463d87ca3619199fd1efa47a77675b0bbf55a5821bd7de1498c5fcd999d96");
const _: () = assert!(DEC19.len() <= 32768 && DEC23.len() <= 32768);
const BETA: &[u8] = include_bytes!("../../../../assets/charles-lamp-boundaries-beta-1fc762a18d6a.json");
const BETA_HASH: [u8; 32] = crate::asset_hash::digest(b"9a5d08f48ac4c45581992f261eefad9d69889377f1b67bd8d5b5d25caaa34651");
const RAW_HASH: [u8; 32] = crate::asset_hash::digest(b"0c1b964fcee64380d29433452b92b899ba68f016f417a4ff9514d66990c408c9");

#[test]
fn embedded_topology_preserves_canonical_bytes_on_checkout() {
    assert_eq!(sha256(RAW), RAW_HASH);
    assert_eq!(sha256(BETA), BETA_HASH);
    assert_eq!(sha256(DEC19), DEC19_HASH);
    assert_eq!(sha256(DEC23), DEC23_HASH);
}

fn topology(index: &crate::MapIndex) -> (&'static [u8], [u8; 32], bool) {
    // The December exports pin the exact runtime metadata for each tile.
    match (index.area.as_str(), index.built.as_str()) {
        ("praha", "2026-12-23T14:47:00Z") => (DEC23, DEC23_HASH, true),
        ("praha", "2026-12-19T13:53:33Z") => (DEC19, DEC19_HASH, true),
        ("praha", "2026-12-17T18:51:02Z") => (BETA, BETA_HASH, true),
        _ => (RAW, RAW_HASH, false),
    }
}
pub const RETAINED_BYTES: usize = 128 * 1024;
pub const PREPARATION_BYTES: usize = 8 * 1024 * 1024;
const MAX_RAILS: usize = 2048;
fn clipped_input(world:&World,metadata:&[u8],phase:usize)->Result<Option<(Bridge,Input)>>{
    let Some(bridge) = Bridge::prepare(&world.index)? else {
        return Ok(None);
    };
    ensure!(world.tiles.len() == 1, "Charles single actual tile");
    let tile = &world.tiles[0].metadata;
    if !bridge.overlaps(tile.r#box) {
        return Ok(None);
    }
    let (bytes, hash, exact) = topology(&world.index);
    ensure!(
        bytes.len() <= 32768 && phase >= PREPARATION_BYTES,
        "Charles remaining cold phase"
    );
    ensure!(
        sha256(bytes) == hash,
        "Charles canonical topology checksum"
    );
    let c: Canonical = serde_json::from_slice(bytes)?;
    ensure!(
        c.format == 1 && c.tiles.len() == 3 && Some(c.bbox) == world.index.bbox_wgs84,
        "Charles canonical map source"
    );
    let Some(input) = c.tiles.into_iter().find(|t| t.id == [tile.i, tile.j]) else {
        return Ok(None);
    };
    // The deployed December survey has new clips at both bridge ends.
    let digest = sha256(metadata);
    let expected = if exact || tile.utility.is_empty() {
        input.input_hash
    } else if staged::input_hash(input.id) == Some(digest) {
        digest
    } else {
        survey::input_hash(input.id).context("Charles surveyed tile identity")?
    };
    ensure!(
        expected == digest && input.bounds == tile.r#box,
        "Charles exact tile input digest"
    );
    let source = c
        .source
        .get("src/charlesBridge.json")
        .context("Charles source hash")?;
    let hash = bridge.source_hash().map(|b| format!("{b:02x}")).concat();
    ensure!(source == &hash, "Charles canonical bridge source changed");
    Ok(Some((bridge,input)))
}

/// Use the same authenticated clipDecks boundary for the furniture zone mask.
pub(crate) fn furniture_decks(world:&World, metadata:&[u8], phase:usize)->Result<Vec<Polygon>>{
    let tile=&world.tiles[0].metadata;
    let clipped=if requested(world){clipped_input(world,metadata,phase)?}else{None};
    let mut result=Vec::new();
    for (i,s) in tile.structures.iter().enumerate(){
        let changed=clipped.as_ref().and_then(|(_,input)|input.structures.iter().find(|r|r.ordinal==i));
        if let Some(row)=changed{
            ensure!(row.level==s.level && s.kind==crate::levels::Kind::Bridge,"Charles furniture deck identity");
            result.extend_from_slice(&row.polys);
        }else{result.extend_from_slice(&s.polys);}
    }
    Ok(result)
}
pub fn requested(world: &World) -> bool {
    world
        .tiles
        .first()
        .is_some_and(|t| t.metadata.j == 64 && (52..=54).contains(&t.metadata.i))
}
pub fn canonical_hash(index: &crate::MapIndex) -> [u8; 32] {
    sha256(topology(index).0)
}
#[derive(Deserialize)]
struct Canonical {
    format: u8,
    bbox: [f64; 4],
    source: std::collections::BTreeMap<String, String>,
    tiles: Vec<Input>,
}
#[derive(Deserialize)]
struct Input {
    id: [i32; 2],
    input_hash: [u8; 32],
    bounds: [f64; 4],
    structures: Vec<Structure>,
}
#[derive(Deserialize)]
struct Structure {
    ordinal: usize,
    level: i32,
    polys: Vec<Polygon>,
}
/// Six values are actual Float32 Source cap centreline XY and inside-bottom H.
#[derive(Clone, Copy, Debug)]
pub struct Rail(pub [f64; 6]);
pub struct Prepared {
    world: Weak<World>,
    digest: [u8; 32],
    rails: Vec<Rail>,
    pub source_hash: [u8; 32],
    pub preparation_bytes: usize,
}
impl Prepared {
    pub fn owns(&self, world: &Arc<World>, digest: [u8; 32]) -> bool {
        self.world.strong_count() > 0
            && self.world.ptr_eq(&Arc::downgrade(world))
            && self.digest == digest
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + size_of::<World>() + 16 + self.rails.capacity() * size_of::<Rail>()
    }
    pub fn rails(&self) -> &[Rail] {
        &self.rails
    }
    pub fn nearest(
        &self,
        world: &Arc<World>,
        digest: [u8; 32],
        p: [f64; 2],
    ) -> Result<Option<[f64; 3]>> {
        ensure!(
            self.owns(world, digest) && p.into_iter().all(f64::is_finite),
            "Charles real query owner/input"
        );
        let mut best = 1.6 * 1.6;
        let mut foot = None;
        for Rail([ax, ay, ah, bx, by, bh]) in &self.rails {
            let dx = bx - ax;
            let dy = by - ay;
            let len = dx * dx + dy * dy;
            let t = (((p[0] - ax) * dx + (p[1] - ay) * dy) / if len == 0. { 1. } else { len })
                .clamp(0., 1.);
            let x = ax + t * dx;
            let y = ay + t * dy;
            let d = (x - p[0]).powi(2) + (y - p[1]).powi(2);
            if d < best {
                best = d;
                foot = Some([x, y, ah + t * (bh - ah)]);
            }
        }
        Ok(foot)
    }
}
/// Source-selected map/tile metadata is authenticated before using its prepared
/// topology. Changed inputs refuse; all heights are from this exact live World.
pub fn prepare(
    world: &Arc<World>,
    digest: [u8; 32],
    metadata: &[u8],
    retained: usize,
    phase: usize,
    cancelled: &impl Fn() -> bool,
) -> Result<Option<Prepared>> {
    ensure!(!cancelled(), "Charles query cancelled");
    let Some((bridge,input))=clipped_input(world,metadata,phase)? else{return Ok(None);};
    let mut rails = Vec::new();
    rails.try_reserve_exact(MAX_RAILS)?;
    let bytes =
        size_of::<Prepared>() + size_of::<World>() + 16 + rails.capacity() * size_of::<Rail>();
    ensure!(
        bytes <= RETAINED_BYTES.min(retained),
        "Charles remaining packet/query bank"
    );
    let mut total_points = 0usize;
    for s in &input.structures {
        ensure!(!cancelled(), "Charles query cancelled");
        let (_, original) = world
            .declared_level(s.ordinal)
            .context("Charles actual level grid pending")?;
        ensure!(
            original.level == s.level && original.kind == crate::levels::Kind::Bridge,
            "Charles actual structure ordinal"
        );
        for rings in &s.polys {
            for ring in rings {
                total_points = total_points
                    .checked_add(ring.len())
                    .context("Charles point overflow")?;
                ensure!(
                    ring.len() >= 3
                        && total_points <= 512
                        && ring.iter().flatten().all(|v| v.is_finite()),
                    "Charles source polygon bounds"
                );
            }
        }
        let segments = s
            .polys
            .iter()
            .flatten()
            .map(|r| {
                (0..r.len())
                    .map(|i| {
                        let a = r[i];
                        let b = r[(i + 1) % r.len()];
                        ((b[0] - a[0]).hypot(b[1] - a[1]) / 3.).ceil() as usize
                    })
                    .sum::<usize>()
            })
            .sum::<usize>();
        ensure!(segments <= 4096, "Charles side subdivision bound");
        let mask = crate::levels::Mask::new(input.bounds, &s.polys)?;
        ensure!(
            mask.width <= 500 && mask.height <= 500,
            "Charles actual mask size"
        );
        let missing = std::cell::Cell::new(false);
        let h = |x, y| {
            world
                .declared_level_sample(s.ordinal, x, y)
                .unwrap_or(f64::NAN)
        };
        let terrain = |x, y| {
            world.lamp_terrain(x, y).unwrap_or_else(|| {
                missing.set(true);
                f64::NAN
            })
        };
        let sides = crate::bridges::open_sides(
            &s.polys,
            input.bounds,
            &mask,
            &h,
            &terrain,
            original.deck_surface.as_ref(),
        )?;
        ensure!(!missing.get(), "Charles actual terrain owner pending");
        for side in sides {
            ensure!(!cancelled(), "Charles query cancelled");
            let f = |v: f64| f64::from(v as f32);
            // Source plain cap outside/inside offsets are rounded independently before
            // finishBridgeStone averages them; H is the inside bottom, not cap top.
            let center = |p: [f64; 2]| {
                [
                    0.5 * (f(p[0]) + f(p[0] - side.out[0] * 0.35)),
                    0.5 * (f(p[1]) + f(p[1] - side.out[1] * 0.35)),
                ]
            };
            let a = center(side.a);
            let b = center(side.b);
            if !bridge.on_charles(
                [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5],
                [b[0] - a[0], b[1] - a[1]],
                input.bounds,
            ) {
                continue;
            }
            ensure!(rails.len() < MAX_RAILS, "Charles rail count");
            rails.push(Rail([a[0], a[1], f(side.ha), b[0], b[1], f(side.hb)]));
        }
    }
    ensure!(
        !rails.is_empty(),
        "Charles complete rail query has no source sides"
    );
    Ok(Some(Prepared {
        world: Arc::downgrade(world),
        digest,
        rails,
        source_hash: sha256(RAW),
        preparation_bytes: PREPARATION_BYTES,
    }))
}
