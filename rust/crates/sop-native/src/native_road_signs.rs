//! One paid standing-sign page/selected-prop coordinator on the existing cache.
use anyhow::{Context, Result, ensure};
use arrayvec::ArrayVec;
#[cfg(feature = "rapier-physics")]
use sop_world::traffic_signs::post::Part;
use sop_world::{
    models::road_signs::{Image, Role},
    streaming::{Cache, Readiness, TemporaryCpu, TemporaryGpu, Ticket},
    tile_job::PreparedTile,
    traffic_signs::{Source, post::Post},
};
use std::{mem::size_of, sync::Arc};
const CAP: usize = sop_render::road_signs::ACTORS;
#[cfg(feature = "rapier-physics")]
const _: () = assert!(CAP == crate::native_physics::sign_posts::CAPACITY);
const PAGES: usize = 51;
const COLD: usize = 128 * 1024 * 1024;
const FRAME_GPU: usize = 3 * sop_render::road_signs::MODEL_UPLOAD_BYTES + 16;
struct PageCredit {
    ticket: Ticket,
    _cpu: TemporaryCpu,
}
#[cfg(feature = "rapier-physics")]
struct Kept {
    post: Arc<Post>,
    _cpu: TemporaryCpu,
}
#[derive(Default)]
pub struct State {
    epoch: u64,
    metadata: Option<TemporaryCpu>,
    gpu: Option<TemporaryGpu>,
    pages: Vec<PageCredit>,
    #[cfg(feature = "rapier-physics")]
    kept: Vec<Kept>,
    pub error: Option<String>,
    pub waiting: bool,
    detail_budget_wait: Option<&'static str>,
    uploads: u64,
    props_ready: bool,
    overlap_ready: bool,
}
fn mip(w: u32, h: u32) -> usize {
    (0..32 - w.max(h).leading_zeros())
        .map(|l| ((w >> l).max(1) as usize) * ((h >> l).max(1) as usize) * 4)
        .sum()
}
fn art_bound(source: &Source, role: Role, ids: &[u32]) -> Result<usize> {
    Ok(source
        .art()
        .image_bound(role, ids)?
        .map_or(0, |(w, h, _)| mip(w, h)))
}
fn image(source: &Source, role: Role, ids: &[u32], available: usize) -> Result<Option<Image>> {
    source.art().image(role, ids, available, &|| false)
}
fn standing_page(readiness: Readiness) -> bool {
    matches!(readiness, Readiness::Coarse | Readiness::Fine)
}
impl State {
    /// Only after real Scene retirement. Keep the old epoch so the ordinary
    /// next update still cancels its unused actor quote and resets occupancy.
    pub(super) fn retire_for_held_start(&mut self, next_epoch: u64) -> Result<()> {
        ensure!(next_epoch > self.epoch, "sign fresh retirement epoch");
        #[cfg(feature = "rapier-physics")]
        self.kept.clear();
        self.props_ready = false;
        self.error = None;
        self.waiting = false;
        self.detail_budget_wait = None;
        // Page/GPU/metadata and submitted Queue loans keep their real owners.
        Ok(())
    }
    pub(super) fn signal_delta(&self,epoch:u64,physics:&crate::native_physics_main::State,id:u32)->Result<Option<[[f64;4];4]>> {
        #[cfg(feature="rapier-physics")]
        if self.epoch==epoch && let Some(k)=self.kept.iter().find(|k|k.post.signal_id()==Some(id)) {
            return physics.signal_delta(epoch,&k.post);
        }
        #[cfg(not(feature="rapier-physics"))]
        let _=(epoch,physics,id);
        Ok(None)
    }
    pub(super) fn stop_pose(&self,epoch:u64,physics:&crate::native_physics_main::State,key:u32)->Result<Option<crate::native_stop_bank::Mount>> {
        #[cfg(feature="rapier-physics")]
        if self.epoch==epoch && let Some(k)=self.kept.iter().find(|k|k.post.key().part==Part::Stop(key)){
            return Ok(physics.sign_post_state(epoch,&k.post)?
                .map(|(down,delta,_)|crate::native_stop_bank::Mount{root:k.post.root(),delta:down.then_some(delta)}));
        }
        #[cfg(not(feature="rapier-physics"))]
        let _=(epoch,physics,key);
        Ok(None)
    }
    pub fn props_ready(&self) -> bool { self.props_ready }
    fn cpu(cache: &Cache<PreparedTile>, bytes: usize) -> Result<TemporaryCpu> {
        cache
            .reserve_temporary_cpu(bytes)
            .context("traffic signs actual shared CPU prepayment")
    }
    fn gpu(cache: &Cache<PreparedTile>, bytes: usize) -> Result<TemporaryGpu> {
        cache
            .reserve_temporary_gpu(bytes)
            .context("traffic signs current/candidate/Queue shared GPU prepayment")
    }
    fn retained_bytes(gpu_bytes: u64) -> Result<usize> {
        usize::try_from(gpu_bytes)?.checked_add(2 * sop_render::road_signs::MODEL_UPLOAD_BYTES)
            .context("sign uniform Queue bound")
    }
    fn split_retired(&mut self, current: u64) -> Result<TemporaryGpu> {
        let owner = self.gpu.as_mut().context("missing standing sign GPU loan")?;
        let retired = owner.bytes().checked_sub(Self::retained_bytes(current)?)
            .context("standing sign retired beyond resident GPU credit")?;
        owner.split_owned(retired)
    }
    // A shrinking prepare_transfer refunds bytes immediately. Merge the
    // prepaid resources first, then split off everything no longer resident
    // without refunding either an old draw or its replacement upload.
    fn sign_retirement(
        &mut self,
        candidate: &mut TemporaryGpu,
        upload: &mut TemporaryGpu,
        current: u64,
    ) -> Result<TemporaryGpu> {
        let owner = self.gpu.as_mut().context("missing sign resource owner")?;
        for loan in [candidate, upload] {
            let total = owner.bytes().checked_add(loan.bytes()).context("sign overlap overflow")?;
            owner.prepare_transfer(loan, total)?.publish();
        }
        self.split_retired(current)
    }
    fn finish_gpu(
        &mut self,
        cache: &Cache<PreparedTile>,
        candidate: &mut TemporaryGpu,
        renderer: &sop_render::Renderer,
    ) -> Result<()> {
        let retained = Self::retained_bytes(renderer.road_signs_gpu_bytes())?;
        if self.gpu.is_none() {
            self.gpu = Some(Self::gpu(cache, 0)?);
        }
        self.gpu
            .as_mut()
            .unwrap()
            .prepare_transfer(candidate, retained)?
            .publish();
        Ok(())
    }
    pub fn status(
        &self,
        cache: &Cache<PreparedTile>,
        renderer: Option<&sop_render::Renderer>,
    ) -> serde_json::Value {
        serde_json::json!({"waiting":self.waiting,"props_ready":self.props_ready,"overlap_ready":self.overlap_ready,"detail_budget_wait":self.detail_budget_wait,"error":self.error,"uploads":self.uploads,"cpu_bytes":self.metadata.as_ref().map_or(0,TemporaryCpu::bytes)+self.pages.iter().map(|p|p._cpu.bytes()).sum::<usize>(),"gpu_bytes":self.gpu.as_ref().map_or(0,TemporaryGpu::bytes),"renderer":renderer.and_then(|r|r.road_signs_status()),"tiles":cache.residents().filter_map(|r|r.payload.as_ref().map(|p|serde_json::json!({"ticket":r.ticket,"requested":p.world.traffic_signs_requested,"ready":p.world.traffic_signs.get().is_some(),"error":p.world.traffic_signs_error.get(),"source":p.world.traffic_signs.get().map(|s|s.counts)}))).collect::<Vec<_>>()})
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Same page/cache/Scene and renderer transaction with explicit Source epoch and view"
    )]
    pub fn update(
        &mut self,
        epoch: u64,
        cache: &Cache<PreparedTile>,
        renderer: &mut sop_render::Renderer,
        runtime: &tokio::runtime::Runtime,
        physics: &mut crate::native_physics_main::State,
        walker: Option<[f64; 2]>,
        street: bool,
        preview: bool,
        stops: Option<crate::native_stop_bank::StopPosts<'_>>,
        signals: Option<&crate::native_signal_placement::State>,
        actor_gpu: &mut impl FnMut(usize, Option<usize>)->Option<TemporaryGpu>,
    ) -> Result<bool> {
        #[cfg(not(feature="rapier-physics"))]
        let _=(stops,signals);
        if preview {
            ensure!(!physics.has_scene(),"standing sign preview cannot replace a live Scene");
            #[cfg(feature="rapier-physics")] ensure!(self.kept.is_empty(),"standing sign preview retains actual physical owners");
        }
        self.props_ready = false;
        self.overlap_ready = true;
        self.waiting = true;
        self.detail_budget_wait = None;
        if self.epoch != epoch {
            // Cancel only this owner's unused prior-Scene reservation.
            drop(actor_gpu(0, Some(0)));
            #[cfg(feature = "rapier-physics")]
            self.kept.clear();
            // Same Cache keeps its current GPU/metadata credit across semantic resets.
            // Only the Source post state restarts; GPU recovery keeps the epoch.
            for resident in cache.residents() {
                if let Some(tile) = &resident.payload
                    && let Some(signs) = tile.world.traffic_signs.get()
                {
                    signs.occupancy.reset_scene();
                }
            }
            self.epoch = epoch;
        }
        if self.metadata.is_none() {
            let bytes = sop_render::road_signs::CPU_BYTES
                + PAGES * 2 * size_of::<PageCredit>()
                + CAP
                    * (4 * size_of::<Arc<Post>>()
                        + 4 * size_of::<sop_render::road_signs::PostPose>()
                        + 256)
                + 32 * 1024;
            self.metadata = Some(Self::cpu(cache, bytes)?);
            self.pages.try_reserve_exact(PAGES)?;
            #[cfg(feature = "rapier-physics")]
            self.kept.try_reserve_exact(CAP)?;
        }
        if renderer.road_signs_status().is_none() {
            let _cold = Self::cpu(cache, 2 * 1024 * 1024)?;
            let Some(mut candidate) = actor_gpu(FRAME_GPU, None) else {return Ok(false);};
            runtime.block_on(renderer.prepare_road_signs())?;
            self.finish_gpu(cache, &mut candidate, renderer)?;
        }
        // A held menu has retired the real Scene and its selected Post owners.
        // Publish the matching empty actor roster before its standing pages;
        // their ordinary pose guard must never see the preceding Scene's draws.
        // The current GPU loan remains charged, including submitted Queue use.
        if preview && !renderer.road_signs_actors_current(&[]) {
            runtime.block_on(renderer.prepare_road_sign_actors(&[]))?.publish();
        }
        let mut live = ArrayVec::<Ticket, PAGES>::new();
        for resident in cache.residents() {
            if let Some(tile) = &resident.payload
                && tile.world.traffic_signs_requested
                && resident.gpu_requested()
                && standing_page(resident.readiness)
            {
                live.try_push(resident.ticket).ok().context("sign exact current Source page envelope")?;
            }
        }
        let old_gpu = renderer.road_signs_gpu_bytes();
        renderer.retire_road_sign_pages(&live);
        self.pages.retain(|p| live.contains(&p.ticket));
        let current = renderer.road_signs_gpu_bytes();
        if current < old_gpu {
            // Shared atlases still held by another page or actor remain in
            // current. Only the exact difference can follow the old draws.
            if let Some(cpu) = cache.reserve_temporary_cpu(crate::streaming::RENDER_RETIRE_CPU_BYTES) {
                let retired = self.split_retired(current)?;
                crate::streaming::retire_after_submission(renderer, retired, cpu);
            } else {
                runtime.block_on(renderer.wait_source_preparation())?;
                let mut candidate = Self::gpu(cache, 0)?;
                self.finish_gpu(cache, &mut candidate, renderer)?;
            }
        }
        // CPU-only constructor/support pages are not standing GPU pages. Their
        // actual Scene tickets still contribute selected physical posts below.
        #[cfg(feature = "rapier-physics")]
        if !preview && physics.sign_posts_requested() {
            self.props_ready = physics.post_sources_initialized(epoch)?
                && self.update_props(epoch, cache, renderer, runtime, physics, walker, street, stops, signals, actor_gpu)?;
        }
        #[cfg(feature = "rapier-physics")]
        if !preview && !physics.sign_posts_requested() { self.props_ready = true; }
        #[cfg(not(feature = "rapier-physics"))]
        { self.props_ready = !preview; }
        // Optional standing art must not refill space ahead of the selected
        // physical transaction that is holding the sole next solve.
        if (!self.props_ready && !preview) || !self.overlap_ready {return Ok(false);}
        for &ticket in &live {
            let tile = cache
                .resident(ticket.tile)
                .filter(|r| r.ticket == ticket)
                .and_then(|r| r.payload.as_ref())
                .context("sign current Source page retired")?;
            if let Some(error) = tile.world.traffic_signs_error.get() {
                anyhow::bail!("required Source signs: {error}");
            }
            let p = tile
                .world
                .traffic_signs
                .get()
                .context("requested Source sign page not prepared")?;
            if renderer.road_signs_current(ticket, p) {
                continue;
            }
            let source = p.source().context("sign source map retired")?;
            let need_base = !renderer.road_sign_art_current(p.source_digest, &[]);
            let need_dir = !p.direction_ids().is_empty()
                && !renderer.road_sign_art_current(p.source_digest, p.direction_ids());
            let geometry = p
                .counts
                .vertices
                .checked_mul(size_of::<sop_world::Vertex>())
                .context("sign picture bound")?;
            let tables = [p.traffic(), p.directions()]
                .into_iter()
                .flatten()
                .map(|m| m.ranges().len() * size_of::<std::ops::Range<u32>>())
                .sum::<usize>()
                + 2 * CAP * 4
                + p.direction_ids().len() * 4
                + 512;
            // No decoder, mip chain or upload scratch for an existing atlas.
            let art_scratch = if need_base || need_dir { 3 * 32 * 1024 * 1024 } else { 0 };
            let cold = geometry
                .checked_add(art_scratch + tables * 2 + 1024 * 1024)
                .context("sign cold page bytes")?;
            ensure!(cold <= COLD, "sign existing bounded upload phase");
            // This standing picture is optional once the physical posts are
            // ready. Retain the accepted picture and retry before decoding or
            // allocating anything when the shared cache cannot fund detail.
            let Some(_cold) = cache.reserve_temporary_cpu(cold) else {
                self.detail_budget_wait = Some("standing page cold CPU");
                return Ok(false);
            };
            let Some(page_credit) = cache.reserve_temporary_cpu(tables) else {
                self.detail_budget_wait = Some("standing page retained CPU");
                return Ok(false);
            };
            let atlas = (if need_base {
                art_bound(&source, Role::Base, &[])? + art_bound(&source, Role::Emissive, &[])?.max(4)
            } else {
                0
            }) + (if need_dir {
                art_bound(&source, Role::Direction, p.direction_ids())? + 4
            } else {
                0
            });
            let Some(mut candidate) = cache.reserve_temporary_gpu(2 * (atlas + geometry)) else {
                self.detail_budget_wait = Some("standing page current/candidate/Queue GPU");
                return Ok(false);
            };
            let base = if need_base {
                image(&source, Role::Base, &[], cold)?
            } else {
                None
            };
            let emissive = if need_base {
                image(
                    &source,
                    Role::Emissive,
                    &[],
                    cold - base.as_ref().map_or(0, Image::retained_bytes),
                )?
            } else {
                None
            };
            let direction = if need_dir {
                image(
                    &source,
                    Role::Direction,
                    p.direction_ids(),
                    cold - base.as_ref().map_or(0, Image::retained_bytes)
                        - emissive.as_ref().map_or(0, Image::retained_bytes),
                )?
            } else {
                None
            };
            let _upload = crate::native_cpu_phase("sign_page_upload");
            // Split the already prepaid second copy. Upload new textures on
            // this same queue before drawing. Both generations stay charged
            // until the ACK, including art that fails publication.
            let overlap = if let Some(cpu) = cache.reserve_temporary_cpu(crate::streaming::RENDER_RETIRE_CPU_BYTES) {
                Some((cpu, candidate.split_owned(atlas + geometry)?))
            } else { None };
            let result = runtime.block_on(renderer.prepare_road_sign_page(
                ticket, p, base.as_ref(), emissive.as_ref(), direction.as_ref(),
                overlap.as_ref().map(|(_, loan)| loan),
            )).and_then(|page| renderer.install_road_sign_page(page));
            if let Some((cpu, mut upload)) = overlap {
                let retired = self.sign_retirement(
                    &mut candidate, &mut upload, renderer.road_signs_gpu_bytes(),
                )?;
                crate::streaming::retire_after_submission(renderer, retired, cpu);
            } else if result.is_ok() {
                self.finish_gpu(cache, &mut candidate, renderer)?;
            }
            result?;
            #[cfg(feature = "rapier-physics")]
            if self.props_ready { self.update_poses(epoch, renderer, physics, street)?; }
            self.pages.push(PageCredit {
                ticket,
                _cpu: page_credit,
            });
            self.uploads += 1;
            self.waiting = true;
            return Ok(false);
        }
        if !self.props_ready && !preview {
            self.waiting = true;
            return Ok(false);
        }
        #[cfg(not(feature = "rapier-physics"))]
        let _ = (physics, walker);
        #[cfg(feature = "rapier-physics")]
        if preview || !physics.sign_posts_requested() {
            renderer.update_road_sign_poses(street, &[])?;
        }
        #[cfg(not(feature = "rapier-physics"))]
        renderer.update_road_sign_poses(street, &[])?;
        self.waiting = false;
        self.error = None;
        Ok(true)
    }
    #[cfg(feature = "rapier-physics")]
    #[allow(
        clippy::too_many_arguments,
        reason = "Borrowed existing Scene, cache and selected same-body draw transaction"
    )]
    fn update_props(
        &mut self,
        epoch: u64,
        cache: &Cache<PreparedTile>,
        renderer: &mut sop_render::Renderer,
        runtime: &tokio::runtime::Runtime,
        physics: &mut crate::native_physics_main::State,
        walker: Option<[f64; 2]>,
        street: bool,
        stops: Option<crate::native_stop_bank::StopPosts<'_>>,
        signals: Option<&crate::native_signal_placement::State>,
        actor_gpu: &mut impl FnMut(usize, Option<usize>)->Option<TemporaryGpu>,
    ) -> Result<bool> {
        use crate::native_physics::sign_posts::LiveSource;
        if !physics.post_sources_initialized(epoch)? { return Ok(true); }
        physics.plan_lamp_post_sources(epoch)?;
        let query = physics.sign_queries();
        if signals.is_some_and(|s|s.unresolved_contact(query)) {return Ok(false);}
        let interested = |p| query(p,true);
        ensure!(self.kept.len() <= CAP, "retained sign actor capacity");
        let mut wanted = ArrayVec::<Arc<Post>, CAP>::new();
        let mut additions = ArrayVec::<Kept, CAP>::new();
        for k in &self.kept {
            let state = physics
                .sign_post_state(epoch, &k.post)?
                .context("sign retained same body authority absent")?;
            if let Some(id) = k.post.signal_id() {
                let [x,_,z]=k.post.root();
                let live=signals.is_none_or(|s|s.owns_pole([x,-z],id));
                if (state.0 && (live || !state.2))
                    || (live && query([x,0.,z],false))
                    || !physics.can_retire_sign_post(epoch,&k.post,walker)? {
                    wanted.push(k.post.clone());
                }
            } else if k.post.is_stop() {
                let [x,_,z]=k.post.root();
                // StopSign.lift retires a hidden sign. Preserve live contacts
                // until the same swept-body retirement check permits release.
                if (state.0 && (stops.is_none_or(|s|s.platforms.shown([x,-z])) || !state.2))
                    || (!state.0 && query([x,0.,z],false))
                    || !physics.can_retire_sign_post(epoch,&k.post,walker)? {
                    wanted.push(k.post.clone());
                }
            } else if state.0
                || k.post
                    .legs()
                    .iter()
                    .any(|p| interested(*p))
                || !physics.can_retire_sign_post(epoch, &k.post, walker)?
            {
                wanted.push(k.post.clone());
            }
        }
        let mut source_vertices=0;
        for ticket in physics.bench_tickets() {
            let tile = cache
                .resident(ticket.tile)
                .filter(|r| r.ticket == ticket)
                .and_then(|r| r.payload.as_ref())
                .context("sign installed actual World retired")?;
            let Some(p) = tile.world.traffic_signs.get() else {
                continue;
            };
            // The same CPU World is authoritative even when its render page
            // is not resident. Selected detached geometry has its own art/mesh
            // transaction; it never relies on a far standing-page upload.
            let parts = p
                .worker()
                .groups
                .iter()
                .enumerate()
                .map(|(i, _)| Part::Knock(i as u32))
                .chain(
                    p.worker()
                        .directions
                        .bodies
                        .iter()
                        .enumerate()
                        .filter(|(_, b)| b.gantry.is_some())
                        .map(|(i, _)| Part::FixedGantry(i as u32)),
                );
            for part in parts {
                let old = wanted
                    .iter()
                    .position(|k| k.key().ticket.tile == ticket.tile && k.key().part == part);
                let (legs, n, vertices) = Post::selected_geometry(p, part)?;
                source_vertices=source_vertices.max(vertices);
                if old.is_none() && !legs[..n].iter().any(|v| interested(*v)) {
                    continue;
                }
                if old
                    .is_some_and(|i| wanted[i].key().ticket == ticket && wanted[i].owns_receipt(p))
                {
                    continue;
                }
                ensure!(
                    old.is_some() || wanted.len() < physics.sign_post_capacity(),
                    "complete Source sign/gantry union exceeds the paid sign body pool"
                );
                let charge =
                    Self::cpu(cache, Post::reservation_bytes(p, part)? + size_of::<Kept>())?;
                let post = Post::prepare(
                    ticket,
                    &tile.world,
                    p,
                    tile.source_digest,
                    part,
                    charge.bytes() - size_of::<Kept>(),
                )?;
                if let Some(i) = old {
                    ensure!(
                        wanted[i].same_actor(&post),
                        "sign current replacement differs from retained authority"
                    );
                    wanted[i] = post.clone();
                } else {
                    wanted.push(post.clone());
                }
                additions.try_push(Kept { post, _cpu: charge }).ok().context("sign replacement capacity")?;
            }
        }
        if let Some(stops)=stops {
            stops.platforms.visit(|key,[x,y],angle| {
                let previous=wanted.iter().position(|p|p.key().part==Part::Stop(key));
                if previous.is_none() && !query([x,0.,-y],false) {return Ok(());}
                for ticket in physics.bench_tickets(){
                    let tile=cache.resident(ticket.tile).filter(|r|r.ticket==ticket)
                        .and_then(|r|r.payload.as_ref()).context("stop post installed World retired")?;
                    let b=tile.world.bounds;
                    if x<b[0] || y<b[1] || x>=b[2] || y>=b[3] {continue;}
                    if let Some(i)=previous {
                        let old=&wanted[i];
                        if (old.key().ticket==ticket && old.owns_world(&tile.world))
                            || physics.sign_post_state(epoch,old)?.is_some_and(|s|s.0) {
                            return Ok(());
                        }
                    }
                    ensure!(previous.is_some()||wanted.len()<physics.sign_post_capacity(),
                        "stop and road sign union exceeds funded body capacity");
                    let charge=Self::cpu(cache,Post::stop_reservation_bytes()+size_of::<Kept>())?;
                    let post=Post::prepare_stop(ticket,&tile.world,tile.source_digest,stops.bank,
                        stops.template,key,[x,y],angle,charge.bytes()-size_of::<Kept>())?;
                    if let Some(i)=previous {
                        ensure!(wanted[i].same_actor(&post),"stop post replacement changed live placement");
                        wanted[i]=post.clone();
                    } else {wanted.push(post.clone());}
                    additions.try_push(Kept { post, _cpu: charge }).ok().context("stop replacement capacity")?;
                    break;
                }
                Ok(())
            })?;
        }
        if let Some(signals)=signals {
            let (source,poles)=signals.signal_posts();
            for pole in poles {
                let [x,y]=pole.point;
                if !query([x,0.,-y],false) { continue; }
                let previous=wanted.iter().position(|p|p.signal_id()==Some(pole.id));
                for ticket in physics.bench_tickets() {
                    let tile=cache.resident(ticket.tile).filter(|r|r.ticket==ticket)
                        .and_then(|r|r.payload.as_ref()).context("signal installed World retired")?;
                    let b=tile.world.bounds;
                    if x<b[0] || y<b[1] || x>=b[2] || y>=b[3] {continue;}
                    if let Some(i)=previous {
                        let old=&wanted[i];
                        if (old.key().ticket==ticket && old.owns_world(&tile.world))
                            || physics.sign_post_state(epoch,old)?.is_some_and(|s|s.0) { break; }
                    }
                    ensure!(previous.is_some() || wanted.len()<physics.sign_post_capacity(),
                        "signal, stop and road sign union exceeds funded body capacity");
                    let charge=Self::cpu(cache,Post::signal_reservation_bytes()+size_of::<Kept>())?;
                    let post=Post::prepare_signal(ticket,&tile.world,tile.source_digest,source,
                        pole,charge.bytes()-size_of::<Kept>())?;
                    if let Some(i)=previous {
                        ensure!(wanted[i].same_actor(&post),"signal pole replacement changed placement");
                        wanted[i]=post.clone();
                    } else {wanted.push(post.clone());}
                    additions.try_push(Kept { post, _cpu: charge }).ok().context("signal replacement capacity")?;
                    break;
                }
            }
        }
        // Signal and stop meshes remain in their own GPU banks.
        // Stop cases already own their meshes in the StopSign bank.
        let mut road = ArrayVec::<Arc<Post>, CAP>::new();
        road.extend(wanted.iter().filter(|p|!p.is_stop() && p.signal_id().is_none()).cloned());
        ensure!(
            wanted.len() <= physics.sign_post_capacity(),
            "complete sign Source retained/selected union exceeds the paid sign body pool"
        );
        // Prepay the genuine configured pool, including larger unselected Source
        // groups already encountered by this same scan, before any
        // optional page/detail uploads. Current actors keep their own retained loan.
        let future = renderer.road_sign_actor_replacement_bytes(&road, physics.sign_post_capacity(), source_vertices)?;
        self.overlap_ready=actor_gpu(0, Some(future)).is_some();
        // Retained rigid parts keep only their exact art recipe, never a birth World.
        for post in &road {
            let ids = if post.mesh() == 0 {
                &[][..]
            } else {
                post.direction_ids()
            };
            if renderer.road_sign_art_current(post.key().source, ids) {
                continue;
            }
            let source = post
                .source()
                .context("retained sign original Source art owner retired")?;
            let role = if ids.is_empty() {
                Role::Base
            } else {
                Role::Direction
            };
            let bound = art_bound(&source, role, ids)?
                + if ids.is_empty() {
                    art_bound(&source, Role::Emissive, &[])?
                } else {
                    4
                };
            let _cpu = Self::cpu(cache, 2 * 32 * 1024 * 1024)?;
            let Some(mut candidate) = actor_gpu(2 * bound, None) else {return Ok(false);};
            let base = image(&source, role, ids, 64 * 1024 * 1024)?
                .context("retained Source sign art absent")?;
            let emit = if ids.is_empty() {
                image(
                    &source,
                    Role::Emissive,
                    &[],
                    64 * 1024 * 1024 - base.retained_bytes(),
                )?
            } else {
                None
            };
            let _upload = crate::native_cpu_phase("sign_art_upload");
            runtime.block_on(renderer.prepare_retained_sign_art(
                post.key().source,
                ids,
                &base,
                emit.as_ref(),
            ))?;
            self.finish_gpu(cache, &mut candidate, renderer)?;
            drop(candidate);
            self.overlap_ready=actor_gpu(0, Some(future)).is_some();
        }
        let changed = physics.sign_post_transaction_needed(&wanted);
        let scratch = if changed {
            Some(Self::cpu(cache, physics.sign_post_construction_bytes())?)
        } else {
            None
        };
        let picture_changed = !renderer.road_signs_actors_current(&road);
        let bytes=if picture_changed{renderer.road_sign_actor_upload_bytes(&road)?}else{0};
        // Current meshes/art remain paid by self.gpu through the producer's
        // Queue ACK. Retained exact Post/atlas buffers need no new allocation.
        let Some(mut candidate) = actor_gpu(bytes, None) else {return Ok(false);};
        let mut sources = ArrayVec::<_, CAP>::new();
        for p in &wanted {
            if let Some(tile) = cache
                .resident(p.key().ticket.tile)
                .filter(|r| r.ticket == p.key().ticket)
                .and_then(|r| r.payload.as_ref())
                && p.owns_world(&tile.world)
            {
                sources.push(LiveSource {
                    ticket: p.key().ticket,
                    world: &tile.world,
                    descriptor: p,
                });
            }
        }
        if picture_changed {
            let _upload = crate::native_cpu_phase("sign_actor_upload");
            // Mapped-at-creation vertex buffers can require a temporary copy.
            // Keep it and any replaced resident meshes/art paid through the
            // actual queue ACK. If either loan is unavailable, drain as before.
            let overlap = cache.reserve_temporary_cpu(crate::streaming::RENDER_RETIRE_CPU_BYTES)
                .and_then(|cpu| cache.reserve_temporary_gpu(bytes).map(|upload| (cpu, upload)));
            let result = (|| -> Result<bool> {
                let frame = runtime.block_on(renderer.prepare_road_sign_actor_frame(&road, overlap.as_ref().map(|(_, loan)| loan)))?;
                physics.publish_sign_posts(
                    epoch, &sources, &wanted, walker, cache, scratch.as_ref(), || frame.publish(),
                )
            })();
            if let Some((cpu, mut upload)) = overlap {
                // Refused publication leaves the previous frame resident. In
                // either case the renderer names the actual current owners.
                let retired = self.sign_retirement(
                    &mut candidate, &mut upload, renderer.road_signs_gpu_bytes(),
                )?;
                crate::streaming::retire_after_submission(renderer, retired, cpu);
            } else if matches!(result, Ok(true)) {
                self.finish_gpu(cache, &mut candidate, renderer)?;
            }
            if !result? { return Ok(false); }
        } else if !physics.publish_sign_posts(
            epoch, &sources, &wanted, walker, cache, scratch.as_ref(), || {},
        )? {
            return Ok(false);
        }
        self.overlap_ready=actor_gpu(0, Some(future)).is_some();
        // Survivors were appended in their existing order. A stable roster
        // requires neither a second membership scan nor a sort.
        if !additions.is_empty() || self.kept.len() != wanted.len() {
            self.kept.retain(|k| wanted.iter().any(|p| Arc::ptr_eq(p, &k.post)));
            self.kept.extend(additions.drain(..));
            self.kept.sort_by_key(|k| wanted.iter().position(|p| Arc::ptr_eq(p, &k.post)));
        }
        self.update_poses(epoch, renderer, physics, street)?;
        Ok(true)
    }
    #[cfg(feature = "rapier-physics")]
    fn update_poses(&self, epoch: u64, renderer: &mut sop_render::Renderer, physics: &crate::native_physics_main::State, street: bool) -> Result<()> {
        ensure!(self.kept.len() <= CAP, "published sign actor capacity");
        let mut poses = ArrayVec::<sop_render::road_signs::PostPose, CAP>::new();
        for kept in &self.kept {
            let p = &kept.post;
            if p.is_stop() || p.signal_id().is_some(){continue;}
            let (down, matrix, _) = physics
                .sign_post_state(epoch, p)?
                .context("sign actual published authority absent")?;
            poses.push((p.clone(), down, matrix));
        }
        renderer.update_road_sign_poses(street, &poses)?;
        Ok(())
    }
}

