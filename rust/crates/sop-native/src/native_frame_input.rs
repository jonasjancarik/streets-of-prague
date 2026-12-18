//! A retained city tick already owns its sampled controls, random stream and
//! mission and fare callbacks. Deliver later edges at the next complete frame boundary.
use crate::{
    App,
    native_mission_dialog::{Key, PictureKey},
};
use sop_app::mvp::MissionAction;
use sop_core::taxi_mission::State;

use crate::{
    native_fares::Seat,
    native_transit_input::{Choice, Choices},
};
use sop_core::{
    city_identity::CityActorId,
    inspector::{Phase, Where},
    trams::TramId,
};
use winit::keyboard::KeyCode;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ride {
    Machine(sop_world::streaming::Ticket,u32),
    Bus(CityActorId),
    Tram(TramId),
    Ferry(usize),
    Funicular(usize),
}

enum Edge {
    Ticket(Seat, Ride, KeyCode),
    Fine(Where, [f64; 2]),
    Stop(Seat, Ride, KeyCode),
    Strip(Choice, Choices),
    Cab(Ride, KeyCode, bool),
    Turn(TramId, i8, usize),
    Card(MissionAction, (u64, State, bool)),
    Line(Key, PictureKey),
}
#[derive(Default)]
pub(super) struct Pending {
    epoch: u32,
    edges: [Option<Edge>; 8],
}
impl Pending {
    pub(super) fn any(&self) -> bool { self.edges.iter().any(Option::is_some) }
    // A quick tap can end before the retained press can ring. Still ring
    // once, but never start a repeating crowd pulse after the release.
    pub(super) fn release_bells(&mut self) {
        for edge in self.edges.iter_mut().flatten() {
            if let Edge::Cab(Ride::Tram(_), KeyCode::KeyQ, released) = edge {
                *released = true;
            }
        }
    }

    fn push(&mut self, epoch: u32, edge: Edge) -> anyhow::Result<bool> {
        if self.epoch != epoch {
            *self = Self::default();
            self.epoch = epoch;
        }
        let slot = self
            .edges
            .iter_mut()
            .find(|e| e.is_none())
            .ok_or_else(|| anyhow::anyhow!("frame input queue full during city preparation"))?;
        *slot = Some(edge);
        Ok(true)
    }
}

impl App {
    fn ride_for_input(&self, seat: Seat) -> Option<Ride> {
        match seat {
            Seat::Street=>self.street_machine().map(|(owner,row)|Ride::Machine(owner,row)),
            Seat::Tram if !self.tram_service.driving() => self
                .tram_service
                .owner
                .as_ref()?
                .ride
                .vehicle
                .map(Ride::Tram),
            Seat::Bus => self.bus_service.owner.as_ref()?.ride.vehicle.map(Ride::Bus),
            Seat::Ferry => self.ferries.owner.as_ref()?.me.map(|id| Ride::Ferry(id.0)),
            Seat::Funicular => self.funicular.owner.rider.map(Ride::Funicular),
            _ => None,
        }
    }

    pub(super) fn retain_turn(&mut self, id: TramId, turn: i8, node: usize) -> anyhow::Result<()> {
        self.frame_edges
            .push(self.scene_epoch, Edge::Turn(id, turn, node))?;
        Ok(())
    }

    pub(super) fn retain_strip(&mut self, choice: Choice, strip: Choices) -> anyhow::Result<()> {
        self.frame_edges
            .push(self.scene_epoch, Edge::Strip(choice, strip))?;
        Ok(())
    }

    pub(super) fn retain_bus_doors(&mut self, id: CityActorId) -> anyhow::Result<bool> {
        self.frame_edges.push(
            self.scene_epoch,
            Edge::Cab(Ride::Bus(id), KeyCode::KeyX, false),
        )
    }

    pub(super) fn retain_tram_button(&mut self, id: TramId, key: KeyCode) -> anyhow::Result<bool> {
        self.frame_edges
            .push(self.scene_epoch, Edge::Cab(Ride::Tram(id), key, false))
    }

    pub(super) fn retain_ticket(&mut self, seat: Seat, key: KeyCode) -> anyhow::Result<bool> {
        let Some(ride) = self.ride_for_input(seat) else {
            return Ok(true);
        };
        self.frame_edges
            .push(self.scene_epoch, Edge::Ticket(seat, ride, key))
    }

    pub(super) fn retain_stop(&mut self, seat: Seat, key: KeyCode) -> anyhow::Result<bool> {
        let Some(ride) = self.ride_for_input(seat) else {
            return Ok(true);
        };
        self.frame_edges
            .push(self.scene_epoch, Edge::Stop(seat, ride, key))
    }

    pub(super) fn retain_fine(&mut self) -> anyhow::Result<bool> {
        let Some(i) = &self.police.inspector else {
            return Ok(false);
        };
        self.frame_edges
            .push(self.scene_epoch, Edge::Fine(i.core.place, i.core.at))
    }

    pub(super) fn retain_job(&mut self, action: MissionAction) -> anyhow::Result<bool> {
        let Some(runtime) = &self.missions else {
            return Ok(false);
        };
        if runtime.dialog_active() {
            return Ok(false);
        }
        self.frame_edges
            .push(self.scene_epoch, Edge::Card(action, runtime.input_card()))
    }

