use super::*;
use crate::driving::cycle::bags::{BagColour, Carried};
use serde_json::{Value, json};
use std::collections::VecDeque;

// Test-only scripted consumer. Replays recorded ORIGINAL passenger returns to
// qualify scheduler ordering, not a second passenger algorithm or live readiness.
struct TestHost {
    tram_scope:Arc<()>,
    tram:Option<(bool,Option<u32>,usize,usize)>,
    places: Arc<Places>,
    draws: usize,
    results: VecDeque<Outcome<u64>>,
    dialog_done: bool,
    ready: bool,
    burnt: Option<u64>,
    fail_tick: bool,
    log: Vec<String>,
    earn: Vec<Value>,
    carried: Carried,
    me: [f64; 2],
    speed: Option<f64>,
    classic: bool,
    foot: Option<crate::foot_courier::Walk>,
    sights: Option<Arc<Places>>,
    hospitals:Option<Arc<Places>>,
    fire:bool,fire_results:VecDeque<FireOutcome>,
    fetch: bool,
    pubs: f64,
    wanted: Option<crate::police::Wanted>,
    fetch_results: VecDeque<FetchOutcome<u64>>,
}
impl TestHost {
    fn new() -> Self {
        Self {
            tram_scope:Arc::new(()),tram:None,
            places: Places::new(vec![
                Place {
                    name: "A".into(),
                    x: 200.,
                    y: 0.,
                },
                Place {
                    name: "B".into(),
                    x: 800.,
                    y: 0.,
                },
                Place {
                    name: "C".into(),
                    x: 0.,
                    y: 250.,
                },
            ])
            .unwrap(),
            draws: 0,
            results: VecDeque::new(),
            dialog_done: false,
            ready: true,
            burnt: None,
            fail_tick: false,
            log: Vec::new(),
            earn: Vec::new(),
            carried: Carried::default(),
            me: [0., 0.],
            speed: None,
            classic: true,
            foot: None,
            sights: None,
            hospitals:None,fire:false,fire_results:VecDeque::new(),
            fetch: false,
            pubs: 0.,
            wanted: None,
            fetch_results: VecDeque::new(),
        }
    }
}
impl Host<u64> for TestHost {
    type Dialog = u64;
    fn tram(&self)->Result<Option<crate::tram_mission::Observation<'_>>,Error>{Ok(self.tram.map(|(doors,at,on,off)|crate::tram_mission::Observation{epoch:1,scope:&self.tram_scope,vehicle:crate::trams::TramId(7),point:self.me,doors,at,next:None,on,off}))}
    fn fire_preflight(&mut self)->Result<(),Error>{if self.fire{Ok(())}else{Err(Error::Unready("actual test Fire owner"))}}
    fn fire_tick(&mut self,_run:u64,_plan:&Plan,_dt:f64)->Result<FireOutcome,Error>{Ok(self.fire_results.pop_front().unwrap_or(FireOutcome::Pending))}
    fn fire_end(&mut self,_run:u64)->Result<(),Error>{self.log.push("fire.end".into());Ok(())}
    fn places(&mut self) -> Result<Arc<Places>, Error> {
        Ok(self.places.clone())
    }
    fn hospitals(&mut self)->Result<Arc<Places>,Error>{self.hospitals.clone().ok_or(Error::Unready("actual hospital catalogue"))}
    fn rng(&mut self) -> Result<f64, Error> {
        self.draws += 1;
        Ok(0.)
    }
    fn pubs_standing(&mut self) -> Result<f64, Error> {
        Ok(self.pubs)
    }
    fn classic_courier(&mut self) -> Result<(), Error> {
        if self.classic {
            Ok(())
        } else {
            Err(Error::Unready("Source pedestrian Eye handoff"))
        }
    }
    fn courier_walk(&mut self) -> Result<Option<crate::foot_courier::Walk>, Error> {
        Ok(self.foot.take())
    }
    fn tour_preflight(&mut self) -> Result<(), Error> {
        self.sights
            .as_ref()
            .map(|_| ())
            .ok_or(Error::Unready("actual Tour catalogue"))
    }
    fn getaway_preflight(&mut self)->Result<(),Error>{self.wanted.as_ref().map(|_|()).ok_or(Error::Unready("actual wanted owner"))}
    fn wanted(&mut self,stars:u8)->Result<(),Error>{self.wanted.as_mut().ok_or(Error::Unready("actual wanted owner"))?.want_at_least(stars).map_err(|_|Error::Invalid("wanted stars"))}
    fn police_lost(&mut self)->Result<bool,Error>{Ok(self.wanted.as_ref().ok_or(Error::Unready("actual wanted owner"))?.stars()==0)}
    fn fetch_preflight(&mut self) -> Result<(), Error> {
        if self.fetch {
            Ok(())
        } else {
            Err(Error::Unready("actual existing-car Fetch provider"))
        }
    }
    fn fetch_tick(
        &mut self,
        _run: u64,
        step: FetchStep,
        _plan: &Plan,
        _dt: f64,
    ) -> Result<FetchOutcome<u64>, Error> {
        self.log.push(format!("fetch.tick:{step:?}"));
        Ok(self
            .fetch_results
            .pop_front()
            .unwrap_or(FetchOutcome::Pending))
    }
    fn wreck_tick(&mut self, _run: u64, _plan: &Plan, _dt: f64) -> Result<Outcome<u64>, Error> { Ok(self.results.pop_front().unwrap_or(Outcome::Pending)) }
    fn fetch_end(&mut self, _run: u64) -> Result<(), Error> {
        self.log.push("fetch.end".into());
        Ok(())
    }
    fn sights(&mut self) -> Result<Arc<Places>, Error> {
        self.sights
            .clone()
            .ok_or(Error::Unready("actual Tour catalogue"))
    }
    fn courier_outcome(
        &mut self,
        run: u64,
        step: PassengerStep,
        plan: &Plan,
    ) -> Result<Outcome<u64>, Error> {
        if plan.pedestrian().is_some() {
            self.log.push(format!("handoff.tick:{step:?}"));
            Ok(self.results.pop_front().unwrap_or(Outcome::Pending))
        } else {
            self.courier_tick(run, step, plan).map(|done| {
                if done {
                    Outcome::Done { cargo: None }
                } else {
                    Outcome::Pending
                }
            })
        }
    }
    fn courier_tick(&mut self, _: u64, step: PassengerStep, plan: &Plan) -> Result<bool, Error> {
        let spot = if step == PassengerStep::Pickup {
            plan.from()
        } else {
            plan.to()
        };
        if !courier_go_to(self.me, spot, self.speed)? {
            return Ok(false);
        }
        self.carried
            .carry((step == PassengerStep::Pickup).then_some(BagColour::Parcel));
        self.log.push(format!("carry:{step:?}"));
        Ok(true)
    }
    fn courier_end(&mut self, _: u64, step: PassengerStep) -> Result<(), Error> {
        self.log.push(format!("courier.end:{step:?}"));
        if step == PassengerStep::Pickup {
            self.carried.carry(None);
        }
        Ok(())
    }
    fn preflight_accept(&mut self, _: &Plan, _: bool) -> Result<(), Error> {
        if self.ready {
            Ok(())
        } else {
            Err(Error::Unready("real passenger consumer"))
        }
    }
    fn cargo_burnt(&mut self, key: u64) -> Result<bool, Error> {
        self.log.push(format!("burnt:{key}"));
        Ok(self.burnt == Some(key))
    }
    fn begin_dialog(&mut self, run: u64, plan: &Plan, lines: &[&str]) -> Result<u64, Error> {
        assert_eq!(lines, plan.briefing());
        self.log.push("dialog.begin".into());
        Ok(run)
    }
    fn dialog_finished(&mut self, _: &u64) -> Result<bool, Error> {
        Ok(self.dialog_done)
    }
    fn end_dialog(&mut self, _: u64) -> Result<(), Error> {
        self.log.push("dialog.end".into());
        Ok(())
    }
    fn passenger_tick(
        &mut self,
        _: u64,
        step: PassengerStep,
        _: &Plan,
        _: Option<u64>,
        _: f64,
    ) -> Result<Outcome<u64>, Error> {
        self.log.push(format!("tick:{step:?}"));
        if self.fail_tick {
            return Err(Error::Unready("runtime actor retired unexpectedly"));
        }
        Ok(self.results.pop_front().unwrap_or(Outcome::Pending))
    }
    fn passenger_end(&mut self, _: u64, step: PassengerStep) -> Result<(), Error> {
        self.log.push(format!("end:{step:?}"));
        Ok(())
    }
    fn on_earn(&mut self, w: &Wallet, e: MoneyEvent<'_>, p: Progress) {
        self.log.push("wallet.earn".into());
        self.earn.push(json!({"what":e.what,"amount":e.amount,"balance":w.balance,"done":p.done,"earned":p.earned}))
    }
}

