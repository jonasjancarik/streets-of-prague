use sop_core::{
    driving::{Car, Controls},
    play::Ground,
};
struct Plane(f64);
impl Ground for Plane {
    fn height(&self, x: f64, _: f64) -> f64 {
        self.0 * x
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
#[test]
fn matches_reference_physical_handling() {
    let trace: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/physical.json")).unwrap();
    for case in trace["cases"].as_array().unwrap() {
        let mut car = Car::new(0., 0., 0.);
        let ground = Plane(case["slope"].as_f64().unwrap());
        let mut samples = case["samples"].as_array().unwrap().iter().peekable();
        for (i, input) in case["inputs"].as_array().unwrap().iter().enumerate() {
            let dt = input["dt"].as_f64().unwrap();
            let ctl: Controls = serde_json::from_value(input.clone()).unwrap();
            car.velocity(ctl, &ground, dt).unwrap();
            car.x += car.vx * dt;
            car.y += car.vy * dt;
            if samples
                .peek()
                .is_some_and(|s| s["frame"].as_u64() == Some(i as u64 + 1))
            {
                let expected = samples.next().unwrap()["state"].as_array().unwrap();
                let mut actual = vec![car.x, car.y, car.h, car.vx, car.vy, car.w];
                actual.extend(car.origin);
                actual.push(car.steer);
                actual.extend(car.travel);
                for (k, (a, b)) in actual.iter().zip(expected).enumerate() {
                    let b = b.as_f64().unwrap();
                    assert!(
                        (a - b).abs() < 1e-7,
                        "slope {} frame {} field {}: {} != {} (error {})",
                        ground.0,
                        i + 1,
                        k,
                        a,
                        b,
                        a - b
                    );
                }
            }
        }
    }
}
