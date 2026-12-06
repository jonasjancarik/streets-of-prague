use serde_json::{Value, json};
use sop_app::{
    persistence::{
        Storage,
        preferences::{self, PersistenceOutcome},
        radio_preferences::{
            self as prefs, Change, Distribution, ListenerId, Policy, PolicyEffects,
            RadioPreferences, ResourceError,
        },
    },
    sound::radio::*,
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/radio-audio-control.json"
    ))
    .unwrap()
}
fn equal(a: &Value, b: &Value) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => assert_eq!(a.as_f64(), b.as_f64()),
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(b) {
                equal(a, b);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len());
            for (k, v) in a {
                equal(
                    v,
                    b.get(k)
                        .unwrap_or_else(|| panic!("missing source field {k}")),
                );
            }
        }
        _ => assert_eq!(a, b),
    }
}
type Trace = Rc<RefCell<Vec<Value>>>;
#[derive(Clone, Default)]
struct Store {
    values: Rc<RefCell<BTreeMap<String, String>>>,
    trace: Trace,
    read_fault: Vec<String>,
    write_fault: Vec<String>,
}
impl Storage for Store {
    type Error = ();
    fn length(&self) -> Result<usize, ()> {
        Ok(self.values.borrow().len())
    }
    fn key(&self, i: usize) -> Result<Option<String>, ()> {
        Ok(self.values.borrow().keys().nth(i).cloned())
    }
    fn get_item(&self, k: &str) -> Result<Option<String>, ()> {
        self.trace.borrow_mut().push(if k == "radio" {
            json!(["intent"])
        } else {
            json!(["load_policy"])
        });
        if self.read_fault.iter().any(|v| v == k) {
            Err(())
        } else {
            Ok(self.values.borrow().get(k).cloned())
        }
    }
    fn set_item(&mut self, k: &str, v: &str) -> Result<(), ()> {
        self.trace.borrow_mut().push(if k == "radio" {
            json!(["save", v == "on"])
        } else {
            json!(["policy_store", v])
        });
        if self.write_fault.iter().any(|x| x == k) {
            self.trace.borrow_mut().push(json!(["store_failed", k]));
            Err(())
        } else {
            self.values.borrow_mut().insert(k.into(), v.into());
            Ok(())
        }
    }
    fn remove_item(&mut self, k: &str) -> Result<(), ()> {
        self.values.borrow_mut().remove(k);
        Ok(())
    }
}
struct Permit {
    calls: u16,
    limit: u16,
    static_starts: u8,
    opens: u8,
}
impl Permit {
    fn take(&mut self) {
        self.calls += 1;
        assert!(self.calls <= self.limit, "native source callback budget");
    }
}
struct Env {
    store: Store,
    seed: u64,
    frame: u64,
    reads: u64,
    full: bool,
    owners: Vec<Owner>,
    media: Vec<(StreamToken, bool)>,
    statics: u64,
}
impl Env {
    fn new(store: Store) -> Self {
        Self {
            store,
            seed: 17,
            frame: 0,
            reads: 0,
            full: false,
            owners: Vec::new(),
            media: Vec::new(),
            statics: 0,
        }
    }
    fn log(&self, v: Value) {
        self.store.trace.borrow_mut().push(v);
    }
}
impl Effects for Env {
    type Permit = Permit;
    fn reserve(&mut self, b: Budget) -> Result<Permit, ResourceError> {
        if self.full {
            Err(ResourceError::Full)
        } else {
            Ok(Permit {
                calls: 0,
                limit: if b.effects == 0 { 1 } else { 48 },
                static_starts: b.static_starts,
                opens: b.opens,
            })
        }
    }
    fn clock(&mut self, p: &mut Permit) -> ContextFrame {
        p.take();
        let frame = self.frame + self.reads * 128;
        self.reads += 1;
        self.log(json!(["clock", frame]));
        ContextFrame::new(frame).unwrap()
    }
    fn random(&mut self, p: &mut Permit) -> UnitRandom {
        p.take();
        self.seed = self.seed * 16807 % 2147483647;
        let v = self.seed as f64 / 2147483647.;
        self.log(json!(["random", v]));
        UnitRandom::new(v).unwrap()
    }
    fn emit(&mut self, p: &mut Permit, e: Effect) {
        p.take();
        let row = match e {
            Effect::OwnerStation { key, index } => {
                let o = self.owners.iter_mut().find(|o| o.key == key).unwrap();
                o.remembered = Some(index);
                json!(["owner", key, index])
            }
            Effect::Open { stream } => {
                assert!(p.opens > 0);
                p.opens -= 1;
                self.media.push((stream, true));
                json!(["open", stream.index(), stream.generation()])
            }
            Effect::Close { stream } => {
                self.media.iter_mut().find(|(s, _)| *s == stream).unwrap().1 = true;
                json!(["close", stream.generation()])
            }
            Effect::Play { stream } => {
                self.media.iter_mut().find(|(s, _)| *s == stream).unwrap().1 = false;
                json!(["play", stream.generation()])
            }
            Effect::Output { at, level } => json!(["output", at.frames(), level]),
            Effect::StreamGain { stream, at, level } => {
                json!(["stream_gain", stream.generation(), at.frames(), level])
            }
            Effect::StaticStart { voice, at } => {
                assert!(p.static_starts > 0);
                p.static_starts -= 1;
                self.statics += 1;
                json!(["static_start", voice.generation(), at.frames()])
            }
            Effect::StaticStop { voice, at } => {
                json!(["static_stop", voice.generation(), at.frames()])
            }
            Effect::Fail { index } => json!(["fail", index]),
        };
        self.log(row);
    }
    fn save_intent(&mut self, p: &mut Permit, on: bool) -> bool {
        p.take();
        preferences::save_radio_intent(on, &mut self.store) == PersistenceOutcome::Stored
    }
    fn radio_intent(&mut self, p: &mut Permit) -> bool {
        p.take();
        preferences::radio_intent(&self.store)
    }
    fn paused(&mut self, p: &mut Permit, s: StreamToken) -> bool {
        p.take();
        let paused = self.media.iter().find(|(token, _)| *token == s).unwrap().1;
        self.log(json!(["paused", s.generation(), paused]));
        paused
    }
}
enum ListenerPermit {
    Ui(Permit),
    Radio(PreparedAction<Permit>),
}
struct Listeners<'a> {
    radio: &'a mut Controller,
    env: &'a mut Env,
}
impl PolicyEffects for Listeners<'_> {
    type Permit = Vec<(ListenerId, Option<ListenerPermit>)>;
    fn prepare_change(
        &mut self,
        policy: Policy,
        listeners: &[ListenerId],
    ) -> Result<Self::Permit, ResourceError> {
        listeners
            .iter()
            .map(|&id| {
                let p = if id.0 == 1 {
                    ListenerPermit::Radio(
                        self.radio
                            .prepare(Command::PolicyChanged(policy), self.env)
                            .map_err(|_| ResourceError::Full)?,
                    )
                } else {
                    ListenerPermit::Ui(self.env.reserve(Budget::ACTION)?)
                };
                Ok((id, Some(p)))
            })
            .collect()
    }
    fn notify(&mut self, permit: &mut Self::Permit, id: ListenerId, _: Policy) {
        self.env.log(json!(["listener", id.0]));
        match permit
            .iter_mut()
            .find(|(i, p)| *i == id && p.is_some())
            .unwrap()
            .1
            .take()
            .unwrap()
        {
            ListenerPermit::Ui(mut p) => p.take(),
            ListenerPermit::Radio(p) => {
                self.radio.commit(p, self.env);
            }
        }
    }
}
fn snapshot(r: &Controller, p: &RadioPreferences, e: &Env) -> Value {
    json!({"tuned":r.station_index(),"station":r.station().map(|s|s.id),"want":r.wants_audio(),"streaming":r.streaming(),"away":r.away(),"warm":r.warm(),"owner":r.owner().map(|o|o.key),"linger":r.lingering().map(|l|json!({"owner":l.key,"index":l.index,"away":l.away})),"output":r.output_level(),"static":r.has_loading_static(),"static_sources":e.statics,"streams":r.streams().map(|s|json!({"index":s.index(),"generation":s.generation(),"paused":e.media.iter().find(|(t,_)|*t==s).unwrap().1})).collect::<Vec<_>>(),"owners":e.owners.iter().map(|o|json!({"key":o.key,"defined":o.remembered.is_some(),"radio":o.remembered})).collect::<Vec<_>>(),"saved":*e.store.values.borrow(),"distribution":if p.policy().distribution==Distribution::Audience{"audience"}else{"random"},"allowed":p.policy().allowed})
}
#[test]
fn actual_source_radio_constructor_actions_effect_order_and_persistence() {
    let fixture = fixture();
    for c in fixture["logs"].as_array().unwrap() {
        let mut store = Store::default();
        for (k, v) in c["saved"].as_object().unwrap() {
            store
                .values
                .borrow_mut()
                .insert(k.clone(), v.as_str().unwrap().into());
        }
        store.read_fault = c["readFault"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().into())
            .collect();
        store.write_fault = c["writeFault"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().into())
            .collect();
        let mut prefs = RadioPreferences::load(&store).unwrap();
        prefs.register(ListenerId(0)).unwrap();
        let intent = preferences::radio_intent(&store);
        let mut env = Env::new(store.clone());
        let mut radio = Controller::new(intent, prefs.policy(), &mut env).unwrap();
        prefs.register(ListenerId(1)).unwrap();
        equal(&json!(*store.trace.borrow()), &c["constructor"]["logical"]);
        equal(&snapshot(&radio, &prefs, &env), &c["constructor"]["state"]);
        for step in c["steps"].as_array().unwrap() {
            store.trace.borrow_mut().clear();
            env.frame = step["frame"].as_u64().unwrap();
            env.reads = 0;
            let input = &step["input"];
            let args = input["args"].as_array().unwrap();
            let method = input["method"].as_str().unwrap();
            if method == "allow" || method == "distribution" {
                let change = if method == "allow" {
                    Change::Allowed {
                        id: args[0].as_str().unwrap(),
                        allowed: args[1].as_bool().unwrap(),
                    }
                } else {
                    Change::Distribution(if args[0] == "audience" {
                        Distribution::Audience
                    } else {
                        Distribution::Random
                    })
                };
                prefs
                    .edit(
                        change,
                        &mut store,
                        &mut Listeners {
                            radio: &mut radio,
                            env: &mut env,
                        },
                    )
                    .unwrap();
            } else {
                let command = match method {
                    "next" => Command::Next,
                    "prev" => Command::Prev,
                    "pick" => Command::Pick(args[0].as_i64().unwrap() as i32),
                    "set" => Command::Set(args[0].as_bool().unwrap()),
                    "setStreaming" => Command::SetStreaming(args[0].as_bool().unwrap()),
                    "update" => {
                        let owner = args.get(1).map(|v| {
                            let key = v.as_u64().unwrap();
                            if !env.owners.iter().any(|o| o.key == key) {
                                let remembered = c["owners"]
                                    .get(key.to_string())
                                    .and_then(Value::as_i64)
                                    .map(|i| i as i32);
                                env.owners.push(Owner { key, remembered });
                            }
                            *env.owners.iter().find(|o| o.key == key).unwrap()
                        });
                        Command::Update {
                            want: args[0].as_bool().unwrap(),
                            owner,
                        }
                    }
                    "warm" => Command::Warm {
                        near: args[0].as_bool().unwrap(),
                        dt: args[1].as_f64().unwrap(),
                        near_linger: args.get(2).and_then(Value::as_bool).unwrap_or(false),
                    },
                    "emit" => {
                        let generation = args[0].as_u64().unwrap();
                        let stream = env
                            .media
                            .iter()
                            .find(|(s, _)| s.generation() == generation)
                            .unwrap()
                            .0;
                        Command::Media {
                            stream,
                            event: if args[1] == "playing" {
                                MediaEvent::Playing
                            } else {
                                MediaEvent::Error
                            },
                        }
                    }
                    _ => panic!("unknown source fixture"),
                };
                radio.apply(command, &mut env).unwrap();
            }
            equal(&json!(*store.trace.borrow()), &step["logical"]);
            equal(&snapshot(&radio, &prefs, &env), &step["state"]);
        }
    }
}
#[test]
fn actual_source_equal_and_audience_selector_decisions() {
    assert_eq!(
        json!(STATIONS.map(|s| json!({"id":s.id,"name":s.name,"url":s.url}))),
        fixture()["stations"]
    );
    assert_eq!(STATIONS.map(|s| s.id), prefs::STATION_IDS);
    for set in fixture()["selections"].as_array().unwrap() {
        let policy = Policy {
            distribution: if set["distribution"] == "audience" {
                Distribution::Audience
            } else {
                Distribution::Random
            },
            ..Policy::default()
        };
        for row in set["rows"].as_array().unwrap() {
            assert_eq!(
                select_station(
                    policy,
                    row["not"].as_i64().unwrap() as i32,
                    UnitRandom::new(row["random"].as_f64().unwrap()).unwrap()
                ),
                row["index"].as_i64().unwrap() as i32
            );
        }
    }
}
#[test]
fn actual_source_policy_loads_and_opaque_utf16_survive_edits() {
    for c in fixture()["preference_loads"].as_array().unwrap() {
        let p = RadioPreferences::parse(c["raw"].as_str().unwrap()).unwrap();
        equal(&json!(p.policy().allowed), &c["allowed"]);
        assert_eq!(
            if p.policy().distribution == Distribution::Audience {
                "audience"
            } else {
                "random"
            },
            c["distribution"].as_str().unwrap()
        );
        equal(&json!(p.blocked_units().collect::<Vec<_>>()), &c["blocked"]);
        let again = RadioPreferences::parse(&p.encode().unwrap()).unwrap();
        assert_eq!(p.policy(), again.policy());
        assert_eq!(
            p.blocked_units().collect::<Vec<_>>(),
            again.blocked_units().collect::<Vec<_>>()
        );
    }
}
#[test]
fn actual_source_utf16_ids_can_be_edited_without_replacement_or_private_encoding() {
    for c in fixture()["preference_edits"].as_array().unwrap() {
        let mut p = RadioPreferences::parse(c["raw"].as_str().unwrap()).unwrap();
        let units: Vec<u16> = c["units"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as u16)
            .collect();
        p.edit(
            Change::AllowedUnits {
                id: &units,
                allowed: c["allowed"].as_bool().unwrap(),
            },
            &mut Store::default(),
            &mut NoListeners,
        )
        .unwrap();
        equal(&json!(p.blocked_units().collect::<Vec<_>>()), &c["blocked"]);
        let text = p.encode().unwrap();
        assert!(!text.contains('\u{fffd}'));
        let source = RadioPreferences::parse(c["normalized"].as_str().unwrap()).unwrap();
        let round = RadioPreferences::parse(&text).unwrap();
        assert_eq!(
            source.blocked_units().collect::<Vec<_>>(),
            round.blocked_units().collect::<Vec<_>>()
        );
    }
}
struct NoListeners;
impl PolicyEffects for NoListeners {
    type Permit = ();
    fn prepare_change(&mut self, _: Policy, l: &[ListenerId]) -> Result<(), ResourceError> {
        assert!(l.is_empty());
        Ok(())
    }
    fn notify(&mut self, _: &mut (), _: ListenerId, _: Policy) {
        panic!("no registered listeners")
    }
}
#[test]
fn source_policy_bounds_refuse_without_broadening_or_delivering_external_effects() {
    assert!(matches!(
        RadioPreferences::parse(&" ".repeat(prefs::MAX_BYTES + 1)),
        Err(prefs::LoadError::Resource(ResourceError::Bytes))
    ));
    let raw = format!("{{\"blocked\":[\"{}\"]}}", "x".repeat(4096));
    assert_eq!(
        RadioPreferences::parse(&raw)
            .unwrap()
            .blocked_units()
            .next()
            .unwrap()
            .len(),
        4096
    );
    assert!(matches!(
        RadioPreferences::parse(&format!("{{\"blocked\":[\"{}\"]}}", "x".repeat(4097))),
        Err(prefs::LoadError::Resource(ResourceError::String))
    ));
    let flat = format!("{{{}}}", vec!["\"x\":0"; 4097].join(","));
    assert!(RadioPreferences::parse(&flat).is_err());
    let nested = |n| format!("{{\"x\":{}0{}}}", "[".repeat(n), "]".repeat(n));
    assert!(RadioPreferences::parse(&nested(255)).is_ok());
    assert!(RadioPreferences::parse(&nested(256)).is_err());
    let opaque = format!(
        "{{\"blocked\":[\"wave\"],\"ignored\":[{}]}}",
        vec!["0"; 4097].join(",")
    );
    assert!(RadioPreferences::parse(&opaque).is_err());
    let oversized_string = format!(
        "{{\"blocked\":[\"wave\"],\"ignored\":\"{}\"}}",
        "x".repeat(4097)
    );
    assert!(matches!(
        RadioPreferences::parse(&oversized_string),
        Err(prefs::LoadError::Resource(ResourceError::String))
    ));
    let mut found = false;
    for n in 4000..=4096 {
        let raw = serde_json::to_string(&json!({"blocked":vec!["x".repeat(n);16]})).unwrap();
        let encoded = serde_json::to_string(
            &json!({"blocked":vec!["x".repeat(n);16],"distribution":"random"}),
        )
        .unwrap();
        if raw.len() <= prefs::MAX_BYTES && encoded.len() > prefs::MAX_BYTES {
            assert!(matches!(
                RadioPreferences::parse(&raw),
                Err(prefs::LoadError::Resource(ResourceError::Bytes))
            ));
            found = true;
            break;
        }
    }
    assert!(found);
    let mut p = RadioPreferences::parse(&format!(
        "{{\"blocked\":[{}]}}",
        vec!["\"opaque\""; 4096].join(",")
    ))
    .unwrap();
    let before = p.encode().unwrap();
    let mut store = Store::default();
    assert_eq!(
        p.edit(
            Change::Allowed {
                id: "wave",
                allowed: false
            },
            &mut store,
            &mut NoListeners
        ),
        Err(prefs::EditError::Resource(ResourceError::Blocked))
    );
    assert_eq!(p.encode().unwrap(), before);
    assert!(store.trace.borrow().is_empty());
    assert_eq!(
        p.edit(
            Change::Allowed {
                id: &"x".repeat(4097),
                allowed: false
            },
            &mut store,
            &mut NoListeners
        ),
        Err(prefs::EditError::Resource(ResourceError::String))
    );
    assert_eq!(p.encode().unwrap(), before);
    assert!(store.trace.borrow().is_empty());
    for i in 0..8 {
        p.register(ListenerId(i)).unwrap();
    }
    assert_eq!(p.register(ListenerId(8)), Err(ResourceError::Listeners));
    assert_eq!(p.listener_count(), 8);
    // Audio-context replacement removes only the old actual listener. Repeated
    // context lifetimes do not consume the fixed simultaneous listener bank.
    p.unregister(ListenerId(3));
    p.unregister(ListenerId(3));
    assert_eq!(p.listener_count(), 7);
    p.register(ListenerId(8)).unwrap();
    assert_eq!(p.listener_count(), 8);
    struct Reject;
    impl PolicyEffects for Reject {
        type Permit = ();
        fn prepare_change(&mut self, _: Policy, _: &[ListenerId]) -> Result<(), ResourceError> {
            Err(ResourceError::Full)
        }
        fn notify(&mut self, _: &mut (), _: ListenerId, _: Policy) {
            panic!()
        }
    }
    assert_eq!(
        p.edit(
            Change::Distribution(Distribution::Audience),
            &mut store,
            &mut Reject
        ),
        Err(prefs::EditError::Resource(ResourceError::Full))
    );
    assert_eq!(p.encode().unwrap(), before);
    assert!(store.trace.borrow().is_empty());
}
#[test]
fn source_preflight_full_invalid_and_foreign_or_stale_actions_have_no_external_delivery() {
    let store = Store::default();
    let mut env = Env::new(store.clone());
    let mut radio = Controller::new(true, Policy::default(), &mut env).unwrap();
    store.trace.borrow_mut().clear();
    let index = radio.station_index();
    let seed = env.seed;
    env.full = true;
    assert_eq!(
        radio.apply(Command::Pick(2), &mut env),
        Err(Error::Resource(ResourceError::Full))
    );
    assert_eq!(radio.station_index(), index);
    assert_eq!(env.seed, seed);
    assert!(store.trace.borrow().is_empty());
    assert_eq!(
        radio.apply(
            Command::Warm {
                near: false,
                dt: f64::NAN,
                near_linger: false
            },
            &mut env
        ),
        Err(Error::Invalid)
    );
    assert!(store.trace.borrow().is_empty());
    env.full = false;
    let prepared = radio.prepare(Command::Pick(1), &mut env).unwrap();
    radio.apply(Command::Pick(2), &mut env).unwrap();
    store.trace.borrow_mut().clear();
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || radio.commit(prepared, &mut env)
        ))
        .is_err()
    );
    assert!(store.trace.borrow().is_empty());
    assert_eq!(radio.station_index(), 2);
    let mut other = Controller::new(false, Policy::default(), &mut env).unwrap();
    let fresh = Controller::new(false, Policy::default(), &mut env).unwrap();
    let foreign = fresh.prepare(Command::Set(true), &mut env).unwrap();
    store.trace.borrow_mut().clear();
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || other.commit(foreign, &mut env)
        ))
        .is_err()
    );
    assert!(store.trace.borrow().is_empty());
    assert!(UnitRandom::new(f64::NAN).is_none());
    assert!(UnitRandom::new(1.).is_none());
    assert!(UnitRandom::new(-1.).is_none());
    assert!(ContextFrame::new((1u64 << 53) + 1).is_none());
}
#[test]
fn provider_violation_after_store_is_a_contract_failure_without_invented_rollback() {
    let store = Store::default();
    let mut env = Env::new(store.clone());
    let mut radio = Controller::new(true, Policy::default(), &mut env).unwrap();
    env.frame = 1024;
    radio.apply(Command::Pick(1), &mut env).unwrap();
    store.trace.borrow_mut().clear();
    env.frame = 0;
    env.reads = 0;
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || radio.apply(Command::Set(false), &mut env)
        ))
        .is_err()
    );
    assert_eq!(
        store.values.borrow().get("radio").map(String::as_str),
        Some("off")
    );
    assert_eq!(radio.station_index(), -1);
    assert_eq!(store.trace.borrow()[0], json!(["save", false]));
}
#[test]
fn policy_reserves_radio_listener_before_store_and_storage_failure_still_notifies() {
    let mut store = Store::default();
    let mut env = Env::new(store.clone());
    let mut radio = Controller::new(true, Policy::default(), &mut env).unwrap();
    let mut prefs = RadioPreferences::default();
    prefs.register(ListenerId(0)).unwrap();
    prefs.register(ListenerId(1)).unwrap();
    store.trace.borrow_mut().clear();
    env.full = true;
    assert_eq!(
        prefs.edit(
            Change::Allowed {
                id: "wave",
                allowed: false
            },
            &mut store,
            &mut Listeners {
                radio: &mut radio,
                env: &mut env
            }
        ),
        Err(prefs::EditError::Resource(ResourceError::Full))
    );
    assert!(prefs.policy().allowed[0]);
    assert!(store.trace.borrow().is_empty());
    env.full = false;
    store.write_fault.push(prefs::KEY.into());
    env.frame = 4410;
    assert_eq!(
        prefs
            .edit(
                Change::Allowed {
                    id: "wave",
                    allowed: false
                },
                &mut store,
                &mut Listeners {
                    radio: &mut radio,
                    env: &mut env
                }
            )
            .unwrap(),
        PersistenceOutcome::Failed
    );
    assert!(!prefs.policy().allowed[0]);
    let trace = store.trace.borrow();
    assert_eq!(trace[1], json!(["store_failed", prefs::KEY]));
    assert_eq!(trace[2], json!(["listener", 0]));
    assert_eq!(trace[3], json!(["listener", 1]));
    assert!(trace.iter().any(|r| r[0] == "random"));
}
#[test]
fn source_media_tokens_cannot_alias_a_new_context_same_station_and_generation() {
    let store = Store::default();
    let mut env = Env::new(store.clone());
    env.owners.push(Owner {
        key: 0,
        remembered: None,
    });
    env.owners.push(Owner {
        key: 1,
        remembered: None,
    });
    let mut old = Controller::new(false, Policy::default(), &mut env).unwrap();
    old.apply(Command::Pick(0), &mut env).unwrap();
    old.apply(
        Command::Update {
            want: true,
            owner: Some(env.owners[0]),
        },
        &mut env,
    )
    .unwrap();
    let stale = old.streams().next().unwrap();
    let mut new = Controller::new(false, Policy::default(), &mut env).unwrap();
    env.frame = 4410;
    env.reads = 0;
    new.apply(Command::Pick(0), &mut env).unwrap();
    new.apply(
        Command::Update {
            want: true,
            owner: Some(env.owners[1]),
        },
        &mut env,
    )
    .unwrap();
    let current = new.streams().next().unwrap();
    assert_eq!(stale.index(), current.index());
    assert_eq!(stale.generation(), current.generation());
    assert_ne!(stale.context(), current.context());
    store.trace.borrow_mut().clear();
    new.apply(
        Command::Media {
            stream: stale,
            event: MediaEvent::Playing,
        },
        &mut env,
    )
    .unwrap();
    new.apply(
        Command::Media {
            stream: stale,
            event: MediaEvent::Error,
        },
        &mut env,
    )
    .unwrap();
    assert!(store.trace.borrow().is_empty());
    assert!(new.has_loading_static());
    new.apply(
        Command::Media {
            stream: current,
            event: MediaEvent::Playing,
        },
        &mut env,
    )
    .unwrap();
    assert!(!new.has_loading_static());
}
