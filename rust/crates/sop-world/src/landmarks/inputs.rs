//! Cold optional landmark assets travel inside the caller's existing Source
//! worker loan. A refused entry retains its original IPR; it is never an empty
//! completed replacement.
use super::*;
use crate::{AssetSource, tile_sources::TileSources};
const ENCODED_BYTES: usize = 16 * 1024 * 1024;
enum Input {
    Encoded(Vec<u8>),
    Ready(Arc<Prepared>),
    Refused(String),
}
struct Named {
    name: String,
    input: Input,
}
pub struct Inputs {
    files: Vec<Named>,
    neighbors: Vec<NeighborInput>,
    alias: bool,
}
struct NeighborInput {
    bytes: Box<crate::tile_job::TileBytes>,
    ticket: crate::streaming::Ticket,
    digest: [u8; 32],
    world: std::sync::Weak<crate::bounded::World>,
}
#[derive(Default)]
pub struct Outcome {
    pub attempted: bool,
    pub replacements: Vec<Arc<Replacement>>,
    pub adjacent:Vec<Arc<Replacement>>,
    pub errors: Vec<(String, String)>,
}
impl Outcome {
    // All participating tiles own their local IPR masks, height queries
    // and standing cells. Only the home uploads or emits Rapier faces.
    /// Reuse every decoded model when the same tile is rebuilt. Adjacent
    /// sites own collision here even though their GPU page lives elsewhere.
    pub fn reusable_sites(&self) -> Vec<Arc<Replacement>> {
        self.sites().cloned().collect()
    }
    pub fn sites(&self)->impl Iterator<Item=&Arc<Replacement>> + Clone{self.replacements.iter().chain(&self.adjacent)}
    pub fn is_empty(&self)->bool{self.replacements.is_empty()&&self.adjacent.is_empty()}
    pub fn parents(&self) -> Vec<u32> {
        let mut out = self.sites()
            .flat_map(|p| p.parents.iter().copied())
            .collect::<Vec<_>>();
        out.sort_unstable();
        out.dedup();
        out
    }
    pub fn excludes(&self, parent: u32) -> bool {
        self.sites().any(|p| p.excludes(parent))
    }
    pub fn excludes_solid(&self, row: u32) -> bool {
        self.sites()
            .any(|p| p.solids.binary_search(&row).is_ok())
    }
    pub(crate) fn partial_solid_work(&self, tile: TileId, row: u32) -> usize {
        self.sites()
            .filter(|p| p.tile == tile && p.partial_solids.binary_search(&row).is_ok())
            .flat_map(|p| p.footprints.iter())
            .flat_map(|p| p.iter())
            .map(Vec::len)
            .sum()
    }
    pub(crate) fn partial_footprints(&self, tile: TileId, row: u32) -> impl Iterator<Item=&Polygon> + Clone {
        self.sites()
            .filter(move |p| p.tile == tile && p.partial_solids.binary_search(&row).is_ok())
            .flat_map(|p| p.footprints.iter())
    }
    pub fn excludes_house(&self, row: u32) -> bool {
        self.sites()
            .any(|p| p.houses.binary_search(&row).is_ok())
    }
    pub fn gpu_bytes(&self) -> usize {
        // Keep actual level-zero queue staging and the actual16B mip uniform charged
        // with each page through submission/recovery, independently of the
        // exact retained renderer byte counters.
        self.replacements
            .iter()
            .map(|p| p.model.upload_bytes())
            .sum()
    }
    /// Native uploader waits for each aligned bounded stripe before another.
    pub fn bounded_upload_gpu_bytes(&self)->Result<usize>{
        self.replacements.iter().try_fold(0usize,|sum,p|sum.checked_add(p.model.bounded_upload_bytes()?).context("landmark stripe GPU sum"))
    }
    /// Actual completed images/geometry; excludes acknowledged Queue staging
    /// and the temporary mip uniform destroyed when the upload finishes.
    pub fn retained_gpu_bytes(&self)->usize{
        self.replacements.iter().map(|p|p.model.gpu_bytes()).sum()
    }
    pub fn retained_bytes(&self) -> usize {
        (self.replacements.capacity()+self.adjacent.capacity()) * size_of::<Arc<Replacement>>()
            + self.replacements.len() * PAGE_ALLOWANCE
            + self.sites()
                .map(|p| p.retained_bytes() + 2 * size_of::<usize>())
                .sum::<usize>()
            + self.errors.capacity() * size_of::<(String, String)>()
            + self
                .errors
                .iter()
                .map(|(a, b)| a.capacity() + b.capacity())
                .sum::<usize>()
    }
}
fn short(error: impl std::fmt::Display) -> String {
    let mut text = error.to_string();
    if text.len() > 1024 {
        let mut end = 1024;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    text
}
fn decode(
    index: &Arc<MapIndex>,
    entry: &LandmarkEntry,
    bytes: &[u8],
    available: usize,
    held: usize,
    remaining: usize,
) -> Result<Arc<Prepared>> {
    #[cfg(any(feature = "landmark-assets", feature = "compat"))]
    {
        let mut model = if crate::landmark_roofs::custom_placement(
            &entry.name,
            &index.projection()?,
            index.reference(),
        )?
        .is_some()
        {
            Prepared::custom_with_budget(index, &entry.name, bytes, available)?
        } else {
            Prepared::survey_with_budget(index, entry, bytes, available)?
        };
        ensure!(
            model.preparation_bytes <= available,
            "landmark geometry actual worker envelope"
        );
        model.decode_atlas(held, remaining)?;
        Ok(Arc::new(model))
    }
    #[cfg(not(any(feature = "landmark-assets", feature = "compat")))]
    {
        let _ = (index, entry, bytes, available, held, remaining);
        anyhow::bail!("landmark-assets codec feature is required")
    }
}
/// Authored overrides live at --assets; manifest survey files live in --data.
struct AssetRoots<'a, A, D> {
    assets: &'a A,
    data: &'a D,
}
impl<A: AssetSource, D: AssetSource> AssetSource for AssetRoots<'_, A, D> {
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        crate::validate_path(path)?;
        if path.starts_with("landmarks/") {
            self.data.read(path).await
        } else {
            self.assets.read(path).await
        }
    }
}
impl Inputs {
    pub fn without_ipr(self) -> Outcome {
        Outcome {
            attempted: true,
            replacements: Vec::new(),adjacent:Vec::new(),
            errors: self
                .files
                .into_iter()
                .map(|n| (n.name, "original IPR ownership required".into()))
                .collect(),
        }
    }
    pub async fn fetch(
        source: &impl AssetSource,
        index: &Arc<MapIndex>,
        context: &TileSources,
        id: TileId,
        previous: &[Arc<Replacement>],
    ) -> Result<Self> {
        Self::fetch_coupled(source, index, context, id, previous, &[]).await
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "two real asset roots and the existing exact Source/map/tile/previous/donor context"
    )]
    pub async fn fetch_with_data(
        assets: &impl AssetSource,
        data: &impl AssetSource,
        index: &Arc<MapIndex>,
        context: &TileSources,
        id: TileId,
        previous: &[Arc<Replacement>],
        donors: &[crate::native_wires::Coverage],
    ) -> Result<Self> {
        Self::fetch_coupled(
            &AssetRoots { assets, data },
            index,
            context,
            id,
            previous,
            donors,
        )
        .await
    }
    pub async fn fetch_coupled(
        source: &impl AssetSource,
        index: &Arc<MapIndex>,
        context: &TileSources,
        id: TileId,
        previous: &[Arc<Replacement>],
        donors: &[crate::native_wires::Coverage],
    ) -> Result<Self> {
        let mut files = Vec::new();
        let mut encoded = 0usize;
        for entry in context.landmark_entries(id)?.filter(|e| e.home == Some(id)||e.placed) {
            ensure!(
                files.len() < MAX_REPLACEMENTS,
                "all landmark offers exceed bounded map family"
            );
            ensure!(
                !files.iter().any(|e: &Named| e.name == entry.name),
                "duplicate Source landmark name/home"
            );
            let coupled = entry.home == Some(id)
                && coupled_neighbor(entry).is_some_and(|neighbor| {
                    donors.iter().any(|d| {
                        d.provenance().ticket.tile == neighbor
                            && d.world().source_ground
                            && Arc::ptr_eq(&d.world().index, index)
                    })
                });
            let input = if entry.tiles.as_slice() != [id] && !coupled && !entry.placed {
                Input::Refused("complete multi-tile landmark ownership pending".into())
            } else if let Some(old) = previous
                .iter()
                .find(|p| p.model.name.as_ref() == entry.name && p.model.owns(index))
            {
                Input::Ready(old.model.clone())
            } else if let Some((file, _)) = crate::landmark_roofs::custom_placement(
                &entry.name,
                &index.projection()?,
                index.reference(),
            )? {
                match source.read(file).await {
                    Ok(bytes) => {
                        encoded = encoded
                            .checked_add(bytes.capacity())
                            .context("landmark encoded input overflow")?;
                        ensure!(
                            encoded <= ENCODED_BYTES,
                            "aggregate landmark encoded input bound"
                        );
                        Input::Encoded(bytes)
                    }
                    Err(error) => Input::Refused(short(error)),
                }
            } else {
                if matches!(
                    entry.name.as_str(),
                    "manes"
                        | "obecni"
                        | "mostecka"
                        | "vit"
                        | "vysehrad"
                        | "emauzy"
                        | "rudolfinum"
                        | "muzeum"
                        | "ludmila"
                        | "okamura"
                        | "tancici"
                ) {
                    let file = entry
                        .file
                        .as_deref()
                        .context("actual survey file missing")?;
                    crate::validate_path(file)?;
                    match source.read(file).await {
                        Ok(bytes) => {
                            encoded = encoded
                                .checked_add(bytes.capacity())
                                .context("landmark encoded input overflow")?;
                            ensure!(
                                encoded <= ENCODED_BYTES,
                                "aggregate landmark encoded input bound"
                            );
                            Input::Encoded(bytes)
                        }
                        Err(error) => Input::Refused(short(error)),
                    }
                } else {
                    Input::Refused("actual multi-material survey producer pending".into())
                }
            };
            files.push(Named {
                name: entry.name.clone(),
                input,
            });
        }
        Ok(Self {
            files,
            neighbors: Vec::new(),
            alias: false,
        })
    }
    pub(crate) fn is_alias(&self) -> bool { self.alias }
    pub(crate) fn alias(model: Arc<Prepared>) -> Self {
        Self {
            files: vec![Named {
                name: model.name.to_string(),
                input: Input::Ready(model),
            }],
            neighbors: Vec::new(),
            alias: true,
        }
    }
    pub async fn fetch_neighbors(
        &mut self,
        source: &impl AssetSource,
        index: &Arc<MapIndex>,
        context: &TileSources,
        id: TileId,
        donors: &[crate::native_wires::Coverage],
    ) -> Result<()> {
        for entry in context
            .landmark_entries(id)?
            .filter(|e| !e.placed && e.home == Some(id) && e.tiles.len() > 1)
        {
            if !self
                .files
                .iter()
                .any(|n| n.name == entry.name && !matches!(n.input, Input::Refused(_)))
            {
                continue;
            }
            ensure!(
                coupled_neighbor(entry).is_some() && self.neighbors.is_empty(),
                "bounded genuine authored neighbor inputs"
            );
            let donor = donors
                .iter()
                .find(|d| Some(d.provenance().ticket.tile) == coupled_neighbor(entry))
                .context("multi-tile landmark actual donor missing")?;
            let identity = donor.provenance();
            let bytes =
                crate::tile_job::TileBytes::fetch(source, index, identity.ticket.tile).await?;
            ensure!(
                bytes.source_digest() == identity.source_digest,
                "multi-tile landmark current donor digest"
            );
            self.neighbors.push(NeighborInput {
                bytes: Box::new(bytes),
                ticket: identity.ticket,
                digest: identity.source_digest,
                world: Arc::downgrade(donor.world()),
            });
        }
        Ok(())
    }
    pub fn held_bytes(&self) -> usize {
        let neighbors = self
            .neighbors
            .iter()
            .map(|n| n.bytes.landmark_input_bytes().unwrap_or(usize::MAX))
            .fold(0usize, usize::saturating_add);
        (self.neighbors.capacity() * size_of::<NeighborInput>())
            .saturating_add(neighbors)
            .saturating_add(self.files.capacity() * size_of::<Named>())
            .saturating_add(
                self.files
                    .iter()
                    .map(|n| {
                        n.name.capacity()
                            + match &n.input {
                                Input::Encoded(b) => b.capacity(),
                                Input::Ready(p) => p.retained_bytes() + 2 * size_of::<usize>(),
                                Input::Refused(e) => e.capacity(),
                            }
                    })
                    .sum::<usize>(),
            )
    }
    /// Existing immutable decoded assets are transferred to the resulting
    /// World. Their escaping pins remain in the SAME worker total, but are not
    /// terrain/level decoder inputs or a new48MiB allowance.
    pub(crate) fn retained_model_bytes(&self) -> usize {
        self.files
            .iter()
            .map(|n| match &n.input {
                Input::Ready(p) => p.retained_bytes() + 2 * size_of::<usize>(),
                _ => 0,
            })
            .sum()
    }

    /// Finish GLB decoding before terrain construction on shared passage and
    /// landmark jobs. The encoded buffer stays charged through atlas decode.
    /// Only the ready model survives into the existing replacement path.
    pub(crate) fn decode_before_terrain(
        &mut self,
        index: &Arc<MapIndex>,
        context: &TileSources,
        id: TileId,
        remaining: usize,
        cancelled: &impl Fn() -> bool,
    ) -> Result<()> {
        // Match prepare(): the atlas child keeps the full original input
        // charge. Completed models occupy the parent worker's remaining
        // credit, just as when already attached to earlier replacements.
        let held = self.held_bytes();
        let mut budget = remaining;
        for i in 0..self.files.len() {
            let named = &self.files[i];
            let Input::Encoded(bytes) = &named.input else { continue };
            ensure!(!cancelled(), "landmark input cancelled");
            let entry = context.landmark_entries(id)?
                .find(|e| e.name == named.name)
                .context("landmark current manifest entry")?;
            let available = budget.checked_sub(held)
                .context("landmark cold input credit")?
                .min(crate::models::landmarks::PREPARATION_BYTES);
            let model = decode(index, entry, bytes, available, held, budget)
                .with_context(|| format!("landmark input {}", named.name))?;
            ensure!(model.owns(index), "landmark decoded map owner changed");
            budget = budget.checked_sub(model.retained_bytes() + 2 * size_of::<usize>())
                .context("landmark model worker credit")?;
            ensure!(held <= budget, "landmark input and model overlap");
            self.files[i].input = Input::Ready(model);
            ensure!(self.held_bytes() <= remaining, "landmark decoded input credit");
        }
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Explicit actual map/manifest/tile/source bytes and remaining caller-owned worker credit"
    )]
    pub fn prepare(
        self,
        index: &Arc<MapIndex>,
        context: &Arc<TileSources>,
        tile: &TileMetadata,
        raw: &[u8],
        metadata: &[u8],
        other_live: usize,
        budget: usize,
        coverage: &[crate::native_wires::Coverage],
    ) -> Outcome {
        let mut out = Outcome {
            attempted: true,
            ..Default::default()
        };
        let held = self.held_bytes();
        let mut neighbors = self.neighbors;
        let alias = self.alias;
        for named in self.files {
            if context.landmark_entries(TileId(tile.i,tile.j)).is_ok_and(|mut rows|rows.any(|e|e.name==named.name&&!e.applies(tile))){continue}
            let prepared = (|| -> Result<Arc<Replacement>> {
                let entry = context
                    .landmark_entries(TileId(tile.i, tile.j))?
                    .find(|e| e.name == named.name)
                    .context("landmark current manifest entry")?;
                let model = match named.input {
                    Input::Refused(ref error) => anyhow::bail!("{error}"),
                    Input::Ready(ref model) => model.clone(),
                    Input::Encoded(ref bytes) => {
                        let live = other_live
                            .checked_add(held)
                            .and_then(|n| n.checked_add(out.retained_bytes()))
                            .context("landmark cold live input overflow")?;
                        let available = budget
                            .checked_sub(live)
                            .context("landmark actual worker credit unavailable")?
                            .min(crate::models::landmarks::PREPARATION_BYTES);
                        decode(
                            index,
                            entry,
                            bytes,
                            available,
                            held,
                            budget
                                .checked_sub(other_live + out.retained_bytes())
                                .context("landmark atlas live owner credit")?,
                        )?
                    }
                };
                ensure!(model.owns(index), "landmark decoded map owner changed");
                let plan = metadata
                    .len()
                    .checked_mul(16)
                    .and_then(|n| n.checked_add(raw.len()))
                    .and_then(|n| {
                        n.checked_add(tile.ipr.as_ref().map_or(0, |p| p.triangles as usize) * 136)
                    })
                    .and_then(|n| n.checked_add(64 * 1024))
                    .and_then(|n| n.checked_add(footprint_preparation_bytes(entry).ok()?))
                    .context("landmark complete plan envelope overflow")?;
                ensure!(
                    plan <= crate::models::landmarks::PREPARATION_BYTES
                        && other_live
                            .checked_add(held)
                            .and_then(|n| n.checked_add(out.retained_bytes()))
                            .and_then(|n| n.checked_add(model.retained_bytes()))
                            .and_then(|n| n.checked_add(plan))
                            .is_some_and(|n| n <= budget),
                    "landmark plan actual remaining worker envelope"
                );
                let mut replacement =
                    Replacement::prepare(index, entry, tile, raw, metadata, model)?;
                if entry.tiles.len() > 1 && !alias && !entry.placed {
                    ensure!(
                        neighbors.len() == 1,
                        "complete multi-tile landmark donor preparation pending"
                    );
                    let neighbor = neighbors.remove(0);
                    // The decoded input stays charged in held. Replacement
                    // carries another Arc to that same allocation, or a new
                    // decode if the input was encoded. Keep both Arc handles
                    // and every replacement-specific buffer in the overlap.
                    let mut replacement_bytes = replacement.retained_bytes();
                    if let Input::Ready(original) = &named.input {
                        ensure!(Arc::ptr_eq(original, &replacement.model),
                            "landmark replacement changed decoded model owner");
                        replacement_bytes = replacement_bytes.checked_sub(original.retained_bytes())
                            .context("landmark shared model accounting")?;
                    }
                    let live = crate::streaming::checked_bytes([
                        other_live,
                        held,
                        out.retained_bytes(),
                        replacement_bytes,
                        64 * 1024,
                    ])?;
                    let available = budget
                        .checked_sub(live)
                        .context("landmark neighbor remaining worker")?;
                    replacement.neighbors.push(NeighborGrid::prepare(
                        *neighbor.bytes,
                        neighbor.ticket,
                        neighbor.digest,
                        neighbor.world,
                        index,
                        context,
                        replacement.model.clone(),
                        coverage,
                        available,
                    )?);
                }
                Ok(Arc::new(replacement))
            })();
            match prepared {
                Ok(p) if p.tile!=p.home&&!alias=>out.adjacent.push(p),
                Ok(p) => out.replacements.push(p),
                Err(e) => out.errors.push((named.name, short(e))),
            }
        }
        out
    }
}
