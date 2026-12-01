//! Owned, independently schedulable Stage 4 tile jobs. The native host runs build
//! on workers; the browser can schedule the same builder cooperatively/in a worker.
//! No live world or renderer is mutated by fetch/decode/build.
use crate::{
    AssetSource, HeightGrid, MapIndex, Mesh, TileMetadata,
    bounded::{Tile, World},
    streaming::{TileId, checked_bytes},
    unpack,
};
use anyhow::{Context, Result, ensure};
use std::sync::Arc;

pub struct TileBytes {
    pub id: TileId,
    metadata: Vec<u8>,
    heights: Vec<u8>,
    ipr: Option<Vec<u8>>,
    tin: Option<Vec<u8>>,
    levels: Option<Vec<u8>>,
    facades: Result<Option<Vec<u8>>, String>,
    facade_index: Option<Vec<u8>>,
    facade_staging_bytes: usize,
    pub encoded_bytes: usize,
}
pub struct PreparedTile {
    pub world: Arc<World>,
    pub chunks: Vec<crate::chunks::Chunk>,
    /// Immutable CPU cache survives GPU loss; the host prepares GPU resources.
    pub facades: Option<Arc<crate::facade_route::PreparedTile>>,
    pub facade_chunks: Vec<crate::facade_route::FacadeChunk>,
    /// Optional presentation failure never certifies absent source geometry.
    pub facade_error: Option<String>,
    /// Missing legacy graph fields do not masquerade as an empty graph, and
    /// does not prevent a separately ready collision/render tile from loading.
    pub navigation: Result<crate::navigation::Input, String>,
    /// Actual cold fields only; missing land/posts/no-parking inputs still gate
    /// placement. A malformed receipt never changes collision/render decoding.
    pub parking: Result<crate::parking_inputs::Receipt, String>,
    pub sound: Result<crate::sound_surface::PreparedTile, String>,
    /// Shared map-wide evidence is counted once by the owning host.
    pub source_context: Option<Arc<crate::tile_sources::TileSources>>,
    /// Conservative accounting includes a 16x metadata allowance for serde's
    /// pointer-rich arrays/maps. GPU copies and shared index are separate costs.
    pub cpu_budget_bytes: usize,
    pub encoded_bytes: usize,
}
impl TileBytes {
    pub async fn fetch(source: &impl AssetSource, index: &MapIndex, id: TileId) -> Result<Self> {
        ensure!(
            index.tiles.iter().any(|t| t[0] == id.0 && t[1] == id.1),
            "requested tile is not in map index"
        );
        let key = format!("tiles/{}_{}", id.0, id.1);
        let metadata = source
            .read(&format!("{key}.json"))
            .await
            .with_context(|| key.clone())?;
        // Metadata controls optional file presence, never a failed optional read.
        let tile = TileMetadata::decode(&metadata, index, id.0, id.1)?;
        let suffix = if index.gzip { ".gz" } else { "" };
        let heights = source.read(&format!("{key}.height.bin{suffix}")).await?;
        let ipr = if tile.ipr.is_some() {
            Some(source.read(&format!("{key}.ipr.bin{suffix}")).await?)
        } else {
            None
        };
        let tin = if index
            .tin
            .as_ref()
            .is_some_and(|t| t.tiles.contains(&format!("{}_{}", id.0, id.1)))
        {
            Some(source.read(&format!("{key}.tin.bin.gz")).await?)
        } else {
            None
        };
        let levels = if index
            .terrain
            .structures
            .as_ref()
            .is_some_and(|keys| keys.contains(&format!("{}_{}", id.0, id.1)))
        {
            ensure!(
                !tile.structures.is_empty(),
                "declared levels tile has no structures"
            );
            Some(
                source
                    .read(&format!("{key}.levels.bin{suffix}"))
                    .await
                    .context("required level height payload")?,
            )
        } else {
            ensure!(
                index.terrain.structures.is_none() || tile.structures.is_empty(),
                "structure tile missing from levels manifest"
            );
            None
        };
        let encoded_bytes = checked_bytes([
            metadata.len(),
            heights.len(),
            ipr.as_ref().map_or(0, Vec::len),
            tin.as_ref().map_or(0, Vec::len),
            levels.as_ref().map_or(0, Vec::len),
        ])?;
        Ok(Self {
            id,
            metadata,
            heights,
            ipr,
            tin,
            levels,
            facades: Ok(None),
            facade_index: None,
            facade_staging_bytes: 0,
            encoded_bytes,
        })
    }
    /// Optional source-generated presentation cache. Only its presence causes
    /// another index read. A failed cache leaves the required coarse tile path
    /// available; hosts must bound AssetSource reads before returning a Vec.
    pub async fn fetch_facades(
        &mut self,
        cache_source: &impl AssetSource,
        data_source: &impl AssetSource,
    ) {
        // Recompute from owned required inputs, including after cancellation of
        // a previous optional fetch. encoded_bytes is a public diagnostic field.
        self.encoded_bytes = self.metadata.len()
            + self.heights.len()
            + self.ipr.as_ref().map_or(0, Vec::len)
            + self.tin.as_ref().map_or(0, Vec::len)
            + self.levels.as_ref().map_or(0, Vec::len);
        self.facade_staging_bytes = 0;
        self.facade_index = None;
        self.facades = Ok(None);
        let key = format!("tiles/{}_{}.facades.bin", self.id.0, self.id.1);
        self.facades = async {
            let Some(cache) = cache_source.read_optional(&key).await? else {
                return Ok(None);
            };
            self.encoded_bytes += cache.len();
            self.facade_staging_bytes = cache.capacity();
            ensure!(
                cache.len() <= crate::facade_route::MAX_CACHE_BYTES,
                "facade cache encoded byte budget"
            );
            let index = data_source
                .read("index.json")
                .await
                .context("facade source index")?;
            self.encoded_bytes += index.len();
            self.facade_staging_bytes += index.capacity();
            ensure!(
                index.len() <= crate::MAX_ASSET_BYTES,
                "facade index encoded byte budget"
            );
            self.facade_index = Some(index);
            Ok(Some(cache))
        }
        .await
        .map_err(|e: anyhow::Error| format!("{e:#}"));
    }
    pub fn build(self, index: Arc<MapIndex>) -> Result<PreparedTile> {
        self.build_with_sources(index, None)
    }
    pub fn build_with_sources(
        self,
        index: Arc<MapIndex>,
        sources: Option<Arc<crate::tile_sources::TileSources>>,
    ) -> Result<PreparedTile> {
        let decoded_metadata = unpack(&self.metadata)?;
        let metadata_budget = decoded_metadata
            .len()
            .checked_mul(16)
            .context("metadata budget overflow")?;
        checked_bytes([metadata_budget])?;
        let tile = TileMetadata::decode(&decoded_metadata, &index, self.id.0, self.id.1)?;
        let parking = tile
            .prepare_parking_inputs(Arc::clone(&index), &decoded_metadata)
            .map_err(|e| format!("{e:#}"));
        let parking_bytes = parking.as_ref().map_or_else(
            |e| e.capacity(),
            crate::parking_inputs::Receipt::retained_bytes,
        );
        let fields = (|| -> Result<_> {
            let source = sources
                .as_ref()
                .context("effective source context is not ready")?;
            let tile = crate::sound_surface::SoundTile::decode(&decoded_metadata)?;
            Ok((source, tile))
        })()
        .map_err(|e| format!("{e:#}"));
        let (sound, carriageway) = match fields {
            Ok((source, tile)) => {
                // Current native profile disables bridge preview. The source
                // Hus/withPatches changes do not touch these five road groups.
                // Prepare independently of foot/passage success on the same
                // bounded worker input, without a second metadata parse.
                let groups = [
                    tile.roads.get("road"),
                    tile.roads.get("sett"),
                    tile.roads.get("dirt"),
                    tile.areas.get("parking"),
                    tile.roads.get("trambed"),
                ];
                let road = crate::carriageway::Mask::prepare(
                    tile.r#box,
                    groups.into_iter().flatten().flat_map(|p| p.iter()),
                )
                .map_err(|e| format!("{e}"));
                (
                    source
                        .prepare_sound(self.id, tile)
                        .map_err(|e| format!("{e:#}")),
                    road,
                )
            }
            Err(error) => (Err(error.clone()), Err(error)),
        };
        let sound_bytes = sound.as_ref().map_or_else(
            |e| e.capacity(),
            crate::sound_surface::PreparedTile::retained_bytes,
        );
        let navigation = crate::navigation::Input::prepare(&tile).map_err(|e| format!("{e:#}"));
        let navigation_bytes = navigation
            .as_ref()
            .map_or_else(|e| e.capacity(), crate::navigation::Input::retained_bytes);
        let grid = HeightGrid::decode(&unpack(&self.heights)?, &index.terrain, index.reference())?;
        let tin = self
            .tin
            .as_ref()
            .map(|bytes| crate::tin::File::decode(&unpack(bytes)?, tile.r#box)?.build())
            .transpose()?;
        let levels = self
            .levels
            .as_ref()
            .map(|bytes| {
                crate::levels::decode(
                    &unpack(bytes)?,
                    &index.terrain,
                    tile.structures.len(),
                    index.reference(),
                    [tile.r#box[0], tile.r#box[1]],
                )?
                .into_iter()
                .zip(&tile.structures)
                .map(|(grid, s)| crate::levels::Level::new(grid, s, tile.r#box))
                .collect::<Result<Vec<_>>>()
            })
            .transpose()?
            .unwrap_or_default();
        // The world builder keeps survey buildings separate from earth cuts.
        // Terrain is built there from the retained TIN/lattice, before any bore.
        let mut mesh = Mesh::default();
        let terrain_triangles = 0;
        let mut building_triangles = 0;
        let mut roofs = crate::roof_surface::RoofSurface::default();
        let mut facades = None;
        let mut facade_chunks = Vec::new();
        let mut facade_error = self.facades.as_ref().err().cloned();
        if let Some(counts) = &tile.ipr {
            let bytes = unpack(self.ipr.as_ref().context("missing required IPR bytes")?)?;
            let mut ipr = Mesh::ipr(&bytes, [tile.r#box[0], tile.r#box[1]], counts)?;
            roofs = crate::roof_surface::RoofSurface::ipr(&ipr, &bytes)?;
            building_triangles = ipr.vertices.len() / 3;
            if let Ok(Some(cache)) = &self.facades {
                let result = (|| -> Result<_> {
                    let prepared = crate::facade_route::prepare(cache, &index, &tile, &bytes)?;
                    prepared.check_input(
                        "index.json",
                        self.facade_index
                            .as_ref()
                            .context("facade source index missing")?,
                    )?;
                    let key = format!("tiles/{}_{}", self.id.0, self.id.1);
                    let suffix = if index.gzip { ".gz" } else { "" };
                    prepared.check_input(&format!("{key}.json"), &self.metadata)?;
                    prepared.check_input(&format!("{key}.height.bin{suffix}"), &self.heights)?;
                    prepared.check_input(
                        &format!("{key}.ipr.bin{suffix}"),
                        self.ipr.as_ref().context("facade IPR input missing")?,
                    )?;
                    // apply is transactional and accepts only this pristine IPR.
                    let chunks = prepared.apply_families(&mut ipr)?;
                    Ok((Arc::new(prepared), chunks))
                })();
                match result {
                    Ok((owner, chunks)) => {
                        facades = Some(owner);
                        facade_chunks = chunks;
                    }
                    Err(error) => facade_error = Some(format!("{error:#}")),
                }
            }
            mesh.append(ipr);
        } else if matches!(&self.facades, Ok(Some(_))) {
            facade_error = Some("facade cache supplied for a tile without IPR".into());
        }
        let mut world = World::streamed_tile_with_surfaces(
            index,
            Tile {
                metadata: tile,
                grid,
            },
            mesh,
            terrain_triangles,
            building_triangles,
            crate::bounded::TileSurfaces {
                tin,
                levels,
                roofs: Some(roofs),
            },
        )?;
        world.install_carriageway(carriageway);
        let chunks = crate::chunks::partition(&world.mesh, 64.)?;
        world.mesh = Mesh::default();
        let cpu_budget_bytes = checked_bytes([
            world.retained_bytes()?,
            chunks
                .iter()
                .map(crate::chunks::Chunk::retained_bytes)
                .sum(),
            chunks.capacity() * std::mem::size_of::<crate::chunks::Chunk>(),
            std::mem::size_of::<PreparedTile>(),
            metadata_budget,
            std::mem::size_of::<World>(),
            navigation_bytes,
            parking_bytes,
            sound_bytes,
            self.facade_staging_bytes,
            facade_error.as_ref().map_or(0, String::capacity),
            facades.as_ref().map_or(0, |f| {
                f.retained_bytes()
                    + std::mem::size_of::<crate::facade_route::PreparedTile>()
                    + 2 * std::mem::size_of::<usize>() // Arc strong/weak counters
            }),
            facade_chunks
                .iter()
                .map(crate::facade_route::FacadeChunk::retained_bytes)
                .sum(),
            facade_chunks.capacity() * std::mem::size_of::<crate::facade_route::FacadeChunk>(),
        ])?;
        Ok(PreparedTile {
            world: Arc::new(world),
            chunks,
            facades,
            facade_chunks,
            facade_error,
            navigation,
            parking,
            sound,
            source_context: sources,
            cpu_budget_bytes,
            encoded_bytes: self.encoded_bytes,
        })
    }
}
