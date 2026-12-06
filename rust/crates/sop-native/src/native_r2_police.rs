//! Borrowed real responder owners in the existing R2 preflight/contact phases.
use crate::{
    GroundView,
    native_physics::actors::{Inputs, Key, Primitive, Snapshot},
    native_police_main,
    native_r2_host::PeoplePrimitives,
};
use anyhow::{Result, ensure};
use sop_core::{play::Ground, presentation::car_transform};

/// Consume only the exact opaque Source retirement notices. Other queued
/// contacts and body owners retain their order and lifetime.
pub(super) fn retirements(
    physics: &mut crate::native_physics_main::State,
    motion: &mut crate::native_motion::NativeMotion,
    police: &mut crate::native_police::State,
    epoch: u64,
) -> Result<()> {
    for slot in &mut police.r2_retired {
        let Some(key) = *slot else { continue };
        physics.retire_r2_car(
            epoch,
            match key {
                crate::native_motion::Key::Foreground => None,
                crate::native_motion::Key::City(id) => Some(id),
            },
        )?;
        motion.retire_external_body(key);
        *slot = None;
    }
    Ok(())
}
pub(super) fn return_far(
    physics: &mut crate::native_physics_main::State,
    police: Option<&mut crate::native_police::State>,
    motion: Option<&mut crate::native_motion::NativeMotion>,
    centres: [[f64; 2]; 2],
    world: &impl Ground,
    epoch: u64,
) -> Result<()> {
    let mut consider = |v: &mut sop_core::traffic::CityVehicle| -> Result<()> {
        if crate::native_physics::ridden::police_profile(&v.car)
            && v.car.external_motion.is_some()
            && centres.into_iter().all(|p| {
                (v.car.x - p[0]).abs() > 32. + v.car.speed() / 60.
                    || (v.car.y - p[1]).abs() > 32. + v.car.speed() / 60.
            })
            && crate::native_traffic::traffic_footprint_ready(world, &v.car)
        {
            physics.return_r2_police(epoch, v.id(), &mut v.car, &v.support.view(world))?;
        }
        Ok(())
    };
    if let Some(p) = police {
        for c in p.cars_mut() {
            consider(&mut c.vehicle)?;
        }
    }
    if let Some(m) = motion {
        for v in m.vehicles_mut() {
            consider(v)?;
        }
    }
    Ok(())
}
#[allow(clippy::too_many_arguments,reason="Existing responder/skin/Scene inputs plus the same prefix's authenticated missing-support output")]
pub(super) fn append(
    police: &mut native_police_main::State,
    world: &GroundView<'_>,
    input: &mut Inputs,
    near: &impl Fn(f64, f64, f64) -> bool,
    people: &PeoplePrimitives,
    renderer: Option<&sop_render::Renderer>,
    finite: &crate::native_ridden_host::Plan,
    support:&mut Option<crate::native_physics::driver::AdmissionSupport>,
) -> Result<Option<&'static str>> {
    if let Some(owner) = police.owner.as_mut() {
        if (owner
            .cars()
            .iter()
            .any(|c| near(c.vehicle.car.x, c.vehicle.car.y, c.vehicle.car.speed()))
            || owner.contact_officers().iter().any(|o| {
                near(
                    o.actor.point[0],
                    o.actor.point[1],
                    o.actor.velocity[0].hypot(o.actor.velocity[1]),
                )
            }))
            && renderer.is_none_or(|r| {
                !r.police_cars_ready(&owner.assets().bodies)
                    || !owner.assets().roles().iter().all(|role|r.police_people_ready_for(&role.source))
                    || !r.near_city_drivers_ready()
            })
        {
            return Ok(Some("actual_police_model_picture_owner"));
        }
        for chase in owner.cars() {
            let v = &chase.vehicle;
            if finite.contains(v.id()) || !near(v.car.x, v.car.y, v.car.speed()) {
                continue;
            }
            if let Some(reason) =
                crate::native_physics::actors::legacy_car_consumer(&v.car, chase.held, world)
                    .map_err(|e| anyhow::anyhow!("R2 chase consumer: {e:?}"))?
            {
                crate::native_ridden_host::consumer_support(v,reason,support)?;
                return Ok(Some(reason));
            }
            let pose = if chase.held {
                chase.transform
            } else {
                match car_transform(&v.car, &v.support, world) {
                    Ok(p) => p,
                    Err(sop_core::presentation::ExtractError::Unready) => {
                        return Ok(Some("actual_chase_support"));
                    }
                    Err(e) => anyhow::bail!("R2 chase pose: {e:?}"),
                }
            };
            input
                .push(super::native_r2_host::car_snapshot(
                    crate::native_motion::Key::City(v.id()),
                    &v.car,
                    pose.render_matrix_f64().to_cols_array_2d(),
                    chase.held,
                ))
                .map_err(|e| anyhow::anyhow!("R2 local chase envelope: {e:?}"))?;
        }
        let assets = owner.assets().clone();
        for o in owner.officers_mut() {
            if !near(
                o.actor.point[0],
                o.actor.point[1],
                o.actor.velocity[0].hypot(o.actor.velocity[1]),
            ) {
                continue;
            }
            if o.held
                || o.support.height.is_none()
                || !world.ready(o.actor.point[0], o.actor.point[1])
            {
                return Ok(Some("actual_officer_support"));
            }
            let role=o.role();
            let bounds = crate::native_police::r2_bounds::bounds(
                &mut o.r2_bounds,
                assets.role(role),
                &o.controller,
            )?;
            let half = std::array::from_fn(|a| (bounds[1][a] - bounds[0][a]) / 2.);
            let offset = std::array::from_fn(|a| (bounds[1][a] + bounds[0][a]) / 2.);
            let matrix = glam::DMat4::from_rotation_translation(
                glam::DQuat::from_rotation_y(o.actor.heading)
                    * sop_world::models::avatar::avatar_front(),
                glam::DVec3::new(
                    o.actor.point[0],
                    o.support.height.unwrap(),
                    -o.actor.point[1],
                ),
            )
            .to_cols_array_2d();
            input
                .push(Snapshot {
                    key: Key::ExternalPerson(o.id()),
                    primitive: Primitive::Box { half, offset },
                    matrix,
                    velocity: [o.actor.velocity[0], 0., -o.actor.velocity[1]],
                    angular_velocity: [0.; 3],
                    mass: 0.,
                })
                .map_err(|e| anyhow::anyhow!("R2 local officer envelope: {e:?}"))?;
        }
    }
    if let Some(i) = police.inspector.as_ref()
        && let (Some(id), Some(p)) = (i.id(), i.core.person.as_ref())
        && near(p.point[0], p.point[1], p.velocity[0].hypot(p.velocity[1]))
    {
        if i.support.height.is_none() || !world.ready(p.point[0], p.point[1]) {
            return Ok(Some("actual_inspector_support"));
        }
        let matrix = glam::DMat4::from_rotation_translation(
            glam::DQuat::from_rotation_y(p.heading),
            glam::DVec3::new(p.point[0], i.support.height.unwrap(), -p.point[1]),
        )
        .to_cols_array_2d();
        input
            .push(Snapshot {
                key: Key::ExternalPerson(id),
                primitive: people.primitive(p.down > 0., p.animation),
                matrix,
                velocity: [p.velocity[0], 0., -p.velocity[1]],
                angular_velocity: [0.; 3],
                mass: 0.,
            })
            .map_err(|e| anyhow::anyhow!("R2 local inspector envelope: {e:?}"))?;
    }
    Ok(None)
}
pub(super) fn begin(
    police: &mut native_police_main::State,
    medical: Option<&mut crate::native_medical::State>,
    fire: Option<&mut crate::native_fire::State>,
    refuse: Option<&mut dyn crate::native_person_contacts::ExternalPeople>,
    input: &Inputs,
    stamp: (u64, u64),
) -> Result<()> {
    let mut officers = [None; 8];
    let mut inspector = [None; 8];
    let mut n = 0;
    for s in input.iter() {
        if let Key::ExternalPerson(id) = s.key {
            if refuse.as_deref().is_some_and(|r|r.person(crate::native_person_contacts::ExternalKey{id,owner:crate::native_person_contacts::ExternalOwner::Dustman}).is_some())||medical.as_deref().is_some_and(|m|m.crew().iter().any(|m|m.id()==id))||fire.as_deref().is_some_and(|f|f.crew().iter().any(|f|f.id()==id)){continue;}
            if police
                .inspector
                .as_ref()
                .is_some_and(|i| i.id() == Some(id))
            {
                ensure!(inspector[0].is_none(), "R2 duplicate Inspector lease");
                inspector[0] = Some(id);
            } else {
                ensure!(
                    n < officers.len()
                        && police
                            .owner
                            .as_ref()
                            .is_some_and(|p| p.contact_officers().iter().any(|o| o.id() == id)),
                    "R2 actual officer witness"
                );
                officers[n] = Some(id);
                n += 1;
            }
        }
    }
    if let Some(p) = police.owner.as_mut() {
        p.r2_people.begin(stamp, officers)?;
    }
    if let Some(i) = police.inspector.as_mut() {
        i.r2_people.begin(stamp, inspector)?;
    }
    if let Some(m)=medical{m.begin_r2_people(input,stamp)?;}
    if let Some(f)=fire{f.begin_r2_people(input,stamp)?;}
    if let Some(r)=refuse{r.prepare_rigid(stamp,&|id|input.iter().any(|s|s.key==Key::ExternalPerson(id)))?;}
    Ok(())
}
#[allow(
    clippy::too_many_arguments,
    reason = "Actual one-Scene receipts and existing Source contact owners stay borrowed"
)]
pub(super) fn effects<H: crate::native_motion::HostBodies, E: crate::native_police::Environment>(
    physics: &crate::native_physics_main::State,
    owner: &mut crate::native_police::ContactOwner<'_, '_, H, E>,
    contacts: &mut crate::native_person_contacts::NativePersonContacts,
    crowd: &crate::native_crowd::NativeCrowd,
    motion: &crate::native_motion::NativeMotion,
    ground: &impl Ground,
    random: &mut dyn FnMut() -> f64,
) -> Result<()> {
    use crate::{
        native_crowd::rigid_contacts::Outcome,
        native_motion::{HostBodies, Key as CarKey},
        native_person_contacts::{PeopleHost, RigidExternalContact},
    };
    let stamp = physics.r2_contacts_stamp()?;
    for (index, c) in physics.r2_contacts().enumerate() {
        let Key::ExternalPerson(id) = c.key else {
            continue;
        };
        if physics
            .r2_contacts()
            .any(|o| o.key == c.key && o.closing_speed > c.closing_speed)
            || physics
                .r2_contacts()
                .take(index)
                .any(|o| o.key == c.key && o.closing_speed == c.closing_speed)
        {
            continue;
        }
        let key = owner
            .r2_key(id)
            .ok_or_else(|| anyhow::anyhow!("R2 full-ID external person witness absent"))?;
        let live = owner.person(key).is_some();
        if owner.consume_r2(stamp, key, live)? == Outcome::RetiredBeforeEffects {
            continue;
        }
        let car = c.source.map_or(CarKey::Foreground, CarKey::City);
        let body = owner.host().body(car).map(|b| (b.car, b.support.height));
        let actual = body
            .or_else(|| match car {
                CarKey::City(id) => owner
                    .traffic
                    .vehicle(id)
                    .or_else(|| motion.vehicle(id))
                    .map(|v| (&v.car, v.support.height)),
                _ => None,
            });
        let Some((actual,height))=actual else {
            if matches!(car,CarKey::City(id) if owner.host().retired_before_contacts(id)||owner.traffic.retired_before_contacts(id)){continue;}
            anyhow::bail!("R2 external-person actual car owner absent");
        };
        let mut capsule = sop_core::person_contact::Capsule::from_car(actual, height)?;
        capsule.velocity = [c.hatch_velocity[0], -c.hatch_velocity[2]];
        capsule.speed = c.closing_speed;
        contacts.rigid_external(
            owner,
            crowd,
            ground,
            RigidExternalContact {
                person: key,
                car,
                velocity: capsule.velocity,
                normal: [c.normal[0], -c.normal[2]],
                speed: c.closing_speed,
                capsule,
            },
            random,
        )?;
    }
    Ok(())
}
