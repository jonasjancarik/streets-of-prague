//! A driver's report on the DORIS traffic channel. This clock observes
//! real, stationary crash vehicles only on fresh CityLife rounds. No
//! motion command, signal, tram control or incident is changed here.
use super::State;
use crate::native_motion::NativeMotion;
use sop_core::{
    city_identity::CityActorId,
    traffic::{CityVehicle, rail_crossing::Corridor},
    trams::{TramId, line9::{Intervention, Phase}, t15::{Channel, Radio}},
};
use std::fmt::Write;

const OFFER: f64 = 60.;
const RESPONSE: f64 = 45.;

#[derive(Clone, Copy)]
struct Target {
    epoch: u32,
    tram: TramId,
    halt: usize,
    station: f64,
    car: CityActorId,
    at: [f64; 2],
}

impl Target {
    fn same(self, other: Self) -> bool {
        self.epoch == other.epoch && self.tram == other.tram && self.halt == other.halt
            && self.car == other.car && (self.station - other.station).abs() <= 0.35
            && (self.at[0] - other.at[0]).hypot(self.at[1] - other.at[1]) <= 0.6
    }
}

fn obstructs(v: &CityVehicle, height: f64) -> bool {
    let c = &v.car;
    v.crashed_driver() && !v.source_parked_origin() && c.source_loose().is_member()
        && c.four_wheel().is_some_and(|p| p.class.ordinary()) && c.share.is_none()
        && c.burnt != Some(true) && c.speed() <= 0.1 && c.w.abs() <= 0.05
        && v.support.height.is_some_and(|z| (height - z).abs() <= 1.4)
}

fn obstruction(
    owner: &State, epoch: u32, motion: &NativeMotion, mut protected: impl FnMut(&CityVehicle) -> bool,
) -> Option<(Target, Radio)> {
    let svc = &owner.service;
    let trip = svc.trip()?;
    let tram = svc.actor(owner.ride.vehicle?)?;
    let call = &trip.calls[trip.position() - 1];
    let gap = svc.line_for(tram).stop_gap(tram);
    if !trip.active_for(tram.id) || !matches!(trip.phase, Phase::Driving | Phase::Terminus)
        || tram.halt != trip.halt || trip.incidents != 0 || call.arrival_s.is_some()
        || !tram.waiting_for_road() || gap <= 10.
    {
        return None;
    }
    let radio = tram.manual.as_ref()?.t15.as_ref()?.panel.radio;
    let height = owner.body_height(tram.id, 2)?;
    let lead = tram.parts[2];
    let (s, c) = lead.angle.sin_cos();
    let (_, car, at) = motion.loose().iter().filter_map(|loose| {
        let v = loose.vehicle();
        let car = &v.car;
        let dx = car.x - lead.x;
        let dy = car.y - lead.y;
        if dx.hypot(dy) > 27. || dx * c + dy * s < 5.1 || !obstructs(v, height) || protected(v) {
            return None;
        }
        let lane = Corridor::new(car);
        let hit = (0..=32).find(|&i| {
            let advance = f64::from(i) * 0.5;
            advance < gap && lane.fouls_section(svc.leading_section(tram, advance))
        })?;
        Some((hit, v.id(), [car.x, car.y]))
    }).min_by_key(|&(step, id, _)| (step, id))?;
    Some((Target { epoch, tram: tram.id, halt: trip.halt, station: tram.station, car, at }, radio))
}

#[derive(Clone, Copy)]
enum Stage {
    Watching,
    Calling,
    Accepted(f64),
}

#[derive(Clone, Copy)]
struct Wait {
    target: Target,
    since: f64,
    last: f64,
    stage: Stage,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Dispatch {
    wait: Option<Wait>,
    cleared: Option<f64>,
}

pub(crate) struct Receipt(TramId, usize, Intervention);
impl Receipt {
    pub(crate) fn apply(self, owner: &mut State) {
        owner.service.line9_intervention(self.0, self.1, self.2);
    }
}

pub(crate) struct Check<'a> {
    pub(crate) owner: Option<&'a State>,
    pub(crate) dispatch: &'a mut Dispatch,
    pub(crate) now: f64,
    pub(crate) receipt: &'a mut Option<Receipt>,
}

pub(crate) struct Plan {
    pub(crate) tow: Option<CityActorId>,
    next: Dispatch,
    event: Option<Receipt>,
}

