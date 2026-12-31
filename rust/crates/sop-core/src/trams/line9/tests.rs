use super::*;

// Use the same generated diagram that Timing validates.
#[path = "../manual/line9.rs"]
mod diagram;

fn fixture(budget: &GraphBudget) -> Arc<Line> {
    let calls = diagram::CALLS
        .iter()
        .chain(diagram::CALLS.iter().rev())
        .enumerate()
        .map(|(i, (name, ..))| {
            (
                i as f64 * 100.,
                name.to_string(),
                Some(
                    match i {
                        0 => "C",
                        30 | 37 => "B",
                        38 | 45 => "A",
                        46 => "C",
                        75 => "L",
                        _ => "D",
                    }
                    .into(),
                ),
            )
        })
        .collect();
    Arc::new(
        Line::prepare(
            budget,
            "9".into(),
            None,
            "Sídliště Řepy".into(),
            "Spojovací".into(),
            vec![[0., 0.], [3700., 0.], [3700., 100.], [0., 100.], [0., 0.]],
            calls,
            vec![],
            vec![(0., 13.)],
            [3700., 7500.],
            TramTimetable {
                night: false,
                per_hour: None,
            },
        )
        .unwrap(),
    )
}

fn roster(dir: Direction) -> (Service, Ride, TrackNet) {
    let budget = GraphBudget::new(Default::default());
    let dep = Departure {
        direction: dir,
        minute: 8 * 60 + 5,
    };
    let clock = Clock {
        t: dep.clock_start(),
        linked_time: false,
    };
    let lines = vec![fixture(&budget)];
    let net = TrackNet::new(&lines, &budget).unwrap();
    let mut service = Service::new_all(lines, &budget, &clock, &mut || 0.93).unwrap();
    let count = service.actors().len();
    let mut ride = Ride::default();
    service
        .dispatch_line9(dep, &mut ride, &net, &budget)
        .unwrap();
    assert_eq!(service.actors().len(), count);
    assert_eq!(
        service
            .actors()
            .iter()
            .filter(|v| v.kind == Kind::T15)
            .count(),
        1
    );
    let tram = ride.actual(&service).unwrap();
    assert_eq!(tram.halt, dir.first());
    assert!(tram.on_duty() && tram.rider && tram.scheduled());
    assert_eq!(
        tram.manual
            .as_ref()
            .unwrap()
            .t15
            .as_ref()
            .unwrap()
            .load
            .aboard(),
        0
    );
    assert!(service.line_for(tram).stop_gap(tram).abs() < 0.001);
    assert_eq!(
        service.trip().unwrap().calls[COUNT - 1].minute,
        dep.minute + dir.minutes()
    );
    assert!(
        service
            .dispatch_line9(dep, &mut Ride::default(), &net, &budget)
            .is_err()
    );
    (service, ride, net)
}

#[test]
fn unavailable_departure_and_wrong_platform_do_not_book_a_car() {
    let budget = GraphBudget::new(Default::default());
    let mut lines = [fixture(&budget)];
    let mut d = Departure {
        direction: Direction::ToSpojovaci,
        minute: 120,
    };
    let mut clock = Clock {
        t: d.clock_start(),
        linked_time: false,
    };
    assert_eq!(d.origin(&lines, &clock), Err(Unavailable::NoService));
    d.minute = 600;
    clock.set_time(d.clock_start());
    assert!(d.origin(&lines, &clock).is_ok());
    Arc::get_mut(&mut lines[0]).unwrap().halts[37].platform = Some("A".into());
    assert_eq!(d.origin(&lines, &clock), Err(Unavailable::Diagram));
    let line = Arc::get_mut(&mut lines[0]).unwrap();
    line.halts[37].platform = Some("B".into());
    line.halts[30].name = "Wrong".into();
    assert_eq!(d.origin(&lines, &clock), Err(Unavailable::Diagram));
}

#[test]
fn same_name_platforms_in_the_wrong_order_refuse_only_the_affected_working() {
    let budget = GraphBudget::new(Default::default());
    for (direction, index) in [(Direction::ToSpojovaci, 29), (Direction::ToRepy, 45)] {
        let mut lines = [fixture(&budget)];
        let halts = &mut Arc::get_mut(&mut lines[0]).unwrap().halts;
        let (l, r) = halts.split_at_mut(index + 1);
        assert_eq!(l[index].name, r[0].name);
        std::mem::swap(&mut l[index].platform, &mut r[0].platform);
        let mut d = Departure {
            direction,
            minute: 485,
        };
        let clock = Clock {
            t: d.clock_start(),
            linked_time: false,
        };
        assert_eq!(d.origin(&lines, &clock), Err(Unavailable::Diagram));
        d.direction = direction.reverse();
        assert!(d.origin(&lines, &clock).is_ok());
    }
}

