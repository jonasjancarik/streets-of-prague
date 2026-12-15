#[path = "../src/native_mission_dialog.rs"]
mod native_mission_dialog;
#[path = "../src/native_mission_hud.rs"]
mod native_mission_hud;
use native_mission_dialog as dialog;
use native_mission_hud as hud;
use sop_app::persistence::preferences::Lang;
use sop_core::{
    money::{MoneyEvent, Wallet},
    taxi_mission as taxi,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    sync::Arc,
};
thread_local! { static ALLOCS: Cell<Option<usize>> = const { Cell::new(None) }; }
struct Alloc;
fn allocation() {
    let _ = ALLOCS.try_with(|v| {
        if let Some(n) = v.get() {
            v.set(Some(n + 1));
        }
    });
}
unsafe impl GlobalAlloc for Alloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        allocation();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Alloc = Alloc;
/// Only asks the actual scheduler to make a plan. Never admits fake passengers.
struct Host {
    places: Arc<taxi::Places>,
    walk: Option<sop_core::foot_courier::Walk>,
}
impl Host {
    fn new(a: &str, b: &str) -> Self {
        Self {
            walk: None,
            places: taxi::Places::new(vec![
                taxi::Place {
                    name: a.into(),
                    x: 200.,
                    y: 0.,
                },
                taxi::Place {
                    name: b.into(),
                    x: 800.,
                    y: 0.,
                },
            ])
            .unwrap(),
        }
    }
}
impl taxi::Host<u64> for Host {
    type Dialog = ();
    fn places(&mut self) -> Result<Arc<taxi::Places>, taxi::Error> {
        Ok(self.places.clone())
    }
    fn rng(&mut self) -> Result<f64, taxi::Error> {
        Ok(0.)
    }
    fn pubs_standing(&mut self) -> Result<f64, taxi::Error> {
        Ok(0.)
    }
    fn classic_courier(&mut self) -> Result<(), taxi::Error> {
        Ok(())
    }
    fn tour_preflight(&mut self) -> Result<(), taxi::Error> {
        Ok(())
    }
    fn fetch_preflight(&mut self) -> Result<(), taxi::Error> {
        Ok(())
    }
    fn sights(&mut self) -> Result<Arc<taxi::Places>, taxi::Error> {
        taxi::Places::new(
            [
                ("Národní divadlo", 500., 0.),
                ("Karlův most", 800., 0.),
                ("Rudolfinum", 200., 300.),
            ]
            .map(|(name, x, y)| taxi::Place {
                name: name.into(),
                x,
                y,
            })
            .to_vec(),
        )
    }
    fn courier_walk(&mut self) -> Result<Option<sop_core::foot_courier::Walk>, taxi::Error> {
        Ok(self.walk.take())
    }
    fn preflight_accept(&mut self, _: &taxi::Plan, _: bool) -> Result<(), taxi::Error> {
        Err(taxi::Error::Unready(
            "no passenger consumer in text carrier",
        ))
    }
    fn cargo_burnt(&mut self, _: u64) -> Result<bool, taxi::Error> {
        unreachable!()
    }
    fn begin_dialog(&mut self, _: u64, _: &taxi::Plan, _: &[&str]) -> Result<(), taxi::Error> {
        unreachable!()
    }
    fn dialog_finished(&mut self, _: &()) -> Result<bool, taxi::Error> {
        unreachable!()
    }
    fn end_dialog(&mut self, _: ()) -> Result<(), taxi::Error> {
        unreachable!()
    }
    fn passenger_tick(
        &mut self,
        _: u64,
        _: taxi::PassengerStep,
        _: &taxi::Plan,
        _: Option<u64>,
        _: f64,
    ) -> Result<taxi::Outcome<u64>, taxi::Error> {
        unreachable!()
    }
    fn passenger_end(&mut self, _: u64, _: taxi::PassengerStep) -> Result<(), taxi::Error> {
        unreachable!()
    }
    fn on_earn(&mut self, _: &Wallet, _: MoneyEvent<'_>, _: taxi::Progress) {
        unreachable!()
    }
}
fn offer(a: &str, b: &str) -> taxi::TaxiMission<u64, ()> {
    offer_family(a, b, taxi::Family::Taxi)
}
fn offer_family(a: &str, b: &str, family: taxi::Family) -> taxi::TaxiMission<u64, ()> {
    let mut m = taxi::TaxiMission::new(Default::default()).unwrap();
    if family != taxi::Family::Taxi {
        m.enable_classic_courier_after_stop(0.).unwrap();
    }
    if matches!(family, taxi::Family::Tour | taxi::Family::Fetch) {
        m.replace_tour_after_stop(Some(0.)).unwrap();
    }
    if family == taxi::Family::Fetch {
        m.replace_fetch_after_stop(Some(0.)).unwrap();
    }
    let mut h = Host::new(a, b);
    assert!(
        m.key(
            taxi::Key::J,
            taxi::Input {
                me: [0., 0.],
                vehicle: (family == taxi::Family::Taxi).then_some(taxi::Vehicle::Taxi),
                car: (family == taxi::Family::Taxi).then_some(taxi::Car { key: 2 }),
                busy: false,
                allowed: true
            },
            &mut h
        )
        .unwrap()
    );
    for _ in 0..match family {
        taxi::Family::Fetch => 2,
        taxi::Family::Tour => 1,
        _ => 0,
    } {
        m.key(
            taxi::Key::K,
            taxi::Input {
                me: [0., 0.],
                vehicle: None,
                car: None,
                busy: false,
                allowed: true,
            },
            &mut h,
        )
        .unwrap();
    }
    assert_eq!(m.snapshot().state, taxi::State::Offer);
    assert_eq!(m.plan().unwrap().family(), family);
    m
}

