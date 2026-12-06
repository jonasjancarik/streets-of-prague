//! Borrowed Police consumers on the same City/Scene/contact phase.
use super::*;
use anyhow::Context;

use sop_core::play::Ground;
use sop_physics::actors::{Key,Primitive,Snapshot};
impl City{
    pub(super) fn prepare_police_people(&mut self,scene:&sop_physics::Scene,input:&mut sop_physics::actors::Inputs,world:&impl Ground)->Result<bool>{
        let Some(police)=self.wanted.police_mut()else{return Ok(true)};
        let assets=police.owner.assets().clone();
        for officer in police.owner.officers_mut(){
            // The existing canonical skin consumer refuses any coordinate
            // outside +/-6m. Its containing horizontal radius plus this real
            // step's motion is the conservative unknown-height broad phase.
            let radius=6.*std::f64::consts::SQRT_2+officer.actor.velocity[0].hypot(officer.actor.velocity[1])/60.;
            if !scene.r2_person_unknown_relevant(self.epoch,officer.id(),officer.actor.point,radius).map_err(|e|anyhow::anyhow!("Police actual person relevance: {e:?}"))?{continue;}
            let point=officer.actor.point;
            let Some(height)=officer.support.height.filter(|h|h.is_finite())else{self.people_support=Some([[point[0]-8.,point[1]-8.],[point[0]+8.,point[1]+8.]]);self.wait=Some("actual_officer_support");return Ok(false)};
            if officer.held||!world.ready(point[0],point[1]){self.people_support=Some([[point[0]-8.,point[1]-8.],[point[0]+8.,point[1]+8.]]);self.wait=Some("actual_officer_support");return Ok(false);}
            let role=officer.role();
            let bounds=crate::native_police::r2_bounds::bounds(&mut officer.r2_bounds,assets.role(role),&officer.controller)?;
            let candidate=Snapshot{
                key:Key::ExternalPerson(officer.id()),
                primitive:Primitive::Box{half:std::array::from_fn(|a|(bounds[1][a]-bounds[0][a])/2.),offset:std::array::from_fn(|a|(bounds[1][a]+bounds[0][a])/2.)},
                matrix:glam::DMat4::from_rotation_translation(glam::DQuat::from_rotation_y(officer.actor.heading)*sop_world::models::avatar::avatar_front(),glam::DVec3::new(point[0],height,-point[1])).to_cols_array_2d(),
                velocity:[officer.actor.velocity[0],0.,-officer.actor.velocity[1]],angular_velocity:[0.;3],mass:0.,
            };
            if scene.r2_person_proxy_relevant(self.epoch,&candidate).map_err(|e|anyhow::anyhow!("Police actual skin relevance: {e:?}"))?{
                input.push_primary(candidate,&self.ids).map_err(|e|anyhow::anyhow!("Police same-primary skin union: {e:?}"))?;
            }
        }
        if let Some(inspector)=police.inspector.as_ref()&&let (Some(id),Some(person))=(inspector.id(),inspector.core.person.as_ref()){
            let people=self.primitives.as_ref().context("same canonical person primitives")?;
            let primitive=people.primitive(person.down>0.,person.animation);
            let radius=match primitive{Primitive::Capsule{radius,..}|Primitive::Cylinder{radius,..}=>radius,Primitive::Box{half,offset}=>half[0].hypot(half[2])+offset[0].hypot(offset[2])}+person.velocity[0].hypot(person.velocity[1])/60.;
            if scene.r2_person_unknown_relevant(self.epoch,id,person.point,radius).map_err(|e|anyhow::anyhow!("Inspector actual relevance: {e:?}"))?{
                let point=person.point;
                if inspector.support.height.is_none()||!world.ready(point[0],point[1]){self.people_support=Some([[point[0]-8.,point[1]-8.],[point[0]+8.,point[1]+8.]]);self.wait=Some("actual_inspector_support");return Ok(false);}
                if let Some(snapshot)=inspector.rigid_snapshot(people)?&&scene.r2_person_proxy_relevant(self.epoch,&snapshot).map_err(|e|anyhow::anyhow!("Inspector actual rigid relevance: {e:?}"))?{
                    input.push_primary(snapshot,&self.ids).map_err(|e|anyhow::anyhow!("Inspector same-primary rigid union: {e:?}"))?;
                }
            }
        }
        Ok(true)
    }
    pub(super) fn begin_police_people(&mut self,input:&sop_physics::actors::Inputs,stamp:(u64,u64))->Result<()>{
        if let Some(police)=self.wanted.police_mut(){
            police.owner.begin_r2_people(stamp,&|id|input.iter().any(|s|s.key==Key::ExternalPerson(id)))?;
            if let Some(inspector)=police.inspector.as_deref_mut(){
                let mut ids=[None;8];ids[0]=inspector.id().filter(|id|input.iter().any(|s|s.key==Key::ExternalPerson(*id)));
                inspector.r2_people.begin(stamp,ids)?;
            }
        }
        Ok(())
    }
    pub(crate) fn police_target(owner:&crate::van::Owner,game:&sop_core::play::Game,world:&impl Ground)->Result<sop_core::police::Target>{
        // Native police_main::target: the current controlled key, which is the
        // unleased Source Original until a city full-ID is actually controlled.
        let body=if game.driving{Some(owner.controlled_body(game)?)}else{None};
        Ok(crate::native_police::target_body(game,body,world)?)
    }
}
