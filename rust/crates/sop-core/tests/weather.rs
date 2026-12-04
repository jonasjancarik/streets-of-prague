use serde_json::{Value, json};
use sop_core::{
    season::Season,
    weather::{Error, Kind, Weather},
};
use std::io::Read;
fn fixture() -> Value {
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(
        include_bytes!("../../../tests/fixtures/weather.json.gz").as_slice(),
    )
    .take(32 * 1024 * 1024 + 1)
    .read_to_end(&mut raw)
    .unwrap();
    assert!(raw.len() <= 32 * 1024 * 1024);
    serde_json::from_slice(&raw).unwrap()
}
fn equal(a: &Value, b: &Value, context: &str) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => assert!(
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 2e-10,
            "{context}: {a} != {b}"
        ),
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len());
            for (k, a) in a {
                equal(a, &b[k], context);
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(b) {
                equal(a, b, context);
            }
        }
        _ => assert_eq!(a, b, "{context}"),
    }
}
fn snapshot(w: &Weather, used: usize, result: Value) -> Value {
    json!({"kind":w.kind(),"fixed":w.fixed,"live":w.live,"now":w.conditions(),"live_until":w.live_until(),"next":w.next_at(),"last":w.last_at(),"flash_age":w.flash_age(),"used":used,"result":result})
}
#[test]
fn actual_source_season_and_weather_transitions_clock_jumps_rng_and_lightning() {
    let f = fixture();
    for s in f["seasons"].as_array().unwrap() {
        let actual = Season::at(s["day"].as_f64().unwrap()).unwrap();
        equal(&serde_json::to_value(actual).unwrap(), s, "season");
    }
    for c in f["cases"].as_array().unwrap() {
        let i = &c["input"];
        let mut season = Season::at(i["day"].as_f64().unwrap()).unwrap();
        let mut clock = i["clock"].as_f64().unwrap();
        let mut wall = i["wall"].as_f64().unwrap();
        let asked = i["asked"].as_str().and_then(Kind::parse);
        let mut weather =
            Weather::new(asked, clock, season, i["seed"].as_u64().unwrap() as u32).unwrap();
        let mut used = 0;
        equal(
            &snapshot(&weather, used, Value::Null),
            &c["initial"],
            c["name"].as_str().unwrap(),
        );
        for step in c["steps"].as_array().unwrap() {
            let op = &step["op"];
            if let Some(day) = op["day"].as_f64() {
                season = Season::at(day).unwrap();
            }
            if let Some(at) = op["wall"].as_f64() {
                wall = at;
            }
            let kind = || serde_json::from_value(op["kind"].clone()).unwrap();
            let result = match op["op"].as_str().unwrap() {
                "update" => {
                    clock = op["clock"].as_f64().unwrap();
                    weather
                        .update(
                            op["dt"].as_f64().unwrap(),
                            clock,
                            op["real"].as_f64().unwrap(),
                            wall,
                            season,
                            || {
                                let n = i["draws"][used].as_f64().unwrap();
                                used += 1;
                                n
                            },
                        )
                        .unwrap();
                    Value::Null
                }
                "set" => {
                    weather.set(kind(), op["instant"].as_bool().unwrap_or(false));
                    Value::Null
                }
                "begin" => {
                    weather
                        .begin(kind(), clock, op["live"].as_bool().unwrap_or(false), wall)
                        .unwrap();
                    Value::Null
                }
                "follow" => json!(weather.follow(kind(), wall).unwrap()),
                "fixed" => {
                    weather.fixed = op["value"].as_bool().unwrap();
                    Value::Null
                }
                "cycle" => {
                    weather.cycle();
                    Value::Null
                }
                "preview" => json!(weather.preview(clock, season).unwrap()),
                _ => panic!("unknown source op"),
            };
            equal(
                &snapshot(&weather, used, result),
                &step["state"],
                &format!("{} {op}", c["name"]),
            );
        }
    }
}
#[test]
fn invalid_weather_and_budget_refusals_preserve_state() {
    let season = Season::at(15.).unwrap();
    assert!(Season::at(f64::NAN).is_none());
    assert!(Season::at(0.).is_none());
    assert!(Kind::parse("Rain").is_none());
    for seed in [0, 2147483647, u32::MAX] {
        assert!(Weather::new(Some(Kind::Clear), 0., season, seed).is_err());
    }
    let mut w = Weather::new(Some(Kind::Storm), 36000., season, 11).unwrap();
    let before = snapshot(&w, 0, Value::Null);
    assert_eq!(
        w.update(1., 36001., 1., 0., season, || f64::NAN),
        Err(Error::InvalidRandom)
    );
    assert_eq!(snapshot(&w, 0, Value::Null), before);
    assert_eq!(
        w.update(3601., 36001., 1., 0., season, || 0.),
        Err(Error::Limit)
    );
    assert_eq!(snapshot(&w, 0, Value::Null), before);
    assert_eq!(
        w.begin(Kind::Clear, f64::NAN, false, 0.),
        Err(Error::Invalid)
    );
    assert_eq!(snapshot(&w, 0, Value::Null), before);
}

#[test]
fn pending_live_report_keeps_forecast_and_only_genuine_report_owns_freshness() {
    let season=Season::at(180.).unwrap();
    let mut w=Weather::new(Some(Kind::Rain),43200.,season,19).unwrap();
    let picture=serde_json::to_value(w.conditions()).unwrap();let next=w.next_at();
    w.request_live();
    assert!(w.live&&!w.fixed);assert_eq!(w.live_until(),0.);
    assert_eq!(w.next_at(),next);assert_eq!(serde_json::to_value(w.conditions()).unwrap(),picture);
    assert!(w.follow(Kind::Mist,5000.).unwrap());assert_eq!(w.kind(),Kind::Cloudy);
    let until=w.live_until();
    w.update(0.,next+1.,0.,6000.,season,||0.5).unwrap();assert_eq!(w.next_at(),next);
    w.update(0.,next+1.,0.,until+1.,season,||0.5).unwrap();assert!(w.next_at()>next+1.);
    w.set(Kind::Rain,false);assert!(!w.follow(Kind::Snow,until+2.).unwrap());assert_eq!(w.kind(),Kind::Rain);
}