#[test]
fn fetch_uses_actual_source_brief_and_cached_marked_car_goal_without_new_eligibility() {
    let m = offer_family("Újezd", "Anděl", taxi::Family::Fetch);
    let p = m.plan().unwrap();
    let mut dialog = dialog::State::default();
    let lease = dialog
        .play(dialog::Prepared::job(1, p, Lang::En).unwrap())
        .unwrap();
    assert!(
        dialog
            .current_line()
            .unwrap()
            .text
            .starts_with("Jarka says you drive.")
    );
    dialog.handle(dialog::Key::Enter);
    assert!(
        dialog
            .current_line()
            .unwrap()
            .text
            .contains("Every dent comes off your pay.")
    );
    dialog.handle(dialog::Key::E);
    assert_eq!(dialog.completion(&lease), Ok(dialog::Completion::Finished));
    let mut h = hud::State::default();
    let mut s = on();
    s.step = Some(1);
    let unmarked = h.rows(input(&s, Some(p), Lang::En)).unwrap().join(" ");
    assert!(unmarked.contains("Find the car near Újezd"));
    let mut marked = input(&s, Some(p), Lang::En);
    marked.fetch_marked = true;
    let rows = h.rows(marked).unwrap();
    fitted(rows);
    assert!(rows.join(" ").contains("Get into the marked car"));
    let builds = h.rebuilds();
    ALLOCS.with(|a| a.set(Some(0)));
    for _ in 0..100 {
        let mut marked = input(&s, Some(p), Lang::En);
        marked.fetch_marked = true;
        h.rows(marked).unwrap();
    }
    assert_eq!(ALLOCS.with(|a| a.replace(None)), Some(0));
    assert_eq!(h.rebuilds(), builds);
    s.step = Some(2);
    let rows = h.rows(input(&s, Some(p), Lang::Cs)).unwrap();
    fitted(rows);
    assert!(rows.join(" ").contains("Anděl"));
}

