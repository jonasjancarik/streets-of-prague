//! One owned build/cook slot; no WebGame borrow across IO or cold work.
use super::*;
use sop_physics::Cooked;
pub(super) enum Work {
    Build {
        physics: bool,
        install: bool,
    },
    Cook {
        source: Arc<sop_world::physics_source::Prepared>,
        world_bytes: usize,
    },
}
pub(super) enum Finished {
    Build {
        tile: PreparedTile,
        bytes: usize,
        cooked: Option<Cooked>,
    },
    Cook {
        source: Arc<sop_world::physics_source::Prepared>,
        cooked: Cooked,
    },
}
#[wasm_bindgen]
pub struct SourceJob {
    pub(super) ticket: Ticket,
    pub(super) index: Arc<MapIndex>,
    pub(super) sources: Arc<TileSources>,
    pub(super) scene: Weak<()>,
    pub(super) flag: Arc<AtomicBool>,
    pub(super) data: Data,
    pub(super) materials: bool,
    pub(super) epoch: Option<u64>,
    pub(super) work: Work,
    // Source/context data drops before either of its prepaid ownership guards.
    pub(super) scope: Arc<TemporaryCpu>,
    pub(super) permit: TemporaryCpu,
}
#[wasm_bindgen]
pub struct SourceResult {
    pub(super) ticket: Ticket,
    pub(super) scene: Weak<()>,
    pub(super) build: bool,
    pub(super) epoch: Option<u64>,
    // The entire uncommitted packet/shape must drop BEFORE its loan, even if JS
    // frees a result without ever calling source_finish.
    pub(super) result: Result<Finished>,
    pub(super) scope: Arc<TemporaryCpu>,
    pub(super) permit: TemporaryCpu,
}
#[wasm_bindgen]
impl SourceJob {
    pub async fn run(self) -> SourceResult {
        let Self {
            ticket,
            index,
            sources,
            scene,
            flag,
            data,
            materials,
            epoch,
            work,
            scope,
            permit,
        } = self;
        let cancelled = || flag.load(Ordering::Acquire) || scene.strong_count() == 0;
        let build = matches!(&work, Work::Build { .. });
        let result = async {
            ensure!(!cancelled(), "Source job cancelled");
            match work {
                Work::Build { physics, install } => {
                    let mut bytes = TileBytes::fetch(&data, &index, ticket.tile).await?;
                    if materials {
                        bytes
                            .fetch_shell(
                                &data,
                                &index,
                                sop_world::building_shell::Request::Requested,
                            )
                            .await;
                    }
                    ensure!(!cancelled(), "Source job cancelled");
                    let tile = bytes
                        .with_source_ground()
                        .with_worker_budget(
                            sop_world::tile_job::physics_budget::WorkerBudget::Maximum,
                        )
                        .build_with_sources_and_coverage_and_bins_and_physics(
                            index,
                            Some(sources),
                            &[],
                            None,
                            physics,
                            cancelled,
                        )?;
                    if materials {
                        check_shell(&tile, &tile.world.index)?;
                    }
                    let cooked = if install {
                        Some(crate::rapier::cook(&tile, cancelled)?)
                    } else {
                        None
                    };
                    ensure!(!cancelled(), "Source job cancelled");
                    let bytes = tile
                        .cpu_budget_bytes
                        .checked_add(sop_render::Renderer::streamed_page_cpu_bytes(&tile)?)
                        .context("Source retained page accounting")?;
                    Ok(Finished::Build {
                        tile,
                        bytes,
                        cooked,
                    })
                }
                Work::Cook {
                    source,
                    world_bytes,
                } => {
                    let cooked = crate::rapier::cook_source(&source, world_bytes, cancelled)?;
                    ensure!(!cancelled(), "Source cook cancelled");
                    Ok(Finished::Cook { source, cooked })
                }
            }
        }
        .await;
        SourceResult {
            ticket,
            scene,
            build,
            epoch,
            result,
            scope,
            permit,
        }
    }
}
