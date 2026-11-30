use serde::Deserialize;
use sop_core::{
    play::Ground,
    support::{self, Support},
};
#[test]
fn exact_historical_surface_restore_does_not_query_or_replace_other_source_fields() {
    use support::{EdgeHint, Hint, Kind, Overboard};
    struct Trap;
    impl Ground for Trap {
        fn height(&self, _: f64, _: f64) -> f64 {
            panic!("historical gz must not be resampled")
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    let mut state = Support::default();
    state.hint = Some(Hint::Kind(Kind::Bridge));
    state.road_level = Some(2);
    state.edge = Some(EdgeHint {
        bridge: true,
        tunnel: false,
        level: Some(2),
    });
    state.overboard = Some(Overboard {
        level: 2,
        z: 8.,
        down: true,
    });
    assert!(state.restore_surface(3., 4., 2, 123.456789));
    assert_eq!(state.height, Some(123.456789));
    assert!(state.hint.is_some());
    assert_eq!(state.road_level, Some(2));
    assert!(state.edge.unwrap().bridge);
    assert!(state.overboard.unwrap().down);
    let before = serde_json::to_value(&state).unwrap();
    for (x, y, z) in [
        (f64::NAN, 4., 9.),
        (3., f64::INFINITY, 9.),
        (3., 4., f64::NEG_INFINITY),
    ] {
        assert!(!state.restore_surface(x, y, 2, z));
        assert_eq!(serde_json::to_value(&state).unwrap(), before);
    }
    // Source caller separately copies its cleared overboard value, then tracking
    // at the restored _tx/_ty keeps the exact historical level/gz.
    state.overboard = None;
    assert_eq!(state.track(&Trap, 3., 4.), 2);
    assert_eq!(state.height, Some(123.456789));
}
#[derive(Deserialize)]
struct Level {
    level: i32,
    r#box: [f64; 4],
    profile: Vec<(f64, Option<f64>)>,
}
#[derive(Deserialize)]
struct Event {
    x: f64,
    y: f64,
    set: Option<serde_json::Value>,
    revision: Option<u64>,
}
#[derive(Deserialize)]
struct State {
    event: Event,
    result: serde_json::Value,
    cell: u8,
}
#[derive(Deserialize)]
struct Trace {
    name: String,
    initial: serde_json::Value,
    states: Vec<State>,
}
#[derive(Deserialize)]
struct Query {
    x: f64,
    y: f64,
    z: f64,
    guess: Answer,
    below: Answer,
    landing: Answer,
    cells: Vec<(i32, u8)>,
}
#[derive(Deserialize)]
struct Answer {
    level: i32,
    h: f64,
    roof: Option<f64>,
}
#[derive(Deserialize)]
struct Golden {
    levels: Vec<Level>,
    water: [f64; 4],
    roof: [f64; 4],
    traces: Vec<Trace>,
    queries: Vec<Query>,
}
struct World<'a> {
    data: &'a Golden,
    revision: u64,
}
fn on(b: [f64; 4], x: f64, y: f64) -> bool {
    x >= b[0] && y >= b[1] && x < b[2] && y < b[3]
}
impl World<'_> {
    fn sample(l: &Level, x: f64) -> f64 {
        let mut i = 0;
        while i + 2 < l.profile.len() && x > l.profile[i + 1].0 {
            i += 1;
        }
        let (a, b) = (l.profile[i], l.profile[i + 1]);
        let (Some(ah), Some(bh)) = (a.1, b.1) else {
            return f64::NAN;
        };
        ah + (bh - ah) * ((x - a.0) / (b.0 - a.0)).clamp(0., 1.)
    }
}
impl Ground for World<'_> {
    fn rooftop_at(&self, x: f64, y: f64) -> f64 {
        self.level_height(x, y, support::ROOFTOP)
    }
    fn height(&self, _x: f64, y: f64) -> f64 {
        0.01 * y
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        on(self.data.water, x, y)
    }
    fn raw_level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        self.data
            .levels
            .iter()
            .find(|l| l.level == level && on(l.r#box, x, y))
            .map_or(f64::NAN, |l| Self::sample(l, x))
    }
    fn level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        if level == 0 {
            return self.height(x, y);
        }
        if level == support::ROOFTOP {
            return if on(self.data.roof, x, y) {
                12.
            } else {
                f64::NEG_INFINITY
            };
        }
        self.data
            .levels
            .iter()
            .find(|l| l.level == level && on(l.r#box, x, y))
            .map_or(f64::NAN, |l| {
                let h = Self::sample(l, x);
                if h.is_finite() { h } else { self.height(x, y) }
            })
    }
    fn each_level(&self, x: f64, y: f64, visit: &mut dyn FnMut(i32, f64)) {
        if self.has_levels(x, y) {
            for l in &self.data.levels {
                if on(l.r#box, x, y) {
                    visit(l.level, self.level_height(x, y, l.level));
                }
            }
        }
    }
    fn has_levels(&self, x: f64, y: f64) -> bool {
        x.abs() <= 100. && y.abs() <= 100.
    }
    fn revision(&self, _x: f64, _y: f64) -> u64 {
        self.revision
    }
    fn cell_at(&self, x: f64, y: f64, level: i32, z: f64) -> u8 {
        if !self.has_levels(x, y) {
            return 255;
        }
        if level == support::ROOFTOP {
            return if (self.level_height(x, y, level) - z).abs() <= 1.5 {
                0
            } else {
                255
            };
        }
        let g = self.base_cell(x, y);
        if level == 0 && g == 0 {
            return 0;
        }
        let mut open = false;
        self.each_level(x, y, &mut |_, h| open |= (h - z).abs() < 1.5);
        if open {
            0
        } else if level != 0 {
            if g == 0 && (self.height(x, y) - z).abs() < 1.5 {
                0
            } else {
                255
            }
        } else {
            g
        }
    }
}
#[test]
fn actor_support_matches_source_transitions_and_below_queries() {
    let data: Golden =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/support.json")).unwrap();
    let mut world = World {
        data: &data,
        revision: 1,
    };
    for t in &data.traces {
        let mut support: Support = serde_json::from_value(t.initial.clone()).unwrap();
        world.revision = 1;
        for (i, s) in t.states.iter().enumerate() {
            if let Some(set) = &s.event.set {
                let mut value = serde_json::to_value(&support).unwrap();
                for (k, v) in set.as_object().unwrap() {
                    value[k] = v.clone();
                }
                // Applying fields must preserve the private spatial cache.
                let new: Support = serde_json::from_value(value).unwrap();
                support.hint = new.hint;
                support.road_level = new.road_level;
                support.grounded = new.grounded;
                support.overboard = new.overboard;
                support.edge = new.edge;
            }
            if let Some(revision) = s.event.revision {
                world.revision = revision;
            }
            support.track(&world, s.event.x, s.event.y);
            let expected: Support = serde_json::from_value(s.result.clone()).unwrap();
            assert_eq!(support.level, expected.level, "{} {i}", t.name);
            assert!(
                (support.height.unwrap() - expected.height.unwrap()).abs() < 1e-10,
                "{} {i}",
                t.name
            );
            assert_eq!(support.hint, expected.hint, "{} {i}", t.name);
            assert_eq!(
                support.view(&world).solid(s.event.x, s.event.y),
                s.cell != 0,
                "{} {i} collision view",
                t.name
            );
        }
    }
    for q in &data.queries {
        let guess = support::guess(&world, q.x, q.y);
        assert_eq!(guess.0, q.guess.level);
        assert!((guess.1 - q.guess.h).abs() < 1e-10);
        let below = support::below(&world, q.x, q.y, q.z);
        let landing = support::landing(&world, q.x, q.y, q.z);
        assert_eq!(landing.level, q.landing.level);
        assert!((landing.height - q.landing.h).abs() < 1e-10);
        assert_eq!(below.level, q.below.level);
        assert!((below.height - q.below.h).abs() < 1e-10);
        if let Some(roof) = q.below.roof {
            assert_eq!(below.roof, roof);
        } else {
            assert!(below.roof.is_infinite());
        }
        for &(l, cell) in &q.cells {
            assert_eq!(world.cell_at(q.x, q.y, l, q.z), cell);
        }
    }
}
