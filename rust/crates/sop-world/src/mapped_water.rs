//! Genuine Source ground.ts water/quiet-water, shore and weir pictures.
//! Immutable cold render data only; water queries/support/collision stay unchanged.
use crate::{
    bounded::{Polygon, World},
    ground_subdivision as g,
    road_height::Side,
    streaming::TileId,
};
use anyhow::{Context, Result, ensure};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
mod geometry;
pub mod weir;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[repr(u8)]
pub enum Kind {
    Open,
    Quiet,
    ShoreShade,
    Rim,
    Weir,
    WeirFoam,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    /// Shore alpha, or genuine laying angle for Rim/Weir.
    pub scalar: f32,
}
pub struct Part {
    pub kind: Kind,
    pub vertices: Vec<Vertex>,
    pub indices: Indices,
    pub bounds: [[f32; 3]; 2],
}
/// Exact triangle indices, packed into aligned 16-bit words when every index
/// fits. The original logical count excludes the final alignment half-word.
/// Larger meshes keep their complete 32-bit stream.
pub struct Indices { words: Vec<u32>, narrow_count: Option<usize> }
impl Indices {
    pub fn new(words:Vec<u32>)->Self{Self{words,narrow_count:None}}
    pub fn len(&self)->usize{self.narrow_count.unwrap_or(self.words.len())}
    pub fn is_empty(&self)->bool{self.len()==0}
    pub fn is_u16(&self)->bool{self.narrow_count.is_some()}
    pub fn bytes(&self)->&[u8]{bytemuck::cast_slice(&self.words)}
    pub fn retained_bytes(&self)->usize{self.words.capacity()*4}
    pub fn at(&self,i:usize)->u32{assert!(i<self.len());if self.is_u16(){(self.words[i/2]>>((i%2)*16))&0xffff}else{self.words[i]}}
    pub fn iter(&self)->impl ExactSizeIterator<Item=u32>+'_ {(0..self.len()).map(|i|self.at(i))}
    pub fn triangles(&self)->impl Iterator<Item=[u32;3]>+'_ {(0..self.len()/3).map(|i|std::array::from_fn(|j|self.at(i*3+j)))}
    fn seal(&mut self,external:usize,m:&mut Meter<'_>)->Result<()> {
        ensure!(self.narrow_count.is_none(),"water index stream already sealed");
        m.work(self.words.len() as u64)?;
        if !self.words.is_empty()&&self.words.iter().all(|&i|i<=u32::from(u16::MAX)){
            let count=self.words.len();
            for i in 0..count.div_ceil(2){self.words[i]=self.words[i*2]|self.words.get(i*2+1).copied().unwrap_or(0)<<16;}
            self.words.truncate(count.div_ceil(2));
            self.narrow_count=Some(count);
        }
        m.phase(external+self.retained_bytes()+self.words.len()*4)?;
        self.words=std::mem::take(&mut self.words).into_boxed_slice().into_vec();
        Ok(())
    }
}
impl Part {
    pub fn retained_bytes(&self) -> usize {
        self.vertices.capacity() * 16 + self.indices.retained_bytes()
    }
    pub fn gpu_bytes(&self) -> usize {
        self.vertices.len() * 16 + self.indices.bytes().len()
    }
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Stats {
    pub polygons: usize,
    pub quiet: usize,
    pub weirs: usize,
    pub parts: usize,
    pub vertices: usize,
    pub indices: usize,
    pub work: u64,
    pub preparation_peak: usize,
    pub retained_bytes: usize,
}
pub struct Prepared {
    world: Weak<World>,
    pub tile: TileId,
    pub source_digest: [u8; 32],
    pub parts: Vec<Part>,
    pub stats: Stats,
    pub(crate) pair: Option<Box<weir::Pair>>,
    dry_weir: Option<Weak<Vec<crate::chunks::Chunk>>>,
}
impl Prepared {
    pub fn pair(&self) -> Option<&weir::Pair> {
        self.pair.as_deref()
    }
    /// A weir line can cross a neighbouring dry tile. Those two strips
    /// retain the same Page owner but never replace any ground triangles.
    pub fn matches_chunks(&self, owner:&Weak<Vec<crate::chunks::Chunk>>)->bool {
        match (self.pair(),self.dry_weir.as_ref()) {
            (Some(pair),None)=>pair.matches(owner),
            (None,Some(chunks))=>chunks.strong_count()>0 && chunks.ptr_eq(owner)
                && self.stats.polygons==0 && self.stats.weirs>0
                && !self.parts.is_empty()
                && self.parts.iter().all(|p|matches!(p.kind,Kind::Weir|Kind::WeirFoam)),
            _=>false,
        }
    }
    pub fn map_id(&self) -> Option<usize> {
        self.world.upgrade().map(|w| Arc::as_ptr(&w.index) as usize)
    }
    pub fn check(&self, w: &Arc<World>, digest: [u8; 32]) -> Result<()> {
        ensure!(
            self.world.ptr_eq(&Arc::downgrade(w))
                && self.source_digest == digest
                && w.tiles.len() == 1
                && self.tile == TileId(w.tiles[0].metadata.i, w.tiles[0].metadata.j),
            "water actual World/source owner"
        );
        Ok(())
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + 2 * size_of::<usize>()
            + self.parts.capacity() * size_of::<Part>()
            + self.parts.iter().map(Part::retained_bytes).sum::<usize>()
            + self.pair.as_ref().map_or(0, |p| p.retained_bytes())
    }
    pub fn gpu_bytes(&self) -> usize {
        self.parts.iter().map(Part::gpu_bytes).sum::<usize>()
            + self.pair.as_ref().map_or(0, |p| p.gpu_bytes())
    }
}
pub const PREPARATION_BYTES: usize = 32 * 1024 * 1024;
/// Ordinary output target. Native paired cooks may draw on the already
/// reserved 32 MiB worker envelope up to 1/16 of it per retained packet.
/// This leaves room for indexing scratch and fits a single 4 MiB upload frame.
pub const OUTPUT_BYTES: usize = 1024 * 1024;
pub const PAIR_LIMIT: usize = if cfg!(target_arch = "wasm32") {
    OUTPUT_BYTES
} else {
    2 * OUTPUT_BYTES
};
pub const WORK: u64 = 10_000_000;
#[derive(Clone, Copy)]
pub struct Budget {
    pub preparation_bytes: usize,
    pub retained_bytes: usize,
}
struct Meter<'a> {
    budget: Budget,
    work_limit: u64,
    stats: Stats,
    cancel: &'a dyn Fn() -> bool,
    external: usize,
}
impl Meter<'_> {
    fn work(&mut self, n: u64) -> Result<()> {
        ensure!(!(self.cancel)(), "water cancelled");
        self.stats.work = self
            .stats
            .work
            .checked_add(n)
            .context("water work overflow")?;
        ensure!(self.stats.work <= self.work_limit, "water work limit: {} > {}", self.stats.work, self.work_limit);
        Ok(())
    }
    fn phase(&mut self, n: usize) -> Result<()> {
        let n = n
            .checked_add(self.external)
            .context("water external overlap")?;
        ensure!(!(self.cancel)(), "water cancelled");
        self.stats.preparation_peak = self.stats.preparation_peak.max(n);
        ensure!(
            n <= self.budget.preparation_bytes,
            "water preparation bytes"
        );
        Ok(())
    }
}
/// What the ground of a strip takes from the kerbs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Depth {
    /// The drop at a kerb, as the pavements have it.
    Kerbs,
    /// The street's own depth.
    Street,
    /// Nothing: level with the kerb's top.
    Top,
}
struct Source<'a> {
    world: &'a World,
    sides: Option<crate::steps::Sides<'a>>,
    depth: Depth,
    cancel: &'a dyn Fn() -> bool,
}
impl Source<'_> {
    fn height(&self, x: f64, y: f64, side: Side) -> Result<f64> {
        ensure!(!(self.cancel)(), "water cancelled");
        let side = match side {
            Side::Label(n) => Some(n),
            _ => None,
        };
        let h = self.world.tram_ground(x, y, side);
        ensure!(h.is_finite(), "water source height missing");
        Ok(h)
    }
}
impl g::BendSource for Source<'_> {
    type Error = anyhow::Error;
    fn side(&mut self, x: f64, y: f64) -> Result<u8> {
        Ok(self.sides.as_ref().map_or(0, |s| s.at(x, y)))
    }
    fn heights(&mut self, x: f64, y: f64, s: Side) -> Result<[f64; 3]> {
        if self.depth == Depth::Top {
            return Ok([Source::height(self, x, y, s)?, 0., 0.]);
        }
        Ok([
            Source::height(self, x, y, s)?,
            self.world.tram_depth(x, y, true),
            self.world.tram_depth(x, y, false),
        ])
    }
}
impl g::RefinementSource for Source<'_> {
    fn height(&mut self, x: f64, y: f64, s: Option<Side>) -> Result<f64> {
        Source::height(self, x, y, s.unwrap_or(Side::False))
    }
}
impl g::CutSource for Source<'_> {
    type Error = anyhow::Error;
    fn label(&mut self, x: f64, y: f64) -> Result<u8> {
        g::BendSource::side(self, x, y)
    }
}
impl g::DrapeSource for Source<'_> {
    type Error = anyhow::Error;
    fn height(&mut self, x: f64, y: f64, s: Side) -> Result<f64> {
        Source::height(self, x, y, s)
    }
    fn depth(&mut self, x: f64, y: f64) -> Result<f64> {
        Ok(if self.depth == Depth::Top { 0. } else { self.world.tram_depth(x, y, self.depth == Depth::Street) })
    }
}
fn kernel<T, E: std::fmt::Debug>(r: std::result::Result<T, g::Error<E>>) -> Result<T> {
    r.map_err(|e| anyhow::anyhow!("water Source finish: {e:?}"))
}
// ground.ts finish() is shared by ordinary strips on dry ground and the
// mapped shore. Only actual water surfaces use the afloat branch.
pub(crate) fn drape(
    mut mesh:g::Geometry,world:&World,worker_recipe:bool,afloat:bool,depth:Depth,
    limits:g::Limits,cancel:&dyn Fn()->bool,
)->Result<g::Arrays>{
    // The parent worker may fund multiple meshes. A single subdivision
    // takes at most its own hard allowance and reports actual peak usage.
    let hard = g::Limits::default();
    let limits = g::Limits {
        bytes: limits.bytes.min(hard.bytes),
        work: limits.work.min(hard.work),
        ..limits
    };
    for t in mesh.indices.as_chunks_mut::<3>().0 {
        let a = mesh.positions[t[0]];
        let b = mesh.positions[t[1]];
        let c = mesh.positions[t[2]];
        if (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]) < 0. {
            t.swap(1, 2)
        }
    }
    let d = &world.tiles[0].metadata;
    let mut source = Source {
        world,depth,
        sides: crate::steps::Sides::new(
            if worker_recipe {
                world
                    .water_has_labels()
                    .then(|| d.terraces.as_deref().unwrap_or(&[]))
            } else {
                d.terraces.as_deref()
            },
            d.areas.get("water").map_or(&[], Vec::as_slice),
        ),
        cancel,
    };
    // tileWorker.ts supplies the same ordered roadSurfaceBoxes for all
    // ground layers. ground.ts only tests them on non-afloat faces.
    let input_bytes=mesh.retained_bytes();
    let (boxes,box_work)=if worker_recipe && !afloat {
        crate::bounded::physics::grade_boxes(world,limits.bytes.checked_sub(input_bytes)
            .context("water grade input overlap")?)?
    } else {(Vec::new(),0)};
    let held=boxes.capacity()*size_of::<[f64;4]>();
    let limits=g::Limits {
        bytes:limits.bytes.checked_sub(held).context("water grade retention")?,
        work:limits.work.checked_sub(box_work).context("water grade work")?,
        ..limits
    };
    let settings = g::RefinementSettings {
        bend: g::BendSettings {
            fine: if worker_recipe { world.water_refinement() } else { 2. },
            flat: 8.,
            road_boxes: (!boxes.is_empty()).then_some(boxes.as_slice()),
            has_sides: source.sides.is_some(),
        },
        afloat,
        raster: None,
    };
    // The tile worker reads one immutable World and side table.
    // Reuse settled faces only inside this refinement. Subsequent
    // cuts, conformity and draping still consume every original face.
    let p = kernel(if worker_recipe {
        g::prepare_refined_render(mesh, settings, &mut source, limits)
    } else {
        g::prepare_refined(mesh, settings, &mut source, limits)
    }).context("subdivision")?;
    let (p, sides) = if !afloat {
        if let Some(s) = &source.sides {
            let outlines = s.outlines().map(|(_, p)| p.clone()).collect();
            let cut = kernel(g::prepare_cut(p, outlines, &mut source, limits)).context("terrace cuts")?;
            (cut.prepared, Some(cut.sides))
        } else {
            (p, None)
        }
    } else {
        (p, None)
    };
    let p = kernel(g::conform(p, sides, d.r#box, 2., limits)).context("edge conformity")?;
    let mut arrays = kernel(g::pack_draped(p, afloat, &mut source, limits)).context("drape output")?;
    arrays.work+=box_work;
    // The ordered grouping table is freed before refinement starts.
    let groups=if worker_recipe && !afloat {d.magistrala.len()*size_of::<(i64,[f64;4])>()}else{0};
    arrays.peak_bytes=held+arrays.peak_bytes.max(input_bytes+groups);
    Ok(arrays)
}

#[cfg(not(target_arch="wasm32"))]
pub(crate) fn drape_strips(
    world:&World,lines:&[&[[f64;2]]],width:f64,limits:g::Limits,cancel:&dyn Fn()->bool,
)->Result<g::Arrays>{
    let mesh=geometry::strip_lines(lines.iter().copied(),width,true)?;
    drape(mesh,world,true,false,Depth::Kerbs,limits,cancel)
}

#[derive(Clone,Copy)]
enum Finish { Retained{worker_recipe:bool}, TemporaryBase }
fn finish(
    out: &mut Prepared,
    mesh: g::Geometry,
    kind: Kind,
    world: &World,
    afloat: bool,
    m: &mut Meter<'_>,
    output: Finish,
) -> Result<()> {
    let worker_recipe=match output{Finish::Retained{worker_recipe}=>worker_recipe,Finish::TemporaryBase=>true};
    if mesh.indices.is_empty() {
        return Ok(());
    }
    m.work((mesh.positions.len() + mesh.indices.len()) as u64)?;
    let prior = out.retained_bytes();
    m.phase(prior + mesh.retained_bytes() + 1024 * 1024)?;
    if worker_recipe {
        m.work(world.tiles[0].grid.labels.as_ref().map_or(0, Vec::len) as u64)?;
    }
    let limits = g::Limits {
        vertices: 131072,
        indices: 786432,
        bytes: m
            .budget
            .preparation_bytes
            .checked_sub(prior)
            .and_then(|n| n.checked_sub(m.external))
            .context("water output overlap")?,
        work: m.work_limit - m.stats.work,
    };
    let a=drape(mesh,world,worker_recipe,afloat,Depth::Kerbs,limits,m.cancel)?;
    m.work(a.work)?;
    m.phase(prior + a.peak_bytes)?;
    let mut part = Part {
        kind,
        vertices: Vec::new(),
        indices: Indices::new(a.indices),
        bounds: [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]],
    };
    part.vertices.try_reserve_exact(a.positions.len())?;
    m.phase(
        prior
            + a.positions.capacity() * 12
            + a.normals.capacity() * 12
            + a.alpha.as_ref().map_or(0, |v| v.capacity() * 4)
            + part.indices.retained_bytes()
            + part.vertices.capacity() * 16,
    )?;
    for (i, p) in a.positions.into_iter().enumerate() {
        ensure!(
            p.iter().all(|v| v.is_finite()),
            "water finite complete positions"
        );
        for (k, &v) in p.iter().enumerate() {
            part.bounds[0][k] = part.bounds[0][k].min(v);
            part.bounds[1][k] = part.bounds[1][k].max(v);
        }
        let alpha = a.alpha.as_ref().map_or(1., |v| v[i]);
        ensure!(
            alpha.is_finite() && (0. ..=1.).contains(&alpha),
            "water alpha"
        );
        part.vertices.push(Vertex {
            position: p,
            scalar: alpha,
        });
    }
    drop(a.normals);
    drop(a.alpha);
    if matches!(kind, Kind::Rim | Kind::Weir) {
        lay(&mut part, world, out.retained_bytes(), m)?;
    }
    // The packet owns only the four shader words per vertex. Reuse exact
    // duplicates and trim allocator spare capacity before charging retention;
    // every original triangle and attribute word remains represented.
    if matches!(output,Finish::Retained{..}){
        weir::compact(&mut part, prior, m)?;
        part.indices.seal(prior+part.vertices.capacity()*16,m)?;
    }
    m.stats.vertices += part.vertices.len();
    m.stats.indices += part.indices.len();
    out.parts.push(part);
    m.phase(out.retained_bytes())?;
    ensure!(matches!(output,Finish::TemporaryBase)||
        out.retained_bytes() <= m.budget.retained_bytes,
        "water remaining packet: {} > {} (vertices={}, indices={})",out.retained_bytes(),m.budget.retained_bytes,out.parts.iter().map(|p|p.vertices.len()).sum::<usize>(),out.parts.iter().map(|p|p.indices.len()).sum::<usize>()
    );
    Ok(())
}
pub fn prepare(
    world: &Arc<World>,
    digest: [u8; 32],
    budget: Budget,
    cancel: &dyn Fn() -> bool,
) -> Result<Prepared> {
    prepare_profile(world, digest, budget, cancel, false)
}
fn prepare_profile(
    world: &Arc<World>,
    digest: [u8; 32],
    budget: Budget,
    cancel: &dyn Fn() -> bool,
    worker_recipe: bool,
) -> Result<Prepared> {
    ensure!(
        world.tiles.len() == 1
            && budget.preparation_bytes <= PREPARATION_BYTES
            && budget.retained_bytes <= if worker_recipe { PAIR_LIMIT } else { OUTPUT_BYTES },
        "water actual tile/preparation"
    );
    let d = &world.tiles[0].metadata;
    let water = d.areas.get("water").map_or(&[][..], Vec::as_slice);
    let points = water.iter().flatten().map(Vec::len).sum::<usize>()
        + d.weirs.iter().map(Vec::len).sum::<usize>();
    ensure!(
        water.len() <= 256 && d.weirs.len() <= 256 && points <= 8192,
        "water complete source cap"
    );
    ensure!(
        water
            .iter()
            .flatten()
            .flatten()
            .chain(d.weirs.iter().flatten())
            .flatten()
            .all(|v| v.is_finite() && v.abs() <= 1e6),
        "water finite source"
    );
    let mut m = Meter {
        budget,
        work_limit: WORK,
        stats: Stats {
            polygons: water.len(),
            weirs: d.weirs.len(),
            ..Default::default()
        },
        cancel,
        external: 0,
    };
    m.work(points as u64 * 3)?;
    m.phase(points * 256 + 1024 * 1024)?;
    let mut out = Prepared {
        world: Arc::downgrade(world),
        tile: TileId(d.i, d.j),
        source_digest: digest,
        parts: Vec::new(),
        stats: Stats::default(),
        pair: None,
        dry_weir: None,
    };
    for quiet in [false, true] {
        let polys = water
            .iter()
            .filter(|rs| geometry::quiet(rs, d.r#box) == quiet)
            .cloned()
            .collect::<Vec<_>>();
        if quiet {
            m.stats.quiet = polys.len();
        }
        let extra = polys.capacity() * size_of::<Polygon>()
            + polys
                .iter()
                .map(|rs| {
                    rs.capacity() * size_of::<Vec<[f64; 2]>>()
                        + rs.iter().map(|r| r.capacity() * 16).sum::<usize>()
                })
                .sum::<usize>();
        m.phase(out.retained_bytes() + extra + 1024 * 1024)?;
        m.external += extra;
        let g = geometry::polygons(&polys)?;
        finish(
            &mut out,
            g,
            if quiet { Kind::Quiet } else { Kind::Open },
            world,
            true,
            &mut m,
            Finish::Retained{worker_recipe},
        )?;
        m.external -= extra;
    }
    finish(
        &mut out,
        geometry::skirts(water, d.r#box)?,
        Kind::ShoreShade,
        world,
        true,
        &mut m,
        Finish::Retained{worker_recipe},
    )?;
    let outlines = geometry::outlines(water, d.r#box);
    let outline_bytes = lines_bytes(&outlines);
    m.phase(out.retained_bytes() + outline_bytes)?;
    m.external += outline_bytes;
    finish(
        &mut out,
        geometry::strips(&outlines, 0.9)?,
        Kind::Rim,
        world,
        false,
        &mut m,
        Finish::Retained{worker_recipe},
    )?;
    m.external -= outline_bytes;
    drop(outlines);
    finish(
        &mut out,
        geometry::strips(&d.weirs, 2.4)?,
        Kind::Weir,
        world,
        false,
        &mut m,
        Finish::Retained{worker_recipe},
    )?;
    let foam = d
        .weirs
        .iter()
        .map(|line| sop_core::network::offset_line(line, -1.6))
        .collect::<Vec<_>>();
    let foam_bytes = lines_bytes(&foam);
    m.phase(out.retained_bytes() + foam_bytes)?;
    m.external += foam_bytes;
    finish(
        &mut out,
        geometry::strips(&foam, 2.2)?,
        Kind::WeirFoam,
        world,
        false,
        &mut m,
        Finish::Retained{worker_recipe},
    )?;
    m.external -= foam_bytes;
    drop(foam);
    m.phase(out.retained_bytes()+out.parts.len()*size_of::<Part>())?;
    out.parts=std::mem::take(&mut out.parts).into_boxed_slice().into_vec();
    out.stats = m.stats;
    out.stats.parts = out.parts.len();
    out.stats.retained_bytes = out.retained_bytes();
    ensure!(!cancel(), "water cancelled");
    Ok(out)
}
fn lines_bytes(lines: &Vec<Vec<[f64; 2]>>) -> usize {
    lines.capacity() * size_of::<Vec<[f64; 2]>>()
        + lines.iter().map(|p| p.capacity() * 16).sum::<usize>()
}
fn lay(part: &mut Part, world: &World, prior: usize, m: &mut Meter<'_>) -> Result<()> {
    let live = prior
        + part.retained_bytes()
        + part.indices.len() * size_of::<crate::Vertex>()
        + part.vertices.len() * 5
        + size_of::<crate::Mesh>()
        + size_of::<crate::MaterialRange>();
    m.phase(live)?;
    let mut mesh = crate::Mesh::default();
    mesh.vertices.try_reserve_exact(part.indices.len())?;
    for i in part.indices.iter() {
        mesh.vertices.push(crate::Vertex {
            position: part.vertices[i as usize].position,
            normal: [0., 1., 0.],
            color: [1.; 3],
            uv: [0.; 2],
        });
    }
    mesh.materials.push(crate::MaterialRange {
        vertices: 0..mesh.vertices.len(),
        family: crate::MaterialFamily::Pavement,
    });
    let stats = crate::pavement_laying::apply(
        &mut mesh,
        world.tiles[0].metadata.r#box,
        crate::pavement_laying::Limits {
            bytes: m
                .budget
                .preparation_bytes
                .checked_sub(live)
                .and_then(|n| n.checked_sub(m.external))
                .context("water laying overlap")?,
            work: m.work_limit - m.stats.work,
            ..Default::default()
        },
        m.cancel,
    )
    .map_err(|e| anyhow::anyhow!("water Source laying: {e:?}"))?;
    m.work(stats.work)?;
    m.phase(live + stats.scratch_peak)?;
    let mut seen = vec![false; part.vertices.len()];
    for (i, v) in part.indices.iter().zip(&mesh.vertices) {
        let p = &mut part.vertices[i as usize];
        if seen[i as usize] {
            ensure!(p.scalar == v.uv[0], "water laying shared component");
        }
        p.scalar = v.uv[0];
        seen[i as usize] = true;
    }
    Ok(())
}
#[cfg(test)]
mod tests;

#[cfg(test)]
mod weir_preflight;