#[test]
fn same_vehicle_returns_once_on_early_relief() {
    let (mut service, mut ride, _) = roster(Direction::ToRepy);
    let id = ride.vehicle.unwrap();
    ride.leave(&mut service).unwrap();
    assert_eq!(service.trip().unwrap().phase, Phase::Early);
    assert!(ride.leave(&mut service).is_err());
    assert_eq!(
        service
            .actors()
            .iter()
            .filter(|v| v.id == id && v.manual.is_none() && !v.rider && v.dwell > 0.)
            .count(),
        1
    );
}

#[test]
fn a_rejected_handover_keeps_the_driver_and_the_working_live() {
    let (mut service, mut ride, _) = roster(Direction::ToSpojovaci);
    let id = ride.vehicle.unwrap();
    let at = service.actor(id).unwrap().station;
    for (offset, speed, doors, locked) in [
        (0., 0.05, false, false),
        (0., 0., true, false),
        (0., 0., false, true),
        (9.01, 0., false, false),
        (-9.01, 0., false, false),
    ] {
        let v = service.actor_mut(id).unwrap();
        v.station = at + offset;
        v.speed = speed;
        let drive = v.manual.as_mut().unwrap();
        drive.doors = doors;
        drive.locked = locked;
        assert!(!ride.can_leave(&service).unwrap());
        assert!(ride.leave(&mut service).is_err());
        assert_eq!(ride.vehicle, Some(id));
        assert!(service.actor(id).unwrap().on_duty());
        assert_eq!(service.trip().unwrap().phase, Phase::Boarding);
    }
    for edge in [-9., 9.] {
        service.actor_mut(id).unwrap().station = at + edge;
        assert!(ride.can_leave(&service).unwrap());
        let v = service.actor(id).unwrap();
        assert_eq!(service.line_for(v).stop_gap(v), -edge);
    }
    ride.leave(&mut service).unwrap();
    assert_eq!(service.trip().unwrap().phase, Phase::Early);
}

#[test]
fn a_blocked_departure_can_ask_for_clearance_without_moving_first() {
    let (mut service, ride, net) = roster(Direction::ToSpojovaci);
    let id = ride.vehicle.unwrap();
    service
        .drive_steps(1. / 60., Some(id), Default::default(), &net)
        .unwrap();
    let v = service.actor_mut(id).unwrap();
    assert_eq!((v.speed, v.dwell), (0., 1.));
    assert!(!v.waiting_for_road());
    let drive = v.manual.as_mut().unwrap();
    drive.duty.as_mut().unwrap().finish_exchange();
    drive.doors = true;
    assert!(!v.waiting_for_road());
    let drive = v.manual.as_mut().unwrap();
    drive.doors = false;
    drive.locked = true;
    assert!(!v.waiting_for_road());
    v.manual.as_mut().unwrap().locked = false;
    assert!(v.waiting_for_road());
    assert_eq!((v.speed, v.dwell), (0., 1.));
    v.manual.as_mut().unwrap().duty.as_mut().unwrap().terminus_hold = true;
    assert!(!v.waiting_for_road());
    v.manual = None;
    assert!(!v.waiting_for_road());
    v.dwell = 0.;
    assert!(v.waiting_for_road());
    v.speed = 0.5;
    assert!(!v.waiting_for_road());
}

#[test]
fn passing_a_terminal_never_scores_the_return_platform_as_a_replacement() {
    for direction in [Direction::ToSpojovaci, Direction::ToRepy] {
        let (mut service, mut ride, net) = roster(direction);
        let id = ride.vehicle.unwrap();
        let last = direction.last();
        service.trip.as_mut().unwrap().halt = last;
        let stop = service.line.halts[last].station;
        let v = service.actor_mut(id).unwrap();
        v.halt = last;
        v.speed = 3.;
        v.station = stop - HALF + 9.1;
        service
            .drive_steps(0.01, Some(id), Default::default(), &net)
            .unwrap();
        let t = service.trip().unwrap();
        assert_eq!(t.phase, Phase::Overrun);
        assert!(t.calls[COUNT - 1].missed);
        assert_eq!(t.missed, 1);
        assert!(!t.active_for(id));
        assert!(ride.leave(&mut service).is_err());
        let next = direction.reverse().first();
        let stop = service.line.halts[next].station;
        let v = service.actor_mut(id).unwrap();
        assert_eq!(v.halt, next);
        v.speed = 0.;
        v.station = stop - HALF;
        v.manual
            .as_mut()
            .unwrap()
            .duty
            .as_mut()
            .unwrap()
            .finish_exchange();
        service
            .drive_steps(0.01, Some(id), Default::default(), &net)
            .unwrap();
        ride.leave(&mut service).unwrap();
        let t = service.trip().unwrap();
        assert_eq!((t.phase, t.served, t.missed), (Phase::Early, 0, 1));
        assert_eq!(t.halt, last);
        assert_eq!(t.calls[COUNT - 1].arrival_s, None);
    }
}

