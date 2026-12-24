//! Kind0 Source standing content and bounded same-Scene rigid ownership.
//! No clock, source geometry duplication, birth-tile residency pin or mover.
use anyhow::{Context as _, Result, ensure};
use arrayvec::ArrayVec;
use sop_core::Camera;
use sop_render::{Renderer, furniture_benches::TileView};
use sop_world::{
    models::furniture_benches::PreparedBenches,
    native_benches::{Bench, Receipt},
    streaming::{Cache, Readiness, Resident, TemporaryCpu, Ticket, TileId},
    tile_job::PreparedTile,
};
use std::{mem::size_of, sync::Arc};

const ACTORS: usize = sop_world::native_benches::MAX_RIGID_ROWS;
const TILES: usize = 64;
#[cfg(feature="rapier-physics")]
const ROWS: usize = ACTORS + crate::native_physics::BASE_PROP_CAPACITY;

pub use sop_world::native_benches::LiveSource as Source;
struct Kept {
    source: Arc<Bench>,
    detached: bool,
    _charge: TemporaryCpu,
}
// Borrowed views end at publication. Keep the existing prepaid bounds and
// limit their combined scratch size on the Windows event thread.
type Poses<'a> = ArrayVec<sop_world::native_benches::RigidPose<'a>, ACTORS>;
type Views<'a> = ArrayVec<TileView<'a>, TILES>;
const _: () = assert!(size_of::<(
    Poses<'static>, Views<'static>, ArrayVec<Source<'static>, TILES>,
    ArrayVec<Arc<Bench>, ACTORS>, ArrayVec<Kept, ACTORS>,
)>() <= 34 * 1024);
#[derive(Default)]
pub struct State {
    epoch: u64,
    kept: Vec<Kept>,
    published: Vec<Ticket>,
    published_view: Option<(Camera, bool)>,
    _metadata: Option<TemporaryCpu>,
    pub error: Option<String>,
    transactions: u64,
    grid_revision: u64,
    fixing_revision: u64,
    #[cfg(feature="rapier-physics")]
    detached_rows: Option<[u32;ROWS]>,
    cold_bytes:usize,
    preparation_cpu:Option<usize>,
}
impl State {
    /// The caller has retired the real Scene, before opening a fresh held
    /// start. These admitted cells/actor loans cannot become preview owners.
    pub(super) fn retire_for_held_start(&mut self, next_epoch: u64) -> Result<()> {
        ensure!(next_epoch > self.epoch, "bench fresh retirement epoch");
        self.retire_grid(next_epoch)?;
        self.error = None;
        self.cold_bytes = 0;
        self.preparation_cpu = None;
        // Same Cache/model/frame bank: retained Vec capacity remains paid by
        // _metadata. Cumulative transaction history is not a new Scene owner.
        Ok(())
    }
    fn retire_grid(&mut self, epoch: u64) -> Result<()> {
        self.grid_revision = self.grid_revision.checked_add(1).context("bench retirement revision")?;
        self.fixing_revision = self.grid_revision;
        self.kept.clear();
        self.published.clear();
        self.published_view = None;
        self.epoch = epoch;
        #[cfg(feature = "rapier-physics")]
        { self.detached_rows = None; }
        Ok(())
    }

    // The host restores the simulation camera at the end of an interpolated
    // redraw. An intervening support transaction still shares the *drawn*
    // bin matrices. The renderer rechecks camera, aspect, owner and wear.
    #[cfg(feature = "rapier-physics")]
    pub(super) fn published_view(&self, epoch: u64) -> Option<(Camera, bool)> {
        self.published_view.filter(|_| self.epoch == epoch)
    }

    pub fn preparation_cpu_bytes(&self)->Option<usize>{self.preparation_cpu}
    fn reserve_cpu(&mut self,cache:&Cache<PreparedTile>,bytes:usize,message:&'static str)->Result<TemporaryCpu>{
        if let Some(permit)=cache.reserve_temporary_cpu(bytes){Ok(permit)}else{self.preparation_cpu=Some(bytes);anyhow::bail!(message)}
    }
    // Do not restart local samplers when an unrelated tile publishes.
    pub(super) fn published_fixings(&self, ticket: Ticket) -> Option<u64> {
        self.published.contains(&ticket).then_some(self.fixing_revision)
    }
    pub(super) fn grid_revision(&self) -> u64 { self.grid_revision }