#[test]
fn tram_shift_uses_real_door_edges_stop_deadlines_and_one_final_source_award(){
    let mut host=TestHost::new();host.tram=Some((false,None,0,0));
    let input=Input{me:[0.,0.],vehicle:Some(Vehicle::Tram),car:None,busy:false,allowed:true};
    let mut mission=TaxiMission::new(Progress::default()).unwrap();mission.replace_tram_after_stop(Some(0.)).unwrap();
    let mut wallet=Wallet::default();let before=wallet.balance;
    mission.update(2.6,input,&mut host,&mut wallet).unwrap();assert_eq!(mission.plan().unwrap().family(),Family::Tram);assert_eq!(host.draws,0);
    mission.key(Key::J,input,&mut host).unwrap();host.dialog_done=true;mission.update(0.1,input,&mut host,&mut wallet).unwrap();
    assert_eq!(mission.active_step(),Some(MissionStep::Serve));assert_eq!(mission.snapshot().left,Some(240.));
    for stop in 0..5{
        host.tram=Some((true,Some(stop),3,2));mission.update(0.1,input,&mut host,&mut wallet).unwrap();assert_eq!(wallet.balance,before);
        host.tram=Some((false,Some(stop),3,2));mission.update(0.1,input,&mut host,&mut wallet).unwrap();
        if stop<4{assert_eq!(mission.snapshot().left,Some(240.));assert_eq!(mission.snapshot().pay,90.*(stop+1) as f64);
            host.tram=Some((true,Some(stop),3,2));mission.update(1.,input,&mut host,&mut wallet).unwrap();host.tram=Some((false,Some(stop),3,2));mission.update(1.,input,&mut host,&mut wallet).unwrap();
            assert_eq!(mission.snapshot().left,Some(238.));assert_eq!(mission.plan().unwrap().tram().unwrap().served,stop as u8+1);
        }
    }
    assert_eq!(mission.tram_done(),Some(1.));assert_eq!(wallet.balance,before+450.);assert_eq!(mission.progress().earned,450.);assert_eq!(mission.progress().done,0.);
    assert_eq!(mission.events().filter(|e|matches!(e,Event::TramDone{paid} if *paid==450.)).count(),1);
    assert_eq!(host.earn[0]["what"],"tram");assert_eq!(host.earn[0]["earned"],0.);
    mission.update(3.9,input,&mut host,&mut wallet).unwrap();assert_eq!(mission.snapshot().state,State::Idle);
    mission.update(0.2,input,&mut host,&mut wallet).unwrap();assert_eq!(mission.snapshot().state,State::Offer);assert_eq!(host.draws,0);
    mission.key(Key::J,input,&mut host).unwrap();mission.update(240.,input,&mut host,&mut wallet).unwrap();assert_eq!(mission.progress().failed,1.);assert_eq!(wallet.balance,before+450.);
    mission.key(Key::J,input,&mut host).unwrap();mission.key(Key::J,input,&mut host).unwrap();
    mission.update(20.1,Input{vehicle:None,..input},&mut host,&mut wallet).unwrap();assert_eq!(mission.progress().failed,2.);assert_eq!(mission.tram_done(),Some(1.));
}

