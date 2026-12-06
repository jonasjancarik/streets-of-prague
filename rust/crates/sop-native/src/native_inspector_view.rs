//! One independently owned inspector picture, sharing the existing canonical
//! civilian assets. No actor, appearance draw, movement, or gameplay timer.
use anyhow::{Result, ensure};
use sop_core::{
    Camera,
    city_identity::CityActorId,
    crowd::Look,
    network::{GraphBudget, GraphMemory},
    player::AnimationState,
    presentation::Transform,
};
use sop_render::{Renderer, city_avatars};
use sop_world::models::avatar::{
    AvatarAction, AvatarController, AvatarDrawPacket, AvatarLook, AvatarVisualInput, PreparedAvatar,
};
use std::{mem::size_of, sync::Arc};
#[derive(Clone, Copy)]
pub struct Person {
    pub id: CityActorId,
    pub look: Look,
    pub animation: AnimationState,
    pub transform: Transform,
}
pub struct View {
    source: Arc<PreparedAvatar>,
    controller: AvatarController,
    packet: AvatarDrawPacket,
    id: Option<CityActorId>,
    look: Option<Look>,
    outfit: i8,
    visible: bool,
    cohort_claim:Option<bool>,
    point:[f64;2],
    _charge: GraphMemory,
    bytes: usize,
}
impl View {
    pub fn prepare(source: Arc<PreparedAvatar>, budget: &GraphBudget) -> Result<Self> {
        // PreparedAvatar already proves the controller <=256KiB. Hold construction
        // and retained peaks against the SAME existing graph allowance before alloc.
        let staging = budget.reserve_memory(256 * 1024 + size_of::<Self>())?;
        let controller = source.civilian_controller(1, 0)?;
        let packet = source.pose(&controller)?;
        let bytes = size_of::<Self>() + controller.retained_bytes() - size_of::<AvatarController>();
        ensure!(
            bytes <= 256 * 1024 + size_of::<Self>(),
            "inspector evaluator preparation bound"
        );
        let charge = budget.reserve_memory(bytes)?;
        drop(staging);
        Ok(Self {
            source,
            controller,
            packet,
            id: None,
            look: None,
            outfit: -1,
            visible: false,
            cohort_claim:None,point:[0.;2],
            _charge: charge,
            bytes,
        })
    }
    pub fn owns(&self, source: &Arc<PreparedAvatar>) -> bool {
        Arc::ptr_eq(&self.source, source)
    }
    pub fn ready(&self, renderer: &Renderer) -> bool {
        renderer.city_avatars_ready_for(&self.source.source)
            && renderer.city_avatar_status().capacity >= 3
    }
    pub fn update(
        &mut self,
        person: Option<Person>,
        camera: Camera,
        dt: f64,
        life_size: bool,
        detail: bool,
    ) -> Result<()> {
        ensure!(
            dt.is_finite() && (0. ..=0.25).contains(&dt),
            "inspector picture dt"
        );
        let Some(p) = person else {
            if self.id.is_some() {
                self.controller.release(&self.source.source)?;
            }
            self.id = None;
            self.cohort_claim=self.cohort_claim.map(|_|false);
            self.look = None;
            self.visible = false;
            return Ok(());
        };
        let look = AvatarLook::from_hex(p.look.hex, p.look.sleeves)?;
        if self.id != Some(p.id) {
            self.cohort_claim=self.cohort_claim.map(|_|false);
            self.controller
                .reclaim_civilian(&self.source.source, &self.source.clips, 1, 0)?;
            self.id = Some(p.id);
            self.look = Some(p.look);
            self.outfit = sop_world::models::avatar::source_outfit(&self.source.wardrobe.matching, look);
        }
        ensure!(
            self.look == Some(p.look),
            "inspector Look changed within same full identity"
        );
        let forward = glam::DVec3::from_array(camera.target) - glam::DVec3::from_array(camera.eye);
        ensure!(
            forward.is_finite() && forward.length_squared() > 1e-12,
            "inspector actual camera"
        );
        let a = p.animation;
        // The actual Source action/phase drives the canonical controller. Its regular
        // deterministic update requires no additional gameplay/appearance RNG draws.
        self.controller.update(
            &self.source.source,
            &self.source.clips,
            AvatarVisualInput {
                target: p.transform.render_matrix_f64(),
                action: AvatarAction {
                    name: a.name.as_str(),
                    time: a.t,
                    from: a.from.map(|c| c.as_str()),
                    from_time: a.ft,
                    from_weight: a.w,
                    looped: a.name.looping(),
                    from_looped: a.from.is_some_and(|c| c.looping()),
                    blend: a.blend,
                    gait: a.gait,
                    phase: a.phase,
                    foot_down: 0.,
                },
                seat: None,
                dt,
                camera_forward: forward.normalize().to_array(),
                idle_choice: 0.,
            },
            None,
        )?;
        self.packet = AvatarDrawPacket::new(
            &self.source.source,
            self.controller.evaluator(),
            self.controller.state().root
                * glam::DMat4::from_scale(glam::DVec3::splat(if life_size { 1. } else { 1.35 })),
            self.source.wardrobe.wear(self.outfit)?,
            &self.source.phone,
            self.controller.state().phone_visible,
        )?;
        let d =
            (p.transform.origin[0] - camera.eye[0]).hypot(p.transform.origin[1] + camera.eye[2]);
        self.visible = detail && d <= if self.visible { 42. } else { 36. };
        // Browser's existing local selection remains the canonical update
        // above. Native supplies its whole global-role claim after this call.
        #[cfg(target_arch="wasm32")]
        self.source_claim(self.visible);
        self.point=[p.transform.origin[0],p.transform.origin[1]];
        Ok(())
    }
    pub fn offer(&self)->Option<(CityActorId,[f64;2])>{self.id.map(|id|(id,self.point))}
    pub fn source_claim(&mut self,accepted:bool){self.cohort_claim=Some(accepted);}
    pub fn instance(&self) -> Option<city_avatars::Instance<'_>> {
        self.offer().map(|(id,_)|id)
            .filter(|_| self.cohort_claim.unwrap_or(self.visible))
            .map(|id| city_avatars::Instance {
                id,
                packet: &self.packet,
            })
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"role":"canonical_civilian_inspector","id":self.id,"encoded":self.id.map(CityActorId::encoded),"look":self.look,"visible":self.cohort_claim.unwrap_or(self.visible),"source_claim":self.cohort_claim,"outfit":self.outfit,"cpu_bytes":self.bytes,"controller_cpu_bytes":self.controller.retained_bytes(),"root":self.id.map(|_|self.controller.state().root.to_cols_array()),"extra_gameplay_random_draws":0})
    }
}