impl crate::App {
    pub(super) fn road_signs_packet(
        &self,
        packet: sop_render::source_scene::SourceFramePacket,
    ) -> Result<sop_render::source_scene::SourceFramePacket> {
        let enabled = self.streaming.as_ref().is_some_and(|s| s.signs_requested());
        if enabled {
            ensure!(
                self.gpu
                    .as_ref()
                    .and_then(|g| g.renderer.road_signs_status())
                    .is_some_and(|s| s.ready),
                "Source standing sign packet is not prepared"
            );
        }
        Ok(packet.with_standing_signs(enabled))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sign_page_and_actor_growth_shrink_reorder_and_refusal_retain_exact_overlap() {
        for (incoming, current) in [(200, 300), (100, 50), (0, 100), (0, 0), (200, 100)] {
            let old = State::retained_bytes(100).unwrap();
            let total = old + 2 * incoming;
            let cache = Cache::<PreparedTile>::new(sop_world::streaming::Budget {
                tiles: 1, jobs: 1, cpu_bytes: 4096, gpu_bytes: total,
            }).unwrap();
            let mut state = State { gpu: cache.reserve_temporary_gpu(old), ..Default::default() };
            let mut candidate = cache.reserve_temporary_gpu(incoming).unwrap();
            let mut upload = cache.reserve_temporary_gpu(incoming).unwrap();
            let retired = state.sign_retirement(&mut candidate, &mut upload, current).unwrap();
            assert_eq!(candidate.bytes() + upload.bytes(), 0);
            let held = State::retained_bytes(current).unwrap();
            assert_eq!(state.gpu.as_ref().unwrap().bytes(), held);
            assert_eq!(retired.bytes(), total - held);
            assert_eq!(cache.gpu_limit(), 0);
            drop(retired);
            assert_eq!(cache.gpu_limit(), total - held);
            drop(state);
            assert_eq!(cache.gpu_limit(), total);
        }
    }
    #[test]
    fn retired_sign_pages_keep_their_charge_until_each_ack() {
        let total = State::retained_bytes(9600).unwrap();
        let cache = Cache::<PreparedTile>::new(sop_world::streaming::Budget {
            tiles: 1, jobs: 1, cpu_bytes: 4096, gpu_bytes: total,
        }).unwrap();
        let mut state = State { gpu: cache.reserve_temporary_gpu(total), ..Default::default() };
        let a = state.split_retired(6400).unwrap();
        let b = state.split_retired(6300).unwrap();
        assert_eq!((a.bytes(), b.bytes()), (3200, 100));
        assert!(state.split_retired(6301).is_err());
        assert_eq!(cache.gpu_limit(), 0);
        drop(b);
        assert_eq!(cache.gpu_limit(), 100);
        assert!(cache.reserve_temporary_gpu(101).is_none());
        drop(state);
        assert_eq!(cache.gpu_limit(), total - 3200);
        drop(a);
        assert_eq!(cache.gpu_limit(), total);
    }
    #[test]
    fn collision_support_does_not_request_standing_sign_art() {
        assert!(!standing_page(Readiness::Collision));
        assert!(!standing_page(Readiness::Queued));
        assert!(!standing_page(Readiness::Loading));
        assert!(!standing_page(Readiness::Failed));
        assert!(standing_page(Readiness::Coarse));
        assert!(standing_page(Readiness::Fine));
    }
}
