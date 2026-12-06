use serde_json::{Value, json};
use sop_app::{
    hud::{self, TicketUnit},
    persistence::{
        Storage,
        preferences::{
            self, Bus, FirstPersonEdit, Handling, Lang, LoadContext, Motion, PersistenceOutcome,
            PreferenceEdit, Preferences, SettingsTab, SourceView, ViewFlags, ViewOrigin,
        },
    },
};
use sop_core::{
    clock::Clock,
    health::Health,
    money::{HeldTicket, Wallet},
};
use std::collections::{BTreeMap, BTreeSet};

fn fixture() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/preferences-hud.json"
    ))
    .unwrap()
}
fn n(v: &Value) -> f64 {
    match v.as_str() {
        Some("@NaN") => f64::NAN,
        Some("@Infinity") => f64::INFINITY,
        Some("@-Infinity") => f64::NEG_INFINITY,
        Some("@-0") => -0.0,
        _ => v.as_f64().unwrap(),
    }
}
fn num(v: f64) -> Value {
    if v.is_nan() {
        json!("@NaN")
    } else if v == f64::INFINITY {
        json!("@Infinity")
    } else if v == f64::NEG_INFINITY {
        json!("@-Infinity")
    } else if v == 0.0 && v.is_sign_negative() {
        json!("@-0")
    } else {
        json!(v)
    }
}
fn equal(a: &Value, b: &Value, context: &str) {
    if a.is_number() && b.is_number() {
        assert_eq!(n(a).to_bits(), n(b).to_bits(), "{context}: {a} != {b}");
    } else if let (Some(a), Some(b)) = (a.as_object(), b.as_object()) {
        assert_eq!(a.len(), b.len(), "{context}");
        for (k, v) in b {
            equal(&a[k], v, &format!("{context}.{k}"));
        }
    } else if let (Some(a), Some(b)) = (a.as_array(), b.as_array()) {
        assert_eq!(a.len(), b.len(), "{context}");
        for (i, (a, b)) in a.iter().zip(b).enumerate() {
            equal(a, b, &format!("{context}[{i}]"));
        }
    } else {
        assert_eq!(a, b, "{context}");
    }
}
#[derive(Default)]
struct Store {
    map: BTreeMap<String, String>,
    read_fail: BTreeSet<String>,
    write_fail: BTreeSet<String>,
    writes: Vec<Value>,
}
impl Storage for Store {
    type Error = ();
    fn length(&self) -> Result<usize, ()> {
        Ok(self.map.len())
    }
    fn key(&self, i: usize) -> Result<Option<String>, ()> {
        Ok(self.map.keys().nth(i).cloned())
    }
    fn get_item(&self, k: &str) -> Result<Option<String>, ()> {
        if self.read_fail.contains(k) {
            Err(())
        } else {
            Ok(self.map.get(k).cloned())
        }
    }
    fn set_item(&mut self, k: &str, v: &str) -> Result<(), ()> {
        let ok = !self.write_fail.contains(k);
        self.writes.push(json!({"key":k,"value":v,"ok":ok}));
        if !ok {
            return Err(());
        }
        self.map.insert(k.into(), v.into());
        Ok(())
    }
    fn remove_item(&mut self, k: &str) -> Result<(), ()> {
        self.map.remove(k);
        Ok(())
    }
}
fn snapshot(p: &Preferences) -> Value {
    let volumes = preferences::BUSES
        .into_iter()
        .map(|bus| (bus.as_str().to_owned(), num(p.audio.volume(bus))))
        .collect::<serde_json::Map<_, _>>();
    json!({"lang":p.lang.as_str(),"view":p.view.as_str(),"first_person":{"fov":num(p.first_person.fov),"sensitivity":num(p.first_person.sensitivity),"motion":p.first_person.motion.as_str(),"vrShortView":p.first_person.vr_short_view},"audio":{"on":p.audio.on,"volumes":volumes,"anc":p.audio.anc,"radio_on":p.audio.radio_on},"tab":p.tab.as_str()})
}
fn setup(case: &Value) -> (Preferences, Store) {
    let mut s = Store::default();
    for entry in case["entries"].as_array().unwrap() {
        s.map.insert(
            entry[0].as_str().unwrap().into(),
            entry[1].as_str().unwrap().into(),
        );
    }
    for key in case["read_fail"].as_array().unwrap() {
        s.read_fail.insert(key.as_str().unwrap().into());
    }
    for key in case["write_fail"].as_array().unwrap() {
        s.write_fail.insert(key.as_str().unwrap().into());
    }
    let params = &case["params"];
    let p = Preferences::load(
        &s,
        LoadContext {
            lang_query: params["lang"].as_str(),
            host_language: case["host"].as_str().unwrap(),
            view_flags: ViewFlags {
                vr: params.get("vr").is_some(),
                tps: params.get("tps").is_some(),
                fps: params.get("fps").is_some(),
            },
        },
    );
    (p, s)
}

