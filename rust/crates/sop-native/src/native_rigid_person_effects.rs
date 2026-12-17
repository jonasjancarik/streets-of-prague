//! One Source strongest-contact delivery policy shared by actual hosts.
//! No contact storage, person/body constructor, solver or clock lives here.
use crate::native_crowd::NativeCrowd;
use crate::native_physics::actors::{Contact, Key as ActorKey};
use anyhow::{Context, Result};
use sop_core::play::Game;
#[derive(Clone,Copy,Debug)]
pub(crate) struct WalkerImpact {
    pub car:crate::native_motion::Key,
    pub point:[f64;2],
    pub speed:f64,
    pub mass:f64,
}
impl WalkerImpact {
    pub fn damage(self)->f64 { self.speed * 2.5 }
    pub fn crash(self)->crate::native_person_contacts::Event {
        crate::native_person_contacts::Event::PersonCrash{
            victim:None,car:self.car,point:self.point,speed:self.speed,mass:self.mass,
        }
    }
}

pub fn apply<'a, I: Iterator<Item = &'a Contact>>(
    stamp: (u64, u64),
    contacts: impl Fn() -> I,
    crowd: Option<&mut NativeCrowd>,
    traffic: Option<&crate::native_traffic::NativeTraffic>,
    game: &mut Game,
    random: &mut dyn FnMut() -> f64,
) -> Result<Option<WalkerImpact>> {
    let mut crowd = crowd;
    let mut impact = None;
    // Source excludes traffic-mode cars from the civilian leap. Still
    // consume the exact witness when every contact is traffic, and never
    // let one of those contacts hide an eligible second car.
    let strength = |c: &Contact| {
        if matches!(c.key, ActorKey::Person(_)) && c.car_speed() > 3.
            && c.source.is_some_and(|id| traffic.is_some_and(|t|
                t.vehicle(id).is_some() || t.retired_before_contacts(id))) {
            0.
        } else {
            c.car_speed()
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
                if speed > 4.
                    && !game.driving
                    && !game.boarding.active()
                    && game.walker.down <= 0.
                    && !game.walker.airborne() =>
            {
                game.walker.knock(
                    c.car_velocity[0] + c.normal[0] * 2.,
                    c.car_velocity[1] - c.normal[2] * 2.,
                );
                impact=Some(WalkerImpact{
                    car:c.source.map_or(crate::native_motion::Key::Foreground,crate::native_motion::Key::City),
                    point:[game.walker.x,game.walker.y],
                    speed,
                    mass:c.car_mass,
                });
            }
            _ => {}
        }
    }
    Ok(impact)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn walker_damage_uses_the_moving_car_not_closing_or_yaw_speed() {
        let parked = Contact {
            source: None, already_solved:false, key:ActorKey::Walker,
            point:[0.;3], normal:[1.,0.,0.], impulse:[1.,0.,0.],
            closing_speed:8., mass:75.,car_mass:1100.,car_velocity:[0.;2],
            hatch_velocity:[8.,0.,0.],other_velocity:[-8.,0.,0.],
        };
        let mut game=Game::default();
        game.driving=false;
        let mut no_rng=||panic!("walker knock must not consume a crowd draw");
        assert!(apply((1,1),||std::iter::once(&parked),None,None,&mut game,&mut no_rng).unwrap().is_none());
        let glancing=Contact{car_velocity:[3.,4.],closing_speed:1.,..parked};
        let contacts=[parked,glancing];
        let hit=apply((1,2),||contacts.iter(),None,None,&mut game,&mut no_rng).unwrap().unwrap();
        assert_eq!(hit.damage(),12.5);
        assert!(matches!(hit.crash(),crate::native_person_contacts::Event::PersonCrash{victim:None,speed:5.,mass:1100.,..}));
        assert!(apply((1,3),||contacts.iter(),None,None,&mut game,&mut no_rng).unwrap().is_none());
    }
}