impl Check<'_> {
    pub(crate) fn plan(
        &self, epoch: u32, motion: &NativeMotion, protected: impl FnMut(&CityVehicle) -> bool,
    ) -> Plan {
        let observed = self.owner.and_then(|o| obstruction(o, epoch, motion, protected));
        let mut next = *self.dispatch;
        let mut event = None;
        let tow = next.step(self.now, observed, &mut event);
        Plan { tow, next, event }
    }

    pub(crate) fn commit(self, plan: Plan) {
        *self.dispatch = plan.next;
        if plan.event.is_some() { *self.receipt = plan.event; }
    }
}

impl Dispatch {
    // A tram can arrive long after a collision. A seated driver who
    // stopped outside the contact island may still be a loose Source
    // body, without the wheel readback needed by prepare_clearance.
    // Ask only for a normal physics import of the exact car spotted
    // on a fresh city round. No input, ownership or dispatch change.
    #[cfg(feature = "rapier-physics")]
    pub(crate) fn driver_for_physics(
        &self,
        owner: &State,
        epoch: u32,
        now: f64,
        motion: &NativeMotion,
    ) -> Option<CityActorId> {
        let w = self.wait?;
        if !matches!(w.stage, Stage::Watching)
            || w.target.epoch != epoch
            || !(0. ..=1.).contains(&(now - w.last))
        {
            return None;
        }
        let row = motion.loose().iter().find(|r| r.vehicle().id() == w.target.car)?;
        let c = &row.vehicle().car;
        if row.held() || c.external_motion.is_some() || c.damage >= 35. {
            return None;
        }
        let (current, _) = obstruction(owner, epoch, motion, |v| v.id() != w.target.car)?;
        w.target.same(current).then_some(current.car)
    }

    // Arm only on a successful button press while the offer is visible.
    // Leaving an earlier, unrelated radio session open is not a report.
    pub(crate) fn call(&mut self, tram: TramId) {
        if let Some(w) = &mut self.wait && w.target.tram == tram
            && matches!(w.stage, Stage::Watching) && w.last - w.since >= OFFER
        {
            w.stage = Stage::Calling;
        }
    }

    fn step(
        &mut self, now: f64, next: Option<(Target, Radio)>, receipt: &mut Option<Receipt>,
    ) -> Option<CityActorId> {
        // A missing round, a different driver, movement or a lost height
        // witness stops the clock. Credit only the last confirmed sample.
        if let Some(old) = self.wait && !(next.is_some_and(|(t, _)| old.target.same(t))
            && (0. ..=1.).contains(&(now - old.last)))
        {
            if let Stage::Accepted(at) = old.stage {
                *receipt = Some(Receipt(old.target.tram, old.target.halt, Intervention::Resolved {
                    further_s: (old.last - at) as u16, towed: false,
                }));
            }
            self.wait = None;
        }
        let (target, radio) = next?;
        let w = self.wait.get_or_insert(Wait { target, since: now, last: now, stage: Stage::Watching });
        w.last = now;
        match w.stage {
            Stage::Calling if radio.channel != Channel::Traffic => w.stage = Stage::Watching,
            Stage::Calling if radio.connected => {
                *receipt = Some(Receipt(target.tram, target.halt, Intervention::Report {
                    waited_s: (now - w.since) as u16,
                }));
                w.stage = Stage::Accepted(now);
            }
            Stage::Accepted(at) if now - at >= RESPONSE => {
                self.cleared = Some(now);
                self.wait = None;
                *receipt = Some(Receipt(target.tram, target.halt, Intervention::Resolved {
                    further_s: (now - at) as u16, towed: true,
                }));
                return Some(target.car);
            }
            _ => {}
        }
        None
    }

    pub(crate) fn fade(&self, now: f64) -> f32 {
        if let Some(Wait { stage: Stage::Accepted(at), .. }) = self.wait {
            return (now - at - RESPONSE + 2.).clamp(0., 1.) as f32;
        }
        self.cleared.filter(|&t| now >= t).map_or(0., |t| (1.5 - (now - t)).clamp(0., 1.) as f32)
    }

    pub(crate) fn status(&self) -> serde_json::Value {
        let Some(w) = self.wait else { return serde_json::Value::Null };
        let held = w.last - w.since;
        let stage = match w.stage {
            Stage::Watching if held >= OFFER => "available",
            Stage::Watching => "waiting",
            Stage::Calling => "calling",
            Stage::Accepted(_) => "accepted",
        };
        serde_json::json!({"car":w.target.car, "waiting_s":held, "stage":stage})
    }

