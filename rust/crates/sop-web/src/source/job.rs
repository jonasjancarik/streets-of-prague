//! One owned build/cook slot; no WebGame borrow across IO or cold work.
use super::*;
use sop_physics::Cooked;
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub(super) enum Key{TramCatalogue(super::tram_catalogue::CatalogueKey),Bus(crate::scheduled_bus::Key),Metro(crate::metro::Key),Page(Ticket),Roof(super::roofs::Key),WeatherGround(super::weather_grounds::Key),TrafficGround(super::grounds::Key),TrafficMetadata(super::grounds::Key),Footfall(super::footfall::Key),PoliceAir(super::police_air::AirKey),PolicePeople(super::police_people::PeopleKey)}
impl Key{pub fn tile(self)->Result<TileId>{Ok(match self{Self::Page(t)=>t.tile,Self::Roof(k)=>k.tile,Self::WeatherGround(k)=>k.tile,Self::TrafficGround(k)|Self::TrafficMetadata(k)=>k.tile,Self::Footfall(_)|Self::PoliceAir(_)|Self::PolicePeople(_)|Self::Metro(_)|Self::Bus(_)|Self::TramCatalogue(_)=>anyhow::bail!("map/air actor work is not a Cache tile")})}}

pub(super) enum Work {
    TramCatalogue(Box<super::tram_catalogue::CatalogueWork>),
    Bus(Box<crate::scheduled_bus::Work>),
    Metro(Box<crate::metro::Work>),
    PoliceAir(Box<super::police_air::AirWork>),
    PolicePeople(Box<super::police_people::PeopleWork>),
    Footfall,
    TrafficMetadata,
    TrafficGround,
    Roof,
    WeatherGround,
    Build {
        physics: bool,
        install: bool,
        /// The exact recipe the held permit paid for (State::job).
        recipe: WorkerBudget,
    },
    Cook {
        source: Arc<sop_world::physics_source::Prepared>,
        world_bytes: usize,
    },
}
#[allow(clippy::large_enum_variant, reason="One bounded owned worker result; embedding its PreparedTile avoids another allocation and preserves owner-before-credit drop order")]
pub(super) enum Finished {
    TramCatalogue(super::tram_catalogue::CatalogueReady),
    Bus(crate::scheduled_bus::Finished),
    Metro(crate::metro::Finished),
    PoliceAir(super::police_air::AirFinished),
    PolicePeople(super::police_people::PeopleFinished),
    Footfall(super::footfall::Payload),
    TrafficMetadata(crate::traffic::roads::Metadata),
    TrafficGround{world:Arc<sop_world::bounded::World>,input:[u8;32]},
    Roof{roof:sop_world::bounded::roof_projection::RoofProjection,input:[u8;32]},
    WeatherGround{projection:sop_world::bounded::weather_projection::WeatherProjection,input:[u8;32]},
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
impl Finished {
    /// Completed immutable output beside a borrowed Scene reservation. The
    /// sealed Build path cooked from this SAME page World; that World is paid
    /// once by `bytes`, not charged again through Cooked's Arc alias.
    pub(super) fn worker_live_bytes(&self)->Result<usize> {
        if let Self::TrafficGround{world,..}=self {
            return world.retained_bytes()?.checked_add(2*std::mem::size_of::<usize>()).and_then(|n|n.checked_add(std::mem::size_of::<SourceResult>())).context("completed support World live invoice");
        }
        let Self::Build {bytes,cooked,..}=self else {anyhow::bail!("Scene credit belongs only to a capturing page build");};
        let cooked=cooked.as_ref().map(|c|c.owned_bytes_without_world().map_err(|e|anyhow::anyhow!("completed cooked ownership: {e:?}"))).transpose()?.unwrap_or(0);
        bytes.checked_add(std::mem::size_of::<SourceResult>()).and_then(|n|n.checked_add(cooked)).context("completed capturing page live invoice")
    }
}
/// Bounded authenticated landmark IO inside the existing worker/cancellation scope.
struct LandmarkAssets<'a,F>{base:&'a crate::browser::FetchAssets,data:&'a Data,index:&'a MapIndex,sources:&'a TileSources,cancelled:&'a F}
impl<F:Fn()->bool> AssetSource for LandmarkAssets<'_,F>{
    async fn read(&self,path:&str)->Result<Vec<u8>>{
        ensure!(!(self.cancelled)(),"Source landmark IO cancelled");
        if path.starts_with("tiles/")||path=="index.json"{return self.data.read(path).await;}
        let projection=self.index.projection()?;
        let mut authored=false;
        for entry in self.sources.all_landmark_entries()?{
            authored|=sop_world::landmark_roofs::custom_placement(&entry.name,&projection,self.index.reference())?.is_some_and(|(file,_)|file==path);
        }
        let base=if authored{self.base}else{ensure!(sop_world::landmarks::authenticated_data_asset(self.sources,path)?,"Source landmark asset outside authenticated catalogue");&self.data.base};
        // Same16MiB aggregate encoded category enforced again by Inputs.
        let bytes=base.read_limited(path,self.data.signal.as_ref(),16*1024*1024,false).await?.context("required Source landmark absent")?;
        ensure!(!(self.cancelled)(),"Source landmark IO cancelled");Ok(bytes)
    }
    async fn read_optional(&self,path:&str)->Result<Option<Vec<u8>>>{
        ensure!(!(self.cancelled)(),"Source landmark IO cancelled");self.data.read_optional(path).await
    }
}
#[wasm_bindgen]
pub struct SourceJob {
    pub(super) ticket: Key,
    pub(super) index: Arc<MapIndex>,
    pub(super) sources: Arc<TileSources>,
    pub(super) scene: Weak<()>,
    pub(super) flag: Arc<AtomicBool>,
    pub(super) data: Data,
    pub(super) landmark_assets: crate::browser::FetchAssets,
    pub(super) materials: bool,
    pub(super) epoch: Option<u64>,
    pub(super) work: Work,
    // Source/context data drops before either of its prepaid ownership guards.
    pub(super) scope: Arc<TemporaryCpu>,
    pub(super) permit: crate::rapier::WorkerCredit,
}
#[wasm_bindgen]
pub struct SourceResult {
    pub(super) ticket: Key,
    pub(super) scene: Weak<()>,
    pub(super) build: bool,
    pub(super) epoch: Option<u64>,
    // The entire uncommitted packet/shape must drop BEFORE its loan, even if JS
    // frees a result without ever calling source_finish.
    pub(super) result: Result<Finished>,
    pub(super) scope: Arc<TemporaryCpu>,
    pub(super) permit: crate::rapier::WorkerCredit,
}
// The host-neutral real-data restoration case uses this stricter envelope;
// publication above still invoices the actual target-sized header exactly.
const _:()=assert!(std::mem::size_of::<SourceResult>()<=64*1024);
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
            landmark_assets,
            materials,
            epoch,
            work,
            scope,
            permit,
        } = self;
        let cancelled = || flag.load(Ordering::Acquire) || scene.strong_count() == 0;
        let build = matches!(&work, Work::Build { .. });
        let held = permit.bytes();
        let result = async {
            let actual_print=matches!(&work,Work::Metro(w) if matches!(&**w,crate::metro::Work::Print(_)));
            // These existing linear slot workers must return their typed ACK
            // even when cancelled before the first poll. No IO/allocation is
            // started by their cancelled arms; the surviving pool can retry.
            let bus_ack=matches!(&work,Work::Bus(w) if matches!(&**w,crate::scheduled_bus::Work::Caption(_)|crate::scheduled_bus::Work::Image(_)));
            ensure!(actual_print||bus_ack||!cancelled(), "Source job cancelled");
            match work {
                Work::TramCatalogue(work)=>Ok(Finished::TramCatalogue((*work).run(&data,&index,&cancelled).await?)),
                Work::Bus(work)=>Ok(Finished::Bus((*work).run(&data.base,data.signal.as_ref(),&index,held,&cancelled).await?)),
                Work::Metro(work)=>Ok(Finished::Metro((*work).run(&data.base,data.signal.as_ref(),&index,held,&cancelled).await?)),
                Work::PolicePeople(work)=>Ok(Finished::PolicePeople((*work).run().await?)),
                Work::PoliceAir(work)=>Ok(Finished::PoliceAir((*work).run().await?)),
                Work::Footfall=>Ok(Finished::Footfall(super::footfall::Payload::prepare(&data,&index,held,&cancelled).await?)),
                Work::TrafficMetadata=>{
                    ensure!(held==crate::traffic::roads::COLD_BYTES,"traffic metadata paid worker recipe");
                    let metadata=crate::traffic::roads::Metadata::prepare(&data,&index,ticket.tile()?,held,&cancelled).await?;
                    ensure!(!cancelled(),"traffic metadata cancelled");
                    Ok(Finished::TrafficMetadata(metadata))
                }
                Work::TrafficGround=>{
                    ensure!(held==TRAFFIC_GROUND_RECIPE.bytes(),"traffic support exact same-Cache worker recipe");
                    let mut bytes=TileBytes::fetch(&data,&index,ticket.tile()?).await?;
                    bytes.fetch_shell(&data,&index,sop_world::building_shell::Request::Requested).await;
                    ensure!(!cancelled(),"traffic donor cancelled");
                    // SAME paid SourceSupport worker; complete authored roofs
                    // need their genuine opaque parent replacement, never a GPU bank.
                    let assets=LandmarkAssets{base:&landmark_assets,data:&data,index:&index,sources:&sources,cancelled:&cancelled};
                    bytes.fetch_landmarks_with_neighbors(&assets,&assets,&index,&sources,&[],&[]).await?;
                    ensure!(!cancelled(),"traffic landmark donor cancelled");
                    let support=bytes.build_source_support_world(index,sources,cancelled)?;
                    let input=support.source_digest;
                    let world=support.world;
                    ensure!(world.retained_bytes()?<=held&&!cancelled(),"traffic donor retained credit/current request");
                    Ok(Finished::TrafficGround{world,input})
                }
                Work::WeatherGround=>{
                    ensure!(held==GROUND_RECIPE.bytes(),"weather projection exact shared worker recipe");
                    let mut bytes=TileBytes::fetch(&data,&index,ticket.tile()?).await?;
                    bytes.fetch_shell(&data,&index,sop_world::building_shell::Request::Requested).await;
                    ensure!(!cancelled(),"weather projection cancelled");
                    let tile=bytes.with_source_ground().with_worker_budget(GROUND_RECIPE)
                        .build_with_sources_and_coverage_and_bins_and_physics(index,Some(sources),&[],None,false,cancelled)?;
                    check_shell(&tile,&tile.world.index)?;
                    let input=tile.source_digest;
                    let world=Arc::clone(&tile.world);drop(tile);
                    let world=Arc::try_unwrap(world).map_err(|_|anyhow::anyhow!("weather donor unexpected retained World alias"))?;
                    let projection=world.into_weather_projection()?;
                    ensure!(projection.retained_bytes()?<=held&&!cancelled(),"weather projection retained/current cold owner");
                    Ok(Finished::WeatherGround{projection,input})
                }
                Work::Roof=>{
                    ensure!(held==GROUND_RECIPE.bytes(),"roof donor exact worker recipe");
                    let mut bytes=TileBytes::fetch(&data,&index,ticket.tile()?).await?;
                    bytes.fetch_shell(&data,&index,sop_world::building_shell::Request::Requested).await;
                    ensure!(!cancelled(),"roof donor cancelled");
                    let tile=bytes.with_source_ground().with_worker_budget(GROUND_RECIPE)
                        .build_with_sources_and_coverage_and_bins_and_physics(index,Some(sources),&[],None,false,cancelled)?;
                    check_shell(&tile,&tile.world.index)?;
                    let tail=held.checked_sub(tile.cpu_budget_bytes).context("roof packet exceeds worker credit")?;
                    let input=tile.source_digest;
                    // Destructure/drop ALL packet fields before retaining the
                    // World alone, then consume that World. No IR/chunks/model
                    // reference escapes into a roof-only resident.
                    let world=Arc::clone(&tile.world);
                    drop(tile);
                    let world=Arc::try_unwrap(world).map_err(|_|anyhow::anyhow!("roof donor unexpected retained World alias"))?;
                    let roof=world.into_roof_projection(tail)?;
                    ensure!(!cancelled(),"roof donor cancelled");
                    Ok(Finished::Roof{roof,input})
                }

                Work::Build { physics, install, recipe } => {
                    // Every World phase below is checked against `recipe`; the
                    // loan must be exactly that, never a different allowance.
                    ensure!(held == recipe.bytes(), "Source worker loan {held} differs from its recipe {recipe:?}");
                    let mut bytes = TileBytes::fetch(&data, &index, ticket.tile()?).await?;
                    if materials {
                        bytes
                            .fetch_shell(
                                &data,
                                &index,
                                sop_world::building_shell::Request::Requested,
                            )
                            .await;
                        // Source ground relief/sky view, reusing the shell's shapes.
                        bytes = bytes.with_ground_relief_request(sop_world::ground_relief::Request::Requested);
                        bytes.fetch_ground_relief(&data, &index).await;
                    }
                    ensure!(!cancelled(), "Source job cancelled");
                    let tile = bytes
                        .with_optional_overlay()
                        .with_source_ground()
                        .with_worker_budget(recipe)
                        .build_with_sources_and_coverage_and_bins_and_physics(
                            index,
                            Some(sources),
                            &[],
                            None,
                            physics,
                            cancelled,
                        )?;
                    check_required(&tile, &tile.world.index, materials, physics)?;
                    let cooked = if install {
                        // The collider cook overlaps the finished packet inside
                        // this SAME loan: check it against the loan actually
                        // held, not the larger maximum worker recipe.
                        let source = tile
                            .physics
                            .as_ref()
                            .map_err(|e| anyhow::anyhow!("Source physics IR: {e}"))?
                            .as_ref()
                            .context("requested Source physics IR absent")?;
                        let overlap = crate::rapier::cold_bytes(source, tile.cpu_budget_bytes)?;
                        ensure!(overlap <= held, "Source cook overlap {overlap} exceeds the held worker loan {held}");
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
