//! Cached exact Source wheel coefficients and bounded same-step rolling scrub.
use super::{Error,raycast_vehicle::{RaycastVehicle,FIXED_DT}};
use sop_core::{damage::WheelDamage,driving::Car};
use rapier3d_f64::{math::Vector,pipeline::PhysicsWorld};
#[derive(Clone,Copy,Debug)]
pub(super) struct Cache{pub version:u64,pub wheels:[WheelDamage;4]}
impl Cache{
    pub fn preview(last:Option<Self>,car:&Car)->Result<Self,Error>{
        let c=car.four_wheel().ok_or(Error::ForeignSource)?;
        if let Some(last)=last&&last.version==c.dents.version(){return Ok(last);}
        Ok(Self{version:c.dents.version(),wheels:c.dents.wheel_dynamics(c.axles).map_err(|_|Error::Invalid)?})
    }
}
/// Uses the current controller's real ray/load and already spent friction room.
/// No extra controller update, world step, pose write or allocated work table.
pub(super) fn scrub(vehicle:&mut RaycastVehicle,world:&mut PhysicsWorld,damage:[WheelDamage;4],mass:f64,front_share:f64)->Result<(),Error>{
    if !damage.iter().any(|w|w.scrub>0.){return Ok(());}
    let handle=vehicle.chassis_handle();
    for (i,d) in damage.into_iter().enumerate(){
        if d.scrub==0.{continue;}
        let w=&vehicle.controller().wheels()[i];let hit=w.raycast_info();
        if !hit.is_in_contact||hit.ground_object.is_none(){continue;}
        let normal=hit.contact_normal_ws;let axle=w.axle();let projected=(axle-normal*axle.dot(normal)).normalize_or_zero();
        let forward=normal.cross(projected).normalize_or_zero();let point=hit.contact_point_ws;
        let load=w.wheel_suspension_force.min(w.max_suspension_force).min(mass*9.81*if i<2{front_share/2.}else{(1.-front_share)/2.}*3.5).max(0.);
        let max=w.wheel_suspension_force*FIXED_DT*w.friction_slip;
        // Rapier's actual forward/side ellipse uses factors .5 and1.
        let available=((max*max-w.side_impulse*w.side_impulse).max(0.)).sqrt()*2.;
        let previous=w.forward_impulse;
        let ground=hit.ground_object.and_then(|h|world.colliders.get(h)).and_then(|c|c.parent());
        let ground_v=ground.and_then(|h|world.bodies.get(h)).map_or(Vector::ZERO,|b|b.velocity_at_point(point));
        let speed=(world.bodies[handle].velocity_at_point(point)-ground_v).dot(forward);
        let magnitude=(d.scrub*load*FIXED_DT).min(speed.abs()*mass/4.);
        let wanted=(previous-speed.signum()*magnitude).clamp(-available,available);
        let delta=wanted-previous;
        if ![load,max,available,speed,delta].into_iter().all(f64::is_finite){return Err(Error::Invalid);}
        if delta!=0.{
            // Same chassis-side friction authority as the existing Rapier wheel
            // impulse pass; ground/body contacts remain in the sole world solve.
            world.bodies[handle].apply_impulse_at_point(forward*delta,point,false);
            vehicle.controller_mut().wheels_mut()[i].forward_impulse=wanted;
        }
    }
    Ok(())
}