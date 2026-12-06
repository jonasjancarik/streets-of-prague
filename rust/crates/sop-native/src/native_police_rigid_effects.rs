//! Exact existing Native external-person effect delivery over borrowed contacts.
//! No second contact storage, actor/body owner, simulation or RNG stream.
use crate::native_physics::actors::{Contact,Key};
use sop_core::play::Ground;
use anyhow::Result;
#[allow(clippy::too_many_arguments,reason="Actual one-Scene receipts and existing Source contact owners stay borrowed")]
pub(crate) fn apply<'c,H:crate::native_motion::HostBodies,E:crate::native_police::Environment,I:Iterator<Item=&'c Contact>>(
    stamp:(u64,u64),read:impl Fn()->I,
    owner:&mut crate::native_police::ContactOwner<'_, '_, H,E>,
    contacts:&mut crate::native_person_contacts::NativePersonContacts,
    crowd:&crate::native_crowd::NativeCrowd,motion:&crate::native_motion::NativeMotion,
    ground:&impl Ground,random:&mut dyn FnMut()->f64,
)->Result<()>{
    use crate::{
        native_crowd::rigid_contacts::Outcome,
        native_motion::{HostBodies, Key as CarKey},
        native_person_contacts::{PeopleHost, RigidExternalContact},
    };
    for (index, c) in read().enumerate() {
        let Key::ExternalPerson(id) = c.key else {
            continue;
        };
        if read()
            .any(|o| o.key == c.key && o.closing_speed > c.closing_speed)
            || read()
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