    /// Called between the physical solve (including foot kicks) and the
    /// first subsequent grid consumer. A detached row stays out even if its
    /// birth tile has been replaced. No body motion is inferred here.
    #[cfg(feature="rapier-physics")]
    pub(super) fn read_fixings(&mut self,epoch:u64,scene:&crate::native_physics::Scene)->Result<()> {
        let detached=scene.detached_furniture_rows(epoch)
            .map_err(|e|anyhow::anyhow!("furniture fixing epoch: {e:?}"))?;
        self.publish_fixings(detached)
    }

    #[cfg(feature = "rapier-physics")]
    fn publish_fixings(&mut self, detached: impl IntoIterator<Item = u32>) -> Result<()> {
        let mut rows=[u32::MAX;ROWS];
        let mut n=0;
        for row in detached {
            *rows.get_mut(n).context("detached furniture exceeds physical roster")?=row;
            n+=1;
        }
        rows[..n].sort_unstable();
        let next=(n!=0).then_some(rows);
        if self.detached_rows!=next {
            self.grid_revision=self.grid_revision.checked_add(1).context("standing furniture revision")?;
            self.fixing_revision = self.grid_revision;
            self.detached_rows=next;
        }
        Ok(())
    }
    fn released(&self,row:u32)->bool {
        #[cfg(feature="rapier-physics")]
        { self.detached_rows.as_ref().is_some_and(|rows|rows.binary_search(&row).is_ok()) }
        #[cfg(not(feature="rapier-physics"))]
        { self.kept.iter().any(|k|k.source.row()==row && k.detached) }
    }
    /// The unlevelled grid query already chose its tile. Read its current
    /// receipt only, with the same detached-row witness as physical views.
    pub(super) fn crowd_cell(&self, cache: &Cache<PreparedTile>, id: TileId, x: f64, y: f64) -> u8 {
        let Some(ticket) = self.crowd_ticket(id) else { return 0; };
        self.ticket_cell(cache, ticket, x, y)
    }

    fn crowd_ticket(&self, id: TileId) -> Option<Ticket> {
        self.published.iter().copied().find(|t| t.tile == id)
    }

