use serde::Deserialize;
use serde_json::Value;
use sop_app::persistence::{self, Check, SavePatch, Storage};

#[test]
fn bounded_raw_object_edits_keep_unknown_utf16_keys_and_transactional_failures() {
    use persistence::RawObject;
    let raw = serde_json::value::RawValue::from_string(
        r#"{"depth":1,"d\u0065pth":2,"opaque":{"text":"\ud800"},"\udfff":"kept"}"#.into(),
    )
    .unwrap();
    let object = RawObject::parse(&raw).unwrap();
    assert_eq!(object.get("depth").unwrap().get(), "2");
    let edited = object
        .patched([SavePatch::set(&["depth"], serde_json::json!(0.3))])
        .unwrap();
    let reread = RawObject::parse(&edited).unwrap();
    assert_eq!(reread.get("opaque").unwrap().get(), r#"{"text":"\ud800"}"#);
    assert!(edited.get().contains(r#""\udfff":"kept""#));
    assert!(
        RawObject::parse(&raw)
            .unwrap()
            .patched([SavePatch::set(&["absent", "depth"], serde_json::json!(0.1))])
            .is_err()
    );
    assert_eq!(
        RawObject::parse(&raw).unwrap().get("depth").unwrap().get(),
        "2"
    );
}

#[derive(Deserialize)]
struct Case {
    name: String,
    raw: String,
    area: String,
    accepted: bool,
    expected_raw: Option<String>,
    how: String,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Faults {
    get_fail: Option<String>,
    set_fail: bool,
    remove_fail: bool,
    length_fail: bool,
    key_fail: Option<usize>,
}
#[derive(Deserialize)]
struct Operation {
    op: Value,
    value: Value,
}
#[derive(Deserialize)]
struct StorageCase {
    name: String,
    entries: Vec<(String, String)>,
    faults: Faults,
    results: Vec<Operation>,
    remaining: Vec<(String, String)>,
}
#[derive(Deserialize)]
struct Golden {
    cases: Vec<Case>,
    storage_cases: Vec<StorageCase>,
}
fn golden() -> Golden {
    serde_json::from_slice(include_bytes!("../../../tests/fixtures/saves.json")).unwrap()
}

#[test]
fn source_save_upgrade_validation_and_unknown_field_round_trip() {
    for c in golden().cases {
        let data = persistence::decode(&c.raw);
        assert_eq!(data.is_ok(), c.accepted, "{} acceptance: {data:?}", c.name);
        if let Ok(data) = data {
            let expected = serde_json::from_str::<Value>(c.expected_raw.as_ref().unwrap());
            if let Ok(expected) = &expected {
                assert_eq!(&data.try_value().unwrap(), expected, "{} migration", c.name);
                if let Ok(input) = serde_json::from_str::<Value>(&c.raw) {
                    assert_eq!(
                        &persistence::upgrade(input).unwrap().try_value().unwrap(),
                        expected,
                        "{} owned Value upgrade",
                        c.name
                    );
                }
            } else {
                assert!(
                    data.try_value().is_err(),
                    "{} cannot be expressed by UTF-8 Value",
                    c.name
                );
            }
            let encoded = persistence::encode(&data).unwrap();
            if let Ok(expected) = expected {
                assert_eq!(
                    serde_json::from_str::<Value>(&encoded).unwrap(),
                    expected,
                    "{} round trip",
                    c.name
                );
            }
            assert_eq!(
                persistence::decode(&encoded).unwrap(),
                data,
                "{} reimport",
                c.name
            );
        }
        let how = match persistence::check(&c.raw, &c.area) {
            Check::Ok(_) => "ok",
            Check::OtherArea => "other area",
            Check::Unreadable => "unreadable",
        };
        assert_eq!(how, c.how, "{} area check", c.name);
    }
}

#[test]
fn exact_js_lone_surrogate_string_gate() {
    let c = golden()
        .cases
        .into_iter()
        .find(|c| c.name == "lone-surrogate-string")
        .unwrap();
    let data = persistence::decode(&c.raw).unwrap();
    assert!(c.accepted);
    assert!(
        data.try_value().is_err(),
        "a full UTF-8 Value cannot represent this save"
    );
    assert_eq!(
        data.field_raw(&["street"]).unwrap().unwrap().get(),
        "\"\\ud800\""
    );
    let edited = data
        .patched([SavePatch::set(&["money"], 700.into())])
        .unwrap();
    assert_eq!(
        edited.field_raw(&["street"]).unwrap().unwrap().get(),
        "\"\\ud800\""
    );
    let wire = persistence::encode(&edited).unwrap();
    assert!(wire.contains("\\ud800"));
    assert_eq!(persistence::decode(&wire).unwrap(), edited);
}

struct Memory {
    entries: Vec<(String, String)>,
    faults: Faults,
}
impl Storage for Memory {
    type Error = &'static str;
    fn length(&self) -> Result<usize, Self::Error> {
        if self.faults.length_fail {
            Err("blocked")
        } else {
            Ok(self.entries.len())
        }
    }
    fn key(&self, index: usize) -> Result<Option<String>, Self::Error> {
        if self.faults.key_fail == Some(index) {
            Err("blocked")
        } else {
            Ok(self.entries.get(index).map(|(k, _)| k.clone()))
        }
    }
    fn get_item(&self, key: &str) -> Result<Option<String>, Self::Error> {
        if self.faults.get_fail.as_deref() == Some(key) {
            Err("blocked")
        } else {
            Ok(self
                .entries
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone()))
        }
    }
    fn set_item(&mut self, key: &str, value: &str) -> Result<(), Self::Error> {
        if self.faults.set_fail {
            return Err("quota");
        }
        if let Some((_, v)) = self.entries.iter_mut().find(|(k, _)| k == key) {
            *v = value.into();
        } else {
            self.entries.push((key.into(), value.into()));
        }
        Ok(())
    }
    fn remove_item(&mut self, key: &str) -> Result<(), Self::Error> {
        if self.faults.remove_fail {
            Err("blocked")
        } else {
            self.entries.retain(|(k, _)| k != key);
            Ok(())
        }
    }
}
#[test]
fn source_slot_keys_listing_partial_errors_quota_and_delete_outcomes() {
    for c in golden().storage_cases {
        let mut store = Memory {
            entries: c.entries,
            faults: c.faults,
        };
        for r in c.results {
            let op = r.op;
            let slot = op["slot"].as_str().unwrap_or("");
            let area = op["area"].as_str().unwrap_or("");
            let previous = store.entries.clone();
            let actual=match op["op"].as_str().unwrap() {
                "read"=>persistence::read_save(&store,slot,area).map_or(Value::Null,|s|s.try_value().unwrap()),
                "unreadable"=>persistence::unreadable(&store,slot,area).into(),
                "list"=>Value::Array(persistence::list_saves(&store,area).into_iter().map(|s|serde_json::json!({"slot":s.slot,"data":s.data.map(|s|s.try_value().unwrap())})).collect()),
                "write"=>persistence::write_save(&mut store,slot,&persistence::upgrade(op["data"].clone()).unwrap_or_else(||panic!("{} invalid write payload {op}",c.name))).into(),
                "clear"=>persistence::clear_save(&mut store,slot).into(),
                other=>panic!("unknown fixture operation {other}"),
            };
            assert_eq!(actual, r.value, "{} operation {op}", c.name);
            if actual == Value::Bool(false) && matches!(op["op"].as_str(), Some("write" | "clear"))
            {
                assert_eq!(
                    store.entries, previous,
                    "{} failed mutation changed stored data",
                    c.name
                );
            }
        }
        assert_eq!(
            store.entries.len(),
            c.remaining.len(),
            "{} remaining slots",
            c.name
        );
        for ((k, v), (expected_key, expected_raw)) in store.entries.iter().zip(c.remaining) {
            assert_eq!(k, &expected_key, "{} key order", c.name);
            match (
                serde_json::from_str::<Value>(v),
                serde_json::from_str::<Value>(&expected_raw),
            ) {
                (Ok(a), Ok(b)) => assert_eq!(a, b, "{} payload {k}", c.name),
                _ => assert_eq!(v, &expected_raw, "{} unreadable payload {k}", c.name),
            }
        }
    }
    assert_eq!(persistence::key("auto"), "save:auto");
    assert_eq!(persistence::new_slot(1700000000000), "hand:1700000000000");
}

#[test]
fn validated_edits_are_transactional_and_preserve_unimplemented_progress() {
    let c = golden()
        .cases
        .into_iter()
        .find(|c| c.name == "all-optional-fields")
        .unwrap();
    let data = persistence::decode(&c.raw).unwrap();
    assert!(data.patched([SavePatch::set(&["lat"], 90.into())]).is_err());
    let edited = data
        .patched([
            SavePatch::set(&["lat"], 50.09.into()),
            SavePatch::set(&["lon"], 14.43.into()),
            SavePatch::set(&["heading"], 90.into()),
        ])
        .unwrap();
    assert_eq!(data.position().lat, 50.08);
    assert_eq!(edited.position().lat, 50.09);
    for key in ["car", "jobs", "rep", "extension"] {
        assert_eq!(
            edited.field_raw(&[key]).unwrap().unwrap().get(),
            data.field_raw(&[key]).unwrap().unwrap().get()
        );
    }
    assert_eq!(
        edited.field_value(&["car", "box"]).unwrap().unwrap(),
        "courier"
    );
}

#[test]
fn raw_patches_preserve_opaque_utf16_siblings_and_last_wins_key_semantics() {
    let cases = golden().cases;
    let c = cases
        .iter()
        .find(|c| c.name == "opaque-utf16-car-and-progression")
        .unwrap();
    let data = persistence::decode(&c.raw).unwrap();
    let edited = data
        .patched([
            SavePatch::set(&["lat"], 50.12.into()),
            SavePatch::set(&["car", "damage"], 12.5.into()),
        ])
        .unwrap();
    for path in [
        &["car", "paint"][..],
        &["car", "variant"],
        &["car", "metadata"],
        &["jobs"],
        &["rep"],
        &["extension"],
    ] {
        assert_eq!(
            data.field_raw(path).unwrap().unwrap().get(),
            edited.field_raw(path).unwrap().unwrap().get(),
            "opaque {path:?} changed"
        );
    }
    assert!(edited.field_value(&["car", "paint"]).is_err());
    assert_eq!(
        edited.field_value(&["car", "damage"]).unwrap(),
        Some(12.5.into())
    );
    assert_eq!(
        persistence::decode(&persistence::encode(&edited).unwrap()).unwrap(),
        edited
    );
    assert!(data.patched([SavePatch::from_raw(&["lat"], "90")]).is_err());
    assert!(
        data.patched([SavePatch::from_raw(&["car", "paint"], "\"unterminated")])
            .is_err()
    );
    assert!(
        data.patched([SavePatch::set(&["car", "damage", "nested"], 0.into())])
            .is_err()
    );
    let c = cases
        .iter()
        .find(|c| c.name == "opaque-utf16-duplicate-keys")
        .unwrap();
    let data = persistence::decode(&c.raw).unwrap();
    let edited = data
        .patched([SavePatch::set(&["extension", "new"], 4.into())])
        .unwrap();
    assert_eq!(
        edited.field_raw(&["extension"]).unwrap().unwrap().get(),
        r#"{"\ud800":2,"\ud801":3,"new":4}"#
    );
    let c = cases
        .iter()
        .find(|c| c.name == "unpaired-area-is-other-area")
        .unwrap();
    let data = persistence::decode(&c.raw).unwrap();
    assert!(data.area().is_none());
    assert!(!data.matches_area("ujezd"));
    assert_eq!(persistence::check(&c.raw, "ujezd"), Check::OtherArea);
    let edited = data
        .patched([SavePatch::set(&["area"], "ujezd".into())])
        .unwrap();
    assert!(edited.matches_area("ujezd"));
    let array = serde_json::json!([1,2,{"first":[3,4],"second":[false,null,"text"]}]);
    let edited = edited
        .patched([SavePatch::set(&["extension"], array.clone())])
        .unwrap();
    assert_eq!(edited.field_value(&["extension"]).unwrap(), Some(array));
}

#[test]
fn deep_source_saves_remain_raw_and_resource_limits_are_explicit() {
    let fixture: Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/save-depth.json")).unwrap();
    let limits = persistence::DecodeLimits::default();
    for c in fixture["cases"].as_array().unwrap() {
        let raw = c["raw"].as_str().unwrap();
        let depth = c["depth"].as_u64().unwrap() as usize;
        let data = persistence::decode(raw);
        if depth + 1 > limits.max_depth {
            assert_eq!(data.unwrap_err(), persistence::DecodeError::ResourceLimit);
            continue;
        }
        assert!(c["accepted"].as_bool().unwrap());
        let data = data.unwrap();
        let before = data.field_raw(&["extension"]).unwrap().unwrap();
        let edited = data
            .patched([SavePatch::set(&["money"], 17.into())])
            .unwrap();
        assert_eq!(
            edited.field_raw(&["extension"]).unwrap().unwrap().get(),
            before.get()
        );
        assert_eq!(
            persistence::decode(&persistence::encode(&edited).unwrap()).unwrap(),
            edited
        );
        if depth >= 127 {
            assert!(data.try_value().is_err());
        }
    }
    let c = golden()
        .cases
        .into_iter()
        .find(|c| c.name == "v2-minimal")
        .unwrap();
    for limits in [
        persistence::DecodeLimits {
            max_bytes: c.raw.len() - 1,
            ..limits
        },
        persistence::DecodeLimits {
            max_depth: 1,
            ..limits
        },
        persistence::DecodeLimits {
            max_members: 1,
            ..limits
        },
    ] {
        assert_eq!(
            persistence::decode_with_limits(&c.raw, limits).unwrap_err(),
            persistence::DecodeError::ResourceLimit
        );
    }
    let limit = c.raw.len() + 50;
    let data = persistence::decode_with_limits(
        &c.raw,
        persistence::DecodeLimits {
            max_bytes: limit,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        data.patched([SavePatch::set(&["extension"], "x".repeat(100).into())])
            .unwrap_err(),
        persistence::DecodeError::ResourceLimit
    );
    assert_eq!(data.try_value().unwrap()["money"], 250);
    let raw = format!(
        "{},\"extension\":[{}]}}",
        &c.raw[..c.raw.len() - 1],
        vec!["1e19"; 50].join(",")
    );
    assert_eq!(
        persistence::decode_with_limits(
            &raw,
            persistence::DecodeLimits {
                max_bytes: raw.len(),
                ..Default::default()
            }
        )
        .unwrap_err(),
        persistence::DecodeError::ResourceLimit,
        "normalization must not expand past the byte budget"
    );
}

#[test]
fn deeply_nested_raw_and_owned_value_errors_are_drop_safe_on_a_small_stack() {
    let c = golden()
        .cases
        .into_iter()
        .find(|c| c.name == "v2-minimal")
        .unwrap();
    std::thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(move || {
            let raw = format!(
                "{},\"extension\":{}0{}}}",
                &c.raw[..c.raw.len() - 1],
                "[".repeat(65_536),
                "]".repeat(65_536)
            );
            let data = persistence::decode_with_limits(
                &raw,
                persistence::DecodeLimits {
                    max_depth: 65_537,
                    ..Default::default()
                },
            )
            .unwrap();
            let edited = data
                .clone()
                .patched([SavePatch::set(&["money"], 29.into())])
                .unwrap();
            assert_eq!(
                edited
                    .field_raw(&["extension"])
                    .unwrap()
                    .unwrap()
                    .get()
                    .len(),
                131_073
            );
            drop(edited);
            drop(data);
            let mut owned = Value::Null;
            for _ in 0..100_000 {
                owned = Value::Array(vec![owned]);
            }
            let patch = SavePatch::set(&["extension"], owned);
            let base = persistence::decode(&c.raw).unwrap();
            assert_eq!(
                base.patched([patch]).unwrap_err(),
                persistence::DecodeError::ResourceLimit
            );
            let mut owned = Value::Null;
            for _ in 0..100_000 {
                owned = Value::Array(vec![owned]);
            }
            assert!(persistence::upgrade(owned).is_none());
        })
        .unwrap()
        .join()
        .unwrap();
}