#[test]
fn tour_uses_source_two_lines_all_five_cards_and_retained_zero_alloc_rows() {
    let m = offer_family("Újezd", "Anděl", taxi::Family::Tour);
    let p = m.plan().unwrap();
    let mut dialog = dialog::State::default();
    let lease = dialog
        .play(dialog::Prepared::job(1, p, Lang::Cs).unwrap())
        .unwrap();
    assert!(dialog.current_line().unwrap().text.starts_with("Turisti."));
    dialog.handle(dialog::Key::Enter);
    assert!(
        dialog
            .current_line()
            .unwrap()
            .text
            .contains("Národní divadlo")
    );
    assert!(dialog.current_line().unwrap().text.contains("Karlův most"));
    dialog.handle(dialog::Key::E);
    assert_eq!(dialog.completion(&lease), Ok(dialog::Completion::Finished));
    let mut hud = hud::State::default();
    let mut snapshot = on();
    snapshot.steps = 6;
    for step in 0..6 {
        snapshot.step = Some(step);
        snapshot.left = if (2..=4).contains(&step) {
            None
        } else {
            Some(100.)
        };
        let rows = hud.rows(input(&snapshot, Some(p), Lang::En)).unwrap();
        fitted(rows);
        let text = rows.join(" ");
        assert!(text.contains("Sightseeing tour"));
        if (2..=4).contains(&step) {
            assert!(text.contains(&p.tour().unwrap().sights()[step - 2].name));
            assert!(text.contains("of 3"));
        }
    }
    let before = hud.rebuilds();
    ALLOCS.with(|a| a.set(Some(0)));
    for _ in 0..100 {
        fitted(hud.rows(input(&snapshot, Some(p), Lang::En)).unwrap());
    }
    let allocations = ALLOCS.with(|a| a.replace(None)).unwrap();
    assert_eq!(allocations, 0);
    assert_eq!(hud.rebuilds(), before);
}
fn input<'a>(
    s: &'a taxi::Snapshot<u64>,
    p: Option<&'a taxi::Plan>,
    lang: Lang,
) -> hud::Input<'a, u64> {
    hud::Input {
        lang,
        snapshot: s,
        plan: p,
        me: [0., 0.],
        target: None,
        busy: false,
        note: None,
        handoff: None,
        fetch_marked: false,
    }
}
fn on() -> taxi::Snapshot<u64> {
    taxi::Snapshot {
        state: taxi::State::On,
        offer_left: None,
        step: Some(1),
        steps: 3,
        left: Some(61.99),
        away: 0.,
        pay: 1234.5,
        cargo: None,
        sure: 0.,
        note_left: 0.,
    }
}
fn fitted(rows: &[String]) {
    assert!(
        rows.iter()
            .all(|r| r.chars().count() <= 64 && !r.chars().any(char::is_control))
    );
}
#[test]
fn source_two_lines_require_two_acknowledgements_no_timer_and_no_gameplay_key_leak() {
    let m = offer("Újezd", "Karlovo náměstí");
    let plan = m.plan().unwrap();
    let mut state = dialog::State::default();
    assert!(matches!(
        state.play(dialog::Prepared::taxi_text(plan, Lang::En).unwrap()),
        Err(dialog::Error::Invalid)
    ));
    let lease = state
        .play(
            dialog::Prepared::taxi_text(plan, Lang::En)
                .unwrap()
                .bind_run(1)
                .unwrap(),
        )
        .unwrap();
    assert_eq!(lease.run(), 1);
    assert_eq!(state.current_line().unwrap().text, taxi::BRIEFING[0]);
    assert_eq!(state.current_line().unwrap().who, "driver");
    assert_eq!(state.current_line().unwrap().name, "Taxi dispatch");
    assert_eq!(state.completion(&lease), Ok(dialog::Completion::Pending));
    assert!(state.handle(dialog::Key::Other));
    assert_eq!(state.status().line, Some(1));
    assert!(!state.status().portrait_ready);
    assert_eq!(state.status().run, Some(1));
    assert_eq!(state.rows()[13], "E  Next");
    // Source line remains in its prepared language; next() translates its footer.
    state.set_language(Lang::Cs);
    assert_eq!(state.rows()[13], "E  Next");
    assert!(state.handle(dialog::Key::E));
    assert_eq!(state.status().line, Some(2));
    assert!(
        state
            .current_line()
            .unwrap()
            .text
            .contains("Pick the fare up at Újezd")
    );
    assert_eq!(state.rows()[13], "E  Pokračovat");
    fitted(state.rows());
    assert!(state.handle(dialog::Key::Enter));
    assert!(!state.active());
    assert_eq!(state.completion(&lease), Ok(dialog::Completion::Finished));
    assert_eq!(state.end(lease), Ok(dialog::Completion::Finished));
    assert!(!state.handle(dialog::Key::Space));
}
#[test]
fn busy_foreign_stale_and_cancelled_leases_never_finish_or_close_a_new_conversation() {
    let m = offer("Main Station", "Prague Castle");
    let p = m.plan().unwrap();
    let mut a = dialog::State::default();
    let mut b = dialog::State::default();
    let old = a
        .play(dialog::Prepared::taxi(1, p, Lang::Cs).unwrap())
        .unwrap();
    let foreign = b
        .play(dialog::Prepared::taxi(1, p, Lang::Cs).unwrap())
        .unwrap();
    assert_eq!(a.completion(&foreign), Err(dialog::Error::Stale));
    assert_eq!(a.end(foreign), Err(dialog::Error::Stale));
    assert!(matches!(
        a.play(dialog::Prepared::taxi(2, p, Lang::En).unwrap()),
        Err(dialog::Error::Busy)
    ));
    assert_eq!(a.status().run, Some(1));
    assert_eq!(a.current_line().unwrap().name, "Dispečink taxi");
    a.handle(dialog::Key::Pointer);
    a.handle(dialog::Key::Space);
    let current = a
        .play(dialog::Prepared::taxi(2, p, Lang::Cs).unwrap())
        .unwrap();
    assert_eq!(a.completion(&old), Err(dialog::Error::Stale));
    assert_eq!(a.end(old), Err(dialog::Error::Stale));
    assert_eq!(a.status().run, Some(2));
    a.handle(dialog::Key::E);
    assert!(a.current_line().unwrap().text.contains("Hlavní nádraží"));
    assert!(a.current_line().unwrap().text.contains("Pražský hrad"));
    assert_eq!(a.end(current), Ok(dialog::Completion::Cancelled));
    assert!(!a.active());
    let long = offer(&"a".repeat(129), "B");
    assert!(matches!(
        dialog::Prepared::taxi(3, long.plan().unwrap(), Lang::En),
        Err(dialog::Error::Limit)
    ));
    assert!(matches!(
        dialog::Prepared::taxi(0, p, Lang::En),
        Err(dialog::Error::Invalid)
    ));
}
#[test]
fn real_offer_plan_source_labels_and_caller_target_distance_are_used_without_effects() {
    let m = offer("Main Station", "Prague Castle");
    let p = m.plan().unwrap();
    let snapshot = m.snapshot();
    let mut h = hud::State::default();
    let rows = h.rows(input(&snapshot, Some(p), Lang::Cs)).unwrap();
    fitted(rows);
    assert_eq!(rows[0], "Dispečink taxi - nabídka práce");
    assert!(rows[1..6].join(" ").contains("Hlavní nádraží"));
    assert!(rows[6].starts_with("Odměna: asi "));
    assert_eq!(rows[7], "J vzít práci - K jinou - 20 s");
    let mut s = on();
    let mut i = input(&s, Some(p), Lang::En);
    i.target = Some([2550., 0.]);
    let rows = h.rows(i).unwrap();
    assert_eq!(rows[4], "1:01 - 2.5 km - 1,235 Kč");
    assert!(rows[1].contains("Pick up your fare at Main Station"));
    // Source pickup at() can move: UI must not substitute Plan.from() (200m).
    let mut i = input(&s, Some(p), Lang::En);
    i.target = Some([1250., 0.]);
    assert!(h.rows(i).unwrap()[4].contains("1.3 km"));
    s.step = Some(2);
    s.away = 1.01;
    s.cargo = Some(2);
    s.sure = 0.1;
    let rows = h.rows(input(&s, Some(p), Lang::Cs)).unwrap();
    assert!(rows[1].contains("Odvez zákazníka: Pražský hrad"));
    assert_eq!(rows[5], "Vrať se do auta: 19 s");
    assert_eq!(rows[7], "J  znovu a je po práci");
    s.cargo = None;
    assert_eq!(
        h.rows(input(&s, Some(p), Lang::Cs)).unwrap()[5],
        "Vrať se do vozu: 19 s"
    );
    s.away = 1.;
    assert!(h.rows(input(&s, Some(p), Lang::En)).unwrap()[5].is_empty());
    assert_eq!(m.snapshot().state, taxi::State::Offer);
    assert_eq!(m.snapshot().offer_left, Some(20.));
}
#[test]
fn terminal_notes_use_core_note_lifetime_and_distinguish_all_failure_reasons() {
    let mut h = hud::State::default();
    let mut s = on();
    s.state = taxi::State::Idle;
    s.note_left = 6.;
    for (event, cs) in [
        (taxi::Event::<u64>::NoWork, "Teď tu žádná práce není"),
        (taxi::Event::GaveUp, "Práce zrušena"),
        (
            taxi::Event::Done {
                paid: 1000.5,
                taxi_rep: 1.,
            },
            "Hotovo: 1 001 Kč",
        ),
        (
            taxi::Event::Failed(taxi::Failure::Timeout),
            "Nepovedlo se. Došel ti čas.",
        ),
        (
            taxi::Event::Failed(taxi::Failure::CarWreck),
            "Nepovedlo se. Z auta je vrak.",
        ),
        (
            taxi::Event::Failed(taxi::Failure::Away),
            "Nepovedlo se. Moc dlouho mimo vůz.",
        ),
        (
            taxi::Event::Failed(taxi::Failure::Wasted),
            "Nepovedlo se. Skončilo to v nemocnici.",
        ),
        (
            taxi::Event::Failed(taxi::Failure::Busted),
            "Nepovedlo se. Zatkli tě.",
        ),
        (
            taxi::Event::Failed(taxi::Failure::PassengerKnocked),
            "Nepovedlo se. Někdo ti srazil pasažéra.",
        ),
    ] {
        let mut i = input(&s, None, Lang::Cs);
        i.note = hud::Note::from_event(&event);
        assert_eq!(h.rows(i).unwrap()[0], cs);
    }
    assert!(hud::Note::from_event(&taxi::Event::<u64>::BannerDone { paid: 10. }).is_none());
    assert!(
        hud::Note::from_event(&taxi::Event::<u64>::BannerFailed(taxi::Failure::Away)).is_none()
    );
    assert!(hud::Note::from_event(&taxi::Event::<u64>::GiveUpWarning).is_none());
    assert!(h.rows(input(&s, None, Lang::Cs)).is_err());
    s.note_left = 0.;
    let mut i = input(&s, None, Lang::Cs);
    i.note = Some(hud::Note::Done { paid: 10. });
    assert_eq!(h.rows(i).unwrap()[0], "J  hledat práci");
    let mut i = input(&s, None, Lang::En);
    i.busy = true;
    assert!(h.rows(i).unwrap().iter().all(String::is_empty));
}
#[test]
fn bounded_text_and_cached_normal_frame_and_dialog_reads_allocate_nothing() {
    let m = offer("Újezd", "Malostranské náměstí");
    let p = m.plan().unwrap();
    let mut s = on();
    let mut h = hud::State::default();
    h.rows(input(&s, Some(p), Lang::Cs)).unwrap();
    let builds = h.rebuilds();
    let mut d = dialog::State::default();
    let lease = d
        .play(dialog::Prepared::taxi(1, p, Lang::Cs).unwrap())
        .unwrap();
    ALLOCS.with(|a| a.set(Some(0)));
    for n in 0..100 {
        // Fractional tick changes do not reformat the same displayed second.
        s.left = Some(61.1 + f64::from(n) * 0.001);
        fitted(h.rows(input(&s, Some(p), Lang::Cs)).unwrap());
        assert_eq!(d.completion(&lease), Ok(dialog::Completion::Pending));
        assert!(d.handle(dialog::Key::Other));
        fitted(d.rows());
    }
    let allocations = ALLOCS.with(|a| a.replace(None)).unwrap();
    assert_eq!(allocations, 0);
    assert_eq!(builds, h.rebuilds());
    for lang in [Lang::En, Lang::Cs] {
        let mut d = dialog::State::default();
        let _l = d.play(dialog::Prepared::taxi(1, p, lang).unwrap()).unwrap();
        fitted(d.rows());
        d.handle(dialog::Key::E);
        fitted(d.rows());
        for state in [taxi::State::Offer, taxi::State::On] {
            let mut s = if state == taxi::State::Offer {
                m.snapshot()
            } else {
                on()
            };
            for step in 0..3 {
                s.step = Some(step);
                fitted(h.rows(input(&s, Some(p), lang)).unwrap());
            }
        }
    }
    let before = h.rebuilds();
    s.left = Some(f64::NAN);
    assert!(h.rows(input(&s, Some(p), Lang::Cs)).is_err());
    assert_eq!(before, h.rebuilds());
}

