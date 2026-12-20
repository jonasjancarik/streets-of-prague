//! One synchronous retained-page handoff; no new buffers/pipelines or draws.
use super::*;
pub struct PreparedTileReplacement<'a> {
    renderer: &'a mut Renderer,
    old: Ticket,
    next: Ticket,
}
fn tickets(old: Ticket, next: Ticket) -> anyhow::Result<()> {
    anyhow::ensure!(
        old.tile == next.tile && next.generation > old.generation,
        "foreign/stale tile replacement"
    );
    Ok(())
}
impl Renderer {
    pub fn tile_page_bytes(&self, ticket: Ticket) -> Option<u64> {
        self.pages.get(&ticket).map(Page::bytes)
    }
    pub fn check_tile_replacement(
        &self,
        old: Ticket,
        next: Ticket,
        normal: usize,
        facades: usize,
    ) -> anyhow::Result<()> {
        tickets(old, next)?;
        anyhow::ensure!(
            self.pages.get(&old).is_some_and(|p| p.ready),
            "old tile page unavailable"
        );
        self.ground_relief_commit_gate(next)?;
        self.pages
            .get(&next)
            .ok_or_else(|| anyhow::anyhow!("replacement upload page missing"))?
            .check_commit(normal, facades)
    }
    pub fn prepare_tile_replacement(
        &mut self,
        old: Ticket,
        next: Ticket,
        normal: usize,
        facades: usize,
    ) -> anyhow::Result<PreparedTileReplacement<'_>> {
        self.check_tile_replacement(old, next, normal, facades)?;
        Ok(PreparedTileReplacement {
            renderer: self,
            old,
            next,
        })
    }
}
impl PreparedTileReplacement<'_> {
    /// Exclusive borrow keeps readiness/count checks valid. Optional old-ticket
    /// accounting/receipts must retire before constructing this token. The
    /// cache/collider commits run adjacent, without presenting an interim frame.
    pub fn publish(self) {
        let drawn=self.renderer.pages.get(&self.old).expect("checked old page").render_enabled;
        let next=self.renderer.pages.get_mut(&self.next).expect("checked page");
        next.render_enabled=drawn;next.publish();
        self.renderer.publish_ground_relief(self.next);
        self.renderer.retire_tile(self.old);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::TileId;
    #[test]
    fn replacement_is_same_tile_new_generation_only() {
        let old = Ticket {
            tile: TileId(2, 2),
            generation: 3,
        };
        assert!(
            tickets(
                old,
                Ticket {
                    generation: 4,
                    ..old
                }
            )
            .is_ok()
        );
        assert!(tickets(old, old).is_err());
        assert!(
            tickets(
                old,
                Ticket {
                    generation: 2,
                    ..old
                }
            )
            .is_err()
        );
        assert!(
            tickets(
                old,
                Ticket {
                    tile: TileId(2, 1),
                    generation: 4
                }
            )
            .is_err()
        );
        let page = Page {
            #[cfg(not(target_arch="wasm32"))] fallback_owner:None,
            #[cfg(not(target_arch="wasm32"))] primary_bounds:None,
            primary_heads: [0;4], chunks: Vec::new(),
            stone:Vec::new(), close:None,land:Vec::new(),land_expected:None,land_source:false,fences:Vec::new(),fence_expected:None,fence_source:false,fence_identity:None,trams:Vec::new(),tram_masks:Vec::new(),tram_expected:None,tram_source:false,tram_identity:None,
            ready: false,render_enabled:None,water_chunks:None,landmarks:Vec::new(),landmark_expected:None,landmark_world:None,chimney:None,
        };
        assert!(page.check_commit(0, 0).is_ok());
        assert!(page.check_commit(0, 1).is_err());
        assert!(page.check_commit(1, 0).is_err());
        let ready = Page {
            ready: true,
            ..page
        };
        assert!(ready.check_commit(0, 0).is_err());
    }
}

/// Native CPU publication keeps the complete OLD image and its real source
/// owner. Neither a Cache drop nor a map swap may refund live renderer storage.
#[cfg(not(target_arch="wasm32"))]
pub(crate) struct FallbackOwner {queue:wgpu::Queue,loss:crate::device_loss::DeviceLossState,owner:Option<Box<dyn Send+Sync>>}
#[cfg(not(target_arch="wasm32"))]
impl Drop for FallbackOwner {
    fn drop(&mut self){
        if let Some(owner)=self.owner.take(){
            // A genuine loss/destroy callback means the old device resources
            // are gone; waiting for a future successful submission would leak.
            let lost=self.loss.is_lost()||self.loss.observe_retired().ok().flatten().is_some();
            // Includes pending BufferInit/uploads even if cancellation prevents
            // the first draw. Register against THIS flush, not prior work.
            super::fallback_retirement::retire(owner,lost,||{self.queue.submit([]);},|owner|self.queue.on_submitted_work_done(move||drop(owner)));
        }
    }
}
#[cfg(not(target_arch="wasm32"))]
pub const TILE_FALLBACK_CPU_BYTES:usize=std::mem::size_of::<Option<FallbackOwner>>()
    +6*std::mem::size_of::<Box<dyn FnOnce()+Send>>()
    +4*std::mem::size_of::<usize>();
#[cfg(not(target_arch="wasm32"))]
pub struct PreparedTileFallback<'a>{renderer:&'a mut Renderer,ticket:Ticket}
#[cfg(not(target_arch="wasm32"))]
impl Renderer {
    pub fn prepare_tile_fallback(&mut self,ticket:Ticket)->anyhow::Result<PreparedTileFallback<'_>>{
        anyhow::ensure!(self.pages.get(&ticket).is_some_and(|p|p.ready&&p.fallback_owner.is_none()),"actual complete old fallback page/owner");
        Ok(PreparedTileFallback{renderer:self,ticket})
    }
}
#[cfg(not(target_arch="wasm32"))]
impl PreparedTileFallback<'_>{
    pub fn publish(self,owner:Box<dyn Send+Sync>){
        self.renderer.pages.get_mut(&self.ticket).expect("checked old fallback page").fallback_owner=Some(FallbackOwner{queue:self.renderer.queue.clone(),loss:self.renderer.device_loss.clone(),owner:Some(owner)});
    }
}