#[test]
fn tour_uses_source_turn_same_cargo_five_steps_two_timers_and_ordered_reward() {
    let mut h = TestHost::new();
    h.sights = Some(
        Places::new(
            [("first", 500., 0.), ("tie", 200., 300.), ("next", 800., 0.)]
                .map(|(name, x, y)| Place {
                    name: name.into(),
                    x,
                    y,
                })
                .to_vec(),
        )
        .unwrap(),
    );
    let mut m = controller(0.);
    m.auto = false;
    m.enable_classic_courier_after_stop(0.).unwrap();
    m.replace_tour_after_stop(Some(0.)).unwrap();
    let mut i = input();
    i.vehicle = None;
    m.key(Key::J, i, &mut h).unwrap();
    assert_eq!(m.plan().unwrap().family(), Family::Courier);
    m.key(Key::K, i, &mut h).unwrap();
    assert_eq!(m.plan().unwrap().family(), Family::Tour);
    let p = m.plan().unwrap();
    let sights = p.tour().unwrap().sights().map(|p| [p.x, p.y]);
    let limits = (p.pickup_limit, p.dropoff_limit);
    m.key(Key::J, i, &mut h).unwrap();
    assert_eq!(m.snapshot().steps, 6);
    h.dialog_done = true;
    h.results.extend([
        Outcome::Done { cargo: Some(2) },
        Outcome::Done { cargo: None },
    ]);
    let mut wallet = Wallet::default();
    let before = wallet.balance;
    m.update(0.1, i, &mut h, &mut wallet).unwrap();
    assert_eq!(
        m.active_step(),
        Some(MissionStep::Passenger(PassengerStep::Pickup))
    );
    m.update(0.1, i, &mut h, &mut wallet).unwrap();
    assert_eq!(m.active_step(), Some(MissionStep::Pass(1)));
    assert!(m.snapshot().left.is_none());
    i.me = [sights[0][0] + 90., sights[0][1]];
    m.update(0.1, i, &mut h, &mut wallet).unwrap();
    assert_eq!(
        m.active_step(),
        Some(MissionStep::Pass(1)),
        "strict90m Source boundary"
    );
    i.car = Some(Car { key: 99 });
    i.me = sights[0];
    m.update(0.1, i, &mut h, &mut wallet).unwrap();
    assert_eq!(
        m.active_step(),
        Some(MissionStep::Pass(1)),
        "nearby wrong car cannot pass"
    );
    i.car = Some(Car { key: 2 });
    for (n, at) in sights.into_iter().enumerate() {
        assert_eq!(m.active_step(), Some(MissionStep::Pass(n + 1)));
        i.me = at;
        m.update(0.1, i, &mut h, &mut wallet).unwrap();
    }
    assert_eq!(
        m.active_step(),
        Some(MissionStep::Passenger(PassengerStep::Dropoff))
    );
    assert_eq!(m.snapshot().left, Some(limits.1));
    m.update(0.1, i, &mut h, &mut wallet).unwrap();
    let paid =
        js_round(950. + 200. * ((limits.0 - 0.1) / limits.0 + (limits.1 - 0.1) / limits.1) / 2.);
    assert_eq!(wallet.balance, before + paid);
    assert_eq!(m.tour_done(), Some(1.));
    assert_eq!(m.courier_done(), Some(0.));
    assert_eq!(m.progress().done, 0.);
    assert_eq!(m.progress().earned, paid);
    assert_eq!(h.earn.len(), 1);
    assert_eq!(h.earn[0]["what"], "tour");
    assert_eq!(h.earn[0]["done"], 0.);
    assert_eq!(h.earn[0]["earned"], 0.);
    assert!(
        m.events()
            .any(|e| matches!(e, Event::TourDone { taxi_rep: 3., .. }))
    );
    assert!(m.next.is_none(), "Source Tour has no automatic repeat");
    assert_eq!(h.log.iter().filter(|s| s.starts_with("tick:")).count(), 2);
    assert_eq!(
        h.log
            .iter()
            .filter(|s| s.starts_with("end:"))
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["end:Pickup", "end:Dropoff"]
    );
}

#[test]
fn pedestrian_recipe_keeps_source_one_line_rates_and_failed_handoff_without_reward() {
    use crate::{
        foot_courier,
        network::{Point, WalkGraph},
    };
    struct Foot;
    impl foot_courier::Host for Foot {
        fn preflight(&mut self, _: Point, _: f64) -> Result<(), Error> {
            Ok(())
        }
        fn accessible(&mut self, _: Point, _: Point, _: i32) -> Result<bool, Error> {
            Ok(true)
        }
        fn street(&mut self, _: Point) -> Result<Option<&str>, Error> {
            Ok(None)
        }
        fn random(&mut self) -> Result<f64, Error> {
            Ok(0.)
        }
    }
    let mut graph = WalkGraph::default();
    let batch=graph.add_batch(serde_json::from_value(json!([{"id":"foot","u":"a","v":"b","pts":[[0.,0.],[400.,0.]],"hw":"footway","width":1.,"name":"Actual footway"}])).unwrap()).unwrap();
    let mut h = TestHost::new();
    h.foot = foot_courier::plan(&graph, batch.edges(), [100., 0.], &mut Foot).unwrap();
    let mut m = controller(0.);
    m.enable_classic_courier_after_stop(0.).unwrap();
    let input = Input {
        vehicle: None,
        car: None,
        ..input()
    };
    m.key(Key::J, input, &mut h).unwrap();
    let p = m.plan().unwrap();
    assert_eq!(p.pedestrian().unwrap().distance(), 91.);
    assert_eq!(
        (p.pay, p.bonus, p.pickup_limit, p.dropoff_limit),
        (110., 60., 120., 155.)
    );
    assert_eq!(p.briefing(), FOOT_COURIER_BRIEFING);
    assert_eq!(p.briefing().len(), 1);
    assert_eq!(
        h.draws, 0,
        "classic Picker must not run after real foot recipe"
    );
    m.key(Key::J, input, &mut h).unwrap();
    assert_eq!(m.snapshot().step, Some(0));
    h.dialog_done = true;
    let mut wallet = Wallet::default();
    m.update(0.1, input, &mut h, &mut wallet).unwrap();
    assert_eq!(m.snapshot().step, Some(1));
    h.results.push_back(Outcome::Done { cargo: None });
    m.update(0.1, input, &mut h, &mut wallet).unwrap();
    assert_eq!(m.snapshot().step, Some(2));
    assert_eq!(m.courier_done(), Some(0.));
    h.results
        .push_back(Outcome::Failed(Failure::HandoffInterrupted));
    m.update(0.1, input, &mut h, &mut wallet).unwrap();
    assert_eq!(m.snapshot().state, State::Idle);
    assert_eq!(wallet.balance, 10000.);
    assert_eq!(m.progress().failed, 1.);
    assert_eq!(m.progress().earned, 0.);
    assert_eq!(m.courier_done(), Some(0.));
    assert!(
        m.events()
            .any(|e| *e == Event::Failed(Failure::HandoffInterrupted))
    );
    assert!(h.earn.is_empty());
    drop(graph.release(batch).unwrap());
}

#[test]
fn unsolicited_courier_obeys_source_eligibility_history_turn_and_rng() {
    for (first, threshold) in [(true, 105), (false, 420)] {
        let mut m = controller(0.);
        m.enable_classic_courier_after_stop(0.).unwrap();
        let mut h = TestHost::new();
        let mut wallet = Wallet::default();
        // Keep the ordinary car. Source vehicle() returns null for it.
        let ordinary = Input { vehicle: None, ..input() };
        let busy = Input { busy: true, ..ordinary };
        m.set_free_job_context(Some(first));
        for _ in 0..threshold * 4 {
            m.update(0.25, ordinary, &mut h, &mut wallet).unwrap();
        }
        assert_eq!(m.free, threshold as f64);
        m.update(0.25, busy, &mut h, &mut wallet).unwrap();
        m.update(0.25, input(), &mut h, &mut wallet).unwrap();
        m.set_free_job_context(None);
        m.update(0.25, ordinary, &mut h, &mut wallet).unwrap();
        m.set_free_job_context(Some(first));
        m.auto = false;
        m.update(0.25, ordinary, &mut h, &mut wallet).unwrap();
        m.auto = true;
        assert_eq!(m.free, threshold as f64);
        h.classic = false;
        m.update(0.25, ordinary, &mut h, &mut wallet).unwrap();
        assert_eq!((h.draws, m.turn, m.snapshot().state), (0, 0, State::Idle));
        h.classic = true;
        m.update(0.25, ordinary, &mut h, &mut wallet).unwrap();
        assert_eq!(m.plan().unwrap().family(), Family::Courier);
        assert_eq!((m.free, m.turn, m.snapshot().state), (0., 1, State::Offer));
        assert_eq!(h.draws, 2);
        for _ in 0..80 {
            m.update(0.25, ordinary, &mut h, &mut wallet).unwrap();
        }
        assert_eq!((m.free, m.turn, m.snapshot().state), (0., 1, State::Idle));
        assert_eq!(h.draws, 2);
    }
}

