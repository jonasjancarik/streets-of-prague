//! Source-only render request over the existing single world transaction lane.
use super::*;
use sop_world::ground_quality::Spacing;
/// Target, two escaping worker keys/acks, resident failure descriptors and
/// exact Weak<physical Prepared> inline allocation/control blocks while held.
pub(super) const CPU_BYTES: usize = std::mem::size_of::<Option<u64>>()
    + (sop_world::streaming::NATIVE_CPU_WORLDS - 9) * std::mem::size_of::<(u64,sop_world::streaming::Ticket,Option<Spacing>,bool)>()
    + 12 * std::mem::size_of::<Option<Spacing>>() + 12 * (std::mem::size_of::<(Option<Spacing>,bool)>() - std::mem::size_of::<Option<Spacing>>()) + std::mem::size_of::<(bool,Option<u64>)>()
    + 2 * (std::mem::size_of::<Option<std::sync::Weak<sop_world::physics_source::Prepared>>>()
        + std::mem::size_of::<sop_world::physics_source::Prepared>()
        + 2 * std::mem::size_of::<usize>());
impl Streaming {
    /// The complete independent render union, including sun/probe owners whose
    /// Resident.required is deliberately false. Manual presets hide all page
    /// publications until EVERY current protected visual owner matches.
    pub(crate) fn manual_quality_pages_ready(&self,renderer:&Renderer)->bool{
        let [ready,all]=self.manual_quality_pages(renderer);
        all!=0&&ready==all
    }
    /// Required streets drawn in the wanted detail, and all of them.
    pub(crate) fn manual_quality_pages(&self,renderer:&Renderer)->[usize;2]{
        let tiles=self.required_gpu.tiles.slice();
        [tiles.iter().filter(|&&id|{
            self.cache.resident(id).is_some_and(|r|matches!(r.readiness,Readiness::Coarse|Readiness::Fine)
                &&renderer.source_tile_drawn(r.ticket)&&r.payload.as_ref().is_some_and(|p|
                    p.world.render_spacing==self.ground_spacing&&crate::streaming::ground_spacing::roof_matches(p.world.render_roof_clutter, self.roof_clutter)
                    &&p.shell.as_ref().is_ok_and(|s|s.as_ref().is_some_and(|s|s.owns(&self.index)&&s.stats.unprepared_roof_parents==0))))
        }).count(),tiles.len()]
    }
    pub(crate) fn set_ground_spacing(&mut self, target: Option<Spacing>) -> Result<()> {
        if let Some(s) = target {
            s.validate()?;
        }
        self.ground_spacing_synced = Some(self.source_epoch);
        if self.ground_spacing != target {
            self.upgrades.cancel_worker();
            self.ground_spacing = target;
            self.last_demand = None;
        }
        Ok(())
    }
    pub(crate) fn sync_ground_spacing(&mut self, target: Option<Spacing>) -> Result<()> {
        if self.ground_spacing_synced != Some(self.source_epoch) {
            self.set_ground_spacing(target)?;
        }
        Ok(())
    }
    pub(crate) fn ground_spacing_target(&self) -> Option<Spacing> {
        self.ground_spacing
    }
    pub(crate) fn ground_spacing_ready(&self) -> bool {
        let mut count = 0;
        let ready = self.cache.residents().filter(|r| r.required()).all(|r| {
            count += 1;
            matches!(r.readiness, Readiness::Coarse | Readiness::Fine)
                && r.payload
                    .as_ref()
                    .is_some_and(|p| p.world.render_spacing == self.ground_spacing)
        });
        ready && count > 0
    }
    pub(crate) fn ground_spacing_failed(&self) -> Option<&str> {
        self.upgrades
            .spacing_error(&self.cache, self.ground_spacing,self.roof_clutter,
                |ticket| self.required_gpu.protected(ticket))
    }
    pub(crate) fn set_roof_clutter(&mut self,target:bool){self.roof_clutter_synced=Some(self.source_epoch);if target!=self.roof_clutter{self.release_donors();self.upgrades.cancel_worker();self.roof_clutter=target;self.last_demand=None;}}
    pub(crate) fn sync_roof_clutter(&mut self,target:bool){if self.roof_clutter_synced!=Some(self.source_epoch){self.set_roof_clutter(target);}}
    pub(crate) fn roof_clutter_target(&self)->bool{self.roof_clutter}
    pub(crate) fn roof_clutter_current(&self)->bool{
        let mut count=0;let ready=self.cache.residents().filter(|r|r.required()).all(|r|{count+=1;matches!(r.readiness,Readiness::Coarse|Readiness::Fine)&&r.payload.as_ref().is_some_and(|p|crate::streaming::ground_spacing::roof_matches(p.world.render_roof_clutter, self.roof_clutter)&&p.shell.as_ref().is_ok_and(|s|s.as_ref().is_some_and(|s|s.owns(&self.index))))});ready&&count>0
    }
    pub(crate) fn roof_clutter_ready(&self)->bool{
        self.roof_clutter_current()&&self.cache.residents().filter(|r|r.required()).all(|r|r.payload.as_ref().is_some_and(|p|p.shell.as_ref().is_ok_and(|s|s.as_ref().is_some_and(|s|s.stats.unprepared_roof_parents==0))))
    }

    pub(crate) fn ground_spacing_status(&self) -> serde_json::Value {
        serde_json::json!({"target":self.ground_spacing,"roof_clutter_target":self.roof_clutter,"roof_clutter_ready":self.roof_clutter_ready(),"required_ready":self.ground_spacing_ready(),"error":self.ground_spacing_failed(),"page_atomic":true,"global_atomic":false,"edge_conform_m":2,"pages":self.cache.residents().filter_map(|r|r.payload.as_ref().map(|p|serde_json::json!({"ticket":r.ticket,"required":r.required(),"current":p.world.render_spacing,"roof_clutter":p.world.render_roof_clutter,"tin":p.world.relief_has_tin(),"render_fine_m":p.world.render_spacing.unwrap_or_default().fine_for_tin(p.world.relief_has_tin()),"mesh_vertices":p.world.mesh.vertices.len(),"physical":p.physics.as_ref().ok().and_then(Option::as_ref).map(|p|p.stats()),"target_ready":p.world.render_spacing==self.ground_spacing}))).collect::<Vec<_>>()})
    }
}

// Only relax demand on installed pages. Incoming jobs must still publish their
// exact descriptor. Keep the entire resident charged until normal eviction.
pub(super) fn roof_matches(prepared: bool, requested: bool) -> bool {
    static REUSE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    compatible_roof(prepared, requested, *REUSE.get_or_init(||
        std::env::var("SOP_REUSE_ROOFS").as_deref() == Ok("1")))
}

fn compatible_roof(prepared: bool, requested: bool, reuse: bool) -> bool {
    prepared == requested || (reuse && prepared)
}

#[test]
fn roof_reuse_only_skips_removal() {
    for old in [true, false] {
        for target in [true, false] {
            assert_eq!(compatible_roof(old, target, false), old == target);
            assert_eq!(compatible_roof(old, target, true), old || !target);
        }
    }
}