    /// The caller already borrowed this exact resident for the grid. A retired
    /// publication must never stamp furniture onto a replacement generation.
    pub(super) fn crowd_receipt<'a>(&self, row: &'a Resident<PreparedTile>) -> Option<&'a Receipt> {
        let receipt = row.payload.as_ref()?.benches.as_ref().ok()?.as_deref()?;
        (self.crowd_ticket(row.ticket.tile) == Some(row.ticket)).then_some(receipt)
    }

    pub(super) fn standing_cell(&self, receipt: &Receipt, x: f64, y: f64) -> u8 {
        receipt.standing_cell(0, x, y, 0, |row| self.released(row))
    }

    fn ticket_cell(&self, cache: &Cache<PreparedTile>, ticket: Ticket, x: f64, y: f64) -> u8 {
        let Some(receipt) = cache.resident(ticket.tile)
            .filter(|r| r.ticket == ticket)
            .and_then(|r| r.payload.as_ref())
            .and_then(|tile| tile.benches.as_ref().ok())
            .and_then(Option::as_ref) else { return 0; };
        self.standing_cell(receipt, x, y)
    }

    /// Only actual published Source owners contribute standing cells. The
    /// baseline, level, overlapping contributors and real cell semantics remain.
    pub fn overlay_cell(
        &self,
        cache: &Cache<PreparedTile>,
        base: u8,
        x: f64,
        y: f64,
        level: i32,
    ) -> u8 {
        if base != 0 || level != 0 {
            return base;
        }
        self.published.iter().find_map(|&ticket| {
            let cell = self.ticket_cell(cache,ticket,x,y);
            (cell != 0).then_some(cell)
        }).unwrap_or(base)
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"error":self.error,"kind":0,"same_prop_pool":ACTORS,"transactions":self.transactions,"cold_construction_bytes":self.cold_bytes,"preparation_cpu_bytes":self.preparation_cpu_bytes(),"published_tiles":self.published,"standing_foot_kick":false,"castor_foot_kick":true,"actor_cpu_bytes":self.kept.iter().map(|k|k._charge.bytes()).sum::<usize>(),"metadata_bytes":self._metadata.as_ref().map_or(0,TemporaryCpu::bytes),"actors":self.kept.iter().map(|k|serde_json::json!({"family":k.source.family(),"row":k.source.row(),"tile":k.source.ticket().tile,"digest":k.source.source_digest(),"detached":self.released(k.source.row())})).collect::<Vec<_>>()})
    }
    fn prepare_metadata(&mut self,cache:&Cache<PreparedTile>,renderer:&Renderer,model:&PreparedBenches)->Result<()>{
        if self._metadata.is_none() {
            // Includes both cold/retained actor vectors and every borrowed
            // bounded frame/admission list below, before any such allocation.
            let bytes = model.retained_bytes()
                + renderer.retained_furniture_bench_cpu_bytes()
                + size_of::<Self>()
                + 2 * ACTORS
                    * (size_of::<Kept>()
                        + size_of::<Arc<Bench>>()
                        + size_of::<sop_world::native_benches::RigidPose<'_>>())
                + 2 * TILES
                    * (size_of::<Ticket>() + size_of::<Source<'_>>() + size_of::<TileView<'_>>())
                + ACTORS * 128;
            self._metadata=Some(self.reserve_cpu(cache,bytes,"bench shared metadata budget")?);
            self.kept.try_reserve_exact(ACTORS)?;
            self.published.try_reserve_exact(TILES)?;
        }
        Ok(())
    }
    /// Picture-only Source standing rows before the first Scene exists. No
    /// rigid actors, source-cell publication, transactions or clock are created.
    pub fn preview(&mut self,cache:&Cache<PreparedTile>,renderer:&mut Renderer,model:&PreparedBenches,camera:Camera,aspect:f32,street:bool)->Result<()>{
        ensure!(self.kept.is_empty()&&self.published.is_empty(),"bench preview cannot replace admitted Source owners");
        ensure!(renderer.furniture_benches_ready(model),"bench preview model preparing");
        self.prepare_metadata(cache,renderer,model)?;
        let mut views=Views::new();
        for r in cache.residents().filter(|r|matches!(r.readiness,Readiness::Coarse|Readiness::Fine)){
            let Some(tile)=&r.payload else{continue;};
            if let Some(receipt)=tile.benches.as_ref().map_err(|e|anyhow::anyhow!("standing bench Source: {e}"))?{
                ensure!(views.len()<TILES&&receipt.owns(&tile.world,receipt.catalogue()),"complete preview bench Source/extent");
                views.push(TileView{ticket:r.ticket,receipt});
            }
        }
        // Renderer pins obey its existing retire_tile-before-payload retirement
        // protocol. Its current frame's own fixed storage is already prepaid.
        renderer.prepare_bench_frame(model,camera,aspect,street,1.,views.iter().copied(),&[])?.publish();
        self.error=None;self.preparation_cpu=None;
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One real frame and its Source, Scene and draw owners"
    )]
    pub fn update(
        &mut self,
        epoch: u64,
        cache: &Cache<PreparedTile>,
        physics: &mut crate::native_physics_main::State,
        renderer: &mut Renderer,
        model: &PreparedBenches,
        camera: Camera,
        aspect: f32,
        street: bool,
        walker:[f64;2],
    ) -> Result<()> {
        self.preparation_cpu=None;
        let result = self.advance(
            epoch, cache, physics, renderer, model, camera, aspect, street, walker,
        );
        if result.is_err() {
            // Bins have already published the FINAL camera and shared matrix
            // prefix. A refused cold transition must still refresh our current
            // admitted actors/standing publication against that exact prefix.
            // The original error/physics hold remains; no candidate is admitted.
            self.refresh_published_frame(
                epoch, cache, physics, renderer, model, camera, aspect, street,
            )
            .context("retained bench current-camera frame")?;
        }
        result
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Same final camera, current owners and existing shared matrix prefix"
    )]
    #[inline(never)]
    fn refresh_published_frame(
        &mut self,
        epoch: u64,
        cache: &Cache<PreparedTile>,
        physics: &crate::native_physics_main::State,
        renderer: &mut Renderer,
        model: &PreparedBenches,
        camera: Camera,
        aspect: f32,
        street: bool,
    ) -> Result<()> {
        if !renderer.furniture_benches_ready(model) {
            return Ok(());
        }
        ensure!(self.epoch == epoch, "retained bench current epoch");
        ensure!(
            self._metadata.is_some() || (self.kept.is_empty() && self.published.is_empty()),
            "retained bench frame metadata owner"
        );
        ensure!(self.kept.len() <= ACTORS && self.published.len() <= TILES,
            "retained bench frame capacity");
        let mut rigid = Poses::new();
        for kept in &self.kept {
            let (matrix, detached) = physics
                .bench_pose(epoch, &kept.source)?
                .context("retained bench current Scene authority")?;
            rigid.push(kept.source.pose(matrix, detached)?);
        }
        let mut views = Views::new();
        for &ticket in &self.published {
            // Normal tile retirement may have removed a standing page. Never
            // revive it from a stale receipt or replace it with a new ticket.
            let Some(tile) = cache
                .resident(ticket.tile)
                .filter(|r| {
                    r.ticket == ticket && matches!(r.readiness, Readiness::Coarse | Readiness::Fine)
                })
                .and_then(|r| r.payload.as_ref())
            else {
                continue;
            };
            let receipt = tile
                .benches
                .as_ref()
                .map_err(|e| anyhow::anyhow!("retained standing bench Source: {e}"))?
                .as_ref()
                .context("retained standing bench receipt")?;
            ensure!(
                receipt.owns(&tile.world, receipt.catalogue()),
                "retained standing bench current Source owner"
            );
            views.push(TileView { ticket, receipt });
        }
        renderer
            .prepare_bench_frame(model, camera, aspect, street, 1., views.iter().copied(), &rigid)?
            .publish();
        // This redraw superseded the old camera even though no new
        // bodies were admitted. A live retry must use this exact prefix.
        self.published_view = Some((camera, street));
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One real frame and its Source, Scene and draw owners"
    )]
    #[inline(never)]
    fn advance(
        &mut self,
        epoch: u64,
        cache: &Cache<PreparedTile>,
        physics: &mut crate::native_physics_main::State,
        renderer: &mut Renderer,
        model: &PreparedBenches,
        camera: Camera,
        aspect: f32,
        street: bool,
        walker:[f64;2],
    ) -> Result<()> {
        if self.epoch != epoch {
            self.retire_grid(epoch)?;
            // Unlike a held restart, this drops the metadata permit. Release
            // its vector storage even if the new renderer is still loading.
            self.kept = Vec::new();
            self.published = Vec::new();
            self._metadata = None;
            self.preparation_cpu=None;self.cold_bytes=0;
        }
        if !renderer.furniture_benches_ready(model) {
            return Ok(());
        }
        #[cfg(feature="rapier-physics")]
        if let Some(scene)=physics.police_scene() { self.read_fixings(epoch,scene)?; }
        self.prepare_metadata(cache,renderer,model)?;
        let mut sources = ArrayVec::<_, TILES>::new();
        for ticket in physics.bench_tickets() {
            ensure!(sources.len() < TILES, "bench actual installed source bound");
            let tile = cache
                .resident(ticket.tile)
                .filter(|r| r.ticket == ticket)
                .and_then(|r| r.payload.as_ref())
                .context("bench actual physics source resident absent")?;
            ensure!(
                physics.bench_source_current(ticket, tile),
                "bench actual physics source changed"
            );
            let receipt = tile
                .benches
                .as_ref()
                .map_err(|e| anyhow::anyhow!("bench Source preparation: {e}"))?
                .as_ref()
                .context("bench actual Source catalogue absent")?;
            ensure!(
                receipt.owns(&tile.world, receipt.catalogue()),
                "bench real World/catalogue owner"
            );
            sources.push(Source {
                ticket,
                receipt,
                world: &tile.world,
            });
        }
        let capacity = physics.bench_capacity().min(ACTORS);
        let interested = physics.bench_queries();
        let mut wanted = ArrayVec::<Arc<Bench>, ACTORS>::new();
        ensure!(self.kept.len() <= ACTORS, "retained bench actor capacity");
        for k in &mut self.kept {
            let pose = physics
                .bench_pose(epoch, &k.source)?
                .context("bench live Scene authority disappeared")?;
            if k.detached != pose.1 {
                #[cfg(not(feature="rapier-physics"))]
                {
                self.grid_revision = self.grid_revision.checked_add(1).context("bench grid revision")?;
                self.fixing_revision = self.grid_revision;
                }
                k.detached = pose.1;
            }
            if k.detached {
                wanted.push(k.source.clone());
            }
        }
        for source in &sources {
            for row in source.receipt.instances() {
                if wanted.iter().any(|b| b.row() == row.row) {
                    continue;
                }
                let old = self.kept.iter().find(|k| {
                    k.source.row() == row.row
                        && k.source.source_digest() == source.receipt.source_digest()
                });
                let centre = old.map_or_else(||row.centre(model), |k| k.source.centre());
                let kickable=row.family.castors() && (walker[0]-row.spot[0]).hypot(walker[1]-row.spot[1])<5.;
                if !kickable && !interested(centre) {
                    continue;
                }
                ensure!(
                    wanted.len() < capacity,
                    "street furniture needs more than {capacity} available physical slots"
                );
                let b = if let Some(old) = old {
                    old.source.clone()
                } else {
                    Bench::from_receipt(
                        source.receipt,
                        source.world,
                        source.ticket,
                        row.row,
                        model,
                    )?
                };
                wanted.push(b);
            }
        }
        let mut additions = ArrayVec::<_, ACTORS>::new();
        for b in &wanted {
            if self.kept.iter().any(|k| Arc::ptr_eq(&k.source, b)) {
                continue;
            }
            let charge=self.reserve_cpu(cache,b.retained_bytes()+size_of::<Kept>(),"bench independent actor/source CPU budget")?;
            additions.push(Kept {
                source: b.clone(),
                detached: false,
                _charge: charge,
            });
        }
        // Current pose belongs to the single Scene. A never-admitted row uses
        // exactly its authenticated authored pose through the adjacent commit.
        let mut rigid = Poses::new();
        for b in &wanted {
            let (m, detached) = physics
                .bench_pose(epoch, b)?
                .unwrap_or((b.model_matrix().to_cols_array_2d(), false));
            rigid.push(b.pose(m, detached)?);
        }
        let mut views = Views::new();
        for r in cache
            .residents()
            .filter(|r| matches!(r.readiness, Readiness::Coarse | Readiness::Fine))
        {
            let Some(tile) = &r.payload else { continue };
            let receipt = tile
                .benches
                .as_ref()
                .map_err(|e| anyhow::anyhow!("standing bench Source: {e}"))?;
            if let Some(receipt) = receipt {
                ensure!(
                    views.len() < TILES && receipt.owns(&tile.world, receipt.catalogue()),
                    "complete standing bench source/extent"
                );
                views.push(TileView {
                    ticket: r.ticket,
                    receipt,
                });
            }
        }
        let changed = physics.bench_transaction_needed(&sources, &wanted);
        self.cold_bytes=if changed{physics.bench_preparation_bytes(epoch,&sources,&wanted,model)?}else{0};
        let scratch=if changed{Some(self.reserve_cpu(cache,self.cold_bytes,"bench actual cold mesh/body shared CPU budget")?)}else{None};
        let frame =
            renderer.prepare_bench_frame(model, camera, aspect, street, 1., views.iter().copied(), &rigid)?;
        // All fallible GPU/source preparation precedes physics. No await/frame
        // or simulation step can intervene between these infallible publishes.
        let admitted = physics.publish_benches(
            epoch,
            &sources,
            &wanted,
            model,
            cache,
            scratch.as_ref(),
            || {
                frame.publish();
            },
        )?;
        if !admitted {
            anyhow::bail!("bench actual Scene/body preparation wait");
        }
        self.published_view = Some((camera, street));
        if !additions.is_empty() || self.kept.len() != wanted.len() {
            self.kept.retain(|k| wanted.iter().any(|b| Arc::ptr_eq(&k.source, b)));
            self.kept.extend(additions.drain(..));
        }
        let published = views.iter().map(|view| view.ticket);
        if !self.published.iter().copied().eq(published.clone()) {
            self.grid_revision = self.grid_revision.checked_add(1).context("bench publication revision")?;
            self.published.clear();
            self.published.extend(published);
        }
        if changed {
            self.transactions = self
                .transactions
                .checked_add(1)
                .context("bench transaction counter")?;
        }
        self.error = None;
        Ok(())
    }
}