#[test]
fn classic_courier_uses_same_scheduler_real_carry_cleanup_and_wallet_order() {
    let mut m = controller(0.);
    m.enable_classic_courier_after_stop(1.).unwrap();
    let mut h = TestHost::new();
    let on_foot = Input {
        vehicle: None,
        car: None,
        ..input()
    };
    m.key(Key::J, on_foot, &mut h).unwrap();
    let p = m.plan().unwrap();
    assert_eq!(p.family(), Family::Courier);
    assert_eq!(
        (
            p.from().x,
            p.to().x,
            p.pay,
            p.bonus,
            p.pickup_limit,
            p.dropoff_limit
        ),
        (200., 800., 260., 130., 164., 283.)
    );
    m.update(0.1, on_foot, &mut h, &mut Wallet::default())
        .unwrap();
    assert_eq!(
        m.snapshot().state,
        State::Offer,
        "no-needs offer incorrectly cleared on foot"
    );
    let draws = h.draws;
    assert_eq!(
        m.key(Key::K, on_foot, &mut h),
        Err(Error::Unready("source next job: sightseeing tour"))
    );
    assert!(m.fault().is_none());
    assert_eq!(m.snapshot().state, State::Offer);
    assert_eq!(
        h.draws, draws,
        "unsupported next definition silently rerolled courier"
    );
    m.key(Key::J, on_foot, &mut h).unwrap();
    assert_eq!(m.snapshot().step, Some(0));
    h.me = [200., 0.];
    h.speed = Some(1.21);
    let mut wallet = Wallet::default();
    m.update(0.1, on_foot, &mut h, &mut wallet).unwrap();
    assert_eq!(h.carried.carried(), None);
    h.speed = Some(1.2);
    m.update(0.1, on_foot, &mut h, &mut wallet).unwrap();
    assert_eq!(h.carried.carried(), Some(BagColour::Parcel));
    assert_eq!(m.snapshot().step, Some(1));
    h.me = [800., 0.];
    m.update(0.1, on_foot, &mut h, &mut wallet).unwrap();
    assert_eq!(h.carried.carried(), None);
    let paid = js_round(260. + 130. * ((163.8 / 164. + 282.9 / 283.) / 2.));
    assert_eq!(wallet.balance, 10000. + paid);
    assert_eq!(
        m.progress().done,
        0.,
        "courier completion incremented taxi count"
    );
    assert_eq!(m.courier_done(), Some(2.));
    assert_eq!(m.progress().earned, paid);
    assert!(m.events().any(|e| *e
        == Event::CourierDone {
            paid,
            courier_rep: 4.
        }));
    assert_eq!(h.earn[0]["what"], "courier");
    assert_eq!(h.earn[0]["earned"], 0.);
    assert!(
        h.log
            .iter()
            .position(|v| v == "courier.end:Pickup")
            .unwrap()
            < h.log.iter().position(|v| v == "wallet.earn").unwrap()
    );
    assert!(m.next.is_none(), "courier is not source again=true");
    m.stop(&mut h).unwrap();
    let clocks = (m.turn, m.in_for, m.asked_in, m.next, m.was_in);
    m.replace_classic_courier_after_stop(None).unwrap();
    assert_eq!(
        m.courier_done(),
        None,
        "unsupported unowned import became Courier0"
    );
    assert_eq!((m.turn, m.in_for, m.asked_in, m.next, m.was_in), clocks);
    assert!(
        m.replace_classic_courier_after_stop(Some(f64::NAN))
            .is_err()
    );
    assert_eq!(m.courier_done(), None);
}
#[test]
fn classic_courier_refuses_eye_before_rng_and_source_stop_clears_actual_carried_colour() {
    let mut m = controller(0.);
    m.enable_classic_courier_after_stop(0.).unwrap();
    let mut h = TestHost::new();
    h.classic = false;
    let foot = Input {
        vehicle: None,
        car: None,
        ..input()
    };
    assert_eq!(
        m.key(Key::J, foot, &mut h),
        Err(Error::Unready("Source pedestrian Eye handoff"))
    );
    assert!(m.fault().is_none());
    assert_eq!(h.draws, 0);
    assert_eq!(m.snapshot().state, State::Idle);
    h.classic = true;
    m.key(Key::J, foot, &mut h).unwrap();
    m.key(Key::J, foot, &mut h).unwrap();
    assert!(m.run.as_ref().unwrap().briefing);
    h.dialog_done = true;
    m.update(0., foot, &mut h, &mut Wallet::default()).unwrap();
    h.carried.carry(Some(BagColour::Courier(
        crate::driving::CourierColour::Blue,
    )));
    m.stop(&mut h).unwrap();
    assert_eq!(
        h.carried.carried(),
        None,
        "source begun pickup end clears actual carried state even before collection"
    );
    assert_eq!(m.progress().failed, 0.);
    assert_eq!(m.courier_done(), Some(0.));
    assert_eq!(
        courier_go_to(
            [12., 0.],
            &Place {
                name: String::new(),
                x: 0.,
                y: 0.
            },
            None
        ),
        Ok(true)
    );
    assert_eq!(
        courier_go_to(
            [12.01, 0.],
            &Place {
                name: String::new(),
                x: 0.,
                y: 0.
            },
            None
        ),
        Ok(false)
    );
}
fn input() -> Input<u64> {
    Input {
        me: [0., 0.],
        vehicle: Some(Vehicle::Taxi),
        car: Some(Car { key: 2 }),
        busy: false,
        allowed: true,
    }
}
fn controller(done: f64) -> TaxiMission<u64, u64> {
    TaxiMission::new(Progress {
        done,
        ..Default::default()
    })
    .unwrap()
}
fn accept(m: &mut TaxiMission<u64, u64>, h: &mut TestHost) {
    m.key(Key::J, input(), h).unwrap();
    m.key(Key::J, input(), h).unwrap();
}

