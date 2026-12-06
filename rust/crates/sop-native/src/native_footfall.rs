//! Cold actual-map Footfall provider. A job reserves on the SAME graph budget
//! before reads/decode. It owns actual MapIndex and graph pins through completion;
//! no absent raster or unready World becomes fabricated uniform busyness.
use anyhow::{Context, Result, ensure};
use sop_core::{
    footfall::{Footfall, PeopleSampler},
    network::{GraphBudget, GraphMemory, WalkEdge, WalkGraph, WalkGraphIdentity},
};
use sop_world::{MapIndex, asset_hash::sha256};
use std::{
    io::Cursor,
    mem::size_of,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
pub const META_LIMIT: usize = 64 * 1024;
pub const PNG_LIMIT: usize = 1024 * 1024;
/// Encoded capacity<=2*(limits)+1024, PNG decoder<=8MiB, expanded pixels<=16MiB,
/// job/pins/metadata below remaining5MiB. Actual retained raster is charged
/// separately before allocation. No global or graph allowance is increased.
pub const WORKER_BYTES: usize = 32 * 1024 * 1024;
const MAX_INDEX_PIN: usize = 4 * 1024 * 1024;
const DECODER_BYTES: usize = 8 * 1024 * 1024;
pub struct Work {
    epoch: u32,
    index: Arc<MapIndex>,
    graph: WalkGraphIdentity,
    budget: GraphBudget,
    cancel: Arc<AtomicBool>,
    _stage: GraphMemory,
}
pub struct Finished {
    work: Work,
    result: Result<Prepared>,
}
pub struct Prepared {
    index: Arc<MapIndex>,
    graph: WalkGraphIdentity,
    field: Footfall,
    meta_hash: [u8; 32],
    png_hash: [u8; 32],
    _memory: GraphMemory,
    index_bytes: usize,
}
#[derive(serde::Deserialize)]
struct Meta {
    size: [u32; 2],
    r#box: [f64; 4],
    cell: f64,
}
impl Work {
    pub fn reserve(index: Arc<MapIndex>, graph: &WalkGraph, epoch: u32) -> Result<Self> {
        ensure!(epoch > 0, "Footfall scene epoch");
        let _ = index_pin_bytes(&index)?;
        let stage = graph
            .budget()
            .reserve_memory(WORKER_BYTES)
            .context("Footfall worker reservation")?;
        Ok(Self {
            epoch,
            index,
            graph: graph.identity(),
            budget: graph.budget().clone(),
            cancel: Arc::new(AtomicBool::new(false)),
            _stage: stage,
        })
    }
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }
    pub fn epoch(&self) -> u32 {
        self.epoch
    }
    /// Reserve is required before either bounded read. The returned Work keeps
    /// its real map/graph pins and worker charge through blocking decode.
    pub async fn fetch(self, assets: &crate::assets::Assets) -> Result<(Self, Vec<u8>, Vec<u8>)> {
        self.check_cancel()?;
        let meta = assets.read_bounded("footfall.json", META_LIMIT).await?;
        self.check_cancel()?;
        let png = assets.read_bounded("footfall.png", PNG_LIMIT).await?;
        self.check_cancel()?;
        Ok((self, meta, png))
    }
    pub fn run(self, meta: Vec<u8>, png: Vec<u8>) -> Finished {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            ensure!(
                meta.capacity()
                    .checked_add(png.capacity())
                    .is_some_and(|n| n <= 2 * (META_LIMIT + PNG_LIMIT) + 1024),
                "Footfall encoded capacity bound"
            );
            self.decode(&meta, &png)
        }))
        .unwrap_or_else(|_| Err(anyhow::anyhow!("Footfall worker panicked")));
        Finished { work: self, result }
    }
    fn decode(&self, meta: &[u8], png: &[u8]) -> Result<Prepared> {
        self.check_cancel()?;
        ensure!(
            meta.len() <= META_LIMIT && png.len() <= PNG_LIMIT,
            "Footfall encoded input bound"
        );
        let m: Meta = serde_json::from_slice(meta).context("actual Footfall metadata")?;
        // build_footfall.py writes this map's local box rounded to centimetres.
        // Equal raster dimensions alone do not authenticate a different map.
        let expected = [
            -self.index.origin[0],
            -self.index.origin[1],
            self.index.size[0] - self.index.origin[0],
            self.index.size[1] - self.index.origin[1],
        ];
        ensure!(
            m.r#box
                .into_iter()
                .zip(expected)
                .all(|(a, b)| a.is_finite() && (a - b).abs() <= 0.005_001)
                && m.cell.is_finite()
                && m.cell > 0.
                && m.size
                    == [
                        ((m.r#box[2] - m.r#box[0]) / m.cell).ceil() as u32,
                        ((m.r#box[3] - m.r#box[1]) / m.cell).ceil() as u32
                    ],
            "Footfall map box/dimensions owner"
        );
        let n = (m.size[0] as usize)
            .checked_mul(m.size[1] as usize)
            .context("Footfall pixel overflow")?;
        ensure!(
            n > 0 && n <= sop_core::footfall::MAX_PIXELS,
            "Footfall pixel bound"
        );
        // Reserve Prepared/identity/header before any output allocation. Index's
        // actual existing allocation is a pin, not a copied map or graph.
        let index_bytes = index_pin_bytes(&self.index)?;
        let memory = self
            .budget
            .reserve_memory(size_of::<Prepared>() + 4 * size_of::<usize>() + index_bytes)
            .context("Footfall owner reservation")?;
        let mut decoder = png::Decoder::new_with_limits(
            Cursor::new(png),
            png::Limits {
                bytes: DECODER_BYTES,
            },
        );
        decoder.set_transformations(png::Transformations::EXPAND);
        let mut reader = decoder.read_info().context("actual Footfall PNG header")?;
        ensure!(
            [reader.info().width, reader.info().height] == m.size,
            "Footfall PNG/metadata dimensions"
        );
        ensure!(
            reader.info().bit_depth == png::BitDepth::Eight,
            "native Footfall requires actual8-bit raster"
        );
        let bytes = reader
            .output_buffer_size()
            .context("Footfall PNG output overflow")?;
        ensure!(
            bytes <= sop_core::footfall::MAX_PIXELS * 4,
            "Footfall expanded output bound"
        );
        let mut pixels = Vec::new();
        pixels
            .try_reserve_exact(bytes)
            .context("Footfall expanded pixels")?;
        pixels.resize(bytes, 0);
        let out = reader
            .next_frame(&mut pixels)
            .context("actual Footfall PNG pixels")?;
        ensure!(
            out.bit_depth == png::BitDepth::Eight,
            "native Footfall expanded bit depth"
        );
        let stride = match out.color_type {
            png::ColorType::Grayscale => 1,
            png::ColorType::GrayscaleAlpha => 2,
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            _ => anyhow::bail!("Footfall PNG expansion profile"),
        };
        ensure!(
            out.buffer_size() == bytes && bytes == n * stride,
            "Footfall expanded layout"
        );
        self.check_cancel()?;
        let field = Footfall::prepare_red8(&self.budget, m.size, m.r#box, m.cell, &pixels, stride)
            .context("Source Footfall samples")?;
        self.check_cancel()?;
        Ok(Prepared {
            index: self.index.clone(),
            graph: self.graph.clone(),
            field,
            meta_hash: sha256(meta),
            png_hash: sha256(png),
            _memory: memory,
            index_bytes,
        })
    }
    fn check_cancel(&self) -> Result<()> {
        ensure!(
            !self.cancel.load(Ordering::Acquire),
            "Footfall job cancelled"
        );
        Ok(())
    }
}
impl Finished {
    /// A foreign/stale completion cannot publish even when bbox/source text is
    /// equal. The physical worker/staging charge is retained until this call.
    pub fn publish(
        self,
        epoch: u32,
        index: &Arc<MapIndex>,
        graph: &WalkGraph,
    ) -> Result<Arc<Prepared>> {
        self.work.check_cancel()?;
        ensure!(
            epoch == self.work.epoch
                && Arc::ptr_eq(index, &self.work.index)
                && graph.owns_identity(&self.work.graph)
                && graph.budget().same_owner(&self.work.budget),
            "foreign/stale Footfall completion"
        );
        Ok(Arc::new(self.result?))
    }
}
impl Prepared {
    pub fn source_anywhere_absent(index:Arc<MapIndex>,graph:&WalkGraph)->Result<Self>{
        ensure!(index.is_source_anywhere()&&index.countryside.as_ref().is_some_and(|c|c.dynamic_source().is_some()),"Footfall absence requires authenticated Source anywhere");
        let index_bytes=index_pin_bytes(&index)?;
        let memory=graph.budget().reserve_memory(size_of::<Self>()+4*size_of::<usize>()+index_bytes)?;
        let field=Footfall::without_map(graph.budget())?;
        Ok(Self{index,graph:graph.identity(),field,meta_hash:sha256(b"Source anywhere: no Footfall metadata"),png_hash:sha256(b"Source anywhere: no Footfall raster"),_memory:memory,index_bytes})
    }

    pub fn owns(&self, index: &Arc<MapIndex>, graph: &WalkGraph) -> bool {
        Arc::ptr_eq(index, &self.index)
            && graph.owns_identity(&self.graph)
            && self.field.same_budget(graph.budget())
    }
    pub fn field(&self, index: &Arc<MapIndex>, graph: &WalkGraph) -> Result<&Footfall> {
        ensure!(self.owns(index, graph), "foreign Footfall map/graph");
        Ok(&self.field)
    }
    #[allow(dead_code,reason="Retained Native Footfall API; shared arrival uses the same weighted field through its borrowed Density provider")]
    pub fn sampler<'a>(
        &'a self,
        index: &Arc<MapIndex>,
        graph: &'a WalkGraph,
        edges: &'a [Arc<WalkEdge>],
    ) -> Result<PeopleSampler<'a>> {
        PeopleSampler::prepare(graph, edges, self.field(index, graph)?)
            .context("Source people sampler")
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + 4 * size_of::<usize>() + self.index_bytes + self.field.retained_bytes()
            - size_of::<Footfall>()
    }
    pub fn hashes(&self) -> ([u8; 32], [u8; 32]) {
        (self.meta_hash, self.png_hash)
    }
}

/// Conservative actual retained MapIndex pin; no whole-index clone is made.
fn index_pin_bytes(index: &MapIndex) -> Result<usize> {
    ensure!(index.tiles.len() <= 65_536, "Footfall map index tile bound");
    let mut n = size_of::<MapIndex>()
        + index.area.capacity()
        + index.built.capacity()
        + index.tiles.capacity() * size_of::<Vec<u32>>();
    for row in &index.tiles {
        n = n
            .checked_add(row.capacity() * size_of::<u32>())
            .context("Footfall index bytes")?;
    }
    for strings in [
        index.terrain.structures.as_ref(),
        index.tin.as_ref().map(|t| &t.tiles),
    ]
    .into_iter()
    .flatten()
    {
        n = n
            .checked_add(strings.capacity() * size_of::<String>())
            .context("Footfall index bytes")?;
        for s in strings {
            n = n
                .checked_add(s.capacity())
                .context("Footfall index bytes")?;
        }
    }
    ensure!(n <= MAX_INDEX_PIN, "Footfall map index pin bound");
    Ok(n)
}
