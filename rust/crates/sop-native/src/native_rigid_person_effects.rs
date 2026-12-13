//! One Source strongest-contact delivery policy shared by actual hosts.
//! No contact storage, person/body constructor, solver or clock lives here.
use crate::native_crowd::NativeCrowd;
use crate::native_physics::actors::{Contact, Key as ActorKey};
use anyhow::{Context, Result};
use sop_core::play::Game;
pub fn apply<'a, I: Iterator<Item = &'a Contact>>(
    stamp: (u64, u64),
    contacts: impl Fn() -> I,
    crowd: Option<&mut NativeCrowd>,
    traffic: Option<&crate::native_traffic::NativeTraffic>,
    game: &mut Game,
    random: &mut dyn FnMut() -> f64,
) -> Result<f64> {
    let mut crowd = crowd;
    let mut hurt: f64 = 0.;
    // Source excludes traffic-mode cars from the civilian leap. Still
    // consume the exact witness when every contact is traffic, and never
    // let one of those contacts hide an eligible second car.
    let strength = |c: &Contact| {
        if matches!(c.key, ActorKey::Person(_)) && c.closing_speed > 3.
            && c.source.is_some_and(|id| traffic.is_some_and(|t|
                t.vehicle(id).is_some() || t.retired_before_contacts(id))) {
            0.
        } else {
            c.closing_speed
        }
    };
    for (index, c) in contacts().enumerate() {
        if !matches!(c.key, ActorKey::Walker | ActorKey::Person(_)) { continue; }
        let speed = strength(c);
        if contacts().any(|other| other.key == c.key && strength(other) > speed)
            || contacts()
                .take(index)
                .any(|other| other.key == c.key && strength(other) == speed)
        {
            continue;
        }
        match c.key {
            ActorKey::Person(id) => {
                let crowd = crowd
                    .as_deref_mut()
                    .context("R2 required person owner disappeared")?;
                let state = crowd.contact_person(id).map(|p| p.0.state);
                let revision = crowd.contact_revision(id);
                match crowd
                    .rigid_contacts
                    .consume_with_revision(stamp, id, revision)?
                {
                    crate::native_crowd::rigid_contacts::Outcome::Live => {
                        let state = state.context("R2 witnessed live person absent")?;
                        if speed > 3. && state != sop_core::crowd::State::Down {
                            crowd.leap_contact(id, [c.normal[0], -c.normal[2]], random)?;
                        }
                    }
                    crate::native_crowd::rigid_contacts::Outcome::RetiredBeforeEffects
                    | crate::native_crowd::rigid_contacts::Outcome::ReusedBeforeEffects => {}
                }
            }
            ActorKey::Walker
                if c.closing_speed > 4.
                    // Closing speed can come entirely from SELF running into
                    // a parked car. Source also requires a moving vehicle.
                    && sop_core::interaction::distance(c.hatch_velocity[0], c.hatch_velocity[2]) > 4.
                    && !game.driving
                    && !game.boarding.active()
                    && game.walker.down <= 0.
                    && !game.walker.airborne() =>
            {
                game.walker.knock(
                    c.hatch_velocity[0] + c.normal[0] * 2.,
                    -c.hatch_velocity[2] - c.normal[2] * 2.,
                );
                hurt = hurt.max(c.closing_speed * 2.5);
            }
            _ => {}
        }
    }
    Ok(hurt)
}
