//! Actual Source stop shelters: immutable authored opaque parts, separate pane
//! ownership and a counted glass-only grid overlay. Glass intentionally has no
//! draw, matching `stopShelters.ts`; fragments are cosmetic, never rigid props.
mod source;
mod fittings;
mod runtime;
pub use runtime::Runtime;
pub mod chips;
use crate::{
    MapIndex, Vertex,
    bounded::{Polygon, World, in_polygon},
    building_stone::FacadeVertex,
    facade_route::StoneChunk,
    raster::Geo,
    streaming::{Ticket, TileId},
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
pub use source::{Part, Shape};
use std::{
    mem::size_of,
    sync::{
        Arc, Weak,
    },
};
pub const PREPARATION_BYTES: usize = 64 * 1024 * 1024;
// Reuse the existing visible-furniture envelope. Exceeding it refuses the WHOLE
// tile; no shelter is truncated to make the frame or Scene fit.
pub const MAX_PANES: usize = crate::native_benches::MAX_INSTANCES;
const MAX_WORK: u64 = 100_000_000;
#[derive(Deserialize)]
struct Raw {
    i: i32,
    j: i32,
    r#box: [f64; 4],
    #[serde(default)]
    buildings: Vec<source::Building>,
    #[serde(default)]
    rails: Vec<source::Rail>,
    #[serde(default)]
    drive: Vec<source::Drive>,
    solid: Option<Vec<Polygon>>,
    ipr: Option<serde::de::IgnoredAny>,
}
pub struct Inputs {
    raw: Raw,
    glass: Vec<(u32, Shape)>,
    drawn: Vec<(u32, Shape)>,
    osm_excluded:Vec<u32>,
    digest: [u8; 32],
    metadata_hash: [u8; 32],
    map: Weak<MapIndex>,
    pub bytes: usize,
}
impl Inputs {
    pub fn decode(
        index: &Arc<MapIndex>,
        tile: TileId,
        json: &[u8],
        hidden: &[&Polygon],
        porch: bool,
        available: usize,
    ) -> Result<Self> {
        ensure!(
            available <= PREPARATION_BYTES
                && json
                    .len()
                    .checked_mul(16)
                    .is_some_and(|n| n + 65536 < available),
            "shelter actual source decode envelope"
        );
        crate::native_bins::json_preflight(json, 4 * 1024 * 1024)?;
        let raw: Raw = serde_json::from_slice(json)?;
        ensure!(TileId(raw.i, raw.j) == tile, "shelter actual tile identity");
        ensure!(
            raw.r#box.into_iter().zip(index.tile_bounds(tile).context("shelter authenticated tile bounds")?)
                .all(|(a, b)| a.is_finite() && (a - b).abs() < 0.02),
            "shelter actual map bounds"
        );
        ensure!(
            raw.buildings.iter().all(|b| b.id.len() <= 256
                && b.rings
                    .iter()
                    .flatten()
                    .flatten()
                    .all(|x| x.is_finite() && x.abs() < 1e7)
                && b.minh.is_finite()
                && b.h.is_none_or(|h| h.is_finite())),
            "shelter source building fields"
        );
        ensure!(
            raw.rails
                .iter()
                .all(|r| r.pts.iter().flatten().all(|v| v.is_finite()))
                && raw.drive.iter().all(|r| r.width.is_finite()
                    && r.width >= 0.
                    && r.pts.iter().flatten().all(|v| v.is_finite())),
            "shelter source stop lines"
        );
        let lines = source::lines(&raw.rails, &raw.drive);
        let marked = raw.buildings.iter().any(|b| b.shelter == Some(1));
        let mut glass = Vec::new();
        for (row, b) in raw.buildings.iter().enumerate() {
            if let Some(s) = source::shape(b, &lines, marked) {
                ensure!(
                    !b.id.is_empty(),
                    "Source shelter positive lacks actual building identity"
                );
                glass.push((row as u32, s));
            }
        }
        ensure!(
            glass.len() <= MAX_PANES,
            "whole Source shelter pane count exceeds existing family envelope"
        );
        // EXACT roofs job subset: own + noIPR and all landmark/stairwell hides.
        let given_way = |b: &source::Building| {
            let Some(r) = b.rings.first().filter(|r| !r.is_empty()) else {
                return false;
            };
            let p = [
                r.iter().map(|p| p[0]).sum::<f64>() / r.len() as f64,
                r.iter().map(|p| p[1]).sum::<f64>() / r.len() as f64,
            ];
            hidden.iter().any(|q| in_polygon(q, p[0], p[1]))
                || raw
                    .buildings
                    .iter()
                    .filter(|b| {
                        matches!(
                            b.id.as_str(),
                            "way/839316634" | "way/839316635" | "way/839316636" | "way/839316637"
                        ) || (porch && b.id == "way/379386266")
                    })
                    .any(|q| in_polygon(&q.rings, p[0], p[1]))
        };
        let extrude: Vec<_> = raw
            .buildings
            .iter()
            .enumerate()
            .filter(|(_, b)| b.own && (raw.ipr.is_none() || b.no_ipr) && !given_way(b))
            .collect();
        let mut osm_excluded=Vec::new();
        osm_excluded.try_reserve_exact(raw.buildings.len())?;
        for (row,b) in raw.buildings.iter().enumerate(){
            if b.own&&(raw.ipr.is_none()||b.no_ipr)&&!extrude.iter().any(|(i,_)|*i==row){osm_excluded.push(row as u32);}
        }
        let marked = extrude.iter().any(|(_, b)| b.shelter == Some(1));
        let mut drawn = Vec::new();
        for (row, b) in extrude {
            if let Some(s) = source::shape(b, &lines, marked) {
                drawn.push((row as u32, s));
            }
        }
        let bytes = size_of::<Self>()+osm_excluded.capacity()*4
            + raw.buildings.capacity() * size_of::<source::Building>()
            + raw
                .buildings
                .iter()
                .map(|b| b.id.capacity() + b.kind.capacity() + polygon_bytes(&b.rings))
                .sum::<usize>()
            + raw.rails.capacity() * size_of::<source::Rail>()
            + raw
                .rails
                .iter()
                .map(|l| l.kind.capacity() + l.pts.capacity() * 16)
                .sum::<usize>()
            + raw.drive.capacity() * size_of::<source::Drive>()
            + raw
                .drive
                .iter()
                .map(|l| l.pts.capacity() * 16)
                .sum::<usize>()
            + raw.solid.as_ref().map_or(0, |p| {
                p.capacity() * size_of::<Polygon>() + p.iter().map(polygon_bytes).sum::<usize>()
            })
            + glass.capacity() * size_of::<(u32, Shape)>()
            + drawn.capacity() * size_of::<(u32, Shape)>();
        ensure!(
            json.len() * 16 + bytes <= available,
            "shelter actual decoded metadata overlap"
        );
        Ok(Self {
            raw,
            glass,
            drawn,
            osm_excluded,
            digest: [0; 32],
            metadata_hash: crate::asset_hash::sha256(json),
            map: Arc::downgrade(index),
            bytes,
        })
    }
    pub fn source_digest(mut self, digest: [u8; 32]) -> Self {
        self.digest = digest;
        self
    }
    pub fn osm_excluded_rows(&self)->impl Iterator<Item=u32>+'_ {self.osm_excluded.iter().copied().chain(self.drawn.iter().map(|p|p.0))}
    pub fn glass_rows(&self) -> impl Iterator<Item = u32> + '_ {
        self.glass.iter().map(|v| v.0)
    }
    pub fn has_glass(&self) -> bool {
        !self.glass.is_empty()
    }
    pub fn opaque_count(&self) -> usize {
        self.drawn.len()
    }
    pub fn prepare(
        self,
        world: &World,
        sky: Option<&crate::building_shell::Inputs>,
        picture: bool,
        runtime:&Arc<Runtime>,
        available: usize,
        cancelled: impl Fn() -> bool,
    ) -> Result<Prepared> {
        self.prepare_with_field(world,(sky,None),picture,false,runtime,available,cancelled)
    }
    pub(crate) fn prepare_with_field(
        self,
        world: &World,
        (sky,shared): (Option<&crate::building_shell::Inputs>,Option<&crate::sky_view::Field>),
        picture: bool,
        // The street props dress the shelters, so that their plain parts aren't drawn.
        dressed: bool,
        runtime:&Arc<Runtime>,
        available: usize,
        cancelled: impl Fn() -> bool,
    ) -> Result<Prepared> {
        let picture = picture && !dressed;
        ensure!(
            available <= PREPARATION_BYTES && self.bytes < available && !cancelled(),
            "shelter current preparation envelope"
        );
        ensure!(
            self.map.ptr_eq(&Arc::downgrade(&world.index))
                && world.tiles.len() == 1
                && self.raw.r#box == world.bounds,
            "shelter actual World owner"
        );
        let geo = Geo {
            size: [
                world.bounds[2] - world.bounds[0],
                world.bounds[3] - world.bounds[1],
            ],
            origin: [-world.bounds[0], -world.bounds[1]],
        };
        let [w, h] = geo.dimensions();
        let point = |i: usize| {
            [
                (i % w) as f64 * 0.5 + 0.25 - geo.origin[0],
                geo.size[1] - ((i / w) as f64 * 0.5 + 0.25) - geo.origin[1],
            ]
        };
        let ipr = self.raw.ipr.is_some() && self.raw.solid.is_some();
        let footprints: Vec<_> = self
            .raw
            .buildings
            .iter()
            .enumerate()
            .filter(|(_, b)| b.minh < 3. && (!ipr || b.no_ipr))
            .map(|(row, b)| (row as u32, &b.rings))
            .collect();
        let solid = |x, y| {
            self.raw
                .solid
                .as_ref()
                .is_some_and(|p| p.iter().any(|p| in_polygon(p, x, y)))
        };
        let mut work = 0u64;
        let mut panes = Vec::new();
        panes.try_reserve_exact(self.glass.len())?;
        let mut cells = Vec::new();
        for &(row, shape) in &self.glass {
            ensure!(!cancelled(), "shelter Source preparation cancelled");
            let building = &self.raw.buildings[row as usize];
            let base = building.rings[0]
                .iter()
                .map(|p| world.capture_height(p[0], p[1]))
                .fold(f64::INFINITY, f64::min);
            ensure!(base.is_finite(), "shelter actual Source ground");
            let parts = shape.parts();
            let keep: Vec<_> = parts.iter().filter(|p| p.h > 1.5 && p.a < 0.5).collect();
            let mut swept = Vec::<(u32, bool)>::new();
            let mut u = -shape.length / 2. - 0.3;
            while u <= shape.length / 2. + 0.3 {
                let mut v = -shape.depth / 2. - 0.3;
                while v <= shape.depth / 2. + 0.3 {
                    charge(&mut work, 1 + footprints.len() as u64)?;
                    let (x, y) = (
                        shape.x + shape.c * u - shape.s * v,
                        shape.y + shape.s * u + shape.c * v,
                    );
                    if let Some(i) = geo.index(w, h, x, y) {
                        let p = point(i);
                        let original = footprints.iter().any(|(_, p0)| in_polygon(p0, p[0], p[1]))
                            || solid(p[0], p[1])
                            || world.cell_at(p[0], p[1], 0, world.ground(p[0], p[1])) == 255;
                        if original {
                            let removed = !keep.iter().any(|p| {
                                ((x - p.x) * p.c + (y - p.y) * p.s).abs() < p.a / 2. + 0.3
                                    && (-(x - p.x) * p.s + (y - p.y) * p.c).abs() < p.b / 2. + 0.3
                            });
                            swept.push((i as u32, removed));
                        }
                    }
                    v += 0.2;
                }
                u += 0.2;
            }
            swept.sort_unstable_by_key(|v| v.0);
            let mut at = 0;
            let start = cells.len();
            let mut released = 0;
            while at < swept.len() {
                let cell = swept[at].0;
                let mut removed = false;
                while at < swept.len() && swept[at].0 == cell {
                    removed |= swept[at].1;
                    at += 1;
                }
                let p = point(cell as usize);
                released += usize::from(removed);
                // World was rastered without ALL shelter rows. Its surviving
                // wall/IPR/barrier contribution already has an authority; do
                // not extrude that other geometry a second time for glass.
                let other = world.cell_at(p[0],p[1],0,world.ground(p[0],p[1]))==255;
                cells.push(Cell {
                    cell,
                    pane: panes.len() as u32,
                    permanent: !removed,
                    owned: !other,
                });
            }
            // Source doesn't admit a Pane with no captured cells. Still retain
            // the authored glass offer and identity, explicitly with zero cells.
            panes.push(Pane {
                row,
                id: building.id.clone().into_boxed_str(),
                shape,
                base,
                cells: start..cells.len(),
                released,
                slot:runtime.register(&world.index,&building.id,&building.rings)?,
                runtime:runtime.clone(),
            });
            ensure!(
                self.bytes
                    + cells.capacity() * size_of::<Cell>()
                    + swept.capacity() * size_of::<(u32, bool)>()
                    + panes.capacity() * size_of::<Pane>()
                    < available,
                "shelter cell preparation overlap"
            );
        }
        // Ground relief, walls, roof fixtures and shelters all sample the
        // same tile and nine-tile shadower set. Without a relief request
        // compute the field once here, never once per shelter.
        drop(footprints);
        let mut live = self.bytes + size_of::<Prepared>() + panes.iter().map(|p|p.id.len()).sum::<usize>()
            + cells.capacity() * size_of::<Cell>()
            + panes.capacity() * size_of::<Pane>() + self.drawn.len() * size_of::<Roof>();
        let private = if picture && !self.drawn.is_empty() && shared.is_none() {
            let input = sky.context("shelter Source sky context required")?;
            let scratch = crate::sky_view::scratch_for(world.bounds,&input.shapes)?;
            ensure!(live.checked_add(scratch).is_some_and(|n|n<=available), "shelter sky worker credit");
            let field = crate::sky_view::field(world,&input.shapes,&mut |n|{
                let before=work;
                charge(&mut work,n)?;
                ensure!(before >> 16 == work >> 16 || !cancelled(),"shelter sky cancelled");
                Ok(())
            })?;
            live += field.retained_bytes();
            Some(field)
        } else { None };
        let field = shared.or(private.as_ref());
        let mut chunks = Vec::new();
        if picture {
            live += self.drawn.len() * size_of::<StoneChunk>();
            ensure!(live <= available,"shelter chunk directory");
            chunks.try_reserve_exact(self.drawn.len())?;
        }
        let mut roofs = Vec::new();
        roofs.try_reserve_exact(self.drawn.len())?;
        for &(row, shape) in &self.drawn {
            let building = &self.raw.buildings[row as usize];
            let base = building.rings[0]
                .iter()
                .map(|p| world.capture_height(p[0], p[1]))
                .fold(f64::INFINITY, f64::min);
            let parts=shape.parts();
            let tram = self.raw.rails.iter().filter(|r| r.kind == "tram").flat_map(|r| &r.pts).any(|p| (p[0] - shape.x).hypot(p[1] - shape.y) < 16.);
            roofs.push(Roof {
                shape,
                tram,
                row,
                part: parts[0],
                panel:parts[1],
                base,
            });
            // A pure World/physics caller has no presentation request. Its
            // authored roof and grid still exist; native's requested pictures
            // must instead have the real Source sky context below.
            if !picture { continue; }
            let parts = fittings::dress(shape, parts);
            let staging = parts.capacity() * size_of::<Part>() + vertex_count(&parts) * (size_of::<Vertex>() + size_of::<[f32;4]>()
                + size_of::<FacadeVertex>() + size_of::<f32>() + size_of::<u32>());
            ensure!(!cancelled() && live.checked_add(staging).is_some_and(|n|n<=available),
                "shelter geometry preparation unavailable");
            let (mut vertices, attrs) = emit(parts, base, world)?;
            charge(&mut work, vertices.len() as u64)?;
            let mut attributes = Vec::new();
            attributes.try_reserve_exact(attrs.len())?;
            let sky = sky
                .context("shelter Source sky context required")?
                .detail_sky(world, &vertices, &attrs, &mut work, field)?;
            attributes.extend(
                attrs
                    .into_iter()
                    .zip(sky)
                    .map(|(facade, sky)| FacadeVertex {
                        facade,
                        detail: [-1., 1., 1., 0.],
                        sky,
                    }),
            );
            let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
            for p in &vertices {
                for i in 0..3 {
                    bounds[0][i] = bounds[0][i].min(p.position[i]);
                    bounds[1][i] = bounds[1][i].max(p.position[i]);
                }
            }
            let indices = (0..vertices.len() as u32).collect::<Vec<_>>();
            vertices.shrink_to_fit();
            chunks.push(StoneChunk {
                vertices,
                attributes,
                indices,
                bounds,
                visibility: Default::default(),
            });
            live += chunks.last().unwrap().retained_bytes();
            ensure!(live <= available, "shelter geometry/sky preparation overlap");
        }
        live -= private.as_ref().map_or(0,crate::sky_view::Field::retained_bytes);
        drop(private);
        ensure!(live + cells.len() * size_of::<(u32,u32)>() <= available, "shelter index credit");
        let mut index: Vec<_> = cells
            .iter()
            .enumerate()
            .map(|(i, c)| (c.cell, i as u32))
            .collect();
        index.sort_unstable();
        let prepared = Prepared {
            tile: TileId(self.raw.i, self.raw.j),
            map: self.map,
            digest: self.digest,
            metadata_hash: self.metadata_hash,
            geo,
            panes,
            cells,
            index,
            chunks,
            roofs,
            work,
        };
        ensure!(
            prepared.retained_bytes() + self.bytes < available,
            "shelter full retained preparation overlap"
        );
        Ok(prepared)
    }
}
fn polygon_bytes(p: &Polygon) -> usize {
    p.capacity() * size_of::<Vec<[f64; 2]>>() + p.iter().map(|r| r.capacity() * 16).sum::<usize>()
}
fn charge(work: &mut u64, n: u64) -> Result<()> {
    *work = work.checked_add(n).context("shelter work overflow")?;
    ensure!(*work <= MAX_WORK, "shelter Source work limit");
    Ok(())
}
pub struct Pane {
    pub row: u32,
    pub id: Box<str>,
    pub shape: Shape,
    pub base: f64,
    cells: std::ops::Range<usize>,
    released: usize,
    slot:u16,
    runtime:Arc<Runtime>,
}
impl Pane {
    pub fn breakable(&self) -> bool {
        self.released > 0
    }
    pub fn broken(&self) -> bool {
        self.runtime.broken(self.slot)
    }
}
#[derive(Clone, Copy)]
struct Cell {
    cell: u32,
    pane: u32,
    permanent: bool,
    owned: bool,
}
pub struct Prepared {
    tile: TileId,
    map: Weak<MapIndex>,
    digest: [u8; 32],
    metadata_hash: [u8; 32],
    geo: Geo,
    panes: Vec<Pane>,
    cells: Vec<Cell>,
    index: Vec<(u32, u32)>,
    pub chunks: Vec<StoneChunk>,
    roofs: Vec<Roof>,
    pub work: u64,
}
/// The state of one shelter's glass, which every copy of the shelter shares.
#[derive(Clone)]
pub struct Glass {
    runtime: Arc<Runtime>,
    slot: u16,
}
impl Glass {
    pub fn broken(&self) -> bool {
        self.runtime.broken(self.slot)
    }
}
/// A shelter that is drawn, for the furniture that dresses it.
pub struct Standing {
    pub shape: Shape,
    pub base: f64,
    /// Trams stop here: it has a departure board more often than not.
    pub tram: bool,
    pub glass: Option<Glass>,
}
#[derive(Clone,Copy)]
struct Roof {
    shape: Shape,
    tram: bool,
    panel:Part,
    row: u32,
    part: Part,
    base: f64,
}
impl Prepared {
    pub fn standing(&self) -> impl Iterator<Item = Standing> + '_ {
        self.roofs.iter().map(|r| Standing {
            shape: r.shape,
            base: r.base,
            tram: r.tram,
            glass: self.panes.iter().find(|p| p.row == r.row && p.breakable()).map(|p| Glass { runtime: p.runtime.clone(), slot: p.slot }),
        })
    }
    pub fn lightboxes(&self)->impl Iterator<Item=[f32;7]>+'_{
        self.roofs.iter().map(|r|{
            let p=&r.panel;
            [p.x,p.y,r.base,p.c,p.s,p.b,p.a].map(|v|v as f32)
        })
    }
    pub fn tile(&self) -> TileId {
        self.tile
    }
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }
    pub fn metadata_hash(&self) -> [u8; 32] {
        self.metadata_hash
    }
    pub fn panes(&self) -> &[Pane] {
        &self.panes
    }
    pub fn owns(&self, world: &World) -> bool {
        self.map.ptr_eq(&Arc::downgrade(&world.index))
            && self.map.strong_count() > 0
            && world.tiles.len() == 1
            && self.tile == TileId(world.tiles[0].metadata.i, world.tiles[0].metadata.j)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.panes.capacity() * size_of::<Pane>()
            + self.panes.iter().map(|p| p.id.len()).sum::<usize>()
            + self.cells.capacity() * size_of::<Cell>()
            + self.index.capacity() * 8
            + self.chunks.capacity() * size_of::<StoneChunk>()
            + self.roofs.capacity() * size_of::<Roof>()
            + self
                .chunks
                .iter()
                .map(StoneChunk::retained_bytes)
                .sum::<usize>()
    }
    pub fn roof_at(&self,x:f64,y:f64)->f64{roof_top(&self.roofs,x,y)}
    pub(crate) fn roof_projection(&self)->Result<RoofProjection>{let mut roofs=Vec::new();roofs.try_reserve_exact(self.roofs.len())?;roofs.extend_from_slice(&self.roofs);Ok(RoofProjection{roofs})}
    pub(crate) fn roof_projection_bound(&self)->usize{std::mem::size_of::<RoofProjection>()+2*self.roofs.len()*std::mem::size_of::<Roof>()}
    pub fn revision(&self) -> u64 {
        self.panes.first().map_or(0,|p|p.runtime.revision())
    }
    pub fn shared_runtime_bytes(&self)->usize{self.panes.first().map_or(0,|p|p.runtime.retained_bytes())}
    pub fn bind_scene(&self,world:&World,epoch:u64)->Result<()>{ensure!(self.owns(world),"Source shelter Scene World");if let Some(p)=self.panes.first(){p.runtime.bind_scene(&world.index,epoch)?;}Ok(())}
    pub fn pristine_overlay_cell(&self,base:u8,x:f64,y:f64,level:i32)->u8{self.overlay_cell_mode(base,x,y,level,true)}
    pub fn overlay_cell(&self,base:u8,x:f64,y:f64,level:i32)->u8{self.overlay_cell_mode(base,x,y,level,false)}
    fn overlay_cell_mode(&self, base: u8, x: f64, y: f64, level: i32,pristine:bool) -> u8 {
        if base == 255 || level != 0 {
            return base;
        }
        let [w, h] = self.geo.dimensions();
        let Some(i) = self.geo.index(w, h, x, y) else {
            return base;
        };
        let start = self.index.partition_point(|p| p.0 < i as u32);
        if self.index[start..]
            .iter()
            .take_while(|p| p.0 == i as u32)
            .any(|p| {
                let c = self.cells[p.1 as usize];
                c.owned && (c.permanent || pristine || !self.panes[c.pane as usize].broken())
            })
        {
            255
        } else {
            base
        }
    }
    /// Only the checked same-source Scene transaction calls this after its full
    /// collider replacement is ready; false never changes current publication.
    pub fn shatter(&self, pane: usize,epoch:u64) -> bool {
        let Some(p) = self.panes.get(pane) else {
            return false;
        };
        p.breakable() && p.runtime.shatter(p.slot,epoch)
    }
    pub fn check_scene(&self,epoch:u64)->Result<()>{ensure!(self.panes.iter().all(|p|p.runtime.epoch()==epoch),"stale Source shelter scene authority");Ok(())}
    pub fn transfer_runtime(&self, old: &Self) -> Result<()> {
        ensure!(
            self.tile == old.tile
                && self.digest == old.digest
                && self.metadata_hash == old.metadata_hash
                && self.map.ptr_eq(&old.map)
                && self.panes.len() == old.panes.len(),
            "shelter source runtime transfer identity"
        );
        for (a, b) in self.panes.iter().zip(&old.panes) {
            ensure!(
                a.row == b.row && a.id == b.id,
                "shelter actual pane identity"
            );
        }
        ensure!(self.panes.iter().zip(&old.panes).all(|(a,b)|a.slot==b.slot&&Arc::ptr_eq(&a.runtime,&b.runtime)),"shelter map-lifetime identity owner changed");
        Ok(())
    }
    pub fn collision(&self, pane: usize, keepers: bool) -> Result<Collision> {
        let p = self.panes.get(pane).context("shelter actual pane index")?;
        let [w, _] = self.geo.dimensions();
        let mut positions = Vec::new();
        let mut triangles = Vec::new();
        let count = self.cells[p.cells.clone()]
            .iter()
            .filter(|c| c.owned && (!keepers || c.permanent))
            .count();
        let roof = usize::from(self.roofs.iter().any(|r| r.row == p.row));
        positions.try_reserve_exact(count * 8 + roof * 8)?;
        triangles.try_reserve_exact(count * 12 + roof * 10)?;
        for cell in self.cells[p.cells.clone()]
            .iter()
            .filter(|c| c.owned && (!keepers || c.permanent))
        {
            let i = cell.cell as usize;
            let x = (i % w) as f64 / 2. - self.geo.origin[0];
            let y = self.geo.size[1] - (i / w) as f64 / 2. - self.geo.origin[1];
            let at = positions.len() as u32;
            // Authentic half-metre Source grid prism, not display slat/roof
            // geometry. All coordinates remain f64 and map axes are explicit.
            for [dx, dy, dz] in [
                [0., 0., 0.],
                [0.5, 0., 0.],
                [0.5, 0., 2.6],
                [0., 0., 2.6],
                [0., -0.5, 0.],
                [0.5, -0.5, 0.],
                [0.5, -0.5, 2.6],
                [0., -0.5, 2.6],
            ] {
                positions.push([x + dx, p.base + dz, -(y + dy)]);
            }
            for t in [
                [0, 2, 1],
                [0, 3, 2],
                [4, 5, 6],
                [4, 6, 7],
                [0, 1, 5],
                [0, 5, 4],
                [3, 7, 6],
                [3, 6, 2],
                [0, 4, 7],
                [0, 7, 3],
                [1, 2, 6],
                [1, 6, 5],
            ] {
                triangles.push(t.map(|v| v + at));
            }
        }
        // Source roofSurface keeps this genuine generated roof after glass
        // shattering. Capture f64 authored faces before display downcast.
        if let Some(r) = self.roofs.iter().find(|r| r.row == p.row) {
            let roof = r.part;
            let at = positions.len() as u32;
            for [u, v, h] in [
                [-1., -1., 0.],
                [1., -1., 0.],
                [1., 1., 0.],
                [-1., 1., 0.],
                [-1., -1., 1.],
                [1., -1., 1.],
                [1., 1., 1.],
                [-1., 1., 1.],
            ] {
                let (x, y) = (u * roof.a / 2., v * roof.b / 2.);
                positions.push([
                    roof.x + roof.c * x - roof.s * y,
                    r.base + roof.lift + h * roof.h,
                    -(roof.y + roof.s * x + roof.c * y),
                ]);
            }
            for t in [
                [0, 5, 1],
                [0, 4, 5],
                [1, 6, 2],
                [1, 5, 6],
                [2, 7, 3],
                [2, 6, 7],
                [3, 4, 0],
                [3, 7, 4],
                [4, 6, 5],
                [4, 7, 6],
            ] {
                triangles.push(t.map(|v| v + at));
            }
        }
        Ok(Collision {
            positions,
            triangles,
        })
    }
    pub fn collision_counts(&self, pane: usize, keepers: bool) -> Option<(usize, usize)> {
        let p = self.panes.get(pane)?;
        let cells = self.cells[p.cells.clone()]
            .iter()
            .filter(|c| c.owned && (!keepers || c.permanent))
            .count();
        let roof = usize::from(self.roofs.iter().any(|r| r.row == p.row));
        Some((cells * 8 + roof * 8, cells * 12 + roof * 10))
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"tile":self.tile,"digest":self.digest,"metadata_hash":self.metadata_hash,"offered":self.panes.len(),"opaque":self.roofs.len(),"revision":self.revision(),"retained_bytes":self.retained_bytes(),"work":self.work,"runtime":self.panes.first().map(|p|p.runtime.status()),"owned_cells":self.cells.iter().filter(|c|c.owned).count(),"other_cells":self.cells.iter().filter(|c|!c.owned).count(),"panes":self.panes.iter().enumerate().map(|(i,p)|serde_json::json!({"pane":i,"row":p.row,"osm":p.id,"shape":p.shape,"base":p.base,"broken":p.broken(),"breakable":p.breakable(),"cells":p.cells.len(),"source_released_cells":p.released,"whole":self.collision_counts(i,false),"keepers":self.collision_counts(i,true)})).collect::<Vec<_>>()})
    }
}
pub struct Collision {
    pub positions: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}