    pub(super) fn retain_line(&mut self, key: Key) -> anyhow::Result<bool> {
        let Some(line) = self.missions.as_ref().and_then(|m| m.picture_key()) else {
            return Ok(false);
        };
        if key == Key::Other {
            return Ok(true);
        }
        self.frame_edges
            .push(self.scene_epoch, Edge::Line(key, line))
    }

    pub(super) fn finish_frame_input(&mut self) {
        if self.frame_edges.edges[0].is_none() || self.profile_frame_pending() {
            return;
        }
        let pending = std::mem::take(&mut self.frame_edges);
        if pending.epoch != self.scene_epoch
            || self.fixed_frame_held()
            || self.exit_requested
            || self.exit_after_source.is_some()
            || self.photo.active()
            || self.navigation_map.active()
            || self.metro_trip.active()
        {
            return;
        }
        for edge in pending.edges.into_iter().flatten() {
            let mission = self.missions.as_ref();
            let result = match edge {
                Edge::Turn(id, turn, node) => {
                    let Some(owner) = self.tram_service.owner.as_mut() else {
                        continue;
                    };
                    if owner.ride.vehicle != Some(id) {
                        continue;
                    }
                    if let Some(driver) =
                        owner.service.actor_mut(id).and_then(|v| v.manual.as_mut())
                        && driver
                            .options
                            .iter()
                            .any(|o| o.turn == turn && o.node == node)
                    {
                        driver.choose(turn);
                    }
                    Ok(true)
                }
                Edge::Strip(choice, strip) => {
                    let actual = match choice {
                        Choice::Page(_) => continue,
                        Choice::Bus(_) => self
                            .bus_service
                            .owner
                            .as_ref()
                            .zip(self.city_traffic.as_ref())
                            .and_then(|(owner, traffic)| Choices::bus(owner, traffic)),
                        _ => Choices::tram(&self.tram_service),
                    };
                    if actual != Some(strip) {
                        continue;
                    }
                    self.transit_press(choice).map(|_| true)
                }
                Edge::Cab(Ride::Bus(id), key, _)
                    if self.game.driving
                        && self.player_vehicle.city_id() == Some(id)
                        && sop_core::traffic::CityVehicle::supported_bus_body(&self.game.car) =>
                {
                    self.bus_key(key)
                }
                Edge::Cab(Ride::Tram(id), key, released)
                    if self.tram_service.driving()
                        && self
                            .tram_service
                            .owner
                            .as_ref()
                            .and_then(|o| o.ride.vehicle)
                            == Some(id) =>
                {
                    let result = self.tram_driver_key(key);
                    if released {
                        self.horn_gameplay.release();
                    }
                    result
                }
                Edge::Ticket(seat, ride, key)
                    if self.ride_for_input(seat) == Some(ride)
                        && !self
                            .police
                            .inspector
                            .as_ref()
                            .is_some_and(|i| i.core.phase == Phase::Decide) =>
                {
                    // A purchase must never turn into consent to a new fine.
                    self.seat_fare(seat, key)
                }
                Edge::Fine(place, at)
                    if self.police.inspector.as_ref().is_some_and(|i| {
                        i.core.phase == Phase::Decide && i.core.place == place && i.core.at == at
                    }) =>
                {
                    self.inspector_pay()
                }
                Edge::Stop(seat, ride, key) if self.ride_for_input(seat) == Some(ride) => {
                    match seat {
                        Seat::Bus => self.bus_key(key),
                        Seat::Tram => self.tram_key(key),
                        _ => continue,
                    }
                }
                Edge::Card(action, (id, state, confirming)) => {
                    let Some(m) = mission.filter(|m| !m.dialog_active()) else {
                        continue;
                    };
                    let current = m.input_card();
                    // A second deliberate J may confirm the first J in this
                    // batch. An expired confirmation cannot start a new one.
                    if (current.0, current.1) != (id, state) || confirming && !current.2 {
                        continue;
                    }
                    self.mission_input(action)
                }
                Edge::Line(key, line) if mission.is_some_and(|m| m.picture_matches(&line)) => {
                    self.mission_dialog_key(key)
                }
                _ => continue,
            };
            if let Err(error) = result {
                tracing::warn!(%error, "retained frame input refused");
                break;
            }
        }
    }
}

#[cfg(test)]
#[test]
fn released_bell_and_next_held_press_are_distinct_across_frame_waits() {
    let bell = || Edge::Cab(Ride::Tram(TramId(4)), KeyCode::KeyQ, false);
    let mut pending = Pending::default();
    pending.push(1, bell()).unwrap();
    pending.release_bells();
    pending.push(1, bell()).unwrap();
    assert!(matches!(pending.edges[0], Some(Edge::Cab(_, _, true))));
    assert!(matches!(pending.edges[1], Some(Edge::Cab(_, _, false))));
    pending.push(2, bell()).unwrap();
    assert!(matches!(pending.edges[0], Some(Edge::Cab(_, _, false))));
    assert!(pending.edges[1].is_none());
}