#[test]
fn actual_tunnel_view_preserves_unknown_source_intent_until_explicit_edit(){
    use sop_core::source_cutaway::Mode;
    let mut store=Store::default();store.map.insert("tunnelView".into(),"future".into());store.map.insert("unrelated".into(),"opaque".into());
    let load=|s:&Store|Preferences::load(s,LoadContext{lang_query:None,host_language:"en",view_flags:ViewFlags::default()});
    let mut prefs=load(&store);assert_eq!(prefs.tunnel_view,Mode::Normal);assert_eq!(store.map["tunnelView"],"future");assert!(store.writes.is_empty());
    assert_eq!(prefs.edit(PreferenceEdit::TunnelView(Mode::Full),&mut store),PersistenceOutcome::Stored);
    assert_eq!(store.map["tunnelView"],"full");assert_eq!(store.map["unrelated"],"opaque");assert_eq!(load(&store).tunnel_view,Mode::Full);
    store.write_fail.insert("tunnelView".into());assert_eq!(prefs.edit(PreferenceEdit::TunnelView(Mode::Wide),&mut store),PersistenceOutcome::Failed);assert_eq!(prefs.tunnel_view,Mode::Wide);assert_eq!(store.map["tunnelView"],"full");
}
fn edit(value: &Value) -> PreferenceEdit {
    let v = &value["value"];
    match value["op"].as_str().unwrap() {
        "lang" => PreferenceEdit::Language(Lang::parse(v.as_str().unwrap()).unwrap()),
        "view" => PreferenceEdit::View(SourceView::parse(v.as_str().unwrap()).unwrap()),
        "first" => PreferenceEdit::FirstPerson(FirstPersonEdit {
            fov: v.get("fov").map(n),
            sensitivity: v.get("sensitivity").map(n),
            motion: v["motion"].as_str().and_then(Motion::parse),
            vr_short_view: v["vrShortView"].as_bool(),
        }),
        "toggle" => PreferenceEdit::ToggleSound,
        "volume" => {
            PreferenceEdit::Volume(Bus::parse(value["bus"].as_str().unwrap()).unwrap(), n(v))
        }
        "anc" => PreferenceEdit::Anc(v.as_bool().unwrap()),
        "radio" => PreferenceEdit::Radio(v.as_bool().unwrap()),
        "tab" => PreferenceEdit::Tab(SettingsTab::parse(v.as_str().unwrap()).unwrap()),
        _ => unreachable!(),
    }
}
fn writes(actual: &[Value], expected: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    for (a, b) in actual.iter().zip(expected) {
        assert_eq!(a["key"], b["key"]);
        assert_eq!(a["ok"], b["ok"]);
        if matches!(a["key"].as_str(), Some("mix" | "firstPersonOptions")) {
            let a: Value = serde_json::from_str(a["value"].as_str().unwrap()).unwrap();
            let b: Value = serde_json::from_str(b["value"].as_str().unwrap()).unwrap();
            equal(&a, &b, "persisted JSON values");
        } else {
            assert_eq!(a["value"], b["value"]);
        }
    }
}

#[test]
fn preferences_match_actual_source_reads_edits_and_storage_faults() {
    for case in fixture()["cases"].as_array().unwrap() {
        let (mut p, mut s) = setup(case);
        assert!(s.writes.is_empty());
        equal(
            &snapshot(&p),
            &case["initial"],
            case["name"].as_str().unwrap(),
        );
        assert_eq!(p.handling(), Handling::Physical);
        for step in case["steps"].as_array().unwrap() {
            let before = p.lang;
            let outcome = p.edit(edit(&step["edit"]), &mut s);
            equal(
                &snapshot(&p),
                &step["state"],
                &format!("{} {}", case["name"], step["edit"]),
            );
            writes(&s.writes, &step["writes"]);
            let expected = if s.writes.is_empty() {
                PersistenceOutcome::NotNeeded
            } else if s.writes[0]["ok"] == true {
                PersistenceOutcome::Stored
            } else {
                PersistenceOutcome::Failed
            };
            assert_eq!(outcome, expected);
            assert_eq!(
                usize::from(p.lang != before),
                step["notifications"].as_u64().unwrap() as usize
            );
            s.writes.clear();
        }
    }
}

