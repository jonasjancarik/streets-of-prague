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
}
#[derive(Default)]
pub struct Outcome {
    pub attempted: bool,
    pub replacements: Vec<Arc<Replacement>>,
    pub errors: Vec<(String, String)>,
}
impl Outcome {
    pub fn parents(&self) -> Vec<u32> {
        let mut out = self
            .replacements
            .iter()
            .flat_map(|p| p.parents.iter().copied())
            .collect::<Vec<_>>();
        out.sort_unstable();
        out.dedup();
        out
    }
    pub fn excludes(&self, parent: u32) -> bool {
        self.replacements.iter().any(|p| p.excludes(parent))
    }
    pub fn excludes_solid(&self, row: u32) -> bool {
        self.replacements
            .iter()
            .any(|p| p.solids.binary_search(&row).is_ok())
    }
    pub(crate) fn partial_solid_work(&self, tile: TileId, row: u32) -> usize {
        self.replacements
            .iter()
            .filter(|p| p.tile == tile && p.partial_solids.binary_search(&row).is_ok())
            .flat_map(|p| p.footprints.iter())
            .flat_map(|p| p.iter())
            .map(Vec::len)
            .sum()
    }
    pub(crate) fn excludes_solid_cell(&self, tile: TileId, row: u32, point: [f64; 2]) -> bool {
        self.replacements
            .iter()
            .filter(|p| p.tile == tile && p.partial_solids.binary_search(&row).is_ok())
            .any(|p| {
                p.footprints
                    .iter()
                    .any(|poly| in_polygon(poly, point[0], point[1]))
            })
    }
    pub fn excludes_house(&self, row: u32) -> bool {
        self.replacements
            .iter()
            .any(|p| p.houses.binary_search(&row).is_ok())
    }
    pub fn gpu_bytes(&self) -> usize {
        // The reused ordered mip helper owns one4B zero-flip uniform through
        // its submission. Keep this conservative cold overlap charged with the
        // page, independently of the exact retained renderer byte counters.
        self.replacements
            .iter()
            .map(|p| p.model.gpu_bytes() + 4)
            .sum()
    }
    pub fn retained_bytes(&self) -> usize {
        self.replacements.capacity() * size_of::<Arc<Replacement>>()
            + self.replacements.len() * PAGE_ALLOWANCE
            + self
                .replacements
                .iter()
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
    name: &str,
    bytes: &[u8],
    available: usize,
    held: usize,
    remaining: usize,
) -> Result<Arc<Prepared>> {
    #[cfg(any(feature = "landmark-assets", feature = "compat"))]
    {
        let mut model = Prepared::custom_with_budget(index, name, bytes, available)?;
        ensure!(
            model.preparation_bytes <= available,
            "landmark geometry actual worker envelope"
        );
        model.decode_atlas(held, remaining)?;
        Ok(Arc::new(model))
    }
    #[cfg(not(any(feature = "landmark-assets", feature = "compat")))]
    {
        let _ = (index, name, bytes, available, held, remaining);
        anyhow::bail!("landmark-assets codec feature is required")
    }
}
impl Inputs {
    pub fn without_ipr(self) -> Outcome {
        Outcome {
            attempted: true,
            replacements: Vec::new(),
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
        let mut files = Vec::new();
        let mut encoded = 0usize;
        for entry in context.landmark_entries(id)?.filter(|e| e.home == Some(id)) {
            ensure!(
                files.len() < MAX_REPLACEMENTS,
                "all landmark offers exceed bounded map family"
            );
            ensure!(
                !files.iter().any(|e: &Named| e.name == entry.name),
                "duplicate Source landmark name/home"
            );
            let input = if entry.tiles.as_slice() != [id] {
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
                Input::Refused("actual survey landmark producer pending".into())
            };
            files.push(Named {
                name: entry.name.clone(),
                input,
            });
        }
        Ok(Self { files })
    }
    pub fn held_bytes(&self) -> usize {
        self.files.capacity() * size_of::<Named>()
            + self
                .files
                .iter()
                .map(|n| {
                    n.name.capacity()
                        + match &n.input {
                            Input::Encoded(b) => b.capacity(),
                            Input::Ready(p) => p.retained_bytes() + 2 * size_of::<usize>(),
                            Input::Refused(e) => e.capacity(),
                        }
                })
                .sum::<usize>()
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Explicit actual map/manifest/tile/source bytes and remaining caller-owned worker credit"
    )]
    pub fn prepare(
        self,
        index: &Arc<MapIndex>,
        context: &TileSources,
        tile: &TileMetadata,
        raw: &[u8],
        metadata: &[u8],
        other_live: usize,
        budget: usize,
    ) -> Outcome {
        let mut out = Outcome {
            attempted: true,
            ..Default::default()
        };
        let held = self.held_bytes();
        for named in self.files {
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
                            &named.name,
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
                Ok(Arc::new(Replacement::prepare(
                    index, entry, tile, raw, metadata, model,
                )?))
            })();
            match prepared {
                Ok(p) => out.replacements.push(p),
                Err(e) => out.errors.push((named.name, short(e))),
            }
        }
        out
    }
}