#[test]
fn preview_comes_from_the_same_diagram_as_the_apex() {
    for direction in [Direction::ToSpojovaci, Direction::ToRepy] {
        let (service, _, _) = roster(direction);
        let trip = service.trip().unwrap();
        let card = trip.departure.preview();
        assert_eq!((card[0].number, card[0].name), (1, direction.origin()));
        assert_eq!(
            (card[10].number, card[10].name),
            (38, direction.destination())
        );
        for row in card {
            let call = &trip.calls[usize::from(row.number) - 1];
            let h = &service.line.halts[usize::from(call.halt)];
            assert_eq!(row.name, h.name);
            if row.platform.is_some() {
                assert_eq!(row.platform, h.platform.as_deref());
            }
            assert_eq!(row.minute, call.minute);
        }
        let pair = card.windows(2).find(|p| p[0].name == p[1].name).unwrap();
        assert_eq!(pair[0].number + 1, pair[1].number);
        assert_ne!(pair[0].platform, pair[1].platform);
        assert_ne!(pair[0].minute, pair[1].minute);
        let late = Departure {
            direction,
            minute: 1430,
        }
        .preview();
        assert_eq!(late[10].minute, direction.minutes() - 10);
    }
}

#[test]
fn dispatch_excuses_only_the_remaining_delay_on_the_same_service() {
    let (mut service, _, _net) = roster(Direction::ToSpojovaci);
    let t = service.trip.as_mut().unwrap();
    let id = t.tram;
    let report = Intervention::Report { waited_s: 65 };
    let tow = Intervention::Resolved { further_s: 45, towed: true };
    service.line9_intervention(id, 0, report); // still boarding
    let t = service.trip.as_mut().unwrap();
    t.calls[0].served = true;
    t.leave(Some(0));
    let halt = t.halt;
    service.line9_intervention(id, halt, tow); // no open request
    service.line9_intervention(id, halt + 1, report);
    assert_eq!(service.trip().unwrap().assistance, Assistance::default());
    for event in [report, report, tow, tow] {
        service.line9_intervention(id, halt, event);
    }
    let t = service.trip.as_mut().unwrap();
    assert_eq!((t.assistance.reports, t.assistance.tows, t.assistance.waiting_s), (1, 1, 110));
    for (i, delta, scored) in [(1, 175, 65), (2, 39, 0), (3, 92, 53), (4, -35, -35), (5, 65, 65)] {
        t.calls[i].served = true;
        t.leave(Some(delta));
        assert_eq!(t.service_delta(&t.calls[i]), Some(delta));
        assert_eq!(t.scored_delta(&t.calls[i]), Some(scored));
        assert_eq!(t.last_delta_s, Some(delta));
    }
    assert_eq!(t.punctuality(), (3, 6));
}

#[test]
fn assistance_uses_actual_arrival_and_rejects_stale_reports() {
    let (mut service, _, _net) = roster(Direction::ToRepy);
    let t = service.trip.as_mut().unwrap();
    let id = t.tram;
    let last = t.last;
    t.halt = last;
    t.phase = Phase::Terminus;
    let report = Intervention::Report { waited_s: 73 };
    service.line9_intervention(TramId(id.0 + 1), last, report);
    service.line9_intervention(id, last, report);
    service.line9_intervention(id, last, Intervention::Resolved { further_s: 5, towed: false });
    let t = service.trip.as_mut().unwrap();
    let c = &mut t.calls[COUNT - 1];
    c.arrival_s = Some(125);
    c.served = true;
    service.line9_intervention(id, last, report);
    let t = service.trip.as_mut().unwrap();
    assert_eq!((t.assistance.reports, t.assistance.tows, t.assistance.waiting_s), (1, 0, 78));
    t.phase = Phase::Ready;
    t.finish(true);
    assert_eq!(t.last_delta_s, Some(125));
    assert_eq!(t.punctuality(), (1, 1));
    assert_eq!(t.phase, Phase::Complete);
}