    pub(crate) fn hint(&self, row: &mut String, tram: TramId, cs: bool) -> bool {
        let Some(w) = self.wait.filter(|w| w.target.tram == tram) else { return false };
        match w.stage {
            Stage::Watching if w.last - w.since < OFFER => return false,
            Stage::Watching => row.push_str(if cs {
                "NEHODA   DORIS > DOPRAVNÍ DISPEČER"
            } else { "BLOCKED   DORIS > TRAFFIC DISPATCH" }),
            Stage::Calling => row.push_str(if cs { "VOLÁM DISPEČINK" } else { "CALLING DISPATCH" }),
            Stage::Accepted(at) => {
                let left = (RESPONSE - (w.last - at)).ceil();
                let _ = write!(row, "{}   {left:.0} s", if cs { "ODTAH ZA" } else { "TOW IN" });
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{city_identity::CityIds, network::DriveGraph};

    fn target(car: CityActorId) -> Target {
        Target { epoch: 2, tram: TramId(17), halt: 31, station: 22., car, at: [3., 6.] }
    }

    fn radio(connected: bool) -> Radio {
        let mut r = Radio::default();
        r.channel = Channel::Traffic;
        r.connected = connected;
        r
    }

    fn ready(t: Target) -> Dispatch {
        let mut d = Dispatch::default();
        let mut receipt = None;
        for i in 0..=120 {
            // An unrelated active radio and a premature click never arm it.
            assert!(d.step(i as f64 * 0.5, Some((t, radio(true))), &mut receipt).is_none());
            if i == 119 { d.call(t.tram); }
        }
        assert!(receipt.is_none());
        assert_eq!(d.status()["stage"], "available");
        d
    }

    fn accepted(t: Target) -> Dispatch {
        let mut d = ready(t);
        let mut receipt = None;
        d.call(t.tram);
        for at in [60.5, 61.] {
            assert!(d.step(at, Some((t, radio(false))), &mut receipt).is_none());
            assert!(receipt.is_none());
        }
        assert!(d.step(61.5, Some((t, radio(true))), &mut receipt).is_none());
        assert!(matches!(receipt, Some(Receipt(TramId(17), 31, Intervention::Report { waited_s: 61 }))));
        d
    }

    #[test]
    fn only_a_connected_report_clears_the_same_vehicle_under_cover() {
        let graph = DriveGraph::default();
        let ids = CityIds::new(graph.budget(), 1).unwrap();
        let lease = ids.allocate().unwrap();
        let t = target(lease.id());
        let mut d = accepted(t);
        let mut receipt = None;
        for i in 1..90 {
            let at = 61.5 + f64::from(i) * 0.5;
            assert!(d.step(at, Some((t, Radio::default())), &mut receipt).is_none());
            assert!(receipt.is_none());
        }
        assert_eq!(d.fade(104.5), 0.);
        assert_eq!(d.fade(105.), 0.5);
        assert_eq!(d.fade(106.), 1.);
        assert_eq!(d.step(106.5, Some((t, Radio::default())), &mut receipt), Some(lease.id()));
        assert!(matches!(receipt.take(), Some(Receipt(TramId(17), 31,
            Intervention::Resolved { further_s: 45, towed: true }))));
        assert_eq!(d.fade(106.5), 1.);
        assert_eq!(d.fade(108.), 0.);
        assert!(d.step(107., None, &mut receipt).is_none());
        assert!(receipt.is_none());
    }

    #[test]
    fn a_cancelled_call_or_a_lost_obstruction_cannot_clear_a_different_car() {
        let graph = DriveGraph::default();
        let ids = CityIds::new(graph.budget(), 1).unwrap();
        let t = target(ids.allocate().unwrap().id());
        let next = ids.allocate().unwrap();
        assert_eq!(next.id().slot(), t.car.slot());
        assert_ne!(next.id(), t.car);
        let mut d = ready(t);
        let mut receipt = None;
        d.call(t.tram);
        assert!(d.step(60.5, Some((t, Radio::default())), &mut receipt).is_none());
        assert!(d.step(61., Some((t, radio(true))), &mut receipt).is_none());
        assert!(receipt.is_none());
        let confirmed = accepted(t);
        for (now, change) in [
            (62., None),
            (62., Some(Target { station: 23., ..t })),
            (62., Some(Target { at: [4., 6.], ..t })),
            (62., Some(Target { epoch: 3, ..t })),
            (62., Some(Target { halt: 32, ..t })),
            (62., Some(Target { car: next.id(), ..t })),
            (107., Some(t)),
        ] {
            let mut d = confirmed;
            assert!(d.step(now, change.map(|p| (p, radio(true))), &mut receipt).is_none());
            assert!(matches!(receipt.take(), Some(Receipt(_, _, Intervention::Resolved {
                further_s: 0, towed: false,
            }))));
            assert_eq!(d.fade(now), 0.);
        }
    }

    fn crashed_car(kind: &str) -> (CityIds, CityVehicle) {
        use sop_core::traffic::{SpawnKind, SpawnOutcome, SpawnSampler, Traffic};
        let street: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
        let mut graph = DriveGraph::default();
        let _roads = graph.add_batch(serde_json::from_value(street["raws"].clone()).unwrap()).unwrap();
        let ids = CityIds::new(graph.budget(), 1).unwrap();
        let mut traffic = Traffic::new(&graph, ids.clone(), Default::default()).unwrap();
        let sampler = SpawnSampler::new(
            &graph, vec![graph.edges()[0].clone()], SpawnKind::Explicit(kind.into()),
        ).unwrap();
        let SpawnOutcome::Spawned(id) = traffic.spawn(
            &graph, &sampler, &mut || 0.5, &mut |_, _, _| true, &mut |_| true,
        ).unwrap() else { panic!("no test car") };
        let mut v = traffic.detach_after_body_contact(id).unwrap();
        v.support.height = Some(5.);
        v.car.vx = 0.;
        v.car.vy = 0.;
        v.car.w = 0.;
        (ids, v)
    }

    #[cfg(feature = "rapier-physics")]
    #[test]
    #[ignore = "requires SOP_NATIVE_PUBLIC and SOP_NATIVE_TRAM_BANK"]
    fn real_slanska_and_jindrisska_reports_follow_the_live_rails_and_desk() {
        use super::super::driving_tests::{Empty, Flat, actual_bank};
        use sop_core::{clock::Clock, trams::{HALF, line9::{Departure, Direction}}};

        let (budget, prepared, models) = actual_bank().expect("actual tram bank");
        for (direction, served, front, kind, x, y, h) in [
            (Direction::ToSpojovaci, 2, 516.7631944776192, "hatch",
                -11427.914110239752, 673.1612911522062, 0.6053541550044494),
            (Direction::ToSpojovaci, 13, 6779.258771075632, "hatch",
                -5444.4997861383035, 1360.4972204231851, 1.787511202279028),
            (Direction::ToRepy, 15, 23753.741092727385, "taxi",
                -2681.6918678667735, 2688.676795443663, 0.14092605228020685),
        ] {
            let dep = Departure { direction, minute: 485 };
            let at = Clock { t: dep.clock_start(), linked_time: false };
            let mut owner = State::new(7, 1, prepared.clone(), models.clone(), &budget, &at, &mut || 0.39).unwrap();
            let svc = &mut owner.service;
            svc.dispatch_line9(dep, &mut owner.ride, &owner.net, &budget).unwrap();
            let id = owner.ride.vehicle.unwrap();
            // The same exchange and departure boundary as an ordinary run.
            for halt in direction.first()..direction.first() + served {
                let stop = svc.line_for(svc.actor(id).unwrap()).halts[halt].station;
                let v = svc.actor_mut(id).unwrap();
                v.station = stop - HALF + 0.4;
                v.speed = 0.;
                v.manual.as_mut().unwrap().duty.as_mut().unwrap().finish_exchange();
                svc.drive_steps(0.01, Some(id), Default::default(), &owner.net).unwrap();
                let v = svc.actor_mut(id).unwrap();
                v.speed = 3.;
                v.station = stop - HALF + 9.1;
                svc.drive_steps(0.01, Some(id), Default::default(), &owner.net).unwrap();
            }
            let v = svc.actor_mut(id).unwrap();
            v.station = front - HALF;
            v.speed = 0.;
            svc.drive_steps(0.01, Some(id), Default::default(), &owner.net).unwrap();
            assert_eq!(svc.trip().unwrap().served as usize, served);
            owner.step(&at, 1. / 60., [x, y], 430., &Empty, false, &mut || 0.39).unwrap();
            assert!(owner.prepare_physics(0., &Flat, &|_, _, _| false, &mut Default::default(), 0).unwrap().is_none());

            let (ids, mut car) = crashed_car(kind);
            assert!(car.complete_source_contact_release());
            car.support.height = Some(0.);
            (car.car.x, car.car.y, car.car.h) = (x, y, h);
            let block = car.id();
            let mut motion = NativeMotion::with_graph(Default::default(), &budget).unwrap();
            motion.insert_source_loose(car, &ids, &Flat).unwrap();
            assert!(obstruction(&owner, 7, &motion, |_| true).is_none());
            assert_eq!(obstruction(&owner, 7, &motion, |_| false).expect("rail obstruction").0.car, block);

            let mut dispatch = Dispatch::default();
            let mut receipt = None;
            for step in 0..=213 {
                let now = f64::from(step) / 2.;
                if step > 120 {
                    owner.service.actor_mut(id).unwrap().manual.as_mut().unwrap().t15.as_mut().unwrap().tick_panel(0.5);
                }
                let check = Check { owner: Some(&owner), dispatch: &mut dispatch, now, receipt: &mut receipt };
                let plan = check.plan(7, &motion, |_| false);
                assert_eq!(plan.tow, (step == 213).then_some(block));
                if let Some(key) = plan.tow {
                    motion.mission_retirement_ready(key).unwrap();
                    assert_eq!(motion.retire_mission_loose(key).unwrap().id(), block);
                }
                check.commit(plan);
                if let Some(r) = receipt.take() { r.apply(&mut owner); }
                if step == 2 && served == 13 {
                    // Erbenova. A second tram had hit the car while the
                    // player was 267 m away. Even when the cab stopped,
                    // the car was outside the 16 m admission square.
                    let centre = owner.service.actor(id).unwrap().parts[1];
                    assert!((centre.x - x).abs() > 16.);
                    let stalled = dispatch.driver_for_physics(&owner, 7, now, &motion);
                    assert_eq!(stalled, Some(block));
                    assert_eq!(dispatch.driver_for_physics(&owner, 8, now, &motion), None);
                    assert_eq!(dispatch.driver_for_physics(&owner, 7, now + 2., &motion), None);
                    let mut physical = crate::native_ridden_host::Plan::default();
                    for requested in [None, stalled] {
                        physical.prepare(
                            None, Some(&motion), None, None, None, std::iter::empty(),
                            None, requested, [[centre.x, centre.y]], [None; 2], &Flat,
                            &mut None, |_| Ok(false),
                        ).unwrap();
                        if requested.is_none() {
                            assert!(physical.is_empty());
                        } else {
                            let row = physical.values[0].as_ref().unwrap();
                            assert_eq!(row.id, block);
                            assert!(row.intent.is_none());
                            assert_eq!(physical.len(), 1);
                        }
                    }
                    assert!(motion.loose()[0].vehicle().car.external_motion.is_none());
                }
                if step == 120 {
                    assert_eq!(dispatch.status()["stage"], "available");
                    let panel = &mut owner.service.actor_mut(id).unwrap().manual.as_mut().unwrap().t15.as_mut().unwrap().panel;
                    panel.dispatch_menu();
                    panel.request_channel(Channel::Traffic);
                    dispatch.call(id);
                }
            }
            let a = &owner.service.trip().unwrap().assistance;
            assert_eq!((a.reports, a.tows, a.waiting_s), (1, 1, 106));
            assert!(motion.loose().is_empty());
        }
    }

    #[test]
    fn only_a_stationary_crashed_car_on_the_same_level_qualifies() {
        let (_ids, mut v) = crashed_car("hatch");
        v.publish_source_loose().unwrap();
        assert!(!obstructs(&v, 5.));
        assert!(v.complete_source_contact_release());
        assert!(obstructs(&v, 5.));
        assert!(!obstructs(&v, 8.));
        v.car.vy = 0.5;
        assert!(!obstructs(&v, 5.));
        v.car.vy = 0.;
        let section = sop_core::trams::Part { x: 0., y: 0., angle: 0. };
        v.car.x = 5.;
        v.car.y = 1.25 + v.car.dimensions().width / 2. - 0.01;
        v.car.h = 0.;
        assert!(Corridor::new(&v.car).fouls_section(section));
        v.car.y += 0.02;
        assert!(!Corridor::new(&v.car).fouls_section(section));
        v.fire_driver_departed();
        assert!(!obstructs(&v, 5.));
    }
}
