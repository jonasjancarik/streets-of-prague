//! One actual first civilian, independently evaluated beside the foreground rig.
//! Immutable upload inputs survive GPU recovery; pause does not advance its mixer.
use crate::native_crowd::NativeCrowd;
use anyhow::{Context, Result, ensure};
use sop_core::{Camera, city_identity::CityActorId};
use sop_render::Renderer;
use sop_world::{
    AssetSource,
    models::avatar::{
        AvatarAction, AvatarAppearance, AvatarChoice, AvatarController, AvatarDrawPacket,
        AvatarLook, AvatarVisualInput, PreparedAvatar,
    },
};
use std::sync::Arc;

pub struct CivilianView {
    pub prepared: Arc<PreparedAvatar>,
    actor: Option<Actor>,
    random: sop_core::random::SessionRandom,
    pub inspector:Option<crate::native_inspector_view::View>,
    pub(crate) donors:Option<Arc<crate::native_avatar_donor_data::Prepared>>,
    pub(crate) original:Option<Arc<crate::native_avatar_donor_data::Original>>,
}
struct Actor {
    id: CityActorId,
    appearance: sop_core::crowd::Appearance,
    controller: AvatarController,
    packet: AvatarDrawPacket,
    outfit: i8,
}
pub async fn prepare(assets: &impl AssetSource) -> Result<Arc<PreparedAvatar>> {
    let choice = AvatarChoice::new(9)?;
    Ok(Arc::new(
        PreparedAvatar::prepare(
            choice,
            &assets
                .read(&format!("rocketbox/{}.glb", choice.id()))
                .await?,
            &assets.read("rocketbox/clips.bin").await?,
            &assets.read("rocketbox/actions.bin").await?,
            AvatarAppearance {
                look: None,
                outfit: -1,
            },
        )
        .context("actual first M013 civilian")?,
    ))
}
impl CivilianView {
    pub fn new(prepared: Arc<PreparedAvatar>) -> Self {
        Self {
            prepared,
            donors:None,original:None,
            actor: None,
            random: Default::default(),
            inspector:None,
        }
    }
    pub fn reset(&mut self) {
        self.actor = None;
        self.inspector=None;
    }
    pub fn ready_person_for_umbrella(&self,p:&crate::native_crowd::Pose)->bool{p.appearance.choice==9}
    pub fn ready_person(&self, p: &sop_core::crowd::Person) -> bool {
        p.appearance.choice == 9 && p.appearance.group == 1 && p.appearance.person == 0
    }
    /// This is called once per successful logical step, never per GPU draw.
    #[allow(dead_code,reason="Legacy standalone carrier entry point retains dry default") ]
    pub fn update(&mut self, crowd: &NativeCrowd, camera: Camera, dt: f64) -> Result<()> {self.update_with_umbrella(crowd,camera,dt,None)}
    pub fn update_with_umbrella(&mut self,crowd:&NativeCrowd,camera:Camera,dt:f64,umbrella:Option<sop_core::city_identity::CityActorId>)->Result<()>{
        // Full Source population publishes ordinal0 through the same FigureKit
        // stream as everyone else. The old single-person preview cannot double it.
        if crowd.source_population_enabled() { self.actor = None; return Ok(()); }
        let Some(p) = crowd
            .poses()
            .iter()
            .find(|p| p.appearance.group == 1 && p.appearance.person == 0)
        else {
            self.actor = None;
            return Ok(());
        };
        ensure!(
            p.appearance.choice == 9,
            "civilian model does not match prepared asset"
        );
        if self.actor.as_ref().is_none_or(|a| a.id != p.id) {
            let controller = self.prepared.civilian_controller(
                p.appearance.group.try_into()?,
                p.appearance.person.try_into()?,
            )?;
            let look = AvatarLook::from_hex(p.appearance.look.hex, p.appearance.look.sleeves)?;
            let outfit = outfit(&self.prepared.wardrobe.matching, look);
            let packet = self.prepared.pose(&controller)?;
            self.actor = Some(Actor {
                id: p.id,
                appearance: p.appearance,
                controller,
                packet,
                outfit,
            });
        }
        let actor = self.actor.as_mut().context("civilian evaluator absent")?;
        ensure!(
            actor.appearance == p.appearance,
            "civilian appearance changed within lifetime"
        );
        let a = p.animation;
        let forward = (glam::DVec3::from_array(camera.target)
            - glam::DVec3::from_array(camera.eye))
        .normalize();
        actor.controller.set_umbrella(umbrella==Some(actor.id));
        actor.controller.set_texting(p.texting);
        actor.controller.update_with_idle_choice(
            &self.prepared.source,
            &self.prepared.clips,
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
                dt: if p.held { 0. } else { dt },
                camera_forward: forward.to_array(),
                idle_choice: 0.,
            },
            None,
            &mut || {
                sop_world::models::avatar::AvatarIdleDraw::new(self.random.draw())
                    .expect("unit visual RNG")
            },
        )?;
        actor.packet = AvatarDrawPacket::new(
            &self.prepared.source,
            actor.controller.evaluator(),
            actor.controller.state().root,
            self.prepared.wardrobe.wear(actor.outfit)?,
            &self.prepared.phone,
            actor.controller.state().phone_visible,
        )?;
        Ok(())
    }
    /// Rebuild only the retained picture at Source FIGURE_SIZE. Logical root,
    /// action/RNG and its controller stay unchanged, including during Photo.
    pub fn picture_scale(&mut self, scale: f64) -> Result<()> {
        ensure!(
            scale == 1. || scale == 1.35,
            "unsupported Source civilian picture size"
        );
        if let Some(actor) = &mut self.actor {
            actor.packet = AvatarDrawPacket::new(
                &self.prepared.source,
                actor.controller.evaluator(),
                actor.controller.state().root * glam::DMat4::from_scale(glam::DVec3::splat(scale)),
                self.prepared.wardrobe.wear(actor.outfit)?,
                &self.prepared.phone,
                actor.controller.state().phone_visible,
            )?;
        }
        Ok(())
    }
    pub fn render(&self, renderer: &mut Renderer) -> Result<()> {
        if !renderer.city_avatars_ready() {
            return Ok(());
        }
        match &self.actor {
            Some(a) if self.donors.is_some() => {
                let donors = self.donors.as_ref().context("complete civilian catalogue")?;
                renderer.update_source_civilian_donors(
                    &donors.sources,
                    &[sop_render::city_avatars::DonorInstance {
                        donor: 9,
                        id: a.id,
                        packet: &a.packet,
                    }],
                )
            }
            Some(a) => renderer.update_warming_city_avatars(
                &self.prepared.source,
                &[sop_render::city_avatars::Instance {
                    id: a.id,
                    packet: &a.packet,
                }],
            ),
            None => {
                renderer.clear_city_avatars();
                Ok(())
            }
        }
    }
    /// The actual retained picture root and corrected left hand are shared with
    /// the drawn rig. Source uses logical turn for the canopy, not rig TURN.
    pub fn umbrella_hand(&self,id:CityActorId)->Result<Option<[f64;3]>>{
        let Some(actor)=self.actor.as_ref().filter(|a|a.id==id)else{return Ok(None);};
        let hand=self.prepared.source.rig.nodes.iter().position(|n|n.name=="Bip01_L_Hand").context("actual umbrella left hand absent")?;
        let root=glam::DMat4::from_cols_array_2d(&actor.packet.uniform().body.model.map(|c|c.map(f64::from)));
        let point=(root*actor.controller.evaluator().globals()[hand]).transform_point3(glam::DVec3::ZERO);
        ensure!(point.is_finite(),"actual current umbrella hand nonfinite");Ok(Some(point.to_array()))
    }
    pub fn instance(&self) -> Option<sop_render::city_avatars::Instance<'_>> {
        self.actor
            .as_ref()
            .map(|a| sop_render::city_avatars::Instance {
                id: a.id,
                packet: &a.packet,
            })
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"model":"male-adult-07","donors":self.donors.as_ref().map(|p|serde_json::json!({"loaded":14,"retained_cpu":p.retained_bytes()})),"prepared_cpu_bytes":self.prepared.retained_bytes(),
            "actor":self.actor.as_ref().map(|a|serde_json::json!({"id":a.id,"appearance":a.appearance,
                "outfit":a.outfit,"root":a.controller.state().root.to_cols_array(),
                "phase":a.controller.state().phase,"speed":a.controller.state().speed,
                "phone":a.controller.state().phone_visible,"controller_cpu_bytes":a.controller.retained_bytes()})),
            "visual_random_draws":self.random.draws(),"inspector":self.inspector.as_ref().map(|v|v.status())})
    }
}
/// Source avatarDyes.outfit: stable colours, no gameplay RNG or per-frame heap.
/// The one implementation lives in sop-world (shared with the player's body).
pub(crate) use sop_world::models::avatar::source_outfit as outfit;