#[test]
fn classic_courier_uses_source_contact_briefing_and_two_explicit_acknowledgements() {
    let m = offer_family("Main Station", "Prague Castle", taxi::Family::Courier);
    let plan = m.plan().unwrap();
    assert!(matches!(
        dialog::Prepared::taxi_text(plan, Lang::En),
        Err(dialog::Error::Invalid)
    ));
    assert!(matches!(
        dialog::Prepared::taxi(7, plan, Lang::Cs),
        Err(dialog::Error::Invalid)
    ));
    for lang in [Lang::En, Lang::Cs] {
        let mut d = dialog::State::default();
        let lease = d
            .play(
                dialog::Prepared::job_text(plan, lang)
                    .unwrap()
                    .bind_run(7)
                    .unwrap(),
            )
            .unwrap();
        let line = d.current_line().unwrap();
        assert_eq!(line.who, "courier");
        assert_eq!(
            line.name,
            if lang == Lang::En {
                "Fofr dispatch"
            } else {
                "Dispečink Fofru"
            }
        );
        assert_eq!(
            line.text,
            if lang == Lang::En {
                taxi::COURIER_BRIEFING[0]
            } else {
                "Nová tvář? To nevadí. Fofr doveze cokoli kamkoli a nikdo se neptá jak."
            }
        );
        fitted(d.rows());
        assert!(d.handle(dialog::Key::Other));
        assert_eq!(d.completion(&lease), Ok(dialog::Completion::Pending));
        d.handle(dialog::Key::E);
        assert_eq!(d.completion(&lease), Ok(dialog::Completion::Pending));
        let expected = if lang == Lang::En {
            "Pick the parcel up at Main Station and get it to Prague Castle. On foot, by bike, by car: your business. Late is ours."
        } else {
            "Balík čeká tady: Hlavní nádraží. Patří sem: Pražský hrad. Pěšky, na kole, autem, to je tvoje věc. Zpoždění je naše."
        };
        assert_eq!(d.current_line().unwrap().text, expected);
        fitted(d.rows());
        d.handle(dialog::Key::E);
        assert_eq!(d.end(lease), Ok(dialog::Completion::Finished));
        let direct = dialog::Prepared::job(8, plan, lang).unwrap();
        let next = d.play(direct).unwrap();
        assert_eq!(d.end(next), Ok(dialog::Completion::Cancelled));
    }
    assert_eq!(
        m.snapshot().state,
        taxi::State::Offer,
        "text never accepts or finishes a Source job"
    );
}