#[test]
fn actual_original_source_trace_and_recorded_passenger_returns() {
    let f: Value =
        serde_json::from_str(include_str!("../../../../tests/fixtures/taxi-mission.json")).unwrap();
    let mut h = TestHost::new();
    h.results = f["returns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| match r["outcome"].as_str().unwrap() {
            "pending" => Outcome::Pending,
            "done" => Outcome::Done {
                cargo: r["cargo"].as_u64(),
            },
            _ => panic!("fixture failure needs explicit source reason"),
        })
        .collect();
    let mut m = controller(0.);
    let mut w = Wallet::default();
    let mut i = input();
    for row in f["trace"].as_array().unwrap() {
        let a = &row["action"];
        match a["label"].as_str() {
            Some("dialog completed") => h.dialog_done = true,
            Some("pickup begins") => i.me = [200., 0.],
            Some("dropoff/reward") => i.me = [800., 0.],
            Some("exact away boundary") => {
                i.car = None;
                i.vehicle = None
            }
            _ => {}
        }
        if let Some(dt) = a["update"].as_f64() {
            m.update(dt, i, &mut h, &mut w).unwrap()
        } else {
            m.key(if a["key"] == "KeyJ" { Key::J } else { Key::K }, i, &mut h)
                .unwrap();
        }
        let s = m.snapshot();
        let p = m.progress();
        let actual = json!({"state":match s.state{State::Idle=>"idle",State::Offer=>"offer",State::On=>"on"},"step":s.step,"steps":s.steps,"left":s.left,"offer_left":s.offer_left,"away":s.away,"pay":s.pay,"cargo":s.cargo,"sure":s.sure,"note_left":s.note_left,"done":p.done,"failed":p.failed,"earned":p.earned,"balance":w.balance,"draws":h.draws});
        for (key, value) in actual.as_object().unwrap() {
            if value.is_number() && row[key].is_number() {
                assert!(
                    (value.as_f64().unwrap() - row[key].as_f64().unwrap()).abs() < 1e-10,
                    "{a}: {key}: {value} vs {}",
                    row[key]
                );
            } else {
                assert_eq!(value, &row[key], "{a}: {key}")
            }
        }
        if s.state == State::Idle && p.done == 1. && a["label"] == "dropoff/reward" {
            assert_eq!(
                m.events().copied().collect::<Vec<_>>(),
                vec![
                    Event::Cargo(None),
                    Event::BannerDone { paid: 169. },
                    Event::Done {
                        paid: 169.,
                        taxi_rep: 4.
                    }
                ]
            );
        }
    }
    assert!(h.results.is_empty());
    assert_eq!(h.earn.len(), 1);
    assert_eq!(h.earn[0]["what"], f["earn"][0]["what"]);
    for k in ["amount", "balance", "done", "earned"] {
        assert_eq!(h.earn[0][k].as_f64(), f["earn"][0][k].as_f64())
    }
    let position = h.log.iter().position(|v| v == "wallet.earn").unwrap();
    assert_eq!(
        &h.log[position - 3..position],
        ["dialog.end", "end:Pickup", "end:Dropoff"]
    );
}

#[test]
fn offer_boundaries_busy_once_exit_and_missing_acceptance_are_real() {
    let mut m = controller(0.);
    let mut h = TestHost::new();
    let mut w = Wallet::default();
    let mut i = input();
    i.busy = true;
    m.update(3., i, &mut h, &mut w).unwrap();
    assert_eq!(h.draws, 0);
    i.busy = false;
    m.update(0., i, &mut h, &mut w).unwrap();
    assert_eq!(m.snapshot().state, State::Offer);
    h.ready = false;
    assert_eq!(
        m.key(Key::J, i, &mut h),
        Err(Error::Unready("real passenger consumer"))
    );
    assert!(m.fault().is_none());
    assert_eq!(m.snapshot().state, State::Offer);
    assert!(h.log.is_empty());
    m.update(20., i, &mut h, &mut w).unwrap();
    assert_eq!(m.snapshot().state, State::Idle);
    assert_eq!(
        m.events().copied().collect::<Vec<_>>(),
        vec![Event::OfferCleared]
    );
    m.update(3., i, &mut h, &mut w).unwrap();
    assert_eq!(h.draws, 2); // asked once in this logical vehicle role
    m.stop(&mut h).unwrap();
    m.replace_progress_after_stop(Progress {
        done: 4.,
        failed: 2.,
        earned: 99.,
    })
    .unwrap();
    m.update(0., i, &mut h, &mut w).unwrap();
    assert_eq!(h.draws, 2); // resume does not reset askedIn or fabricate a new offer
    assert_eq!(m.progress().done, 4.);
    i.vehicle = None;
    i.car = None;
    m.update(0., i, &mut h, &mut w).unwrap();
    i = input();
    m.update(2.501, i, &mut h, &mut w).unwrap();
    assert_eq!(h.draws, 4);
    i.vehicle = None;
    m.update(0., i, &mut h, &mut w).unwrap();
    assert_eq!(m.snapshot().state, State::Idle);
    m.auto = false;
    i = input();
    m.update(100., i, &mut h, &mut w).unwrap();
    assert_eq!(h.draws, 4);
}

#[test]
fn true_cargo_identity_burn_order_and_latched_partial_error() {
    let mut m = controller(1.);
    let mut h = TestHost::new();
    let mut w = Wallet::default();
    accept(&mut m, &mut h);
    h.results.push_back(Outcome::Done { cargo: Some(2) });
    m.update(0.1, input(), &mut h, &mut w).unwrap();
    let mut changed = input();
    changed.car = Some(Car { key: 99 });
    h.burnt = Some(2);
    m.update(25., changed, &mut h, &mut w).unwrap();
    assert!(m.events().any(|e| *e == Event::Failed(Failure::CarWreck)));
    assert_eq!(m.progress().failed, 1.);
    assert_eq!(w.balance, 10000.);
    assert!(h.log.iter().any(|v| v == "burnt:2"));
    let mut m = controller(1.);
    accept(&mut m, &mut h);
    h.fail_tick = true;
    assert!(matches!(
        m.update(0.1, input(), &mut h, &mut w),
        Err(Error::Unready(_))
    ));
    let count = h.log.len();
    assert_eq!(m.update(0.1, input(), &mut h, &mut w), Err(Error::Faulted));
    assert_eq!(h.log.len(), count);
}

#[test]
fn first_dialog_lease_timeout_stop_interruption_and_no_false_money() {
    let mut m = controller(0.);
    let mut h = TestHost::new();
    let mut w = Wallet::default();
    accept(&mut m, &mut h);
    m.update(1., input(), &mut h, &mut w).unwrap();
    assert_eq!(m.snapshot().step, Some(0));
    assert_eq!(m.snapshot().left, None);
    assert!(!h.log.iter().any(|v| v.starts_with("tick:")));
    m.interrupted(&mut h, true).unwrap();
    assert_eq!(m.progress().failed, 1.);
    assert_eq!(
        m.events().copied().collect::<Vec<_>>(),
        vec![Event::Failed(Failure::Wasted)]
    );
    assert_eq!(h.log.last().unwrap(), "dialog.end");
    assert_eq!(w.balance, 10000.);
    let mut m = controller(1.);
    accept(&mut m, &mut h);
    let limit = m.snapshot().left.unwrap();
    m.update(limit, input(), &mut h, &mut w).unwrap();
    assert!(m.events().any(|v| *v == Event::Failed(Failure::Timeout)));
    assert_eq!(m.progress().failed, 1.);
    let mut m = controller(1.);
    accept(&mut m, &mut h);
    m.stop(&mut h).unwrap();
    assert_eq!(m.progress().failed, 0.);
    assert_eq!(m.snapshot().state, State::Idle);
}

