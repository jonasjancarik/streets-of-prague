use sop_core::{play::Ground, support::Support};
struct Missing;
impl Ground for Missing {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
struct Known;
impl Ground for Known {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
    fn road_at(&self, x: f64, _: f64) -> Option<bool> {
        if x < 0. { None } else { Some(x < 1.) }
    }
}
#[test]
fn optional_road_survives_arc_and_actor_support_without_becoming_false() {
    assert_eq!(Missing.road_at(0., 0.), None);
    let world = std::sync::Arc::new(Known);
    let support = Support::default();
    let view = support.view(&world);
    assert_eq!(world.road_at(0., 0.), Some(true));
    assert_eq!(view.road_at(0., 0.), Some(true));
    assert_eq!(view.road_at(2., 0.), Some(false));
    assert_eq!(view.road_at(-1., 0.), None);
}
