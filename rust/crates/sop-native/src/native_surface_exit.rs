//! An exit can wait for either the current fixed frame or a missing grid
//! sample. Only the latter stops the next frame from beginning. Retain the
//! original vehicle identity and action, never a borrowed actor or pose.
use crate::{App, native_interaction};
use anyhow::Result;
use sop_core::{city_identity::CityActorId, play::Ground, trams::TramId};
use sop_world::placement::Landing;

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub(crate) enum BusExit {
    Manual,
    Automatic { lost: bool },
    Takeover,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub(crate) enum Action {
    Bus(CityActorId, BusExit),
    Tram(TramId, bool),
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub(crate) struct Pending {
    action: Action,
    region: Option<[[f64; 2]; 2]>,
}
impl Pending {
    pub fn interest(self) -> Option<([f64; 2], [f64; 2])> {
        self.region.map(|b| (b[0], b[1]))
    }
    pub fn before_steps(self) -> bool {
        matches!(self.action, Action::Bus(_, BusExit::Automatic { .. }))
    }
}

pub(super) fn landing(
    pending: &mut Option<Pending>,
    action: Action,
    world: &impl Ground,
    exit: [f64; 2],
    heading: f64,
    inspector: bool,
) -> Result<Option<[f64; 2]>> {
    let search = Landing::Surface;
    let point = search.search(exit, |x, y| world.placement_cell(x, y));
    if let Some(at) = point {
        anyhow::ensure!(
            !world.outside_coverage(at[0], at[1]),
            "surface exit outside indexed map"
        );
        if world.ready(at[0], at[1])
            && (!inspector || native_interaction::inspector_support(world, at, heading))
        {
            return Ok(Some(at));
        }
    }
    let mut region = search.bounds(exit);
    // inspector.run can sample 1.5 m from the chosen point on either side.
    if inspector {
        for axis in 0..2 {
            region[0][axis] -= 0.5;
            region[1][axis] += 0.5;
        }
    }
    *pending = Some(Pending {
        action,
        region: Some(region),
    });
    Ok(None)
}
impl App {
    pub(super) fn defer_surface_action(&mut self, action: Action) -> bool {
        if self.tram_service.exit.is_some() {
            return true;
        }
        if !self.retained_r2_frame() {
            return false;
        }
        self.tram_service.exit = Some(Pending {
            action,
            region: None,
        });
        true
    }
    pub(super) fn resume_surface_exit(&mut self) -> Result<bool> {
        let Some(p) = self.tram_service.exit else {
            return Ok(true);
        };
        // Automatic bus departure happens after watch(), before speed_up.
        // Its already sampled frame must wait before the first world step.
        if self.game.paused || (!p.before_steps() && self.retained_r2_frame()) {
            return Ok(true);
        }
        self.tram_service.exit = None;
        if self.recovery.state.frozen > 0. || self.progress.health.dead() || self.police.active() {
            return Ok(true);
        }
        match p.action {
            Action::Bus(id, reason)
                if self.bus_service.owner.as_ref().and_then(|o| o.ride.vehicle) == Some(id) =>
            {
                match reason {
                    BusExit::Takeover => {
                        self.bus_takeover()?;
                    }
                    BusExit::Automatic { lost } => {
                        if self.bus_alight(reason)? && lost {
                            self.ticket_notice
                                .bus_lost(self.pause_menu.status().language);
                        }
                    }
                    BusExit::Manual => {
                        self.bus_interact()?;
                    }
                }
            }
            Action::Tram(id, manual)
                if self
                    .tram_service
                    .owner
                    .as_ref()
                    .and_then(|o| o.ride.vehicle)
                    == Some(id) =>
            {
                if manual {
                    self.tram_interact()?;
                } else {
                    self.tram_alight(false)?;
                }
            }
            _ => {}
        }
        Ok(self.tram_service.exit.is_none())
    }
}

#[test]
fn passenger_waits_for_inspector_before_releasing_the_seat() {
    struct Platform(bool);
    impl Ground for Platform {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
        fn ready(&self, _: f64, y: f64) -> bool {
            self.0 || y < 1.5
        }
    }
    let mut pending = None;
    let manual = Action::Tram(TramId(42), true);
    assert_eq!(
        landing(&mut pending, manual, &Platform(false), [0.; 2], 0., true).unwrap(),
        None
    );
    let hold = pending.take().unwrap();
    assert!(matches!(hold.action, Action::Tram(TramId(42), true)));
    assert_eq!(hold.interest(), Some(([-61.5; 2], [61.5; 2])));
    assert_eq!(
        landing(
            &mut pending,
            hold.action,
            &Platform(true),
            [0.; 2],
            0.,
            true
        )
        .unwrap(),
        Some([0.; 2])
    );
    assert!(pending.is_none());
}
