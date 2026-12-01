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
}
impl Host {
    fn new(a: &str, b: &str) -> Self {
        Self {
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
    let mut m = taxi::TaxiMission::new(Default::default()).unwrap();
    let mut h = Host::new(a, b);
    assert!(
        m.key(
            taxi::Key::J,
            taxi::Input {
                me: [0., 0.],
                vehicle: Some(taxi::Vehicle::Taxi),
                car: Some(taxi::Car { key: 2 }),
                busy: false,
                allowed: true
            },
            &mut h
        )
        .unwrap()
    );
    assert_eq!(m.snapshot().state, taxi::State::Offer);
    m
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
    assert_eq!(rows[4], "1:01 - 2.5 km - 1 235 Kč");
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