#[test]
fn complete_places_caps_fallback_ties_name_exclusions_and_budget() {
    let mut h = TestHost::new();
    h.places = Places::new(vec![
        Place {
            name: "same".into(),
            x: 100.,
            y: 0.,
        },
        Place {
            name: "same".into(),
            x: -100.,
            y: 0.,
        },
        Place {
            name: "other".into(),
            x: 700.,
            y: 0.,
        },
    ])
    .unwrap();
    let plan = make_plan([0., 0.], &mut h, Family::Taxi).unwrap().unwrap();
    assert_eq!(plan.from().x, 100.);
    assert_eq!(plan.to().name, "other");
    assert_eq!(h.draws, 1); // fallback stable first; only second ring samples RNG
    let too_many = (0..MAX_PLACES + 1)
        .map(|_| Place {
            name: String::new(),
            x: 0.,
            y: 0.,
        })
        .collect();
    assert!(matches!(Places::new(too_many), Err(Error::Limit(_))));
    let huge = vec![Place {
        name: "a".repeat(MAX_SNAPSHOT_BYTES),
        x: 0.,
        y: 0.,
    }];
    assert!(matches!(Places::new(huge), Err(Error::Limit(_))));
    assert!(matches!(
        Places::new(vec![Place {
            name: String::new(),
            x: f64::NAN,
            y: 0.
        }]),
        Err(Error::Invalid(_))
    ));
    drop(plan);
    let mut m = controller(1.);
    m.key(Key::J, input(), &mut h).unwrap();
    assert!(m.retained_bytes() < 4 * 1024 * 1024);
    let holds = Arc::strong_count(&h.places);
    assert!(holds > 1);
    m.stop(&mut h).unwrap();
    assert_eq!(Arc::strong_count(&h.places), 1);
}

#[test]
fn fetch_source_turn_same_car_base_damage_then_wallet_counter_and_cleanup_order() {
    let mut h = TestHost::new();
    h.fetch = true;
    h.sights = Some(
        Places::new(
            [("first", 500., 0.), ("tie", 200., 300.), ("next", 800., 0.)]
                .map(|(name, x, y)| Place {
                    name: name.into(),
                    x,
                    y,
                })
                .to_vec(),
        )
        .unwrap(),
    );
    let mut m = controller(0.);
    m.auto = false;
    m.enable_classic_courier_after_stop(0.).unwrap();
    m.replace_tour_after_stop(Some(0.)).unwrap();
    m.replace_fetch_after_stop(Some(7.)).unwrap();
    let mut i = input();
    i.vehicle = None;
    m.key(Key::J, i, &mut h).unwrap();
    m.key(Key::K, i, &mut h).unwrap();
    m.key(Key::K, i, &mut h).unwrap();
    assert_eq!(m.plan().unwrap().family(), Family::Fetch);
    let p = m.plan().unwrap();
    let (pay, bonus, pickup, delivery) = (p.pay, p.bonus, p.pickup_limit, p.dropoff_limit);
    assert_eq!([p.from().x, p.from().y], [200., 0.]);
    assert_eq!([p.to().x, p.to().y], [800., 0.]);
    m.key(Key::J, i, &mut h).unwrap();
    h.dialog_done = true;
    let mut wallet = Wallet::default();
    let balance = wallet.balance;
    m.update(0.1, i, &mut h, &mut wallet).unwrap();
    assert_eq!(m.active_step(), Some(MissionStep::Fetch(FetchStep::Take)));
    h.fetch_results.push_back(FetchOutcome::Done {
        cargo: Some(2),
        pay: None,
    });
    m.update(0.1, i, &mut h, &mut wallet).unwrap();
    assert_eq!(m.snapshot().cargo, Some(2));
    assert_eq!(m.active_step(), Some(MissionStep::Fetch(FetchStep::Bring)));
    i.car = Some(Car { key: 99 });
    m.update(0.5, i, &mut h, &mut wallet).unwrap();
    assert_eq!(m.snapshot().away, 0.5);
    i.car = Some(Car { key: 2 });
    let adjusted = crate::fetch_mission::damage_pay(pay, 60.).unwrap();
    h.fetch_results.push_back(FetchOutcome::Done {
        cargo: None,
        pay: Some(adjusted),
    });
    m.update(0.1, i, &mut h, &mut wallet).unwrap();
    let paid =
        js_round(adjusted + bonus * ((pickup - 0.1) / pickup + (delivery - 0.6) / delivery) / 2.);
    assert_eq!(wallet.balance, balance + paid);
    assert_eq!(m.fetch_done(), Some(8.));
    assert_eq!(m.progress().earned, paid);
    assert_eq!(m.progress().failed, 0.);
    assert_eq!(m.tour_done(), Some(0.));
    assert_eq!(m.courier_done(), Some(0.));
    assert!(m.next.is_none());
    assert_eq!(h.earn[0]["what"], "fetch");
    assert_eq!(h.earn[0]["earned"], 0.);
    assert_eq!(h.log.iter().filter(|s| *s == "fetch.end").count(), 1);
    let end = h.log.iter().position(|s| s == "fetch.end").unwrap();
    let earn = h.log.iter().position(|s| s == "wallet.earn").unwrap();
    assert!(end < earn);
    assert!(
        m.events()
            .any(|e| matches!(e,Event::FetchDone{paid:p,pubs_rep:4.}if *p==paid))
    );
}

#[test]
fn wreck_ordinary_pub_rotation_one_place_exactly_once_award_and_retained_car() {
    let mut h = TestHost::new();
    h.fetch = true; h.pubs = 4.; h.sights = Some(Places::new([("first",500.,0.),("tie",200.,300.),("next",800.,0.)].map(|(name,x,y)|Place{name:name.into(),x,y}).to_vec()).unwrap());
    let mut m = controller(0.); m.auto=false;
    m.enable_classic_courier_after_stop(0.).unwrap();
    m.replace_tour_after_stop(Some(0.)).unwrap();
    m.replace_fetch_after_stop(Some(2.)).unwrap();
    m.replace_wreck_after_stop(Some(0.)).unwrap();
    let mut i=input(); i.vehicle=None; i.car=None;
    m.key(Key::J,i,&mut h).unwrap();
    for _ in 0..3 {m.key(Key::K,i,&mut h).unwrap();}
    let p=m.plan().unwrap();
    assert_eq!(p.family(),Family::Wreck);
    assert_eq!([p.from().x,p.from().y],[p.to().x,p.to().y]);
    assert_eq!((p.pay,p.bonus,p.step_count()),(600.,250.,1));
    let limit=p.pickup_limit;
    m.key(Key::J,i,&mut h).unwrap();
    let mut w=Wallet::default(); let balance=w.balance;
    h.dialog_done=true;
    m.update(0.1,i,&mut h,&mut w).unwrap();
    assert_eq!(m.active_step(),Some(MissionStep::Wreck));
    h.results.push_back(Outcome::Done{cargo:None});
    m.update(0.1,i,&mut h,&mut w).unwrap();
    let paid=js_round(600.+250.*((limit-0.1)/limit));
    assert_eq!(w.balance,balance+paid);
    assert_eq!(m.wreck_done(),Some(1.)); assert_eq!(m.fetch_done(),Some(2.));
    assert_eq!(m.progress().earned,paid);
    assert_eq!(h.earn.len(),1); assert_eq!(h.earn[0]["what"],"wreck");
    assert_eq!(h.log.iter().filter(|s|*s=="fetch.end").count(),1);
    m.update(0.1,i,&mut h,&mut w).unwrap(); assert_eq!(w.balance,balance+paid);
    assert!(m.next.is_none());
}