#[test]
fn crowd_ticket_tracks_the_first_publication_and_its_generation() {
    let mut state = State::default();
    let tile = TileId(1, 2);
    let first = Ticket { tile, generation: 1 };
    let next = Ticket { tile, generation: 2 };
    assert_eq!(state.crowd_ticket(tile), None);
    state.published.extend([first, next]);
    assert_eq!(state.crowd_ticket(tile), Some(first));
    state.published.remove(0);
    assert_eq!(state.crowd_ticket(tile), Some(next));
    state.retire_for_held_start(1).unwrap();
    assert_eq!(state.crowd_ticket(tile), None);
}

#[cfg(all(test, feature = "rapier-physics"))]
#[test]
fn detached_rows_follow_reloaded_tickets_until_scene_retirement() {
    let mut state = State::default();
    let ticket = Ticket { tile: sop_world::streaming::TileId(1, 2), generation: 1 };
    state.published.push(ticket);
    state.publish_fixings([42, 7]).unwrap();
    let revision = state.grid_revision();
    assert!(state.released(42));
    assert!(!state.released(41));

    let replacement = Ticket { generation: 2, ..ticket };
    state.published[0] = replacement;
    state.publish_fixings([7, 42]).unwrap();
    assert_eq!(state.published_fixings(ticket), None);
    assert_eq!(state.published_fixings(replacement), Some(revision));
    assert!(state.released(42));

    state.retire_for_held_start(1).unwrap();
    assert!(!state.released(42));
    assert_eq!(state.published_fixings(replacement), None);
    state.published.push(replacement);
    assert!(state.published_fixings(replacement).unwrap() > revision);
}