pub struct Descriptor {
    pub ticket: Ticket,
    pub pane: u32,
    pub world: Weak<World>,
    pub digest: [u8; 32],
    pub metadata_hash: [u8; 32],
}
impl Descriptor {
    pub fn prepare(
        ticket: Ticket,
        world: &Arc<World>,
        source: &Prepared,
        pane: usize,
    ) -> Result<Self> {
        ensure!(
            ticket.generation > 0
                && ticket.tile == source.tile
                && source.owns(world)
                && pane < source.panes.len(),
            "shelter exact current World/ticket/pane"
        );
        Ok(Self {
            ticket,
            pane: pane as u32,
            world: Arc::downgrade(world),
            digest: source.digest,
            metadata_hash: source.metadata_hash,
        })
    }
}
fn vertex_count(parts: &[Part]) -> usize {
    // Grounded boxes omit the buried face. Raised seats and the canopy
    // also need their undersides when viewed from the platform.
    parts.iter().map(|p| if p.lift > 0. { 36 } else { 30 }).sum()
}

fn emit(parts: Vec<Part>, base: f64, world: &World) -> Result<(Vec<Vertex>, Vec<[f32; 4]>)> {
    let (mut vertices, mut attrs) = (Vec::new(), Vec::new());
    vertices.try_reserve_exact(vertex_count(&parts))?;
    attrs.try_reserve_exact(vertex_count(&parts))?;
    let mut quad = |p: [[f64; 3]; 4], want: [f64; 3], rgb: [f64; 3], top: Option<[f32; 2]>| {
        for t in [[0, 1, 2], [0, 2, 3]] {
            let mut t = t;
            let a = p[t[0]];
            let u = std::array::from_fn::<_, 3, _>(|i| p[t[1]][i] - a[i]);
            let v = std::array::from_fn::<_, 3, _>(|i| p[t[2]][i] - a[i]);
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            if cross.into_iter().zip(want).map(|(a, b)| a * b).sum::<f64>() < 0. {
                t.swap(1, 2);
            }
            for i in t {
                let v = p[i];
                vertices.push(Vertex {
                    position: [v[0] as f32, v[2] as f32, -v[1] as f32],
                    normal: [want[0] as f32, want[2] as f32, -want[1] as f32],
                    color: rgb.map(|c| c as f32),
                    uv: [0.; 2],
                });
                attrs.push(if let Some([a, b]) = top {
                    [
                        if matches!(i, 1 | 2) { a } else { 0. },
                        if i >= 2 { b } else { 0. },
                        0.,
                        0.,
                    ]
                } else {
                    [0., (v[2] - world.capture_height(v[0], v[1])) as f32, 0., 5.]
                });
            }
        }
    };
    for p in parts {
        let at = |u: f64, v: f64, h: f64| {
            [
                p.x + p.c * u - p.s * v,
                p.y + p.s * u + p.c * v,
                base + p.lift + h,
            ]
        };
        let (a, b) = (p.a / 2., p.b / 2.);
        let corners = [at(-a, -b, 0.), at(a, -b, 0.), at(a, b, 0.), at(-a, b, 0.)];
        let top = [
            at(-a, -b, p.h),
            at(a, -b, p.h),
            at(a, b, p.h),
            at(-a, b, p.h),
        ];
        for (i, n) in [
            [p.s, -p.c, 0.],
            [p.c, p.s, 0.],
            [-p.s, p.c, 0.],
            [-p.c, -p.s, 0.],
        ]
        .into_iter()
        .enumerate()
        {
            let j = (i + 1) % 4;
            quad([corners[i], corners[j], top[j], top[i]], n, p.side, None);
        }
        quad(top, [0., 0., 1.], p.rgb, Some([p.a as f32, p.b as f32]));
        if p.lift > 0. {
            quad(corners, [0., 0., -1.], p.side, None);
        }
    }
    ensure!(
        vertices.len() == attrs.len()
            && vertices.iter().all(|v| v
                .position
                .iter()
                .chain(v.normal.iter())
                .chain(v.color.iter())
                .all(|v| v.is_finite())),
        "shelter authored geometry"
    );
    Ok((vertices, attrs))
}

/// Immutable roof rectangles only: no panes, grid, draw or shared shatter owner.
pub(crate) struct RoofProjection{roofs:Vec<Roof>}
impl RoofProjection{pub(crate) fn at(&self,x:f64,y:f64)->f64{roof_top(&self.roofs,x,y)} pub(crate) fn retained_bytes(&self)->usize{std::mem::size_of::<Self>()+self.roofs.capacity()*std::mem::size_of::<Roof>()}}
fn roof_top(roofs:&[Roof], x:f64,y:f64)->f64 {
        roofs
            .iter()
            .filter(|r| {
                let p = r.part;
                let (dx, dy) = (x - p.x, y - p.y);
                (dx * p.c + dy * p.s).abs() <= p.a / 2. && (-dx * p.s + dy * p.c).abs() <= p.b / 2.
            })
            .map(|r| r.base + 2.72)
            .fold(f64::NEG_INFINITY, f64::max)
    }