#[test]
fn courier_card_uses_actual_family_minutes_goals_and_core_note_clock() {
    let m = offer_family("Main Station", "Prague Castle", taxi::Family::Courier);
    let p = m.plan().unwrap();
    let taxi = offer("Main Station", "Prague Castle");
    let mut h = hud::State::default();
    for lang in [Lang::En, Lang::Cs] {
        let rows = h.rows(input(&m.snapshot(), Some(p), lang)).unwrap();
        fitted(rows);
        let body = rows[1..6].join(" ");
        let minutes = (p.dropoff_limit / 60.).ceil() as u64;
        if lang == Lang::En {
            assert_eq!(rows[0], "Fofr dispatch - job offer");
            assert!(body.contains(&format!("within {minutes} min.")));
        } else {
            assert_eq!(rows[0], "Dispečink Fofru - nabídka práce");
            assert!(body.contains(&format!("Doručit do {minutes} min:")));
            assert!(body.contains("Hlavní nádraží"));
        }
        assert!(rows[7].starts_with("J ") && rows[7].contains("K "));
        let mut s = on();
        // Same displayed progress/names/pay; changing only actual Plan.family
        // must not reuse a Taxi goal from the previous cached card.
        h.rows(input(&s, taxi.plan(), lang)).unwrap();
        let rows = h.rows(input(&s, Some(p), lang)).unwrap();
        assert_eq!(
            rows[0],
            if lang == Lang::En {
                "Courier run"
            } else {
                "Kurýrní zásilka"
            }
        );
        assert!(rows[1].starts_with(if lang == Lang::En {
            "Pick up the parcel at "
        } else {
            "Vyzvedni balík: "
        }));
        s.step = Some(2);
        let rows = h.rows(input(&s, Some(p), lang)).unwrap();
        assert!(rows[1].starts_with(if lang == Lang::En {
            "Bring the parcel to "
        } else {
            "Doruč balík: "
        }));
        fitted(rows);
        s.step = Some(0);
        assert_eq!(
            h.rows(input(&s, Some(p), lang)).unwrap()[1],
            if lang == Lang::En {
                "Courier run"
            } else {
                "Kurýrní zásilka"
            }
        );
        s.steps = 2;
        assert!(
            h.rows(input(&s, Some(p), lang)).unwrap()[1].starts_with(if lang == Lang::En {
                "Pick up the parcel at "
            } else {
                "Vyzvedni balík: "
            })
        );
    }
    let mut s = on();
    s.state = taxi::State::Idle;
    s.note_left = 6.;
    let mut i = input(&s, None, Lang::Cs);
    i.note = hud::Note::from_event(&taxi::Event::<u64>::CourierDone {
        paid: 150.,
        courier_rep: 4.,
    });
    assert_eq!(h.rows(i).unwrap()[0], "Hotovo: 150 Kč");
    s.note_left = 0.;
    assert_eq!(
        h.rows(input(&s, None, Lang::Cs)).unwrap()[0],
        "J  hledat práci"
    );
}