#[test]
fn getaway_keeps_same_passenger_and_waits_for_actual_wanted_before_dropoff() {
    let mut h=TestHost::new();h.pubs=8.;h.fetch=true;
    h.sights=Some(Places::new([("first",500.,0.),("tie",200.,300.),("next",800.,0.)].map(|(name,x,y)|Place{name:name.into(),x,y}).to_vec()).unwrap());
    let budget=crate::network::GraphBudget::new(crate::network::GraphLimits::default());
    h.wanted=Some(crate::police::Wanted::new(&budget,0.).unwrap());
    let mut m=controller(0.);m.auto=false;
    m.enable_classic_courier_after_stop(0.).unwrap();m.replace_tour_after_stop(Some(0.)).unwrap();m.replace_fetch_after_stop(Some(0.)).unwrap();m.replace_wreck_after_stop(Some(0.)).unwrap();m.replace_getaway_after_stop(Some(0.)).unwrap();
    let mut i=input();i.vehicle=None;
    m.key(Key::J,i,&mut h).unwrap();for _ in 0..4{m.key(Key::K,i,&mut h).unwrap();}
    let p=m.plan().unwrap();assert_eq!(p.family(),Family::Getaway);assert_eq!((p.pay,p.bonus,p.step_count()),(800.,200.,3));
    let pickup=p.pickup_limit;let dropoff=p.dropoff_limit;
    m.key(Key::J,i,&mut h).unwrap();h.dialog_done=true;
    let mut w=Wallet::default();let balance=w.balance;
    m.update(0.1,i,&mut h,&mut w).unwrap();h.results.push_back(Outcome::Done{cargo:Some(2)});
    m.update(0.1,i,&mut h,&mut w).unwrap();
    assert_eq!(m.active_step(),Some(MissionStep::Lose));assert_eq!(m.snapshot().cargo,Some(2));assert!(m.snapshot().left.is_none());
    assert_eq!(h.wanted.as_ref().unwrap().heat(),4.5);assert_eq!(h.wanted.as_ref().unwrap().stars(),2);
    m.update(0.1,i,&mut h,&mut w).unwrap();assert_eq!(m.active_step(),Some(MissionStep::Lose));assert_eq!(w.balance,balance);
    // CPU policy seam: a real Wanted owner reaches zero. The ordinary device
    // scenario must separately qualify natural escape; this is not that claim.
    h.wanted.as_mut().unwrap().forgive();
    m.update(0.1,i,&mut h,&mut w).unwrap();assert_eq!(m.active_step(),Some(MissionStep::Passenger(PassengerStep::Dropoff)));assert_eq!(m.snapshot().cargo,Some(2));
    h.results.push_back(Outcome::Done{cargo:None});m.update(0.1,i,&mut h,&mut w).unwrap();
    let paid=js_round(800.+200.*((pickup-0.1)/pickup+(dropoff-0.1)/dropoff)/2.);
    assert_eq!(w.balance,balance+paid);assert_eq!(m.getaway_done(),Some(1.));assert_eq!(m.wreck_done(),Some(0.));assert_eq!(h.earn.len(),1);assert_eq!(h.earn[0]["what"],"getaway");
    m.update(0.1,i,&mut h,&mut w).unwrap();assert_eq!(w.balance,balance+paid);
}

#[test]
fn ambulance_patient_run_uses_ordered_hospital_source_terms_same_cargo_and_repeat(){
    let mut h=TestHost::new();
    h.hospitals=Some(Places::new(vec![
        Place{name:"too close".into(),x:350.,y:0.},
        Place{name:"first equally near hospital".into(),x:700.,y:0.},
        Place{name:"second equally near hospital".into(),x:-300.,y:0.},
    ]).unwrap());
    let mut m=controller(4.);m.replace_ambulance_after_stop(Some(0.)).unwrap();
    let mut i=input();i.vehicle=Some(Vehicle::Ambulance);let mut wallet=Wallet::default();
    m.update(2.5,i,&mut h,&mut wallet).unwrap();assert_eq!(m.snapshot().state,State::Idle);
    m.update(0.1,i,&mut h,&mut wallet).unwrap();
    let plan=m.plan().unwrap();assert_eq!(plan.family(),Family::Ambulance);assert_eq!(plan.required_vehicle(),Some(Vehicle::Ambulance));assert_eq!(plan.dropoff_radius(),30.);
    assert_eq!(plan.from().name,"A");assert_eq!(plan.to().name,"first equally near hospital");assert_eq!(h.draws,1,"hospital nearest/tie makes no extra RNG draw");
    assert_eq!((plan.pay,plan.bonus,plan.pickup_limit,plan.dropoff_limit),(330.,170.,97.,133.));
    m.key(Key::J,i,&mut h).unwrap();assert_eq!(m.snapshot().steps,3);assert!(m.snapshot().left.is_none());
    m.update(6.,i,&mut h,&mut wallet).unwrap();assert!(m.snapshot().left.is_none(),"actual dialogue is not a timed treatment");
    h.dialog_done=true;m.update(0.1,i,&mut h,&mut wallet).unwrap();
    h.results.push_back(Outcome::Done{cargo:Some(2)});m.update(0.1,i,&mut h,&mut wallet).unwrap();assert_eq!(m.snapshot().cargo,Some(2));
    h.results.push_back(Outcome::Done{cargo:None});m.update(0.1,i,&mut h,&mut wallet).unwrap();
    let paid=js_round(330.+170.*((96.9/97.+132.9/133.)/2.));
    assert_eq!(m.ambulance_done(),Some(1.));assert_eq!(m.progress().done,4.);assert_eq!(m.progress().earned,paid);
    assert!(m.events().any(|e|*e==Event::AmbulanceDone{paid}));assert_eq!(h.earn[0]["what"],"ambulance");assert_eq!(h.earn[0]["earned"],0.);
    assert_eq!(m.snapshot().state,State::Idle);assert!(h.log.ends_with(&["end:Pickup".into(),"end:Dropoff".into(),"wallet.earn".into()]));
    m.update(4.,i,&mut h,&mut wallet).unwrap();assert_eq!(m.plan().unwrap().family(),Family::Ambulance);assert_eq!(m.ambulance_done(),Some(1.));
    m.key(Key::J,i,&mut h).unwrap();assert_eq!(m.snapshot().steps,2,"only first completed family needs its Source briefing");
    i.vehicle=None;i.car=None;m.update(20.,i,&mut h,&mut wallet).unwrap();assert_eq!(m.snapshot().state,State::On);
    m.update(0.1,i,&mut h,&mut wallet).unwrap();assert_eq!(m.snapshot().state,State::Idle);assert_eq!(m.progress().failed,1.);assert_eq!(m.ambulance_done(),Some(1.));
}
#[test]
fn ambulance_empty_hospital_catalogue_uses_existing_source_fallback_picker(){
    let mut h=TestHost::new();h.hospitals=Some(Places::new(Vec::new()).unwrap());
    let mut m=controller(0.);m.auto=false;m.replace_ambulance_after_stop(Some(3.)).unwrap();let mut i=input();i.vehicle=Some(Vehicle::Ambulance);
    m.key(Key::J,i,&mut h).unwrap();let p=m.plan().unwrap();assert_eq!(p.from().name,"A");assert_eq!(p.to().name,"B");assert_eq!(h.draws,2);
    m.key(Key::J,i,&mut h).unwrap();assert_eq!(m.snapshot().steps,2);
    m.key(Key::J,i,&mut h).unwrap();m.key(Key::J,i,&mut h).unwrap();assert_eq!(m.snapshot().state,State::Idle);assert_eq!(m.progress().failed,0.);assert_eq!(m.ambulance_done(),Some(3.));
}