#[test]
fn explicit_handling_migration_has_only_physical_and_independent_write_outcomes() {
    let mut s = Store::default();
    s.map.insert("carHandling".into(), "classic".into());
    s.map.insert("carHandling.first".into(), "realistic".into());
    s.write_fail.insert("carHandling.first".into());
    let outcomes = preferences::migrate_handling(&mut s);
    assert_eq!(s.writes.len(), 5);
    for (i, key) in preferences::HANDLING_KEYS.into_iter().enumerate() {
        assert_eq!(s.writes[i]["key"], key);
        assert_eq!(s.writes[i]["value"], "physical");
        assert_eq!(
            outcomes[i],
            if key == "carHandling.first" {
                PersistenceOutcome::Failed
            } else {
                PersistenceOutcome::Stored
            }
        );
    }
    let p = Preferences::load(
        &s,
        LoadContext {
            lang_query: None,
            host_language: "en",
            view_flags: ViewFlags::default(),
        },
    );
    assert_eq!(p.handling(), Handling::Physical);
    assert_eq!(p.view_origin, ViewOrigin::SourceDefault);
    assert!(SourceView::Vr.native_view().is_none());
    assert_eq!(
        SourceView::First.native_view(),
        Some(sop_core::play::View::Eye)
    );
}

#[test]
fn explicit_overhead_and_vr_intent_are_distinct_from_native_default_policy() {
    for (saved, expected) in [
        (None, ViewOrigin::SourceDefault),
        (Some("overhead"), ViewOrigin::Stored),
        (Some("vr"), ViewOrigin::Stored),
    ] {
        let mut store = Store::default();
        if let Some(saved) = saved {
            store.map.insert("playerView".into(), saved.into());
        }
        let mut p = Preferences::load(
            &store,
            LoadContext {
                lang_query: None,
                host_language: "en",
                view_flags: ViewFlags::default(),
            },
        );
        assert_eq!(p.view_origin, expected);
        p.edit(PreferenceEdit::View(SourceView::Third), &mut store);
        assert_eq!(p.view_origin, ViewOrigin::Edited);
    }
}

#[test]
fn numeric_hud_and_expiry_match_actual_main_source_observations() {
    for case in fixture()["hud_cases"].as_array().unwrap() {
        let input = &case["input"];
        let w = &input["wallet"];
        let mut wallet = Wallet::default();
        wallet.balance = n(&w["balance"]);
        wallet.paid = n(&w["paid"]);
        wallet.paid_t = n(&w["paidT"]);
        wallet.got = n(&w["got"]);
        wallet.got_t = n(&w["gotT"]);
        wallet.set_held(input["ticket"].as_object().map(|_| HeldTicket {
            from: n(&input["ticket"]["from"]),
            minutes: n(&input["ticket"]["minutes"]),
        }));
        let mut health = Health::new();
        health.value = n(&input["health"]["value"]);
        health.flash = n(&input["health"]["flash"]);
        let clock = Clock {
            t: n(&input["clock"]),
            linked_time: false,
        };
        let h = hud::sample_hud(&mut wallet, &health, &clock);
        let ticket=h.ticket.map(|t|json!({"amount":num(t.amount),"unit":match t.unit{TicketUnit::Minutes=>"minutes",TicketUnit::Hours=>"hours"}}));
        let held = wallet
            .held()
            .map(|t| json!({"from":num(t.from),"minutes":num(t.minutes)}));
        let actual = json!({"rounded_money":num(h.rounded_money),"paid":num(h.paid),"got":num(h.got),"paid_visible":h.paid_visible,"got_visible":h.got_visible,"ticket":ticket,"ticket_expired":h.ticket_expired,"hp":num(h.hp),"health_visible":h.health_visible,"health_low":h.health_low,"hurt_opacity":num(h.hurt_opacity),"held":held});
        equal(&actual, &case["expected"], &format!("HUD {input}"));
        if h.ticket_expired {
            assert!(
                !hud::sample_hud(&mut wallet, &health, &clock).ticket_expired,
                "expiry consumed once"
            );
        }
    }
}