#[test]
fn cached_courier_card_and_dialog_reads_do_not_allocate_or_rebuild() {
    let m = offer_family("Újezd", "Karlovo náměstí", taxi::Family::Courier);
    let p = m.plan().unwrap();
    let s = on();
    let mut h = hud::State::default();
    h.rows(input(&s, Some(p), Lang::Cs)).unwrap();
    let before = h.rebuilds();
    let mut d = dialog::State::default();
    let lease = d
        .play(dialog::Prepared::job(1, p, Lang::Cs).unwrap())
        .unwrap();
    ALLOCS.with(|a| a.set(Some(0)));
    for _ in 0..100 {
        fitted(h.rows(input(&s, Some(p), Lang::Cs)).unwrap());
        fitted(d.rows());
        assert_eq!(d.completion(&lease), Ok(dialog::Completion::Pending));
    }
    let allocations = ALLOCS.with(|a| a.replace(None)).unwrap();
    assert_eq!(allocations, 0);
    assert_eq!(h.rebuilds(), before);
}

/// Genuine Core plan selection on a controlled straight graph, not a forged Plan
/// or a claim that native sender/recipient actor readiness has been admitted.
fn pedestrian_offer() -> taxi::TaxiMission<u64, ()> {
    use sop_core::{
        foot_courier,
        network::{Point, WalkGraph},
    };
    struct Foot;
    impl foot_courier::Host for Foot {
        fn preflight(&mut self, _: Point, _: f64) -> Result<(), taxi::Error> {
            Ok(())
        }
        fn accessible(&mut self, _: Point, _: Point, _: i32) -> Result<bool, taxi::Error> {
            Ok(true)
        }
        fn street(&mut self, _: Point) -> Result<Option<&str>, taxi::Error> {
            unreachable!()
        }
        fn random(&mut self) -> Result<f64, taxi::Error> {
            Ok(0.)
        }
    }
    let mut graph = WalkGraph::default();
    let batch=graph.add_batch(serde_json::from_value(serde_json::json!([
        {"id":"foot","u":"a","v":"b","pts":[[0.,0.],[400.,0.]],"hw":"footway","width":1.,"name":"Újezd"}
    ])).unwrap()).unwrap();
    let mut h = Host::new("Újezd", "Újezd");
    h.walk = foot_courier::plan(&graph, batch.edges(), [100., 0.], &mut Foot).unwrap();
    assert!(h.walk.is_some());
    let mut m = taxi::TaxiMission::new(Default::default()).unwrap();
    m.enable_classic_courier_after_stop(0.).unwrap();
    m.key(
        taxi::Key::J,
        taxi::Input {
            me: [100., 0.],
            vehicle: None,
            car: None,
            busy: false,
            allowed: true,
        },
        &mut h,
    )
    .unwrap();
    assert!(m.plan().unwrap().pedestrian().is_some());
    m
}
#[test]
fn pedestrian_briefing_is_one_actual_line_one_ack_and_never_completes_from_reading() {
    let m = pedestrian_offer();
    let p = m.plan().unwrap();
    for lang in [Lang::En, Lang::Cs] {
        let mut d = dialog::State::default();
        let lease = d.play(dialog::Prepared::job(1, p, lang).unwrap()).unwrap();
        assert_eq!(d.current_line().unwrap().who, "courier");
        assert_eq!(
            d.current_line().unwrap().text,
            if lang == Lang::En {
                p.briefing()[0]
            } else {
                "Odesílatele poznáš podle zelené šipky. Až si zásilku vyzvedneš, šipka ti ukáže příjemce."
            }
        );
        assert_eq!(
            d.rows()[13],
            if lang == Lang::En {
                "E  Continue"
            } else {
                "E  Pokračovat"
            }
        );
        for _ in 0..10 {
            fitted(d.rows());
            assert_eq!(d.completion(&lease), Ok(dialog::Completion::Pending));
        }
        d.handle(dialog::Key::Other);
        assert_eq!(d.completion(&lease), Ok(dialog::Completion::Pending));
        d.handle(dialog::Key::E);
        assert_eq!(d.completion(&lease), Ok(dialog::Completion::Finished));
        assert!(d.current_line().is_none());
        let next = d.play(dialog::Prepared::job(2, p, lang).unwrap()).unwrap();
        assert_eq!(d.end(lease), Err(dialog::Error::Stale));
        assert_eq!(d.completion(&next), Ok(dialog::Completion::Pending));
        assert_eq!(d.end(next), Ok(dialog::Completion::Cancelled));
    }
    assert_eq!(m.snapshot().state, taxi::State::Offer);
}
#[test]
fn parcel_card_counts_final_metres_without_granting_a_handoff() {
    let foot = pedestrian_offer();
    let classic = offer_family("Újezd", "Karlovo náměstí", taxi::Family::Courier);
    let mut h = hud::State::default();
    let mut s = on();
    s.steps = 3;
    for step in 0..3 {
        s.step = Some(step);
        for (plan, parcel) in [(foot.plan(), step != 0), (classic.plan(), false)] {
            for (d, close, ordinary) in [
                (0.,0,0), (0.01,1,0), (2.79,3,0), (2.8,3,0), (4.9,5,0),
                (5.,5,10), (11.01,12,10), (19.9,20,20), (20.,20,20), (21.1,20,20)
            ] {
                let mut i = input(&s, plan, Lang::En);
                i.target = Some([d,0.]);
                let rows = h.rows(i).unwrap();
                let metres = if parcel {close} else {ordinary};
                assert!(rows[4].split(" - ").any(|part|part==format!("{metres} m")), "{}", rows[4]);
                assert!(rows[6].is_empty());
            }
        }
    }
}

