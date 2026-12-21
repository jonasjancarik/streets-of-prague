//! Cached exact Source wheel coefficients and bounded same-step rolling scrub.
use super::{Error,raycast_vehicle::RaycastVehicle};
#[cfg(test)] use super::raycast_vehicle::FIXED_DT;
use sop_core::{damage::WheelDamage,driving::Car};
use rapier3d_f64::{math::Vector,pipeline::PhysicsWorld};
#[derive(Clone,Copy,Debug)]
pub(super) struct Cache{pub version:u64,pub wheels:[WheelDamage;4]}
const _:()=assert!(std::mem::size_of::<Cache>()==104 && std::mem::size_of::<Option<Cache>>()==112);
impl Cache{
    pub fn preview(last:Option<Self>,car:&Car)->Result<Self,Error>{
        let c=car.four_wheel().ok_or(Error::ForeignSource)?;
        let dents=car.damage_state().ok_or(Error::ForeignSource)?;
        if let Some(last)=last&&last.version==dents.version(){return Ok(last);}
        Ok(Self{version:dents.version(),wheels:dents.wheel_dynamics(c.axles).map_err(|_|Error::Invalid)?})
    }
}
/// Uses the current controller's real ray/load and already spent friction room.
/// No extra controller update, world step, pose write or allocated work table.
pub(super) fn scrub(vehicle:&mut RaycastVehicle,world:&mut PhysicsWorld,damage:[WheelDamage;4],mass:f64,front_share:f64)->Result<(),Error>{
    if !damage.iter().any(|w|w.scrub>0.){return Ok(());}
    let dt=world.integration_parameters.dt;
    let handle=vehicle.chassis_handle();
    if world.bodies[handle].is_sleeping(){return Ok(());}
    if vehicle.controller().wheels().len()!=4{return Err(Error::Backend);}
    for (i,d) in damage.into_iter().enumerate(){
        if d.scrub==0.{continue;}
        let w=&vehicle.controller().wheels()[i];let hit=w.raycast_info();
        if !hit.is_in_contact||hit.ground_object.is_none(){continue;}
        let normal=hit.contact_normal_ws;let axle=w.axle();let projected=(axle-normal*axle.dot(normal)).normalize_or_zero();
        let forward=normal.cross(projected).normalize_or_zero();let point=hit.contact_point_ws;
        let load=w.wheel_suspension_force.min(w.max_suspension_force).min(mass*9.81*if i<2{front_share/2.}else{(1.-front_share)/2.}*3.5).max(0.);
        let max=w.wheel_suspension_force*dt*w.friction_slip;
        let previous=w.forward_impulse;
        let ground=hit.ground_object.and_then(|h|world.colliders.get(h)).and_then(|c|c.parent());
        let ground_v=ground.and_then(|h|world.bodies.get(h)).map_or(Vector::ZERO,|b|b.velocity_at_point(point));
        let speed=(world.bodies[handle].velocity_at_point(point)-ground_v).dot(forward);
        // Actual chassis point response, including rotational inertia and any
        // locked translational axes. The stop bound cannot reverse this slip.
        let body=&world.bodies[handle];let props=body.mass_properties();
        let arm=(point-body.center_of_mass()).cross(forward);
        let inverse_mass=forward.dot(props.effective_inv_mass*forward)+arm.dot(props.effective_world_inv_inertia*arm);
        let (wanted,delta)=extra_impulse(d.scrub,load,max,w.side_impulse,previous,speed,inverse_mass,dt)?;
        if delta!=0.{
            // Same chassis-side friction authority as the existing Rapier wheel
            // impulse pass; ground/body contacts remain in the sole world solve.
            world.bodies[handle].apply_impulse_at_point(forward*delta,point,false);
            vehicle.controller_mut().wheels_mut()[i].forward_impulse=wanted;
        }
    }
    Ok(())
}
/// Extra rolling loss spends only the current ray's remaining friction ellipse.
/// Rapier's actual forward/side factors are .5 and1. Existing overspent impulses
/// are untouched here; a scrub request cannot acquire unrelated braking force.
#[allow(clippy::too_many_arguments,reason="Explicit wheel friction and solver duration")]
fn extra_impulse(scrub:f64,load:f64,max:f64,side:f64,previous:f64,speed:f64,inverse_mass:f64,dt:f64)->Result<(f64,f64),Error>{
    if ![scrub,load,max,side,previous,speed,inverse_mass].into_iter().all(f64::is_finite)
        ||!(0. ..=0.35).contains(&scrub)||load<0.||max<0.||inverse_mass<0.{return Err(Error::Invalid);}
    let available=(max*max-side*side).max(0.).sqrt()*2.;
    if !available.is_finite(){return Err(Error::Invalid);}
    if scrub==0.||load==0.||speed==0.||inverse_mass==0.||previous.abs()>available{return Ok((previous,0.));}
    let magnitude=(scrub*load*dt).min(speed.abs()/inverse_mass);
    let wanted=(previous-speed.signum()*magnitude).clamp(-available,available);
    let delta=wanted-previous;
    if !delta.is_finite()||delta*speed>0.{return Err(Error::Invalid);}
    Ok((wanted,delta))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn current_load_scrub_spends_remaining_friction_without_reversing_slip(){
        for speed in [-6.,0.,6.]{for side in [-9.,0.,9.]{for previous in [-4.,0.,4.]{
            let (wanted,delta)=extra_impulse(0.35,100.,10.,side,previous,speed,0.01,FIXED_DT).unwrap();
            assert!(delta*speed<=0. && delta.abs()<=0.35*100.*FIXED_DT+1e-12);
            assert!(delta.abs()<=speed.abs()/0.01+1e-12);
            assert!((wanted*0.5).powi(2)+side.powi(2)<=100.+1e-12);
        }}}
        assert_eq!(extra_impulse(0.35,0.,10.,0.,0.,6.,0.01,FIXED_DT).unwrap(),(0.,0.));
        assert_eq!(extra_impulse(0.35,100.,1.,0.,8.,6.,0.01,FIXED_DT).unwrap(),(8.,0.));
        assert!(extra_impulse(0.35,100.,f64::NAN,0.,0.,6.,0.01,FIXED_DT).is_err());
        assert!(extra_impulse(0.35,100.,1.,0.,0.,6.,-1.,FIXED_DT).is_err());
    }
}
