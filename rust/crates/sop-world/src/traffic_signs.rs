//! Actual Source road-sign inputs and genuine committed CPU geometry. The
//! original catalogue keeps its append order; its art uses a checked UV map.
use crate::{
    MapIndex,
    asset_hash::sha256,
    ground_footprints::{Block, blocked, prepare_polygons},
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
    roads: Vec<Block<'a>>,
    outlines: Vec<Block<'a>>,
    work: u64,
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
        let mut work = 0;
        let mut spend = |n| Self::charge(&mut work, n);
        spend(t.buildings.len())?;
        let available = available.checked_sub(size_of::<Self>())
            .ok_or_else(|| anyhow::anyhow!("sign environment credit"))?;
        let roads = prepare_polygons(
            ["road", "sett", "dirt"].into_iter()
                .flat_map(|key| t.roads.get(key).into_iter().flatten()),
            available, &mut spend,
        )?;
        let outlines = prepare_polygons(
            t.buildings.iter()
                .filter(|b| b.minh < 3. && (!ipr || b.no_ipr))
                .map(|b| &b.rings)
                .chain(ipr.then_some(&t.solid).into_iter().flatten())
                .chain(sources.wire_solids(crate::streaming::TileId(t.i, t.j))?),
            available - roads.capacity() * size_of::<Block>(), spend,
        )?;
        Ok(Self { world, roads, outlines, work })
    }
    fn bytes(&self) -> usize {
        size_of::<Self>() + (self.outlines.capacity() + self.roads.capacity()) * size_of::<Block>()
    }
    fn charge(work: &mut u64, n: usize) -> Result<()> {
        *work = work.saturating_add(n as u64);
        ensure!(*work <= sign::Limits::default().work, "sign polygon query work");
        Ok(())
    }
}
impl sign::Environment for Environment<'_> {
    fn on_road(&mut self, x: f64, y: f64) -> std::result::Result<bool, sign::ProviderError> {
        blocked(&self.roads, [x, y], |n| Self::charge(&mut self.work, n))
            .map_err(|_| sign::ProviderError::Limit)
    }
    fn inside(&mut self, x: f64, y: f64) -> std::result::Result<bool, sign::ProviderError> {
        blocked(&self.outlines, [x, y], |n| Self::charge(&mut self.work, n))
            .map_err(|_| sign::ProviderError::Limit)
    }
    fn verge_clear(&mut self, x: f64, y: f64) -> std::result::Result<bool, sign::ProviderError> {
        // The half-metre mask can include a kerb cell, parking space
        // or tram bed even if the exact road polygons miss the point.
        if self.world.road_at(x, y) != Some(false) || self.on_road(x, y)? {
            return Ok(false);
        }
        if let Some(paint) = &self.world.tiles[0].metadata.native_paint {
            Self::charge(&mut self.work, paint.lowered.len())
                .map_err(|_| sign::ProviderError::Limit)?;
            if paint.lowered.iter().any(|e| e.crossing_landing(x, y)) {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn covers_relocation(&self, x: f64, y: f64) -> bool {
        // The polygon lists stop at the edge of this streaming tile.
        // A miss across that edge does not establish a clear verge.
        let [west, south, east, north] = self.world.bounds;
        x >= west && y >= south && x < east && y < north
    }
    fn on_tracks(&mut self, x: f64, y: f64) -> std::result::Result<bool, sign::ProviderError> {
        // Half a car, the edge of a sign and clearance for the swept
        // corners on curves. Test the final post, before grouping and
        // building its visible mesh, occupancy and collision shape.
        const CLEARANCE: f64 = 2.;
        let tracks = &self.world.tram_parts;
        let t = &self.world.tiles[0].metadata;
        let mut near = |line: &Vec<[f64; 2]>| {
            Self::charge(&mut self.work, 1 + line.len()).map_err(|_| sign::ProviderError::Limit)?;
            Ok(line.windows(2).any(|p| {
                sop_core::network::seg_dist(x, y, p[0], p[1]) < CLEARANCE
            }))
        };
        for line in tracks.down.iter().chain(&t.nearby_trams) {
            if near(line)? {
                return Ok(true);
            }
        }
        // A post beside a bridge approach can still extend into the car.
        // Keep signs on streets passing well below or above the tram.
        for (i, deck) in tracks.decks.iter().enumerate() {
            for line in deck {
                if near(line)?
                    && let Some(h) = self.world.declared_level_sample(i, x, y)
                    && (h - self.world.capture_height(x, y)).abs() < 3.5
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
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
        && a.terrain.bare == b.terrain.bare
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
                        + (s.polys.capacity()+s.bays.as_ref().map_or(0,Vec::capacity)) * size_of::<Polygon>()
                        + s.polys
                            .iter().chain(s.bays.iter().flatten())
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
                bays: s.bays.clone(),
            });
        }
        let crossings = t.crossings.clone();
        let selected = self.asset.directions().iter().enumerate().filter(|(_, d)| {
            d.x >= world.bounds[0] && d.x < world.bounds[2]
                && d.y >= world.bounds[1] && d.y < world.bounds[3]
        });
        let mut direction_ids = Vec::new();
        let count = selected.clone().count();
        ensure!(count * 4 + (section_bytes + crossing_bytes) * 2 + 4096 <= available,
            "sign selected direction credit");
        direction_ids.try_reserve_exact(count)?;
        for (i, _) in selected {
            direction_ids.push(u32::try_from(i)?);
        }
        let direction_bytes = direction_ids.capacity() * 4;
        let input_credit = available.checked_sub(direction_bytes)
            .ok_or_else(|| anyhow::anyhow!("sign direction storage"))?;
        let limits = parking::ParkingLimits {
            shared: sign::Limits {
                bytes: input_credit,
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
            parking::prepare_with_islands(&catalogue.snapshot(), &inputs.snapshot(), flags, limits, t.native_paint.as_deref().map_or(&[],|p|p.islands.as_slice()))
                .map_err(|e| anyhow::anyhow!("sign Source parking: {e:?}"))?;
        let spare = input_credit.checked_sub(candidate.output().charged_bytes)
            .ok_or_else(|| anyhow::anyhow!("sign parking output credit"))?;
        let mapping = self.art.mapping(candidate.catalogue(), spare)?;
        let mapping_bytes = mapping.capacity() * 4;
        let mut environment = Environment::new(world, sources,
            spare.checked_sub(mapping_bytes).ok_or_else(|| anyhow::anyhow!("sign mapping credit"))?)?;
        let environment_bytes = environment.bytes() + mapping_bytes + direction_bytes;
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
        let work = packet.data().work().checked_add(environment.work)
            .ok_or_else(|| anyhow::anyhow!("sign polygon accounting"))?;
        drop(environment);
        ensure!(
            walls.belongs(world, parking.json_sha256()),
            "sign original wall source belongs to current tile"
        );
        let mut parts = packet.into_live_parts();
        parts.remap_traffic_uv(&self.art, &mapping)?;
        // The packet now owns its geometry. Release the catalogue before
        // expensive wall probes and reuse the retired mapping/input credit.
        drop(mapping);
        drop(committed);
        drop(catalogue);
        drop(inputs.retire());
        phase_bytes = phase_bytes.max(parts.retained_bytes() + walls.retained_bytes() + direction_bytes);
        let (mounted, mount_work) =
            geometry::mount::apply_live(&mut parts, walls, input_credit, &Cancel(cancel))
                .map_err(|e| anyhow::anyhow!("sign actual rendered-wall mounting: {e:?}"))?;
        let vertices = [parts.traffic.as_ref(), parts.directions.as_ref()]
            .into_iter()
            .flatten()
            .map(|m| m.position().len())
            .sum();
        phase_bytes = phase_bytes.max(
            parts
                .retained_bytes()
                .checked_add(direction_bytes)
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
            input_credit
                .checked_sub(parts.retained_bytes())
                .ok_or_else(|| anyhow::anyhow!("sign occupancy remaining phase"))?,
        )?;
        let bytes = size_of::<Prepared>()
            + 2 * size_of::<usize>()
            + parts.retained_bytes()
            + occupancy.retained_bytes()
            + direction_ids.capacity() * 4;
        ensure!(
            bytes <= available && phase_bytes <= available && !cancel(),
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
