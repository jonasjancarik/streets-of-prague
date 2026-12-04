use serde_json::{Value, json};
use sop_core::{
    city_identity::CityIds,
    crowd::{self, Crowd, Environment, Limits, Wardrobe},
    driving::{
        Car, CourierColour,
        cycle::{bags, ejection},
    },
    network::{GraphBudget, GraphLimits, WalkGraph},
    two_wheel::Kind,
};
use std::cell::{Cell, RefCell};
struct Env {
    blocked: bool,
    cells: RefCell<Vec<[f64; 2]>>,
}
impl Environment for Env {
    fn cell(&self, x: f64, y: f64) -> Result<u8, crowd::Error> {
        self.cells.borrow_mut().push([x, y]);
        Ok(if self.blocked && y < 0. { 255 } else { 0 })
    }
    fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, crowd::Error> {
        Ok(false)
    }
    fn road(&self, _: f64, _: f64) -> Result<Option<bool>, crowd::Error> {
        Ok(None)
    }
    fn obstacles(
        &self,
        _: f64,
        _: f64,
        _: f64,
        _: &mut dyn FnMut(crowd::Obstruction),
    ) -> Result<(), crowd::Error> {
        Ok(())
    }
}
fn compare(a: &Value, b: &Value) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => assert!(
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-8,
            "{a}!={b}"
        ),
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(b) {
                compare(a, b)
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len());
            for (k, b) in b {
                compare(&a[k], b)
            }
        }
        _ => assert_eq!(a, b),
    }
}
fn fixture() -> Value {
    serde_json::from_slice(include_bytes!("../../../tests/fixtures/throw-rider.json")).unwrap()
}
fn car(d: &Value) -> Car {
    let mut c = Car::from_two_wheel(
        if d["kind"] == "bike" {
            Kind::Bike
        } else {
            Kind::Moto
        },
        4.,
        0.,
        0.4,
    )
    .unwrap();
    c.rider = Some(crowd::Look {
        hex: [0xd70f64, 0x23272e, 0xe3b99a, 0x2a1d15],
        sleeves: true,
    });
    c.rider_seed = d["seed"].as_u64();
    c.courier = (d["box"] == true).then_some(CourierColour::Pink.into());
    c
}
#[test]
fn exact_source_throw_rider_order_and_source_bag_lifetime() {
    let f = fixture();
    for case in f["cases"].as_array().unwrap() {
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 8).unwrap();
        let mut graph = WalkGraph::with_budget(budget.clone());
        let _batch = graph
            .add_batch(serde_json::from_value(f["edges"].clone()).unwrap())
            .unwrap();
        let mut crowd = Crowd::new(
            &graph,
            Limits {
                people: 8,
                ..Default::default()
            },
        )
        .unwrap();
        let mut bags = bags::Bags::new(&budget, 128).unwrap();
        let d = &case["definition"];
        let mut car = car(d);
        let env = Env {
            blocked: d["blocked"].as_bool().unwrap(),
            cells: RefCell::new(Vec::new()),
        };
        let draws = Cell::new(0);
        let mut r = || {
            let i = draws.get();
            draws.set(i + 1);
            case["random"][i].as_f64().unwrap()
        };
        let mut heights = Vec::new();
        let mut height = |x, y| {
            heights.push([x, y]);
            Ok(2. + 0.02 * x - 0.03 * y)
        };
        let mut owner = ejection::ThrowRider::default();
        let velocity = [d["v"][0].as_f64().unwrap(), d["v"][1].as_f64().unwrap()];
        let hurt = d["hurt"].as_u64().unwrap() as u8;
        let mut context = ejection::Context {
            graph: &graph,
            env: &env,
            ids: &ids,
            crowd: &mut crowd,
            bags: &mut bags,
            wardrobe: Wardrobe {
                cold: 0.2,
                warm: 0.4,
            },
            random: &mut r,
            ready: &mut |_| true,
            height: &mut height,
        };
        let e = owner
            .run(&mut car, velocity, hurt, &mut context)
            .unwrap()
            .unwrap();
        assert_eq!(context.crowd.people()[0].id(), e.person);
        assert!(owner.work() > 0 && owner.work() <= 100003);
        let p = context.crowd.people()[0].person();
        compare(
            &json!({"x":p.x,"y":p.y,"h":p.heading,"vx":p.vx,"vy":p.vy,"state":p.state,"t":p.time,"then":p.then,"hurt":p.hurt,"grave":p.grave,"seed":p.rider_seed,"look":{"shirt":format!("#{:06x}",p.appearance.look.hex[0]),"trousers":format!("#{:06x}",p.appearance.look.hex[1]),"skin":format!("#{:06x}",p.appearance.look.hex[2]),"hair":format!("#{:06x}",p.appearance.look.hex[3]),"sleeves":p.appearance.look.sleeves}}),
            &case["person"],
        );
        let output:Vec<_>=context.bags.list().iter().map(|b|json!({"x":b.x,"y":b.y,"colour":b.colour.as_str(),"age":b.age,"height":b.height,"h":b.heading})).collect();
        compare(&json!(output), &case["bags"]);
        compare(
            &json!({"tipped":car.two_wheel().unwrap().tipped,"rider":car.rider,"courier":car.courier}),
            &case["after"],
        );
        assert_eq!(draws.get(), case["random"].as_array().unwrap().len());
        let before = draws.get();
        assert_eq!(
            owner.run(&mut car, velocity, hurt, &mut context).unwrap(),
            None
        );
        assert_eq!(draws.get(), before);
        assert_eq!(context.crowd.people().len(), 1);
        assert_eq!(context.bags.list().len(), output.len());

        let expected: Vec<_> = case["cells"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| json!([v[1], v[2]]))
            .collect();
        compare(&json!(*env.cells.borrow()), &json!(expected));
        let expected: Vec<_> = case["heights"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| json!([v[1], v[2]]))
            .collect();
        compare(&json!(heights), &json!(expected));
        assert_eq!(ids.available(), 7);
        assert!(crowd.retire(e.person));
        assert_eq!(ids.available(), 8);
    }
    for case in f["life"].as_array().unwrap() {
        let budget = GraphBudget::new(GraphLimits::default());
        let before = budget.usage().bytes;
        let mut bags = bags::Bags::new(&budget, 1).unwrap();
        let mut calls = Vec::new();
        let mut height = |x, y| {
            calls.push([x, y]);
            Ok(2. + 0.02 * x - 0.03 * y)
        };
        bags.drop_at(
            [case["definition"]["x"].as_f64().unwrap(), 0.],
            CourierColour::Green,
            0.4,
            &mut height,
        )
        .unwrap();
        for frame in case["frames"].as_array().unwrap() {
            bags.update(frame["dt"].as_f64().unwrap(), [0., 0.], &mut height)
                .unwrap();
            let actual: Vec<_> = bags
                .list()
                .iter()
                .map(|b| json!({"x":b.x,"y":b.y,"age":b.age,"height":b.height}))
                .collect();
            compare(&json!(actual), &frame["bags"]);
        }

        compare(&json!(calls), &case["calls"]);
        drop(bags);
        assert_eq!(budget.usage().bytes, before);
    }
}
#[test]
fn capacity_preflight_and_unexpected_producer_failure_keep_owned_state() {
    let f = fixture();
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new(&budget, 8).unwrap();
    let mut graph = WalkGraph::with_budget(budget.clone());
    let _batch = graph
        .add_batch(serde_json::from_value(f["edges"].clone()).unwrap())
        .unwrap();
    let mut crowd = Crowd::new(
        &graph,
        Limits {
            people: 8,
            ..Default::default()
        },
    )
    .unwrap();
    let mut bags = bags::Bags::new(&budget, 1).unwrap();
    let env = Env {
        blocked: false,
        cells: RefCell::new(Vec::new()),
    };
    let mut car = car(&f["cases"][0]["definition"]);
    let mut r = || 0.5;
    let mut h = |_, _| Ok(0.);
    bags.drop_at([0., 0.], CourierColour::Pink, 0., &mut h)
        .unwrap();
    let before = serde_json::to_value(&car).unwrap();
    let mut owner = ejection::ThrowRider::default();
    let mut c = ejection::Context {
        graph: &graph,
        env: &env,
        ids: &ids,
        crowd: &mut crowd,
        bags: &mut bags,
        wardrobe: Wardrobe::default(),
        random: &mut r,
        ready: &mut |_| true,
        height: &mut h,
    };
    assert!(matches!(
        owner.run(&mut car, [8., 2.], 1, &mut c),
        Err(ejection::Error::Bag(bags::Error::Capacity))
    ));
    assert_eq!(owner.fault(), None);
    assert_eq!(serde_json::to_value(&car).unwrap(), before);
    assert!(env.cells.borrow().is_empty());

    let mut bags = bags::Bags::new(&budget, 1).unwrap();
    let mut h = |_, _| Err(bags::Error::Unready);
    let mut c = ejection::Context {
        graph: &graph,
        env: &env,
        ids: &ids,
        crowd: &mut crowd,
        bags: &mut bags,
        wardrobe: Wardrobe::default(),
        random: &mut r,
        ready: &mut |_| true,
        height: &mut h,
    };
    let err = owner.run(&mut car, [8., 2.], 1, &mut c).unwrap_err();
    assert_eq!(err, ejection::Error::Bag(bags::Error::Unready));
    assert_eq!(owner.fault(), Some(err));
    assert_eq!(c.crowd.people().len(), 1);
    assert!(car.rider.is_some() && car.courier.is_some());
    assert_eq!(ids.available(), 7);
    let calls = env.cells.borrow().len();
    assert_eq!(owner.run(&mut car, [8., 2.], 1, &mut c), Err(err));
    assert_eq!(env.cells.borrow().len(), calls);
    assert_eq!(c.crowd.people().len(), 1);
}
