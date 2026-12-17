//! Source main.ts interact() and enterOrExit(false). Only an available
//! interaction may consume E. Each owner checks and commits at most once.
use crate::{App, MissionRequest};
use anyhow::Result;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    Exchange,
    Bus,
    Taxi,
    Aircraft,
    Boat,
    Funicular,
    Ferry,
    Tram,
    Metro,
}

// main.ts streetLevel and people.ts onRoof. A bridge deck is a valid
// transit platform. The individual owner still checks proximity, height
// (boats), stop state, admission and its actual passenger contract.
pub(super) fn street_level(game: &crate::Game) -> bool {
    game.walker.flight.is_none() && game.walker_support.level != Some(sop_core::support::ROOFTOP)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Offer {
    Boat,
    Funicular,
    Ferry,
}

// Proximity is only an offer on foot. Do not query another platform
// through the hidden walking actor during a ride or a boarding handoff.
pub(super) fn nearby_offer(
    eligible: bool,
    boat: impl FnOnce() -> bool,
    cabin: impl FnOnce() -> bool,
    ferry: impl FnOnce() -> bool,
) -> Option<Offer> {
    if !eligible { None }
    else if boat() { Some(Offer::Boat) }
    else if cabin() { Some(Offer::Funicular) }
    else if ferry() { Some(Offer::Ferry) }
    else { None }
}

#[test]
fn active_seats_skip_shore_queries_and_eligible_offers_follow_interaction_order() {
    use Offer::*;
    assert_eq!(nearby_offer(false,|| panic!(),|| panic!(),|| panic!()),None);
    assert_eq!(nearby_offer(true,|| true,|| panic!(),|| panic!()),Some(Boat));
    assert_eq!(nearby_offer(true,|| false,|| true,|| panic!()),Some(Funicular));
    assert_eq!(nearby_offer(true,|| false,|| false,|| true),Some(Ferry));
    assert_eq!(nearby_offer(true,|| false,|| false,|| false),None);
}

fn on_foot<E>(
    roof: bool,
    airborne: bool,
    mut run: impl FnMut(Action) -> Result<bool, E>,
) -> Result<Option<bool>, E> {
    use Action::*;
    // A handoff's own near() predicate precedes every vehicle query. Roof
    // access is possible for helicopters, never for street vehicles below.
    if run(Exchange)? {
        return Ok(Some(true));
    }
    if airborne {
        return Ok(Some(false));
    }
    if !roof && (run(Bus)? || run(Taxi)?) {
        return Ok(Some(true));
    }
    if run(Aircraft)? {
        return Ok(Some(true));
    }
    if roof {
        return Ok(Some(false));
    }
    for action in [Boat, Funicular, Ferry, Tram, Metro] {
        if run(action)? {
            return Ok(Some(true));
        }
    }
    Ok(None)
}

impl App {
    // A published parcel action addresses only Exchange. If proximity changed
    // since the picture, the live mission owner refuses it without trying a car.
    pub(super) fn parcel_button(&mut self, step: crate::native_mission_hud::Handoff) -> Result<()> {
        if self.transit_on_foot() && !self.game.boarding.active()
            && !self.taxi.interaction_held() && !self.player_air.pending()
            && !self.game.paused && !self.police.active() && !self.metro_trip.active()
            && self.recovery.state.frozen <= 0. && self.recovery.pending.is_none()
            && self.city_continuation.is_none() && self.tram_service.takeover.is_none()
            && self.mission_ready()
            && self.missions.as_ref().is_some_and(|m| {
                m.pointer_card().is_some() && m.handoff_prompt() == Some(step)
            })
        {
            self.mission_request(MissionRequest::Exchange)?;
        }
        Ok(())
    }

    pub(super) fn interact_passenger_or_foot(&mut self) -> Result<Option<bool>> {
        if self.taxi.interaction_held() || self.player_air.pending() {
            return Ok(Some(false));
        }
        // An existing passenger can only act on their own ride. A failed
        // landing query must never offer another boarding or a street car.
        if self.taxi.riding() {
            return Ok(Some(self.taxi_interact()));
        }
        if self.bus_service.active() {
            return self.bus_interact().map(Some);
        }
        if self.funicular.active() {
            return self.funicular_interact().map(Some);
        }
        if self.ferries.active() {
            return self.ferry_interact().map(Some);
        }
        if self.tram_service.active() {
            return self.tram_interact().map(Some);
        }
        if self.boats.active() {
            return self.boat_interact().map(Some);
        }
        if self.player_air.active() {
            return self.player_air_interact().map(Some);
        }
        if self.game.driving || self.game.boarding.active() {
            return Ok(None);
        }
        let roof = self.game.walker_support.level == Some(sop_core::support::ROOFTOP);
        on_foot(
            roof,
            self.game.walker.flight.is_some(),
            |action| match action {
                Action::Exchange
                    if self
                        .missions
                        .as_ref()
                        .is_some_and(|r| r.has_pedestrian_handoff()) =>
                {
                    self.mission_request(MissionRequest::Exchange)
                }
                Action::Exchange => Ok(false),
                Action::Bus => self.bus_interact(),
                Action::Taxi => Ok(self.taxi_interact()),
                Action::Aircraft => self.player_air_interact(),
                Action::Boat => self.boat_interact(),
                Action::Funicular => self.funicular_interact(),
                Action::Ferry => self.ferry_interact(),
                Action::Tram => self.tram_interact(),
                Action::Metro => self.try_metro_entry(),
            },
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;
    #[test]
    fn bridge_and_underpass_platforms_are_not_roofs() {
        let mut game = crate::Game::default();
        for level in [None, Some(-2), Some(0), Some(1), Some(4)] {
            game.walker_support.level = level;
            assert!(street_level(&game));
        }
        game.walker_support.level = Some(sop_core::support::ROOFTOP);
        assert!(!street_level(&game));
    }
    #[test]
    fn overlapping_encounters_do_not_produce_duplicate_interactions() {
        let order = [
            Exchange, Bus, Taxi, Aircraft, Boat, Funicular, Ferry, Tram, Metro,
        ];
        for mask in 0..1usize << order.len() {
            let mut calls = Vec::new();
            let consumed = on_foot(false, false, |a| {
                calls.push(a);
                Ok::<_, ()>(mask & (1 << (calls.len() - 1)) != 0)
            })
            .unwrap();
            let count = if mask == 0 {
                order.len()
            } else {
                mask.trailing_zeros() as usize + 1
            };
            assert_eq!(calls, &order[..count]);
            assert_eq!(consumed, (mask != 0).then_some(true));
        }
    }
    #[test]
    fn rooftop_flight_and_unready_platform_never_fall_through_to_ground() {
        for (roof, flight, expected) in [
            (true, false, &[Exchange, Aircraft][..]),
            (false, true, &[Exchange][..]),
        ] {
            let mut seen = Vec::new();
            assert_eq!(
                on_foot(roof, flight, |a| {
                    seen.push(a);
                    Ok::<_, ()>(false)
                })
                .unwrap(),
                Some(false)
            );
            assert_eq!(seen, expected);
        }
        assert_eq!(
            on_foot(false, false, |a| match a {
                Exchange => Ok(false),
                Bus => Err("platform"),
                _ => panic!("queried after wait"),
            }),
            Err("platform")
        );
    }
}

/// An occupied seat owns one outstanding E edge. The owning state clears it on
/// scene reset, successful departure or a new boarding.
#[derive(Clone,Copy,Debug,serde::Serialize)]
pub(crate) struct ShoreExit {
    pub seat:usize,
    pub stop:usize,
    pub bounds:[[f64;2];2],
}
impl ShoreExit {
    pub(crate) fn interest(self)->([f64;2],[f64;2]){
        // The inspector can step 1.5 m from the last candidate.
        (self.bounds[0].map(|v|v-0.5),self.bounds[1].map(|v|v+0.5))
    }
}

pub(super) fn inspector_support(world:&impl sop_core::play::Ground,at:[f64;2],heading:f64)->bool{
    [0.,1.,-1.].into_iter().all(|side|{
        let angle=heading+side*std::f64::consts::FRAC_PI_2;
        let d=if side==0.{0.}else{1.5};
        let x=at[0]+angle.cos()*d;let y=at[1]+angle.sin()*d;
        world.ready(x,y)||(side!=0. && world.outside_coverage(x,y))
    })
}

/// Match the five samples in play::foot_blocked. Unknown support must
/// not send the player through the other door instead.
pub(crate) fn foot_support_known(world:&impl sop_core::play::Ground,[x,y]:[f64;2])->bool{
    [[0.,0.],[0.3,0.],[-0.3,0.],[0.,0.3],[0.,-0.3]].into_iter().all(|[dx,dy]|
        world.ready(x+dx,y+dy)||world.outside_coverage(x+dx,y+dy))
}
impl App {
    pub(super) fn shore_exit_deferred(&self)->bool {
        #[cfg(feature="rapier-physics")]
        if self.r2_prefix.is_some(){return true;}
        self.city_continuation.is_some() || self.tram_service.frame_pending() || self.game.paused
    }
    /// Finish an already accepted prefix with its original rider. Before
    /// scheduling another frame, retry only this stop on this exact seat.
    pub(super) fn resume_shore_exit(&mut self)->Result<bool>{
        if self.funicular.exit_request.is_none() && self.ferries.exit_request.is_none(){return Ok(true);}
        if self.shore_exit_deferred(){return Ok(true);}
        let cancelled=self.recovery.state.frozen>0. || self.progress.health.dead() || self.police.active();
        if let Some(request)=self.funicular.exit_request{
            let owner=&self.funicular.owner;
            if cancelled || owner.rider!=Some(request.seat) || owner.poses[request.seat].stop!=Some(request.stop){
                self.funicular.exit_request=None;
            }else{return self.funicular_alight();}
        }
        if let Some(request)=self.ferries.exit_request{
            let current=self.ferries.owner.as_ref().is_some_and(|owner|
                owner.me.is_some_and(|id| id.0==request.seat && owner.pose(id).is_some_and(|p|p.stop==Some(request.stop)) && owner.landing(id).is_some()));
            if cancelled || !current {
                self.ferries.exit_request=None;
            }else{return self.ferry_alight();}
        }
        Ok(true)
    }
}