#[test]
fn both_diagrams_keep_the_two_zizkov_calls_and_end_on_arrival() {
    for direction in [Direction::ToSpojovaci, Direction::ToRepy] {
        let (mut service, mut ride, net) = roster(direction);
        let id = ride.vehicle.unwrap();
        // Exercise the fixed-step boundary and the real door accounting,
        // including two visits to every threshold. No renderer or traffic.
        for h in direction.first()..=direction.last() {
            let time = service.trip().unwrap().calls[h - direction.first()].minute;
            service.schedule.clock_t = f64::from(time) * 60. - 12.;
            let stop = service.line.halts[h].station;
            let v = service.actor_mut(id).unwrap();
            assert_eq!(v.halt, h);
            // The very end of the nose often crosses the platform mark.
            v.station = stop - HALF + 0.4;
            v.speed = 0.;
            assert_eq!(
                service.headsign(service.actor(id).unwrap()),
                direction.destination()
            );
            for _ in 0..2 {
                let v = service.actor_mut(id).unwrap();
                v.manual
                    .as_mut()
                    .unwrap()
                    .duty
                    .as_mut()
                    .unwrap()
                    .finish_exchange();
                service
                    .drive_steps(0.01, Some(id), Default::default(), &net)
                    .unwrap();
            }
            if h != direction.last() {
                let v = service.actor_mut(id).unwrap();
                v.speed = 3.;
                v.station = stop - HALF + 9.1;
                service.schedule.clock_t += 12.;
                service
                    .drive_steps(0.01, Some(id), Default::default(), &net)
                    .unwrap();
            }
        }
        let t = service.trip().unwrap();
        assert_eq!(t.phase, Phase::Ready);
        assert!(t.calls.iter().all(|c| c.served && !c.missed));
        assert_eq!(t.served, COUNT as u32);
        assert_eq!(t.calls.last().unwrap().departure_s, None);
        assert_eq!(t.punctuality(), (38, 38));
        let controls = manual::Controls {
            movement: 1.,
            ..Default::default()
        };
        service.drive_steps(0.1, Some(id), controls, &net).unwrap();
        assert_eq!(service.actor(id).unwrap().speed, 0.);
        ride.leave(&mut service).unwrap();
        let t = service.trip().unwrap();
        assert_eq!((t.phase, t.last_delta_s), (Phase::Complete, Some(-12)));
        assert_eq!(service.actor(id).unwrap().halt, direction.last());
        assert_eq!(service.actor(id).unwrap().dwell, 3.);
        assert!(!service.actor(id).unwrap().on_duty());
        assert_eq!(
            service.headsign(service.actor(id).unwrap()),
            direction.origin()
        );
    }
}

#[test]
fn working_meters_survive_a_desk_reset_and_freeze_at_handover() {
    let (mut service, mut ride, net) = roster(Direction::ToSpojovaci);
    let id = ride.vehicle.unwrap();
    let v = service.actor_mut(id).unwrap();
    let car = v.manual.as_mut().unwrap().t15.as_mut().unwrap();
    assert!(car.load.board() && car.load.board());
    v.speed = 2.;
    service
        .drive_steps(0.1, Some(id), Default::default(), &net)
        .unwrap();
    let v = service.actor_mut(id).unwrap();
    let car = v.manual.as_mut().unwrap().t15.as_mut().unwrap();
    let distance = car.panel.trip_m;
    assert!(distance > 0.);
    v.speed = 0.;
    car.panel.trip_m = 0.;
    assert!(car.load.alight() && car.load.board() && car.load.alight());
    car.panel.electrical.drawn_kwh = 3.62;
    car.panel.electrical.returned_kwh = 0.9;
    ride.leave(&mut service).unwrap();
    let meters = service.trip().unwrap().meters;
    assert_eq!(meters.distance_m, distance);
    assert_eq!(meters.elapsed_s, 0.1);
    assert_eq!((meters.drawn_kwh, meters.returned_kwh), (3.62, 0.9));
    assert_eq!((meters.boarded, meters.peak, meters.aboard), (3, 2, 1));
    service
        .drive_steps(0.2, None, Default::default(), &net)
        .unwrap();
    assert_eq!(service.trip().unwrap().meters, meters);
}

#[test]
fn missed_stop_incident_and_late_arrival_are_retained_before_release() {
    let (mut s, mut ride, _) = roster(Direction::ToSpojovaci);
    let id = ride.vehicle.unwrap();
    s.line9_incident(id);
    let t = s.trip.as_mut().unwrap();
    t.leave(None);
    assert!(t.calls[0].missed);
    t.halt = t.last;
    let minute = t.calls[COUNT - 1].minute;
    s.schedule.clock_t = f64::from(minute) * 60. + 82.;
    let stop = s.line.halts[37].station;
    let v = s.actor_mut(id).unwrap();
    v.halt = 37;
    v.station = stop - HALF;
    let run = v.manual.as_mut().unwrap().duty.as_mut().unwrap();
    run.finish_exchange();
    run.overspeed_s = 2.;
    ride.leave(&mut s).unwrap();
    s.line9_incident(id);
    let t = s.trip().unwrap();
    assert_eq!(t.phase, Phase::WithErrors);
    assert_eq!(
        (t.missed, t.incidents, t.overspeed_s, t.last_delta_s),
        (1, 1, 2., Some(82))
    );
}