#[test]
fn pedestrian_cards_use_source_goals_explicit_handoff_and_same_family_cache_identity() {
    let foot = pedestrian_offer();
    let p = foot.plan().unwrap();
    let classic = offer_family("Újezd", "Karlovo náměstí", taxi::Family::Courier);
    let mut h = hud::State::default();
    for lang in [Lang::En, Lang::Cs] {
        let rows = h.rows(input(&foot.snapshot(), Some(p), lang)).unwrap();
        fitted(rows);
        let body = rows[1..6].join(" ");
        assert!(body.contains(if lang == Lang::En {
            "A parcel for someone a short walk away."
        } else {
            "Krátká pochůzka se zásilkou."
        }));
        assert!(!body.contains(" min"));
        let mut s = on();
        s.steps = 2;
        s.step = Some(0);
        h.rows(input(&s, classic.plan(), lang)).unwrap();
        let rows = h.rows(input(&s, Some(p), lang)).unwrap();
        fitted(rows);
        assert!(rows[1].starts_with(if lang == Lang::En {
            "Meet the sender at "
        } else {
            "Vyzvedni zásilku u odesílatele: "
        }));
        assert!(rows[6].is_empty(), "UI invented handoff eligibility");
        let mut i = input(&s, Some(p), lang);
        i.handoff = Some(hud::Handoff::TakeParcel);
        let rows = h.rows(i).unwrap();
        assert_eq!(
            rows[6],
            if lang == Lang::En {
                "E  Take parcel"
            } else {
                "E  Převzít zásilku"
            }
        );
        let mut invalid = input(&s, Some(p), lang);
        invalid.handoff = Some(hud::Handoff::HandOverParcel);
        assert!(h.rows(invalid).is_err());
        s.step = Some(1);
        let mut i = input(&s, Some(p), lang);
        i.handoff = Some(hud::Handoff::HandOverParcel);
        let rows = h.rows(i).unwrap();
        fitted(rows);
        assert!(rows[1].starts_with(if lang == Lang::En {
            "Meet the recipient at "
        } else {
            "Předej zásilku příjemci: "
        }));
        assert_eq!(
            rows[6],
            if lang == Lang::En {
                "E  Hand over parcel"
            } else {
                "E  Předat zásilku"
            }
        );
        h.rows(input(&s, Some(p), lang)).unwrap();
        let builds = h.rebuilds();
        ALLOCS.with(|a| a.set(Some(0)));
        for _ in 0..100 {
            h.rows(input(&s, Some(p), lang)).unwrap();
        }
        assert_eq!(ALLOCS.with(|a| a.replace(None)), Some(0));
        assert_eq!(h.rebuilds(), builds);
        s.state = taxi::State::Idle;
        s.note_left = 6.;
        let mut i = input(&s, None, lang);
        i.note = Some(hud::Note::Failed(taxi::Failure::HandoffInterrupted));
        let body = h.rows(i).unwrap().join(" ");
        assert!(body.contains(if lang == Lang::En {
            "The handoff was interrupted"
        } else {
            "Předání se přerušilo"
        }));
    }
}
