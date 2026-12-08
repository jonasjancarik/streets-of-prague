//! Compatible SELF body replacement within the SAME installed Source scene.
//! No scene/generation/material-family reset; the actual current layouts are
//! reused, and a candidate is publishable only after its initial pose really ACKs.
use super::*;
use crate::source_scene::SourceActors;
use std::sync::Weak;

pub(super) struct Scope {
    renderer: Weak<()>,
    scene: Weak<()>,
    generation: u64,
    previous: ModelIdentity,
}
impl Scope {
    fn check(&self, renderer:&Arc<()>, scene: &Arc<()>, generation: u64, previous: &ModelIdentity) -> Result<()> {
        ensure!(self.renderer.ptr_eq(&Arc::downgrade(renderer)) && self.scene.ptr_eq(&Arc::downgrade(scene)) && self.scene.upgrade().is_some()
            && self.generation == generation && self.previous.same_asset(previous),
            "stale compatible SELF scene/generation/model; current kept");
        Ok(())
    }
}
impl Renderer {
    pub async fn prepare_avatar_replacement(&self, source: &PreparedAvatar, initial: &AvatarDrawPacket) -> Result<ReadyAvatar> {
        self.device_loss.poll_and_check(&self.device,&self.lighting_owner)?;
        let scene=self.source_scene().context("compatible SELF requires current Source scene")?;
        self.check_source_owner(scene)?;
        ensure!(scene.actor_contract()==SourceActors::NativeDetailed && initial.owns(&source.source),"compatible SELF actual scene/initial pose contract");
        let current=self.detailed_avatar.as_ref().context("compatible SELF current body absent")?;
        ensure!(Arc::ptr_eq(&current.renderer,&self.hatch_owner),"compatible SELF current renderer owner");
        let scope=Scope{renderer:Arc::downgrade(&self.hatch_owner),scene:Arc::downgrade(scene.city_token()),generation:self.source_generation,previous:current.owner.clone()};
        let mut ready=self.prepare_avatar_with_layouts(source,Some(current)).await?;
        ensure!(ready.pose_layout==current.pose_layout && ready.material_layout==current.material_layout,"compatible SELF actual shared layouts changed");
        self.queue.write_buffer(&ready.pose,0,initial.bytes());
        ready.phone_visible=initial.phone_visible();
        // Covers candidate images/materials/initial pose AND the old body's last
        // actual draw. Failure leaves the old body and its separate loan current.
        self.wait_source_preparation().await?;
        scope.check(&self.hatch_owner,scene.city_token(),self.source_generation,&current.owner)?;
        ready.replacement=Some(scope);
        Ok(ready)
    }
    pub fn install_avatar_replacement(&mut self,mut ready:ReadyAvatar,source:&AvatarSource)->Result<()> {
        self.device_loss.poll_and_check(&self.device,&self.lighting_owner)?;
        let scene=self.source_scene().context("compatible SELF current Source scene retired")?;
        self.check_source_owner(scene)?;
        let current=self.detailed_avatar.as_ref().context("compatible SELF current body retired")?;
        let scope=ready.replacement.as_ref().context("compatible SELF initial pose acknowledgement absent")?;
        scope.check(&self.hatch_owner,scene.city_token(),self.source_generation,&current.owner)?;
        ensure!(scene.actor_contract()==SourceActors::NativeDetailed
            && Arc::ptr_eq(&self.hatch_owner,&ready.renderer) && Arc::ptr_eq(&self.hatch_owner,&current.renderer) && ready.owns(source)
            && ready.pose_layout==current.pose_layout && ready.material_layout==current.material_layout,
            "compatible SELF renderer/model/layout owner mismatch; current kept");
        // Every fallible owner/pose/Queue preflight precedes this one assignment.
        // Source scene/AA/shadow recipes and all unrelated current families stay.
        ready.replacement=None;
        self.detailed_avatar=Some(ready);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compatible_self_scope_rejects_replaced_scene_generation_and_model() {
        let root=std::env::var_os("SOP_TEST_ASSETS").map(std::path::PathBuf::from)
            .unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
        let bytes=std::fs::read(root.join("figures.glb")).unwrap();
        let original=sop_world::models::Model::decode(&bytes,true).unwrap();
        let other=sop_world::models::Model::decode(&bytes,true).unwrap();
        let renderer=Arc::new(());let scene=Arc::new(());let foreign=Arc::new(());
        let scope=Scope{renderer:Arc::downgrade(&renderer),scene:Arc::downgrade(&scene),generation:7,previous:original.identity()};
        assert!(scope.check(&renderer,&scene,7,&original.identity()).is_ok());
        assert!(scope.check(&renderer,&foreign,7,&original.identity()).is_err());
        assert!(scope.check(&renderer,&scene,8,&original.identity()).is_err());
        assert!(scope.check(&renderer,&scene,7,&other.identity()).is_err());
        assert!(scope.check(&foreign,&scene,7,&original.identity()).is_err());
        println!("compatible SELF scope={} Option={} ReadyAvatar={} bytes, prepaid by foreground_cpu_bytes",std::mem::size_of::<Scope>(),std::mem::size_of::<Option<Scope>>(),std::mem::size_of::<ReadyAvatar>());
        let retained=Arc::downgrade(&scene);drop(scope);assert_eq!(retained.strong_count(),1,"cancelled candidate never owns/replaces current scene");
        let scope=Scope{renderer:Arc::downgrade(&renderer),scene:retained,generation:7,previous:original.identity()};drop(scene);
        assert!(scope.scene.upgrade().is_none(),"candidate cannot keep a retired scene alive");
        assert!(scope.check(&renderer,&foreign,7,&original.identity()).is_err());
    }
}
