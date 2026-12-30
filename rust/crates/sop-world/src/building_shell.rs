//! Cold Source facade placement over genuine IPR triangles. No gameplay RNG,
//! replacement terrain or guessed rectangular buildings enter this producer.
mod placement;
mod frontage;
mod neighbours;
mod reuse;
pub use reuse::Reuse;
mod roof_clutter;
mod passage_roofs;
mod roof_coverings;
mod roof_surface;
mod sky;
mod extensions;
pub mod yards;
#[cfg(test)]
mod tests;
use crate::{
    AssetSource, MapIndex, Mesh, Vertex,
    bounded::{Polygon, World},
    building_stone::FacadeVertex,
    facade_route::StoneChunk,
};
use anyhow::{Context as _, Result, ensure};
use std::{
    collections::BTreeMap,
    mem::size_of,
    sync::{Arc, Weak},
};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Request {
    #[default]
    Unrequested,
    Requested,
}
#[derive(serde::Deserialize)]
pub struct Shape {
    pub rings: Polygon,
    pub h: f64,
    #[serde(default)]
    pub minh: f64,
    #[serde(default)]
    pub part: bool,
    #[serde(default)]
    kind: yards::Use,
    /// Source map/stationStairwells.ts isStationStairwell: the four glazed
    /// main-station stairwells are drawn as glazing, never sky-view shadowers. Nor are the
    /// petrol stations' roofs, which stand in the air.
    #[serde(default, rename = "id", deserialize_with = "station_stairwell")]
    pub stairwell: bool,
    /// Belongs to the tile whose file it's in, and doesn't just reach into it.
    #[serde(default)]
    own: bool,
    /// Drawn from this outline, as the survey doesn't have it.
    #[serde(default, rename = "noIpr")]
    no_ipr: bool,
    #[serde(skip)]
    bounds: [f64; 4],
    #[serde(skip)]
    neighbor: bool,
}
impl Shape {
    /// Whether this tile's survey has the house, if any does: not one that belongs to
    /// another tile, may do so by lying on the edge, or is drawn from its outline.
    fn surveyed_in(&self, area: [f64; 4]) -> bool {
        self.own != self.neighbor && !self.no_ipr && (0..2).all(|k| self.bounds[k] >= area[k] && self.bounds[k + 2] <= area[k + 2])
    }
    fn holds(&self, p: [f64; 2]) -> bool {
        (0..2).all(|k| p[k] >= self.bounds[k] && p[k] <= self.bounds[k + 2]) && placement::inside(p, &self.rings)
    }
    /// Source tiles.shadowersFor. The full sets are still needed by the
    /// facade placement queries, so restrict only the sky field traversal.
    pub(crate) fn casts_into(&self, [x0,y0,x1,y1]: [f64;4]) -> bool {
        let margin=crate::sky_view::MARGIN as f64;
        !self.neighbor || (self.bounds[2] > x0-margin && self.bounds[0] < x1+margin
            && self.bounds[3] > y0-margin && self.bounds[1] < y1+margin)
    }
}
#[test]
fn sky_margin_has_strict_edges_and_never_excludes_the_home_tile() {
    let mut shape:Shape=serde_json::from_str(r#"{"h":4,"rings":[]}"#).unwrap();
    let tile=[0.,0.,250.,250.];
    shape.bounds=[310.,40.,315.,50.];
    assert!(shape.casts_into(tile));
    shape.neighbor=true;
    for outside in [[310.,40.,315.,50.],[-65.,40.,-60.,50.],[0.,310.,5.,315.],[0.,-65.,5.,-60.]] {
        shape.bounds=outside;
        assert!(!shape.casts_into(tile));
        shape.bounds=[outside[0]-0.01,outside[1]-0.01,outside[2]+0.01,outside[3]+0.01];
        assert!(shape.casts_into(tile));
    }
}
fn station_stairwell<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<bool, D::Error> {
    struct Id;
    impl serde::de::Visitor<'_> for Id {
        type Value = bool;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a building id")
        }
        fn visit_str<E: serde::de::Error>(self, v: &str) -> std::result::Result<bool, E> {
            Ok(matches!(v, "way/839316634" | "way/839316635" | "way/839316636" | "way/839316637") || crate::fuel_canopies::opened(v))
        }
        fn visit_u64<E: serde::de::Error>(self, _: u64) -> std::result::Result<bool, E> {
            Ok(false)
        }
        fn visit_i64<E: serde::de::Error>(self, _: i64) -> std::result::Result<bool, E> {
            Ok(false)
        }
        fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<bool, E> {
            Ok(false)
        }
    }
    d.deserialize_any(Id)
}
/// Source tiles.ts shadowersFor: the grounded (minh < RAISED), non-stairwell
/// building outlines of a tile and its eight neighbours, read from the same
/// bounded tile JSONs. Returns the shapes and their source hashes.
pub(crate) async fn fetch_shapes(
    source: &impl AssetSource,
    index: &Arc<MapIndex>,
    id: crate::streaming::TileId,
) -> Result<(Vec<Shape>, Vec<u8>)> {
    fetch_shapes_reusing(source,index,id,None).await
}
async fn fetch_shapes_reusing(
    source:&impl AssetSource,index:&Arc<MapIndex>,id:crate::streaming::TileId,reuse:Option<&Reuse>,
)->Result<(Vec<Shape>,Vec<u8>)>{
    let mut shapes = Vec::new();
    let mut hashes = Vec::new();
    for tile in index.local_tile_ids(id) {
        let (i, j) = (tile.0, tile.1);
        if (i as i64 - id.0 as i64).abs() > 1 || (j as i64 - id.1 as i64).abs() > 1 {
            continue;
        }
        let raw = source.read(&format!("tiles/{i}_{j}.json")).await?;
        ensure!(
            raw.len() <= crate::tile_job::physics_budget::METADATA
                && raw.capacity() + raw.len() * 17 + shape_bytes(&shapes)
                    <= crate::tile_job::physics_budget::INPUT_BYTES,
            "shell actual neighbor encoded bound"
        );
        ensure!(
            !raw.starts_with(&[0x1f, 0x8b, 8]),
            "shell actual neighbor plain JSON required"
        );
        let decoded = &raw;
        // Header/box validation uses the real map identity before the
        // lean height/footprint DTO is retained. The temporary drops here.
        let digest=crate::asset_hash::sha256(&raw);
        if let Some(cache)=reuse {
            cache.validate(index,tile,digest,decoded)?;
        } else {
            drop(crate::TileMetadata::decode(decoded, index, i, j)?);
        }
        hashes.extend(digest);
        let envelope: Shapes = serde_json::from_slice(decoded)?;
        // Reserve once for this neighbour. Account for the old and new
        // directory overlapping during growth, and every live ring.
        let count=envelope.buildings.iter().filter(|s|s.minh < 3. && !s.stairwell).count();
        drop(raw);
        let directory=if shapes.capacity()-shapes.len()<count {
            (shapes.len()+count)*size_of::<Shape>()
        }else{0};
        ensure!(crate::streaming::checked_bytes([directory,shape_bytes(&shapes),
            shape_bytes(&envelope.buildings),hashes.capacity()])? <= crate::tile_job::physics_budget::INPUT_BYTES,
            "shell neighbor footprint staging");
        shapes.try_reserve_exact(count)?;
        for mut s in envelope.buildings {
            s.neighbor=tile!=id;
            s.bounds = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            for p in s.rings.first().into_iter().flatten() {
                s.bounds[0] = s.bounds[0].min(p[0]);
                s.bounds[1] = s.bounds[1].min(p[1]);
                s.bounds[2] = s.bounds[2].max(p[0]);
                s.bounds[3] = s.bounds[3].max(p[1]);
            }
            ensure!(
                s.h.is_finite()
                    && s.minh.is_finite()
                    && s.rings.iter().flatten().flatten().all(|v| v.is_finite()),
                "shell actual footprint/height"
            );
            if s.minh < 3. && !s.stairwell {
                shapes.push(s);
            }
        }
    }
    Ok((shapes, hashes))
}
#[derive(serde::Deserialize)]
struct Shapes {
    buildings: Vec<Shape>,
}
pub(crate) fn shape_bytes(shapes: &Vec<Shape>) -> usize {
    shapes.capacity() * size_of::<Shape>()
        + shapes
            .iter()
            .map(|s| {
                s.rings.capacity() * size_of::<Vec<[f64; 2]>>()
                    + s.rings.iter().map(|r| r.capacity() * 16).sum::<usize>()
            })
            .sum::<usize>()
}
pub struct Inputs {
    tile: crate::streaming::TileId,
    owner: Weak<MapIndex>,
    pub shapes: Vec<Shape>,
    rays: Vec<[f64; 7]>,
    pub bytes: usize,
    pub digest: [u8; 32],
    /// The neighbour tile JSONs alone (ground_relief's shadower identity).
    pub(crate) shapes_digest: [u8; 32],
}
impl Inputs {
    /// Same Source plain sky field for original generated shelter parts. This
    /// adds no clock, source copy, per-frame rays or IPR-parent relation.
    pub(crate) fn detail_sky(&self,world:&World,vertices:&[Vertex],attrs:&[[f32;4]],work:&mut u64,field:Option<&crate::sky_view::Field>)->Result<Vec<f32>>{
        ensure!(self.owner.ptr_eq(&Arc::downgrade(&world.index))&&self.tile==crate::streaming::TileId(world.tiles[0].metadata.i,world.tiles[0].metadata.j),"shelter sky current Source context");
        sky::prepare(world,self,vertices,attrs,work,field,None)
    }
    pub async fn fetch(
        source: &impl AssetSource,
        index: &Arc<MapIndex>,
        id: crate::streaming::TileId,
    ) -> Result<Self> {
        Self::fetch_reusing(source,index,id,None).await
    }
    pub(super) async fn fetch_reusing(
        source:&impl AssetSource,index:&Arc<MapIndex>,id:crate::streaming::TileId,reuse:Option<&Reuse>,
    )->Result<Self>{
        let reuse=reuse.filter(|c|c.owns(index));
        let (shapes, mut hashes) = fetch_shapes_reusing(source, index, id,reuse).await?;
        let shapes_digest = crate::asset_hash::sha256(&hashes);
        #[derive(serde::Deserialize)]
        struct Shops {
            trades:Vec<String>,
            shops: Vec<Vec<f64>>,
            #[serde(default)] names:Vec<String>,
        }
        #[derive(serde::Deserialize)]
        struct Furniture {
            #[serde(default)]
            plaques: Vec<Vec<f64>>,
        }
        let footprint_bytes=shape_bytes(&shapes);
        let mut rays = Vec::<[f64;7]>::new();
        for (slot,path) in ["shops.json", "street-furniture.json"].into_iter().enumerate() {
            if let Some(raw) = source.read_optional(path).await? {
                ensure!(raw.len() <= crate::tile_job::physics_budget::METADATA
                    && crate::streaming::checked_bytes([footprint_bytes, raw.capacity(),raw.len()*17,
                        rays.capacity()*2*size_of::<[f64;7]>(),hashes.capacity()])?
                        <= crate::tile_job::physics_budget::INPUT_BYTES, "shell mapped input overlap");
                let digest=crate::asset_hash::sha256(&raw);
                hashes.extend(digest);
                if reuse.is_some_and(|c|c.copy(slot,digest,&mut rays)){continue;}
                let start=rays.len();
                if path == "shops.json" {
                    let data=serde_json::from_slice::<Shops>(&raw)?;
                    let valid = |trade:f64| trade>=0. && trade.fract()==0. && trade < data.trades.len() as f64;
                    rays.try_reserve_exact(data.shops.iter().filter(|r|r.len()>=5 && valid(r[4])).count())?;
                    let names=data.names.iter().map(|n|n.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>();
                    let mut keys=std::collections::BTreeMap::new();
                    for (ordinal,r) in data.shops.into_iter().enumerate() {
                        // Source mappedFrontages.read only emits a ray for
                        // an actual entry of the trade array.
                        if !(5..=7).contains(&r.len()) || !valid(r[4]) { continue; }
                        let name=&data.trades[r[4] as usize];
                        let [stock,word]=crate::building_close::tables().trades.get(name).copied().unwrap_or([-1,-1]);
                        // Same first-occurrence key as the offline Source printer. Low six
                        // bits are the word. The whole code must survive the f32 wall stream.
                        let mut code=word;
                        if let Some(&n)=r.get(5) && n>=0. && n.fract()==0.
                            && let Some(label)=names.get(n as usize).filter(|s|!s.is_empty()){
                            ensure!(ordinal<262143,"shop print identity exceeds exact wall representation");
                            let closes=r.get(6).copied().unwrap_or(-1.);
                            let id=*keys.entry((label.as_str(),word,closes.to_bits())).or_insert(ordinal as i32+1);
                            let noodles=matches!(name.as_str(),"restaurant"|"fast_food") && crate::building_close::signs::vietnamese(label);
                            code=id*64+if noodles{crate::building_close::signs::NOODLES}else if word<0{63}else{word};
                        }
                        rays.push([r[0], r[1], r[2], r[3], 10.,f64::from(stock),f64::from(code)]);
                    }
                } else {
                    let plaques=serde_json::from_slice::<Furniture>(&raw)?.plaques;
                    rays.try_reserve_exact(plaques.len())?;
                    for r in plaques {
                        ensure!(r.len() >= 4, "shell actual plaque ray");
                        rays.push([r[0], r[1], r[2], r[3], 12.,-1.,-1.]);
                    }
                }
                if let Some(cache)=reuse {cache.remember(slot,digest,&rays[start..]);}
            }
        }
        ensure!(
            rays.iter().flatten().all(|v| v.is_finite()),
            "shell actual frontage coordinates"
        );
        let bytes = size_of::<Self>()
            + rays.capacity() * size_of::<[f64; 7]>()
            + footprint_bytes;
        ensure!(
            bytes <= crate::tile_job::physics_budget::INPUT_BYTES,
            "shell neighbor inputs within existing worker input category"
        );
        Ok(Self {
            tile: id,
            owner: Arc::downgrade(index),
            shapes,
            rays,
            bytes,
            digest: crate::asset_hash::sha256(&hashes),
            shapes_digest,
        })
    }
}
/// Bare party wall standing clear above the house next door, for painted adverts and
/// hoardings. `normal` points away from the wall, in map axes; heights are absolute.
#[derive(Clone, Copy, Debug)]
pub struct Gable {
    pub at: [f64; 2],
    pub normal: [f64; 2],
    pub width: f64,
    pub low: f64,
    pub high: f64,
}
#[derive(Clone, Copy, Default, serde::Serialize)]
pub struct Stats {
    /// The largest few on the tile.
    #[serde(skip)]
    pub gables: [Option<Gable>; 4],
    pub roof_clutter:roof_clutter::Stats,
    pub raw_triangles: usize,
    pub groups: usize,
    pub party_groups: usize,
    pub mapped_groups: usize,
    pub eligible_triangles: usize,
    pub output_triangles: usize,
    pub excluded_parents: usize,
    pub unprepared_roof_parents:usize,
    pub passage_roof_parents:usize,
    pub passage_roof_triangles:usize,
    pub bytes: usize,
    pub preparation_bound: usize,
    pub worker_phase_bound: usize,
    pub work: u64,
    pub context_bytes: usize,
    #[serde(skip)]
    preparation_limit: usize,
}
pub struct Prepared {
    pub yards:Vec<yards::Front>,
    pub roof_chunks:Vec<StoneChunk>,
    pub surface_chunks:Vec<StoneChunk>,
    pub surface_parents:Vec<u32>,
    passage:passage_roofs::Owners,
    pub close:Result<Arc<crate::building_close::Source>,String>,
    pub chunks: Vec<StoneChunk>,
    pub parents: Vec<u32>,
    pub stats: Stats,
    pub source_digest: [u8; 32],
    owner: Weak<MapIndex>,
    all_views:bool,
}
impl Prepared {
    pub fn owns(&self, index: &Arc<MapIndex>) -> bool {
        self.owner.strong_count() > 0 && self.owner.ptr_eq(&Arc::downgrade(index))
    }
    pub fn retained_bytes(&self) -> usize {
        self.stats.bytes
    }
    /// Mutate policies only after every parent has been authenticated and every
    /// typed/fallback chunk is complete. Fine parents are never re-hidden.
    pub(crate) fn install(
        self,
        mesh: &mut Mesh,
        start: usize,
        overhead_windows: bool,
    ) -> Result<(Receipt, Vec<crate::facade_route::FacadeChunk>)> {
        // Reuse the same atlas walls above the roofs. Only authenticated wall
        // parents switch representation, never fine exclusions or missing data.
        let show_above = self.all_views || overhead_windows;
        let mut ranges = Vec::<(std::ops::Range<usize>,bool)>::new();
        for (&p,roof) in self.parents.iter().map(|p|(p,false)).chain(self.surface_parents.iter().map(|p|(p,true))) {
            let at = start + p as usize * 3;
            ensure!(
                at + 3 <= mesh.vertices.len(),
                "shell parent outside authenticated span"
            );
            ensure!(
                mesh.visibility
                    .iter()
                    .all(|r| r.vertices.end <= at || r.vertices.start >= at + 3),
                "shell selected fine parent overlap"
            );
            if let Some(last) = ranges.last_mut().filter(|(r,k)| r.end == at&&*k==roof) {
                last.0.end += 3;
            } else {
                ranges.push((at..at + 3,roof));
            }
        }
        mesh.visibility.try_reserve_exact(ranges.len())?;
        let mut chunks = Vec::new();
        chunks.try_reserve_exact(self.chunks.len()+self.roof_chunks.len()+self.surface_chunks.len())?;
        chunks.extend(
            self.chunks
                .into_iter()
                .map(|mut geometry| {
                    geometry.visibility.street_only = !show_above;
                    crate::facade_route::FacadeChunk {
                        family: if self.all_views { crate::facade_route::FacadeFamily::OsmBuilding }
                                else { crate::facade_route::FacadeFamily::Shell },
                        geometry,
                    }
                }),
        );
        let flat_chunks=self.stats.roof_clutter.flat_chunks;
        let fitted=self.roof_chunks.len()-self.stats.roof_clutter.fitting_chunks;
        mesh.visibility
            .extend(ranges.into_iter().map(|(vertices,roof)| crate::VisibilityRange {
                vertices,
                policy: crate::Visibility {
                    above_only: true,
                    street_only: show_above || roof,
                    ..Default::default()
                },
            }));
        // Roof replacement remains independent of the wall policy.
        chunks.extend(self.surface_chunks.into_iter().map(|geometry|crate::facade_route::FacadeChunk{family:crate::facade_route::FacadeFamily::RoofSurface,geometry}));
        // Source inserts unconditional flat equipment before the separately
        // optional pitched clutter; both use the already retained roof kit.
        chunks.extend(self.roof_chunks.into_iter().enumerate().map(|(i,geometry)|crate::facade_route::FacadeChunk{family:if i<flat_chunks{crate::facade_route::FacadeFamily::FlatEquipment}else if i>=fitted{crate::facade_route::FacadeFamily::RoofFitting(geometry.attributes[0].detail[2] as u8)}else{crate::facade_route::FacadeFamily::RoofClutter},geometry}));
        mesh.visibility.sort_unstable_by_key(|r| r.vertices.start);
        Ok((
            Receipt {
                yards:self.yards,
                close:self.close,
                passage:passage_roofs::Owners { overhead_windows: show_above, ..self.passage },
                stats: self.stats,
                source_digest: self.source_digest,
                owner: self.owner,
            },
            chunks,
        ))
    }
}
pub struct Receipt {
    pub yards:Vec<yards::Front>,
    passage:passage_roofs::Owners,
    pub close:Result<Arc<crate::building_close::Source>,String>,
    pub stats: Stats,
    pub source_digest: [u8; 32],
    owner: Weak<MapIndex>,
}
impl Receipt {
    pub fn retained_context_bytes(&self)->usize {
        size_of::<Self>()+self.passage.bytes()+self.close.as_ref().map_or_else(|e|e.capacity(),|s|s.bytes+2*size_of::<usize>())
    }
    pub fn owns(&self, index: &Arc<MapIndex>) -> bool {
        self.owner.ptr_eq(&Arc::downgrade(index)) && self.owner.strong_count() > 0
    }
    pub(crate) fn passage_owners(&self, source: &crate::passages::Prepared) -> Result<&passage_roofs::Owners> {
        ensure!(self.passage.artifact.is_none_or(|d| d == source.artifact()), "passage exact Source artifact");
        Ok(&self.passage)
    }
    pub(crate) fn join(mut self,other:Self,index:&Arc<MapIndex>,parent_offset:u32,chunk_offset:usize,available:usize)->Result<Self>{
        ensure!(other.passage.len()==0,"OSM join cannot replace an IPR passage owner");
        ensure!(self.owns(index)&&other.owns(index),"same actual building Shell map");
        let mut digest=Vec::from(self.source_digest);digest.extend(other.source_digest);let digest=crate::asset_hash::sha256(&digest);
        let old_close_bytes=self.close.as_ref().map_or(0,|s|s.bytes).checked_add(other.close.as_ref().map_or(0,|s|s.bytes)).context("old close join invoices")?;
        let mut inventory_work=0;
        self.close=match(self.close,other.close){
            (Ok(a),Ok(b))=>{
                ensure!(a.tile==b.tile&&a.owns(index)&&b.owns(index),"same actual building close tile/source");
                let mut a=Arc::try_unwrap(a).map_err(|_|anyhow::anyhow!("unpublished IPR close Source unexpectedly escaped"))?;
                let mut b=Arc::try_unwrap(b).map_err(|_|anyhow::anyhow!("unpublished OSM close Source unexpectedly escaped"))?;
                let bytes=(a.walls.len()+b.walls.len()).checked_mul(size_of::<crate::building_close::Wall>()).context("building close join headers")?;
                let inventory=crate::building_close::Source::inventory_bytes_for(a.walls.len()+b.walls.len())?;
                let allocation=bytes.checked_add(size_of::<crate::building_close::Source>()).and_then(|b|b.checked_add(inventory)).context("building close join inventory overlap")?;
                ensure!(allocation<=available,"building close join same worker before allocation");
                let work=a.context_work.checked_add(b.context_work).context("whole building close work")?;
                ensure!(work.checked_add(inventory).is_some_and(|w|w<=crate::building_close::WORK),"joined close inventory work before allocation");
                for wall in &mut b.walls{wall.id=wall.id.checked_add(parent_offset).context("OSM exact wall namespace")?;for p in &mut wall.parents{*p=p.checked_add(parent_offset).context("OSM exact parent namespace")?;}for l in &mut wall.links{l.chunk=l.chunk.checked_add(chunk_offset).context("OSM exact chunk namespace")?;}}
                a.walls.try_reserve_exact(b.walls.len())?;a.walls.append(&mut b.walls);
                let mut context_inputs=[0usize;4];
                for (i,total) in context_inputs.iter_mut().enumerate(){*total=if i==3{a.context_inputs[i].saturating_add(b.context_inputs[i])}else{a.context_inputs[i].checked_add(b.context_inputs[i]).context("whole building close input counts")?};}
                let mut source=crate::building_close::Source::new_funded(index,a.tile,digest,a.walls,work,inventory)?;inventory_work=source.context_work-work;source.context_inputs=context_inputs;Ok(Arc::new(source))
            },(Err(a),Err(b))=>Err(format!("IPR: {a}; OSM: {b}")),(Err(e),_)|(_,Err(e))=>Err(e),
        };
        if self.stats.gables[0].is_none(){self.stats.gables=other.stats.gables;}
        yards::join(&mut self.yards,other.yards);
        self.stats.raw_triangles+=other.stats.raw_triangles;self.stats.groups+=other.stats.groups;self.stats.party_groups+=other.stats.party_groups;self.stats.mapped_groups+=other.stats.mapped_groups;self.stats.eligible_triangles+=other.stats.eligible_triangles;self.stats.output_triangles+=other.stats.output_triangles;self.stats.excluded_parents+=other.stats.excluded_parents;self.stats.unprepared_roof_parents+=other.stats.unprepared_roof_parents;self.stats.passage_roof_parents+=other.stats.passage_roof_parents;self.stats.passage_roof_triangles+=other.stats.passage_roof_triangles;self.stats.bytes+=other.stats.bytes;self.stats.context_bytes+=other.stats.context_bytes;self.stats.work=self.stats.work.checked_add(other.stats.work).context("whole building Shell work")?;self.stats.preparation_bound=self.stats.preparation_bound.max(other.stats.preparation_bound);self.stats.worker_phase_bound=self.stats.worker_phase_bound.max(other.stats.worker_phase_bound);charge(&mut self.stats.work,inventory_work as u64)?;
        self.stats.bytes=self.stats.bytes.checked_sub(old_close_bytes).and_then(|b|b.checked_add(self.close.as_ref().map_or(0,|s|s.bytes))).context("final joined close invoice")?;
        self.source_digest=digest;Ok(self)
    }
    pub fn close_status(&self)->serde_json::Value{match &self.close{Ok(s)=>serde_json::json!({"groups":s.walls.len(),"context_bytes":s.bytes,"empty_walls":s.empty_count(),"empty_inventory_bytes":s.inventory_bytes(),"context_work":s.context_work,"context_input_groups":s.context_inputs[0],"context_split_triangles":s.context_inputs[1],"context_rays":s.context_inputs[2],"context_old_scan_quote_saturated":s.context_inputs[3],"wall_ids":s.walls.iter().take(32).map(|w|w.id).collect::<Vec<_>>()}),Err(e)=>serde_json::json!({"error":e})}}
}
pub(super) fn charge(work: &mut u64, n: u64) -> Result<()> {
    *work = work.checked_add(n).context("shell work overflow")?;
    ensure!(
        *work <= crate::facade_route::MAX_WORK as u64,
        "shell existing facade work envelope"
    );
    Ok(())
}
pub(crate) fn preparation_bound(input: &Inputs, raw: &[u8]) -> Result<usize> {
    let n = u32::from_le_bytes(
        raw.get(..4)
            .context("shell IPR count missing")?
            .try_into()?,
    ) as usize;
    ensure!(n <= 262144 / 3, "shell existing IPR vertex domain");
    let bound = (input.bytes + raw.len() + n * 4096 + 2 * 1024 * 1024 + crate::building_close::SOURCE_BYTES)
        .checked_add(crate::building_close::context_ray_scratch_bytes(input.rays.len())?)
        .context("shell complete context scratch prepayment")?;
    ensure!(
        bound <= crate::facade_route::MAX_PREPARATION_BYTES,
        "shell existing facade preparation envelope"
    );
    Ok(bound)
}
pub fn prepare(world: &World, input: &Inputs, raw: &[u8], excluded: &[u32]) -> Result<Prepared> {
    prepare_limited(
        world,
        input,
        raw,
        excluded,
        crate::facade_route::MAX_PREPARATION_BYTES,
    )
}
pub(crate) fn prepare_limited(
    world: &World,
    input: &Inputs,
    raw: &[u8],
    excluded: &[u32],
    available: usize,
) -> Result<Prepared> {
    prepare_limited_with_sky(world, input, raw, excluded, available, None)
}
/// As prepare_limited; `sky` is this tile's already prepared sky-view field
/// (ground_relief, same World and the same shapes), so the rays run once.
pub(crate) fn prepare_limited_with_sky(
    world: &World,
    input: &Inputs,
    raw: &[u8],
    excluded: &[u32],
    available: usize,
    sky: Option<&crate::sky_view::Field>,
) -> Result<Prepared> {
    prepare_limited_with_sky_cancelled(world,input,raw,excluded,available,sky,false,&||false)
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn prepare_limited_with_sky_cancelled(
    world:&World,input:&Inputs,raw:&[u8],excluded:&[u32],available:usize,sky:Option<&crate::sky_view::Field>,support_only:bool,cancel:&dyn Fn()->bool,
)->Result<Prepared>{
    ensure!(
        input.owner.ptr_eq(&Arc::downgrade(&world.index)),
        "shell actual map owner"
    );
    let tile = &world.tiles[0].metadata;
    ensure!(
        input.tile == crate::streaming::TileId(tile.i, tile.j),
        "shell actual tile owner"
    );
    let extra=if sky.is_none(){
        crate::sky_view::scratch_for(tile.r#box,&input.shapes)?.saturating_sub(crate::sky_view::SCRATCH_LIMIT)
    }else{0};
    let bound = preparation_bound(input, raw)?.checked_add(extra).context("shell private sky credit")?;
    let limit = available.min(crate::facade_route::MAX_PREPARATION_BYTES);
    ensure!(bound <= limit, "shell actual remaining preparation budget");
    let counts = tile.ipr.as_ref().context("shell actual IPR required")?;
    let mesh = Mesh::ipr(raw, [tile.r#box[0], tile.r#box[1]], counts)?;
    let n = mesh.vertices.len() / 3;
    ensure!(n <= 262144 / 3, "shell existing IPR vertex domain");
    let mut stats = Stats {
        raw_triangles: n,
        context_bytes: input.bytes,
        preparation_bound: bound,
        preparation_limit: limit,
        ..Default::default()
    };
    let (faces, attrs, parents, mapped,specs,roof_chunks,roof_stats,yards) =
        placement::place_with_cancel(world, input, raw, mesh.vertices, &mut stats,None,sky,support_only,cancel)?;
    finish_parts(world,input,(faces,attrs,parents,mapped,specs,roof_chunks,roof_stats,yards),stats,crate::asset_hash::sha256(raw),excluded,sky,false)
}
fn wall_detail(mapped: bool) -> [f32; 4] {
    [-1., 1., 1., if mapped { -1. } else { 0. }]
}

/// The wall styles that native_shell.wgsl draws: five with windows, and the same five bare.
/// Any other wall is hidden by the house next door.
pub fn drawn(style: f32) -> bool {
    (0. ..5.).contains(&style) || (placement::BARE..placement::BARE + 5.).contains(&style)
}
#[allow(clippy::too_many_arguments,reason="One Source placement packet and its actual same-worker finishing context")]
fn finish_parts(world:&World,input:&Inputs,placed:placement::Placed,mut stats:Stats,source_hash:[u8;32],excluded:&[u32],sky:Option<&crate::sky_view::Field>,all_views:bool)->Result<Prepared>{
    let (faces,attrs,parents,mapped,specs,roof_chunks,roof_stats,mut yards)=placed;
    extensions::keep_on_walls(&mut yards,&faces,&parents,|p|excluded.binary_search(&p).is_ok()||world.landmarks.excludes(p));
    stats.roof_clutter=roof_stats;
    stats.work=stats.work.checked_add(roof_stats.work).context("roof clutter shell work")?;
    let cut=passage_roofs::Cuts::prepare(world,&faces,&attrs,&parents,excluded,&mapped,&mut stats)?;
    let sky = sky::prepare(world, input, &faces, &attrs, &mut stats.work, sky,Some((&cut.vertices,&cut.attrs)))?;
    let mut digest=Vec::from(source_hash);
    digest.extend(input.digest);
    digest.extend(crate::asset_hash::sha256(bytemuck::cast_slice(&faces)));
    digest.extend(crate::asset_hash::sha256(bytemuck::cast_slice(&attrs)));
    digest.extend(crate::asset_hash::sha256(bytemuck::cast_slice(&sky)));
    digest.extend(crate::asset_hash::sha256(bytemuck::cast_slice(&cut.vertices)));
    digest.extend(crate::asset_hash::sha256(bytemuck::cast_slice(&cut.attrs)));
    digest.extend(crate::asset_hash::sha256(bytemuck::cast_slice(&cut.owners.roofs)));
    if !cut.owners.walls.is_empty() {
        digest.extend(crate::asset_hash::sha256(bytemuck::cast_slice(&cut.owners.walls)));
    }
    digest.extend(crate::asset_hash::sha256(include_bytes!("../../../assets/close-facade-data-v1.json")));
    let digest=crate::asset_hash::sha256(&digest);
    // b1ef18d89 prepaid the whole8MiB Source context (2MiB ->10MiB base).
    // Inventory/header stay INSIDE that unchanged inclusive category. The
    // constructor checks complete owned bytes before allocating its bitset.
    let (mut close,close_owners)=match crate::building_close::gather_funded(&world.index,input.tile,digest,specs,&faces,&attrs,&parents,&sky[..faces.len()],excluded,&input.rays,crate::building_close::SOURCE_BYTES){Ok((s,o))=>(Ok(s),o),Err(e)=>(Err(format!("{e:#}")),BTreeMap::new())};
    if let Ok(source)=&close{charge(&mut stats.work,source.context_work as u64)?;}
    let mut groups = BTreeMap::<(bool, i32, i32), Vec<usize>>::new();
    let mut selected = Vec::new();
    let mut surface_parents = Vec::new();
    let mut landmark_parents=world.landmarks.parents();landmark_parents.sort_unstable();landmark_parents.dedup();
    for t in 0..parents.len() {
        charge(&mut stats.work, 1)?;
        let p = parents[t];
        let a = attrs[t * 3];
        let roof=!all_views&&faces[t*3].normal[1]>0.15;
        if !all_views&&!roof&&(a[2] <= 0. || !drawn(a[3])) {
            continue;
        }
        if excluded.binary_search(&p).is_ok() {
            stats.excluded_parents += 1;
            if roof&&landmark_parents.binary_search(&p).is_err()&&cut.owners.roofs.binary_search(&p).is_err(){stats.unprepared_roof_parents+=1;}
            continue;
        }
        let pos = faces[t * 3].position;
        groups
            .entry((roof,(pos[0] / 64.).floor() as i32, (pos[2] / 64.).floor() as i32))
            .or_default()
            .push(t);
        if roof{surface_parents.push(p);}else{selected.push(p);}
    }
    selected.sort_unstable();
    selected.dedup();
    let mut chunks = Vec::new();
    let mut surface_chunks=Vec::new();
    for (&(roof,_,_),tris) in &groups {
        for batch in tris.chunks(8192) {
            let mut vertices = Vec::new();
            let mut attributes = Vec::new();
            let mut indices = Vec::new();
            vertices.try_reserve_exact(batch.len() * 3)?;
            attributes.try_reserve_exact(batch.len() * 3)?;
            indices.try_reserve_exact(batch.len() * 3)?;
            let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
            for &t in batch {
                if let(Ok(source),Some(&owner))=(&mut close,close_owners.get(&parents[t])){let first=indices.len();let links=&mut source.walls[owner].links;if let Some(link)=links.last_mut().filter(|l|l.chunk==chunks.len()&&l.first+l.count==first){link.count+=3;}else{links.push(crate::building_close::Link{chunk:chunks.len(),first,count:3});}}
                for v in t * 3..t * 3 + 3 {
                    let p = faces[v];
                    for i in 0..3 {
                        bounds[0][i] = bounds[0][i].min(p.position[i]);
                        bounds[1][i] = bounds[1][i].max(p.position[i]);
                    }
                    indices.push(vertices.len() as u32);
                    vertices.push(p);
                    attributes.push(FacadeVertex {
                        facade: attrs[v],
                        detail: if roof {
                            roof_coverings::detail(&p)
                        } else {
                            wall_detail(mapped.binary_search(&parents[t]).is_ok())
                        },
                        sky: sky[v],
                    });
                }
            }
            let chunk=StoneChunk {
                vertices,
                attributes,
                indices,
                bounds,
                visibility: crate::Visibility {
                    street_only: !all_views&&!roof,
                    ..Default::default()
                },
            };
            if roof{surface_chunks.push(chunk);}else{chunks.push(chunk);}
        }
    }
    cut.append(&sky[faces.len()..], &mut stats.work, &mut chunks, &mut surface_chunks)?;
    surface_parents.sort_unstable();surface_parents.dedup();
    if let Ok(source)=&mut close{source.bytes=source.owned_bytes()?;}
    if close.as_ref().is_ok_and(|source|source.bytes>8*1024*1024){close=Err("shell linked close context exceeds 8MiB".into());}
    stats.output_triangles = chunks.iter().chain(&surface_chunks).map(|c| c.indices.len() / 3).sum();
    stats.eligible_triangles = selected.len()+surface_parents.len()+cut.owners.len();
    stats.bytes = roof_stats.retained_bytes+size_of::<Prepared>()+2*yards::LIMIT*size_of::<yards::Front>()
        + (selected.capacity()+surface_parents.capacity()) * 4 + cut.owners.bytes()
        +surface_chunks.capacity()*size_of::<StoneChunk>()+surface_chunks.iter().map(StoneChunk::retained_bytes).sum::<usize>()
        + chunks.capacity() * size_of::<StoneChunk>()
        + chunks.iter().map(StoneChunk::retained_bytes).sum::<usize>()+close.as_ref().map_or_else(|e|e.capacity(),|s|s.bytes);
    ensure!(
        stats.bytes <= crate::facade_route::MAX_RETAINED_BYTES,
        "shell existing facade retained envelope"
    );
    Ok(Prepared {
        yards,
        roof_chunks,
        surface_chunks,surface_parents,
        passage:cut.owners,
        close:close.map(Arc::new),
        chunks,
        parents: selected,
        stats,
        source_digest: digest,
        owner: Arc::downgrade(&world.index),
        all_views,
    })
}

/// Complete Source roofs-job arrays, preserving original float positions and
/// id-selected colour. IPR-only colour/material overrides never enter this path.
pub(crate) fn prepare_osm(world:&World,input:&Inputs,source:&crate::osm_buildings::Prepared,available:usize,sky:Option<&crate::sky_view::Field>)->Result<Prepared>{
    ensure!(source.belongs(world)&&input.owner.ptr_eq(&Arc::downgrade(&world.index)),"OSM Shell actual source/map");
    if source.vertices.is_empty(){
        let bytes=size_of::<Prepared>()+size_of::<crate::building_close::Source>()+2*size_of::<usize>();ensure!(bytes<=available,"genuine empty OSM Shell prepayment");
        let close=crate::building_close::Source::new(&world.index,input.tile,source.metadata_digest(),Vec::new())?;
        return Ok(Prepared{yards:Vec::new(),roof_chunks:Vec::new(),surface_chunks:Vec::new(),surface_parents:Vec::new(),passage:Default::default(),close:Ok(Arc::new(close)),chunks:Vec::new(),parents:Vec::new(),stats:Stats{bytes,preparation_bound:bytes,preparation_limit:available,..Default::default()},source_digest:source.metadata_digest(),owner:Arc::downgrade(&world.index),all_views:true});
    }
    let n=source.vertices.len()/3;let bound=input.bytes.checked_add(n*4096).and_then(|b|b.checked_add(2*1024*1024+crate::building_close::SOURCE_BYTES)).context("OSM facade preparation bound")?;let bound=bound.checked_add(crate::building_close::context_ray_scratch_bytes(input.rays.len())?).context("OSM complete context scratch prepayment")?;
    let bound=if sky.is_none(){
        bound.checked_add(crate::sky_view::scratch_for(world.tiles[0].metadata.r#box,&input.shapes)?
            .saturating_sub(crate::sky_view::SCRATCH_LIMIT)).context("OSM private sky credit")?
    }else{bound};
    ensure!(bound<=available&&bound<=crate::facade_route::MAX_PREPARATION_BYTES,"OSM same facade preparation envelope before copies");
    let mut vertices=Vec::new();vertices.try_reserve_exact(source.body_vertices)?;vertices.extend_from_slice(&source.vertices[..source.body_vertices]);
    let mut stats=Stats{raw_triangles:n,context_bytes:input.bytes,preparation_bound:bound,preparation_limit:available,..Default::default()};
    let(mut faces,mut attrs,mut parents,mapped,specs,roof,roof_stats,yards)=placement::place(world,input,&[],vertices,&mut stats,Some(source))?;
    let details=&source.vertices[source.body_vertices..];faces.try_reserve_exact(details.len())?;attrs.try_reserve_exact(details.len())?;parents.try_reserve_exact(details.len()/3)?;
    faces.extend_from_slice(details);attrs.extend_from_slice(&source.attrs[source.body_vertices..]);parents.extend((source.body_vertices/3..source.vertices.len()/3).map(|n|n as u32));
    finish_parts(world,input,(faces,attrs,parents,mapped,specs,roof,roof_stats,yards),stats,source.metadata_digest(),&[],sky,true)
}
