//! Actual Source road-sign inputs and genuine committed CPU geometry. The
//! original catalogue keeps its append order; its art uses a checked UV map.
use crate::{
    MapIndex,
    asset_hash::sha256,
    bounded::{Polygon, World},
    models::road_signs,
    sign_placement::{self as sign, geometry, parking, raw},
};
use anyhow::{Result, ensure};
use sop_core::network::{DriveBatch, DriveGraph};
use std::{
    mem::size_of,
    sync::{Arc, Mutex, Weak},
};
pub mod inputs;
pub mod occupancy;
pub mod post;
pub mod walls;
pub const PREPARATION_BYTES: usize = 128 * 1024 * 1024;
pub struct Source {
    expected: MapIndex,
    digest: [u8; 32],
    asset: Arc<raw::Asset>,
    catalogue: Mutex<parking::CatalogueOwner>,
    art: Arc<road_signs::Map>,
    retained: usize,
}
/// One genuine currently published source tile and the exact Source sorted
/// parking-neighbour graph, with its complete zones/crossings. No learned graph
/// history or empty missing-page fallback is accepted by the host producer.
pub struct TileInput<'a> {
    pub world: &'a Arc<World>,
    pub graph: &'a DriveGraph,
    pub batch: &'a Arc<DriveBatch>,
    pub parking: &'a crate::parking_inputs::Receipt,
    pub walls: &'a walls::Input,
    pub flags: parking::Flags,
    pub available: usize,
    pub cancel: &'a dyn Fn() -> bool,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Counts {
    pub points: usize,
    pub directions: usize,
    pub traffic_parts: usize,
    pub direction_parts: usize,
    pub posts: usize,
    pub groups: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub bytes: usize,
    pub phase_bytes: usize,
    pub work: u64,
    pub queries: usize,
    pub mounted: [usize; 2],
    pub roof_evidence: walls::RoofEvidence,
}
pub struct Prepared {
    pub post_bounds: crate::parking_inputs::producer::PostBounds,
    world: Weak<World>,
    source: Weak<Source>,
    pub tile: crate::streaming::TileId,
    pub source_digest: [u8; 32],
    pub metadata_digest: [u8; 32],
    parts: geometry::LiveParts,
    pub occupancy: occupancy::Occupancy,
    direction_ids: Vec<u32>,
    pub counts: Counts,
}
struct Environment<'a> {
    world: &'a World,
    outlines: Vec<&'a Polygon>,
}
impl<'a> Environment<'a> {
    fn new(
        world: &'a World,
        sources: &'a crate::tile_sources::TileSources,
        available: usize,
    ) -> Result<Self> {
        ensure!(
            world.source_ground && world.tiles.len() == 1 && sources.known(),
            "road-sign actual Source ground/effective geometry"
        );
        let t = &world.tiles[0].metadata;
        let ipr = t.ipr.is_some() && t.source_solid_present;
        let count = t
            .buildings
            .iter()
            .filter(|b| b.minh < 3. && (!ipr || b.no_ipr))
            .count()
            + if ipr { t.solid.len() } else { 0 }
            + sources
                .wire_solids(crate::streaming::TileId(t.i, t.j))?
                .count();
        ensure!(
            count <= 4096 && count * size_of::<&Polygon>() + size_of::<Self>() <= available,
            "sign actual complete outline references before allocation"
        );
        let mut outlines = Vec::new();
        outlines.try_reserve_exact(count)?;
        outlines.extend(
            t.buildings
                .iter()
                .filter(|b| b.minh < 3. && (!ipr || b.no_ipr))
                .map(|b| &b.rings),
        );
        if ipr {
            outlines.extend(t.solid.iter());
        }
        outlines.extend(sources.wire_solids(crate::streaming::TileId(t.i, t.j))?);
        ensure!(
            outlines.len() <= 4096
                && outlines.iter().map(|p| p.len()).sum::<usize>() <= 16384
                && outlines
                    .iter()
                    .flat_map(|p| p.iter())
                    .map(Vec::len)
                    .sum::<usize>()
                    <= 131072,
            "sign complete effective outline limits"
        );
        Ok(Self { world, outlines })
    }
}
impl sign::Environment for Environment<'_> {
    fn on_road(&mut self, x: f64, y: f64) -> std::result::Result<bool, sign::ProviderError> {
        let t = &self.world.tiles[0].metadata;
        Ok(["road", "sett", "dirt"].into_iter().any(|k| {
            t.roads
                .get(k)
                .into_iter()
                .flatten()
                .any(|p| crate::bounded::in_polygon(p, x, y))
        }))
    }
    fn inside(&mut self, x: f64, y: f64) -> std::result::Result<bool, sign::ProviderError> {
        Ok(self
            .outlines
            .iter()
            .any(|p| crate::bounded::in_polygon(p, x, y)))
    }
    fn height(&mut self, x: f64, y: f64) -> std::result::Result<f64, sign::ProviderError> {
        let h = self.world.capture_height(x, y);
        if h.is_finite() {
            Ok(h)
        } else {
            Err(sign::ProviderError::Unready)
        }
    }
}
fn same_index(a: &MapIndex, b: &MapIndex) -> bool {
    a.format == b.format
        && a.area == b.area
        && a.built == b.built
        && a.size == b.size
        && a.origin == b.origin
        && a.tile == b.tile
        && a.cols == b.cols
        && a.rows == b.rows
        && a.tiles == b.tiles
        && a.bbox_wgs84 == b.bbox_wgs84
        && a.reference() == b.reference()
        && a.terrain.n == b.terrain.n
        && a.terrain.step == b.terrain.step
        && a.terrain.unit == b.terrain.unit
        && a.terrain.structures == b.terrain.structures
        && a.gzip == b.gzip
        && a.tin.as_ref().map(|t| (t.format, &t.tiles))
            == b.tin.as_ref().map(|t| (t.format, &t.tiles))
}
impl Source {
    pub fn decode(
        index_bytes: &[u8],
        source_bytes: &[u8],
        decoded: raw::DecodedSource,
        available: usize,
    ) -> Result<(Arc<Self>, Vec<raw::JunctionTurns>)> {
        ensure!(
            available <= PREPARATION_BYTES && !source_bytes.is_empty(),
            "sign actual bounded source owner"
        );
        ensure!(
            index_bytes.len() <= 4 * 1024 * 1024 && source_bytes.len() <= 64 * 1024 * 1024,
            "sign source transport bounds"
        );
        let index_bound = index_bytes.len() * 16 + size_of::<MapIndex>();
        ensure!(
            decoded.peak_bytes() + index_bound <= available,
            "sign actual index/raw decode overlap before allocation"
        );
        let expected = MapIndex::decode(index_bytes)?;
        let asset = Arc::new(
            raw::admit_native(
                &decoded,
                raw::AdmissionLimits {
                    bytes: available - index_bound,
                    ..Default::default()
                },
            )
            .map_err(|e| anyhow::anyhow!("sign source projection: {e:?}"))?,
        );
        // The entire raw sign/point/direction DTO is really gone before art
        // decoding. Only the original ordered UTF16 paint turns escape.
        let turns = decoded.into_paint_turns();
        let turn_bytes = turns.capacity() * size_of::<raw::JunctionTurns>()
            + turns
                .iter()
                .map(|r| {
                    r.key.capacity() * 2
                        + r.rows.capacity() * size_of::<raw::Turn>()
                        + r.rows.iter().map(|r| r.text.capacity() * 2).sum::<usize>()
                })
                .sum::<usize>();
        let held = turn_bytes
            + asset.retained_bytes_bound()
            + expected.retained_bytes()?
            + source_bytes.len()
            + index_bytes.len();
        ensure!(
            held + road_signs::COLD_METADATA_BYTES <= available,
            "sign source and cold-art phase before allocation"
        );
        let bank = road_signs::Bank::decode(available - held, &|| false)?;
        let digest = sha256(source_bytes);
        let art = bank.for_source(digest, sha256(index_bytes), asset.catalogue())?;
        let catalogue = parking::CatalogueOwner::new(
            asset.clone(),
            parking::ParkingLimits {
                shared: sign::Limits {
                    bytes: available,
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .map_err(|e| anyhow::anyhow!("sign live catalogue: {e:?}"))?;
        let retained = size_of::<Self>()
            + 2 * size_of::<usize>()
            + expected.retained_bytes()?
            + asset.retained_bytes_bound()
            + 2 * size_of::<usize>()
            + parking::CatalogueOwner::retained_capacity_bytes(
                art.names().len(),
                art.names().iter().map(|s| s.len()).sum::<usize>(),
            )
            + art.retained_bytes();
        ensure!(
            retained + turn_bytes <= available,
            "sign source complete retained/raw overlap"
        );
        Ok((
            Arc::new(Self {
                expected,
                digest,
                asset,
                catalogue: Mutex::new(catalogue),
                art,
                retained,
            }),
            turns,
        ))
    }
    pub fn retained_bytes(&self) -> usize {
        self.retained
    }
    pub fn art(&self) -> &Arc<road_signs::Map> {
        &self.art
    }
    pub fn directions(&self) -> &[sign::DirectionSign] {
        self.asset.directions()
    }
    pub fn prepare(
        self: &Arc<Self>,
        input: TileInput<'_>,
        sources: &crate::tile_sources::TileSources,
    ) -> Result<Arc<Prepared>> {
        let TileInput {
            world,
            graph,
            batch,
            parking,
            walls,
            flags,
            available,
            cancel,
        } = input;
        ensure!(
            !cancel() && available <= PREPARATION_BYTES && same_index(&self.expected, &world.index),
            "sign current actual map/source/cancel"
        );
        let t = &world.tiles[0].metadata;
        let tile = crate::streaming::TileId(t.i, t.j);
        ensure!(
            parking.owns_index(&world.index)
                && parking.tile() == tile
                && parking.bounds() == world.bounds,
            "sign same actual tile/parking source receipt"
        );
        let raw_sections = parking.inputs().sections.as_deref().unwrap_or_default();
        let section_bytes = raw_sections.len() * size_of::<parking::Section>()
            + raw_sections
                .iter()
                .map(|s| {
                    s.code.capacity()
                        + s.category.capacity()
                        + s.polys.capacity() * size_of::<Polygon>()
                        + s.polys
                            .iter()
                            .map(|p| {
                                p.capacity() * size_of::<Vec<[f64; 2]>>()
                                    + p.iter().map(|r| r.capacity() * 16).sum::<usize>()
                            })
                            .sum::<usize>()
                })
                .sum::<usize>();
        let crossing_bytes = t.crossings.capacity() * size_of::<Vec<[f64; 2]>>()
            + t.crossings.iter().map(|r| r.capacity() * 16).sum::<usize>();
        ensure!(
            (section_bytes + crossing_bytes) * 2 + 4096 <= available,
            "sign actual DTO copy prepayment"
        );
        let mut sections = Vec::new();
        sections.try_reserve_exact(raw_sections.len())?;
        for s in raw_sections {
            sections.push(parking::Section {
                code: s.code.clone(),
                category: s.category.clone(),
                polys: s.polys.clone(),
            });
        }
        let crossings = t.crossings.clone();
        let mut direction_ids = Vec::new();
        direction_ids.try_reserve_exact(self.asset.directions().len())?;
        for (i, d) in self.asset.directions().iter().enumerate() {
            if d.x >= world.bounds[0]
                && d.x < world.bounds[2]
                && d.y >= world.bounds[1]
                && d.y < world.bounds[3]
            {
                direction_ids.push(u32::try_from(i)?);
            }
        }
        let limits = parking::ParkingLimits {
            shared: sign::Limits {
                bytes: available,
                ..Default::default()
            },
            ..Default::default()
        };
        let inputs =
            parking::TileInputs::new(graph, batch, sections, crossings, world.bounds, limits)
                .map_err(|e| anyhow::anyhow!("sign actual tile inputs: {e:?}"))?;
        let mut catalogue = self
            .catalogue
            .lock()
            .map_err(|_| anyhow::anyhow!("sign catalogue owner poisoned"))?;
        let candidate =
            parking::prepare_tile(&catalogue.snapshot(), &inputs.snapshot(), flags, limits)
                .map_err(|e| anyhow::anyhow!("sign Source parking: {e:?}"))?;
        let mapping = self.art.mapping(candidate.catalogue(), available)?;
        ensure!(!cancel(), "sign Source input cancelled before commit");
        let committed = catalogue
            .commit(&inputs, candidate)
            .map_err(|r| anyhow::anyhow!("sign Source catalogue commit: {:?}", r.kind))?;
        let points = committed.output().points().map_or(0, <[sign::Point]>::len);
        let directions = committed
            .output()
            .directions()
            .map_or(0, <[sign::DirectionSign]>::len);
        struct Cancel<'a>(&'a dyn Fn() -> bool);
        impl geometry::Control for Cancel<'_> {
            fn cancelled(&self) -> bool {
                (self.0)()
            }
        }
        let mut environment = Environment::new(world, sources, available)?;
        let environment_bytes =
            environment.outlines.capacity() * size_of::<&Polygon>() + size_of::<Environment<'_>>();
        let packet = geometry::prepare_packet(
            &committed,
            &mut environment,
            geometry::GeometryLimits {
                shared: sign::Limits {
                    bytes: available
                        .checked_sub(environment_bytes)
                        .ok_or_else(|| anyhow::anyhow!("sign outline/geometry overlap"))?,
                    ..limits.shared
                },
                ..Default::default()
            },
            &Cancel(cancel),
        )
        .map_err(|e| anyhow::anyhow!("sign actual source geometry: {e:?}"))?;
        packet
            .data()
            .validate_native_data()
            .map_err(|e| anyhow::anyhow!("sign actual numeric admission: {e:?}"))?;
        let mut phase_bytes = packet.data().charged_bytes() + environment_bytes;
        drop(environment);
        let work = packet.data().work();
        ensure!(
            walls.belongs(world, parking.json_sha256()),
            "sign original wall source belongs to current tile"
        );
        let mut parts = packet.into_live_parts();
        parts.remap_traffic_uv(&self.art, &mapping)?;
        let (mounted, mount_work) =
            geometry::mount::apply_live(&mut parts, walls, available, &Cancel(cancel))
                .map_err(|e| anyhow::anyhow!("sign actual rendered-wall mounting: {e:?}"))?;
        drop(committed);
        drop(catalogue);
        drop(inputs.retire());
        let vertices = [parts.traffic.as_ref(), parts.directions.as_ref()]
            .into_iter()
            .flatten()
            .map(|m| m.position().len())
            .sum();
        phase_bytes = phase_bytes.max(
            parts
                .retained_bytes()
                .checked_add(mapping.capacity() * 4)
                .and_then(|n| n.checked_add(direction_ids.capacity() * 4))
                .and_then(|n| {
                    n.checked_add(
                        occupancy::Occupancy::preparation_bytes(world, &parts.worker).ok()?,
                    )
                })
                .ok_or_else(|| anyhow::anyhow!("sign complete solid preparation invoice"))?,
        );
        let occupancy = occupancy::Occupancy::prepare(
            world,
            &parts.worker,
            available
                .checked_sub(parts.retained_bytes())
                .ok_or_else(|| anyhow::anyhow!("sign occupancy remaining phase"))?,
        )?;
        let bytes = size_of::<Prepared>()
            + 2 * size_of::<usize>()
            + parts.retained_bytes()
            + occupancy.retained_bytes()
            + direction_ids.capacity() * 4;
        ensure!(
            bytes + mapping.capacity() * 4 <= available && !cancel(),
            "sign actual output/temporary ownership"
        );
        let counts = Counts {
            points,
            directions,
            traffic_parts: parts.traffic.as_ref().map_or(0, |m| m.ranges().len()),
            direction_parts: parts.directions.as_ref().map_or(0, |m| m.ranges().len()),
            posts: parts.worker.posts.len(),
            groups: parts.worker.groups.len(),
            vertices,
            triangles: vertices / 3,
            bytes,
            phase_bytes,
            work: work
                .checked_add(mount_work)
                .ok_or_else(|| anyhow::anyhow!("sign whole mounting work overflow"))?,
            queries: parts.worker.queries,
            mounted,
            roof_evidence: walls.roof,
        };
        let mut post_bounds = crate::parking_inputs::producer::PostBounds::empty();
        for p in &parts.worker.sign_post_list {
            post_bounds.include([p[0], p[1]])?;
        }
        Ok(Arc::new(Prepared {
            post_bounds,
            world: Arc::downgrade(world),
            source: Arc::downgrade(self),
            tile,
            source_digest: self.digest,
            metadata_digest: parking.json_sha256(),
            parts,
            occupancy,
            direction_ids,
            counts,
        }))
    }
}
impl Prepared {
    pub fn world(&self) -> Option<Arc<World>> {
        self.world.upgrade()
    }
    pub fn owns_world(&self, world: &Arc<World>) -> bool {
        self.world.strong_count() > 0
            && self.world.ptr_eq(&Arc::downgrade(world))
            && self.tile
                == crate::streaming::TileId(world.tiles[0].metadata.i, world.tiles[0].metadata.j)
    }
    pub fn source(&self) -> Option<Arc<Source>> {
        self.source.upgrade()
    }
    pub fn direction_ids(&self) -> &[u32] {
        &self.direction_ids
    }
    pub fn traffic(&self) -> Option<&geometry::MeshArrays> {
        self.parts.traffic.as_ref()
    }
    pub fn directions(&self) -> Option<&geometry::MeshArrays> {
        self.parts.directions.as_ref()
    }
    pub fn worker(&self) -> &sign::PreparedWorker {
        &self.parts.worker
    }
    pub fn retained_bytes(&self) -> usize {
        self.counts.bytes
    }
}

#[cfg(test)]
mod tests;
