use super::*;
use serde_json::{Value, json};
fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../tests/fixtures/tram-audio-control.json"
    ))
    .unwrap()
}
pub(in crate::audio::tram) fn frame<'a>(v: &Value, actors: &'a [Actor]) -> Frame<'a> {
    let l = &v["listener"];
    Frame {
        dt: v["dt"].as_f64().unwrap(),
        listener: Listener {
            x: l["x"].as_f64().unwrap(),
            y: l["y"].as_f64().unwrap(),
            right: l["right"].as_object().map(|r| EarRight {
                x: r["x"].as_f64().unwrap(),
                z: r["z"].as_f64().unwrap(),
            }),
        },
        sources: actors,
    }
}
pub(in crate::audio::tram) fn actors(v: &Value) -> Vec<Actor> {
    v["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| Actor {
            key: v["key"].as_u64().unwrap(),
            parts: std::array::from_fn(|i| {
                let p = &v["parts"][i];
                Part {
                    x: p["x"].as_f64().unwrap(),
                    y: p["y"].as_f64().unwrap(),
                    angle: p["angle"].as_f64().unwrap(),
                }
            }),
            speed: v["speed"].as_f64().unwrap(),
            dwell: v["dwell"].as_f64().unwrap(),
            halt: v["halt"].as_u64().unwrap() as u32,
            front: v["front"].as_f64().unwrap(),
            halt_ahead: v["halt_ahead"].as_f64(),
            ring: v["ring"].as_u64(),
            spotted: v["spotted"].as_f64().unwrap(),
            for_player: v["for_player"].as_bool().unwrap(),
            blocker: v["blocker"].as_bool().unwrap(),
        })
        .collect()
}
pub(in crate::audio::tram) fn equal(a: &Value, b: &Value) {
    if let (Some(a), Some(b)) = (a.as_f64(), b.as_f64()) {
        assert!((a - b).abs() < 2e-12 * b.abs().max(1.), "{a} != {b}");
    } else if let (Some(a), Some(b)) = (a.as_object(), b.as_object()) {
        assert_eq!(a.len(), b.len());
        for (k, v) in b {
            equal(&a[k], v);
        }
    } else if let (Some(a), Some(b)) = (a.as_array(), b.as_array()) {
        assert_eq!(a.len(), b.len());
        for (a, b) in a.iter().zip(b) {
            equal(a, b);
        }
    } else {
        assert_eq!(a, b);
    }
}
struct Trace {
    base: u64,
    step: u64,
    reads: u64,
    seed: u64,
    order: Vec<Value>,
    ops: Vec<Value>,
}
impl Trace {
    fn random_value(&mut self) -> f64 {
        self.seed = self.seed * 16807 % 2147483647;
        self.seed as f64 / 2147483647.
    }
}
impl Effects for Trace {
    fn clock(&mut self) -> Result<u64, Error> {
        let at = self.base + self.reads * self.step;
        self.reads += 1;
        self.order.push(json!({"clock":at}));
        Ok(at)
    }
    fn random(&mut self) -> Result<f64, Error> {
        let value = self.random_value();
        self.order.push(json!({"random":value}));
        Ok(value)
    }
    fn emit(&mut self, op: Op) -> Result<(), Error> {
        let mut param = |slot, name, value, at, tau| {
            self.ops
                .push(json!({"slot":slot,"name":name,"value":value,"time":seconds(at),"tau":tau}))
        };
        match op{
            Op::Inert=>{},
            Op::Release{slot,at}=>param(slot,"out",0.,at,0.2),
            Op::Place{slot,at,gain,pan}=>{param(slot,"out",gain,at,0.1);param(slot,"pan",pan,at,0.1);},
            Op::Bed{slot,at,motor_rate,motor,roll_rate,roll,hum,squeal_rate,squeal}=>{for(name,value,tau)in[("motor_rate",motor_rate,0.06),("motor",motor,0.15),("roll_rate",roll_rate,0.06),("roll",roll,0.06),("hum",hum,0.3),("squeal_rate",squeal_rate,0.1),("squeal",squeal,0.2)]{param(slot,name,value,at,tau);}},
            Op::Play{slot,sample,at,gain,rate}=>self.ops.push(json!({"play":true,"slot":slot,"sample":match sample{Sample::Recording(n)=>n.tag(),Sample::Clack=>"clack"},"at":at,"gain":gain,"rate":rate})),
        }
        Ok(())
    }
}
#[test]
fn actual_source_controller_and_every_clock_random_read_order_match() {
    let f = fixture();
    for (case_i, case) in f["cases"].as_array().unwrap().iter().enumerate() {
        let mut model = Model::default();
        let mut trace = Trace {
            base: 0,
            step: 0,
            reads: 0,
            seed: 17,
            order: Vec::new(),
            ops: Vec::new(),
        };
        for _ in 0..6615 + 12 {
            trace.random_value();
        }
        for (step_i, step) in case["steps"].as_array().unwrap().iter().enumerate() {
            let input = &step["input"];
            trace.base = step["clock"]["base"].as_u64().unwrap();
            trace.step = step["clock"]["step"].as_u64().unwrap();
            trace.reads = 0;
            trace.order.clear();
            trace.ops.clear();
            let actors = actors(input);
            let frame = frame(input, &actors);
            if input["running"] != false && input["on"] != false {
                let selection = Selection::new(frame).unwrap();
                model.apply(frame, &selection, &mut trace).unwrap();
            }
            equal(&json!(trace.order), &step["order"]);
            equal(&json!(trace.ops), &step["ops"]);
            let voices:Vec<_>=model.voices.iter().map(|v|json!({"key":v.key,"last_speed":v.last_speed,"joint":v.joint,"bell_t":v.bell_t,"rung":v.rung,"dwelling":v.dwelling,"halt":v.halt,"arrived":v.arrived,"clip_t":v.clip_t})).collect();
            equal(&json!(voices), &step["voices"]);
            assert!(trace.ops.len() <= MAX_OPS + 32, "{case_i}/{step_i}");
        }
    }
}
#[test]
fn snapshots_require_complete_unique_finite_bounded_source_inputs() {
    let f = fixture();
    let input = &f["cases"][0]["steps"][0]["input"];
    let mut actors = actors(input);
    let base = frame(input, &actors);
    assert!(Selection::new(base).is_ok());
    let duplicated = vec![actors[0]; 2];
    assert!(matches!(
        Selection::new(Frame {
            sources: &duplicated,
            ..base
        }),
        Err(Error::DuplicateKey)
    ));
    let many = vec![actors[0]; MAX_ACTORS + 1];
    assert!(matches!(
        Selection::new(Frame {
            sources: &many,
            ..base
        }),
        Err(Error::TooMany)
    ));
    assert!(matches!(
        Selection::new(Frame {
            dt: f64::NAN,
            ..base
        }),
        Err(Error::Invalid)
    ));
    actors[0].parts[1].angle = f64::INFINITY;
    assert!(matches!(
        Selection::new(frame(input, &actors)),
        Err(Error::Invalid)
    ));
    actors[0].parts[1].angle = 0.;
    actors[0].ring = Some(9_007_199_254_740_992);
    assert!(matches!(
        Selection::new(frame(input, &actors)),
        Err(Error::Invalid)
    ));
}
