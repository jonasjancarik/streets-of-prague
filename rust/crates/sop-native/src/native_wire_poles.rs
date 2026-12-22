//! Same Source poles, one Rapier authority and independent charged current-pose
//! draws. Standing content remains complete outside this local contact bank.
use anyhow::{Context as _, Result, ensure};
use arrayvec::ArrayVec;
use sop_world::{
    native_wire_poles::{LiveSource, Pole},
    streaming::{Cache, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::{mem::size_of, sync::Arc};
const ACTORS: usize = 32;
const SOURCES: usize = 128;
const _: () = assert!(ACTORS == crate::native_physics::wire_poles::CAPACITY);
// Only installed Scene tickets can enter source_wait, one per chunk.
// The CPU wire recipe cache independently admits more homes.
const POST_TICKETS: usize = crate::native_physics::NATIVE_R2_SOURCE_CHUNKS;
const _: () = assert!(POST_TICKETS <= crate::native_stream_wires::MAX_HOMES);
struct Kept {
    source: Arc<Pole>,
    charge: TemporaryCpu,
}
pub struct State {
    epoch: u64,
    kept: Vec<Kept>,
    metadata: Option<TemporaryCpu>,
    pub error: Option<String>,
    preparation_cpu: Option<usize>,
    transactions: u64,
    source_wait: [Option<sop_world::streaming::Ticket>; POST_TICKETS],
}
impl Default for State {
    fn default()->Self{Self{epoch:0,kept:Vec::new(),metadata:None,error:None,preparation_cpu:None,transactions:0,source_wait:[None;POST_TICKETS]}}
}
impl State {
    pub(crate) fn lamp_shadow_down(&self,epoch:u64,physics:&crate::native_physics_main::State,live:LiveSource<'_>,ordinal:u32)->Result<bool>{if self.epoch!=epoch{return Ok(false);}for kept in &self.kept{if kept.source.key().ordinal==ordinal&&kept.source.matches_receipt(live.ticket,live.world,live.receipt){return Ok(physics.wire_pole_state(epoch,&kept.source)?.is_some_and(|s|s.0));}}Ok(false)}
    pub fn source_wait(&self) -> &[Option<sop_world::streaming::Ticket>] {
        &self.source_wait
    }
    pub fn waiting_source(&self) -> bool {
        self.source_wait.iter().any(Option::is_some)
    }
    pub fn preparation_cpu_bytes(&self) -> Option<usize> {
        self.preparation_cpu
    }
    fn reserve(&mut self, cache: &Cache<PreparedTile>, bytes: usize) -> Result<TemporaryCpu> {
        match cache.reserve_temporary_cpu(bytes) {
            Some(p) => Ok(p),
            None => {
                self.preparation_cpu = Some(bytes);
                anyhow::bail!("Source post actual retained/construction CPU credit");
            }
        }
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"error":self.error,"actors":self.kept.iter().map(|k|k.source.key()).collect::<Vec<_>>(),"metadata_bytes":self.metadata.as_ref().map_or(0,TemporaryCpu::bytes),"actor_cpu_bytes":self.kept.iter().map(|k|k.charge.bytes()).sum::<usize>(),"preparation_cpu_bytes":self.preparation_cpu,"transactions":self.transactions,"source_wait":self.source_wait.as_slice(),"independent_actor_gpu_allowance":sop_render::tram_wires::ACTOR_GPU_ALLOWANCE_BYTES})
    }
    fn static_ticket(
        pole: &Pole,
        cache: &Cache<PreparedTile>,
        wires: &crate::native_stream_wires::State,
        renderer: &sop_render::Renderer,
    ) -> Result<Option<sop_world::streaming::Ticket>> {
        let Some(resident) = cache.resident(pole.key().ticket.tile) else {
            return Ok(None);
        };
        if !renderer.wire_tile_current(resident.ticket) {
            return Ok(None);
        }
        let tile = resident
            .payload
            .as_ref()
            .context("returned static pole World absent")?;
        let receipt = wires
            .receipt(cache, resident.ticket)
            .context("returned static pole receipt absent")?;
        ensure!(
            pole.matches_receipt(resident.ticket, &tile.world, receipt),
            "returned static pole source recipe changed"
        );
        Ok(Some(resident.ticket))
    }
    fn refresh(
        &self,
        epoch: u64,
        physics: &crate::native_physics_main::State,
        renderer: &mut sop_render::Renderer,
        cache: &Cache<PreparedTile>,
        wires: &crate::native_stream_wires::State,
    ) -> Result<()> {
        if !renderer.native_wires_ready() {
            return Ok(());
        }
        ensure!(self.kept.len() <= ACTORS, "retained Source post capacity");
        let mut views = ArrayVec::<_, ACTORS>::new();
        for k in &self.kept {
            let (detached, delta, _) = physics
                .wire_pole_state(epoch, &k.source)?
                .context("retained Source post authority")?;
            views.push(sop_render::tram_wires::PoleView {
                source: &k.source,
                delta,
                detached,
                static_ticket: Self::static_ticket(&k.source, cache, wires, renderer)?,
            });
        }
        renderer.prepare_wire_pole_frame(&views)?.publish();
        Ok(())
    }
    pub fn update(
        &mut self,
        epoch: u64,
        cache: &Cache<PreparedTile>,
        wires: &crate::native_stream_wires::State,
        physics: &mut crate::native_physics_main::State,
        renderer: &mut sop_render::Renderer,
        walker: Option<[f64; 2]>,
    ) -> Result<()> {
        let result = self.advance(epoch, cache, wires, physics, renderer, walker);
        if result.is_err() && self.epoch == epoch {
            self.refresh(epoch, physics, renderer, cache, wires)?;
        }
        result
    }
    fn advance(
        &mut self,
        epoch: u64,
        cache: &Cache<PreparedTile>,
        wires: &crate::native_stream_wires::State,
        physics: &mut crate::native_physics_main::State,
        renderer: &mut sop_render::Renderer,
        walker: Option<[f64; 2]>,
    ) -> Result<()> {
        self.preparation_cpu = None;
        self.source_wait.fill(None);
        if !physics.wire_poles_requested() {
            return Ok(());
        }
        if !physics.post_sources_initialized(epoch)? { return Ok(()); }
        if self.epoch != epoch {
            self.kept.clear();
            self.metadata = None;
            self.epoch = epoch;
        }
        if !renderer.native_wires_ready() {
            anyhow::bail!("Source post draw bank preparing");
        }
        if self.metadata.is_none() {
            // Includes current/candidate Vec envelopes, exact source views,
            // renderer double-bank weak slots and bounded cold pose frames.
            let bytes = size_of::<Self>()
                + ACTORS
                    * (3 * size_of::<Kept>()
                        + 4 * size_of::<Arc<Pole>>()
                        + 4 * size_of::<sop_render::tram_wires::PoleView<'static>>()
                        + 512)
                + SOURCES * size_of::<LiveSource<'static>>();
            self.metadata = Some(self.reserve(cache, bytes)?);
            self.kept.try_reserve_exact(ACTORS)?;
        }
        let mut sources = ArrayVec::<_, SOURCES>::new();
        for ticket in physics.bench_tickets() {
            let tile = cache
                .resident(ticket.tile)
                .filter(|r| r.ticket == ticket)
                .and_then(|r| r.payload.as_ref())
                .context("Source post real installed World absent")?;
            let Some(receipt) = wires.receipt(cache, ticket) else {
                if physics.wire_pole_source_interest(tile.world.bounds) {
                    *self
                        .source_wait
                        .iter_mut()
                        .find(|t| t.is_none())
                        .context("Source post pending home capacity")? = Some(ticket);
                }
                continue;
            };
            // Physical admission uses this authenticated CPU recipe. The
            // prepaid actor bank draws a standing pole while its optional
            // static page is absent, using the same authored vertices.
            ensure!(
                sources.len() < SOURCES
                    && receipt.owns_world(&tile.world)
                    && receipt.source_digest == tile.source_digest,
                "Source post real current receipt/owner"
            );
            sources.push(LiveSource {
                ticket,
                world: &tile.world,
                receipt,
            });
        }
        ensure!(
            !self.waiting_source(),
            "Source post authenticated neighbor-height preparation pending"
        );
        let interested = physics.post_queries();
        let mut wanted = ArrayVec::<Arc<Pole>, ACTORS>::new();
        let mut additions = ArrayVec::<_, ACTORS>::new();
        ensure!(self.kept.len() <= ACTORS, "retained Source post capacity");
        for k in &self.kept {
            let state = physics
                .wire_pole_state(epoch, &k.source)?
                .context("Source post retained authority absent")?;
            if state.0
                || interested(k.source.ground_origin())
                || !physics.can_retire_wire_pole(epoch, &k.source, walker)?
            {
                wanted.push(k.source.clone());
            }
        }
        for source in &sources {
            for (i, row) in source.receipt.geometry.standing.iter().enumerate() {
                let old = wanted.iter().position(|p| {
                    p.key().ticket.tile == source.ticket.tile && p.key().ordinal == i as u32
                });
                if old.is_none() && !interested([row.x, row.z, -row.y]) {
                    continue;
                }
                if old.is_some_and(|i| {
                    wanted[i].key().ticket == source.ticket
                        && wanted[i].owns_receipt(source.receipt)
                }) {
                    continue;
                }
                // Reserve descriptor and weak provenance BEFORE its exact authored copy.
                let charge = self.reserve(
                    cache,
                    size_of::<Pole>()
                        + sop_world::native_wire_poles::VERTICES * 28
                        + size_of::<sop_world::MapIndex>()
                        + size_of::<sop_world::bounded::World>()
                        + size_of::<sop_world::native_wires::Receipt>()
                        + 128
                        + size_of::<Kept>(),
                )?;
                let pole = Pole::prepare(source.ticket, source.world, source.receipt, i as u32)?;
                ensure!(
                    charge.bytes() >= pole.retained_bytes() + size_of::<Kept>(),
                    "Source post retained invoice"
                );
                if let Some(i) = old {
                    ensure!(
                        wanted[i].same_source(&pole),
                        "Source post changed identity cannot retarget active authority"
                    );
                    wanted[i] = pole.clone();
                } else {
                    ensure!(
                        wanted.len() < physics.wire_pole_capacity(),
                        "complete Source post contact interest exceeds same32 props"
                    );
                    wanted.push(pole.clone());
                }
                additions.try_push(Kept {
                    source: pole,
                    charge,
                }).ok().context("Source post replacement capacity")?;
            }
        }
        ensure!(
            wanted.len() <= physics.wire_pole_capacity(),
            "Source post same32 pool capacity"
        );
        let changed = physics.wire_pole_transaction_needed(&wanted);
        let scratch = if changed {
            Some(self.reserve(cache, physics.wire_pole_construction_bytes())?)
        } else {
            None
        };
        let mut views = ArrayVec::<_, ACTORS>::new();
        for pole in &wanted {
            let (detached, delta, _) = physics.wire_pole_state(epoch, pole)?.unwrap_or((
                false,
                glam::DMat4::IDENTITY.to_cols_array_2d(),
                false,
            ));
            views.push(sop_render::tram_wires::PoleView {
                source: pole,
                delta,
                detached,
                static_ticket: Self::static_ticket(pole, cache, wires, renderer)?,
            });
        }
        let frame = renderer.prepare_wire_pole_frame(&views)?;
        ensure!(
            physics.publish_wire_poles(
                epoch,
                &sources,
                &wanted,
                walker,
                cache,
                scratch.as_ref(),
                || frame.publish()
            )?,
            "Source post actual Scene/support preparation wait"
        );
        if !additions.is_empty() || self.kept.len() != wanted.len() {
            self.kept.retain(|k| wanted.iter().any(|p| Arc::ptr_eq(p, &k.source)));
            self.kept.extend(additions.drain(..));
        }
        if changed {
            self.transactions = self
                .transactions
                .checked_add(1)
                .context("Source post transaction sequence")?;
        }
        self.error = None;
        Ok(())
    }
}