#[test]
fn fire_call_records_arrival_bonus_once_stops_deadline_and_preserves_family_progress(){
 let mut h=TestHost::new();h.fire=true;let mut m=controller(3.);m.replace_fire_after_stop(Some(0.)).unwrap();let mut i=input();i.vehicle=Some(Vehicle::Fire);let mut wallet=Wallet::default();
 m.update(2.6,i,&mut h,&mut wallet).unwrap();let p=m.plan().unwrap();assert_eq!(p.family(),Family::Fire);assert_eq!(p.required_vehicle(),Some(Vehicle::Fire));assert_eq!(p.from().name,"B");assert_eq!((p.pay,p.bonus,p.pickup_limit),(400.,300.,213.));assert_eq!(h.draws,1);
 m.key(Key::J,i,&mut h).unwrap();assert_eq!(m.snapshot().steps,2);h.dialog_done=true;m.update(0.1,i,&mut h,&mut wallet).unwrap();assert_eq!(m.snapshot().left,Some(213.));
 m.update(2.,i,&mut h,&mut wallet).unwrap();h.fire_results.push_back(FireOutcome::Arrived);m.update(0.1,i,&mut h,&mut wallet).unwrap();assert_eq!(m.snapshot().left,None);
 m.update(240.,i,&mut h,&mut wallet).unwrap();assert_eq!(m.snapshot().state,State::On,"Source fire determines pace after arrival");
 h.fire_results.push_back(FireOutcome::Done);m.update(0.1,i,&mut h,&mut wallet).unwrap();let paid=js_round(400.+300.*210.9/213.);
 assert_eq!(m.fire_done(),Some(1.));assert_eq!(m.progress().done,3.);assert_eq!(m.progress().earned,paid);assert!(m.events().any(|e|*e==Event::FireDone{paid}));assert_eq!(h.earn[0]["what"],"fire");assert!(h.log.ends_with(&["dialog.end".into(),"fire.end".into(),"wallet.earn".into()]));
 m.update(4.,i,&mut h,&mut wallet).unwrap();assert_eq!(m.plan().unwrap().family(),Family::Fire);m.key(Key::J,i,&mut h).unwrap();assert_eq!(m.snapshot().steps,1);h.fire_results.push_back(FireOutcome::Failed(Failure::FireExploded));m.update(0.1,i,&mut h,&mut wallet).unwrap();assert_eq!(m.progress().failed,1.);assert_eq!(m.fire_done(),Some(1.));assert!(m.events().any(|e|*e==Event::Failed(Failure::FireExploded)));
}

#[test]
fn direct_tram_launch_on_foot_requires_takeover_within_source_grace() {
    let foot = Input { vehicle: None, car: None, ..input() };
    let cab = Input { vehicle: Some(Vehicle::Tram), ..foot };
    for take_over in [false, true] {
        let mut host = TestHost::new();
        let mut mission = controller(0.);
        mission.replace_tram_after_stop(Some(0.)).unwrap();
        let mut wallet = Wallet::default();
        let before = wallet.balance;
        assert!(mission.key(Key::Start(Family::Tram), foot, &mut host).unwrap());
        assert_eq!(mission.snapshot().steps, 2);
        host.dialog_done = true;
        mission.update(1., foot, &mut host, &mut wallet).unwrap();
        mission.update(19., foot, &mut host, &mut wallet).unwrap();
        assert_eq!(mission.snapshot().away, 20.);
        assert_eq!(mission.snapshot().state, State::On);
        assert!(mission.target().is_none());
        assert!(!mission.plan().unwrap().tram().unwrap().bound());
        if take_over {
            host.tram = Some((true, Some(3), 0, 0));
            mission.update(0.1, cab, &mut host, &mut wallet).unwrap();
            assert!(mission.plan().unwrap().tram().unwrap().bound());
            assert_eq!(mission.snapshot().away, 0.);
            host.tram = Some((false, Some(3), 2, 1));
            mission.update(0.1, cab, &mut host, &mut wallet).unwrap();
            assert_eq!(mission.snapshot().pay, 78.);
            assert_eq!(mission.snapshot().left, Some(240.));
        } else {
            mission.update(0.1, foot, &mut host, &mut wallet).unwrap();
            assert_eq!(mission.snapshot().state, State::Idle);
            assert!(mission.events().any(|e| matches!(e, Event::Failed(Failure::Away))));
            assert_eq!(mission.progress().failed, 1.);
        }
        assert_eq!(wallet.balance, before);
        assert_eq!(mission.tram_done(), Some(0.));
        assert_eq!(host.draws, 0);
    }
}

#[test]
fn direct_job_launch_plans_once_without_asking_or_accepting_an_offer() {
    for done in [0., 1.] {
        let mut host = TestHost::new();
        let mut mission = controller(done);
        let mut user = input();
        user.vehicle = None;
        user.car = None;
        assert!(mission.key(Key::Start(Family::Taxi), user, &mut host).unwrap());
        assert_eq!(mission.snapshot().state, State::On);
        let mut events = mission.events();
        assert_eq!(events.next(), Some(&Event::Started { run: 1, briefing: done == 0. }));
        assert!(!events.any(|e| matches!(e, Event::Offered)));
        assert_eq!(mission.turn, 0);
        let mut normal = controller(done);
        let mut comparison = TestHost::new();
        accept(&mut normal, &mut comparison);
        let planned = mission.plan().unwrap();
        let offered = normal.plan().unwrap();
        for (a, b) in [(planned.from(), offered.from()), (planned.to(), offered.to())] {
            assert_eq!((&a.name, a.x, a.y), (&b.name, b.x, b.y));
        }
    }
}
