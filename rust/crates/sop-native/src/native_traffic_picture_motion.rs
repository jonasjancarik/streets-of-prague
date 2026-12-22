//! Interpolate only the already-selected road bodies. The controller, light
//! membership, near/far selection and wheel readbacks keep their accepted poses.
use crate::{
    native_presentation_motion::Sample,
    native_traffic::{NativeTraffic, Pose},
};
use glam::DVec3;
use sop_core::{
    city_identity::CityActorId,
    network::{GraphBudget, GraphMemory},
    presentation::Transform,
    vehicle::FourWheelClass,
};
use std::{mem::size_of, sync::Arc};

type Model = [[f32; 4]; 4];
type Example = (u64, [f64; 2], [f64; 2]);

#[derive(Clone, Copy, PartialEq)]
enum Source {
    Route,
    Physical,
    Rapier(u64, u64),
}

impl Source {
    fn of(p: &Pose) -> Self {
        let Some(w) = &p.wheel_picture else {
            return Self::Route;
        };
        if let Some(m) = &w.external {
            Self::Rapier(m.owner, m.sequence)
        } else if w.physical {
            Self::Physical
        } else {
            Self::Route
        }
    }

    fn follows(self, old: Self) -> bool {
        match (self, old) {
            (Self::Rapier(a, next), Self::Rapier(b, last)) => {
                a == b && last.checked_add(1) == Some(next)
            }
            _ => self == old,
        }
    }
}

#[derive(Clone, Copy)]
struct Track {
    id: CityActorId,
    class: FourWheelClass,
    level: Option<i32>,
    source: Source,
    tick: u64,
    current: Transform,
    previous: Option<Transform>,
}

impl Track {
    fn record(row: &mut Option<Self>, p: &Pose, tick: u64) -> Option<Transform> {
        let source = Source::of(p);
        let mut previous = None;
        if let Some(old) = row
            && old.id == p.id
            && old.class == p.class
            && old.level == p.level
        {
            if old.current.origin == p.transform.origin && old.current.axes == p.transform.axes {
                // A redraw or capture must never promote an interpolated pose.
                // At rest advance just the stamp and discard any prior motion.
                if old.tick != tick || old.source != source {
                    old.tick = tick;
                    old.source = source;
                    old.previous = None;
                }
                return old.previous;
            }
            if old.tick.checked_add(1) == Some(tick)
                && source.follows(old.source)
                && continuous(old.current, p.transform)
            {
                previous = Some(old.current);
            }
        }
        *row = Some(Self {
            id: p.id,
            class: p.class,
            level: p.level,
            source,
            tick,
            current: p.transform,
            previous,
        });
        previous
    }
}

fn continuous(a: Transform, b: Transform) -> bool {
    // Reject placement jumps, large changes of road height and abrupt flips.
    let delta = DVec3::from_array(a.origin) - DVec3::from_array(b.origin);
    delta.length_squared() <= 4.
        && delta.z.abs() <= 1.
        && a.axes.into_iter().zip(b.axes).all(|(x, y)| {
            DVec3::from_array(x).dot(DVec3::from_array(y)) >= std::f64::consts::FRAC_1_SQRT_2
        })
}

fn between(a: Transform, b: Transform, alpha: f64) -> Transform {
    if alpha == 0. {
        return a;
    }
    if alpha == 1. {
        return b;
    }
    let mix = |x, y| DVec3::from_array(x).lerp(DVec3::from_array(y), alpha);
    let mut result = b;
    result.origin = mix(a.origin, b.origin).to_array();
    if a.axes != b.axes {
        // Blend directions across heading wrap, then restore a rigid, right-
        // handed body frame for the driver, doors, wheels and shadow passes.
        let Some(fwd) = mix(a.axes[0], b.axes[0]).try_normalize() else {
            return b;
        };
        let Some(left) = mix(a.axes[2], b.axes[2]).cross(fwd).try_normalize() else {
            return b;
        };
        result.axes = [fwd, left, fwd.cross(left)].map(|v| v.to_array());
    }
    result
}

struct Bank {
    owner: Arc<()>,
    budget: GraphBudget,
    rows: Vec<Option<Track>>,
    _memory: GraphMemory,
}

impl Bank {
    fn new(owner: &Arc<()>, budget: &GraphBudget) -> Option<Self> {
        let count = crate::native_traffic::Limits::default().agents;
        let bytes = size_of::<History>() + count * size_of::<Option<Track>>();
        let memory = budget.reserve_memory(bytes).ok()?;
        let mut rows = Vec::new();
        rows.try_reserve_exact(count).ok()?;
        if rows.capacity() != count {
            return None;
        }
        rows.resize(count, None);
        Some(Self {
            owner: owner.clone(),
            budget: budget.clone(),
            rows,
            _memory: memory,
        })
    }
}

#[derive(Default)]
pub(super) struct History {
    bank: Option<Bank>,
    sample: Option<Sample>,
    excluded: [Option<CityActorId>; 3],
    eye: [f64; 2],
    reach2: f64,
    example: Option<Example>,
}

impl History {
    fn begin_view(
        &mut self,
        sample: Option<Sample>,
        owner: &Arc<()>,
        budget: &GraphBudget,
        eye: [f64; 2],
        reach: f64,
    ) {
        // A body already drawn at the accepted endpoint must not jump
        // back along its path when the camera crosses the motion radius
        // on a later redraw of this same step. Keep visibility live.
        let repeat = self.bank.as_ref().is_some_and(|b| {
            Arc::ptr_eq(&b.owner, owner) && b.budget.same_owner(budget)
        }) && self.sample.zip(sample).is_some_and(|(a, b)| {
            a.tick == b.tick && a.epoch == b.epoch && a.generation == b.generation
        });
        self.begin(sample, owner, budget);
        if !repeat {
            self.eye = eye;
            self.reach2 = reach * reach;
        }
    }

    fn begin(&mut self, sample: Option<Sample>, owner: &Arc<()>, budget: &GraphBudget) {
        self.example = None;
        if self
            .bank
            .as_ref()
            .is_some_and(|b| !Arc::ptr_eq(&b.owner, owner) || !b.budget.same_owner(budget))
        {
            self.bank = None;
        }
        let last = self.sample.take();
        let Some(s) = sample.filter(|s| (0.0..=1.0).contains(&s.alpha)) else {
            if last.is_some()
                && let Some(b) = &mut self.bank
            {
                b.rows.fill(None);
            }
            return;
        };
        if self.bank.is_none() {
            self.bank = Bank::new(owner, budget);
        }
        let Some(b) = &mut self.bank else { return };
        if last.is_some_and(|l| {
            l.generation != s.generation
                || l.epoch != s.epoch
                || !(l.tick == s.tick || l.tick.checked_add(1) == Some(s.tick))
        }) {
            b.rows.fill(None);
        }
        self.sample = Some(s);
    }

    // Use the very same endpoints for the already painted body at night.
    // A lamp-only query must never create or advance an interpolation track.
    pub(super) fn picture(&self, p: &Pose, traffic: &NativeTraffic) -> Option<Transform> {
        let sample = self.sample?;
        let slot = traffic.picture_motion_slot(p.id)?;
        let r = self.bank.as_ref()?.rows.get(slot)?.as_ref()?;
        if sample.tick != r.tick
            || r.id != p.id
            || r.class != p.class
            || r.level != p.level
            || r.source != Source::of(p)
            || r.current.origin != p.transform.origin
            || r.current.axes != p.transform.axes
            || !self.eligible(p)
        {
            return None;
        }
        Some(between(r.previous?, r.current, sample.alpha))
    }

    fn eligible(&self, p: &Pose) -> bool {
        !p.loose
            && !p.seated_after_crash
            && p.paint[3] == 1.
            && !self.excluded.contains(&Some(p.id))
            && (p.x - self.eye[0]).powi(2) + (p.y - self.eye[1]).powi(2) <= self.reach2
    }

    pub(super) fn model(&mut self, p: &Pose, traffic: Option<&NativeTraffic>) -> Model {
        if self.sample.is_none() || !self.eligible(p) {
            return p.transform.render_matrix();
        }
        let Some(slot) = traffic.and_then(|t| t.picture_motion_slot(p.id)) else {
            return p.transform.render_matrix();
        };
        self.selected(p, slot)
    }

    fn selected(&mut self, p: &Pose, slot: usize) -> Model {
        let Some(sample) = self.sample else {
            return p.transform.render_matrix();
        };
        let Some(row) = self.bank.as_mut().and_then(|b| b.rows.get_mut(slot)) else {
            return p.transform.render_matrix();
        };
        let Some(a) = Track::record(row, p, sample.tick) else {
            return p.transform.render_matrix();
        };
        let model = between(a, p.transform, sample.alpha).render_matrix();
        if self.example.is_none_or(|(id, _, _)| p.id.encoded() < id)
            && a.origin[..2] != p.transform.origin[..2]
        {
            self.example = Some((
                p.id.encoded(),
                [p.transform.origin[0], p.transform.origin[1]],
                [f64::from(model[3][0]), -f64::from(model[3][2])],
            ));
        }
        model
    }

    pub(super) fn example(&self) -> Option<Example> {
        self.example
    }
}

impl crate::App {
    pub(super) fn prepare_traffic_picture_motion(&mut self) {
        let (Some(t), Some(stream), Some(camera)) =
            (&self.city_traffic, &self.streaming, self.camera)
        else {
            self.traffic_picture_motion = History::default();
            return;
        };
        let sample = self.motion_sample.filter(|s| s.epoch == self.scene_epoch);
        let reach = self.model_quality().car_reach * 1.15;
        #[cfg(feature = "rapier-physics")]
        let taxi = self.taxi.booked_id();
        #[cfg(not(feature = "rapier-physics"))]
        let taxi = self.taxi.agent(t).map(|a| a.vehicle().id());
        let h = &mut self.traffic_picture_motion;
        h.begin_view(
            sample,
            t.police_owner(),
            stream.navigation.drive.budget(),
            [camera.eye[0], -camera.eye[2]],
            reach,
        );
        h.excluded = [
            self.player_vehicle.city_id(),
            taxi,
            self.traffic_take.pending.as_ref().map(|p| p.id),
        ];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{city_identity::CityIds, network::GraphLimits};

    fn sample(tick: u64, alpha: f64) -> Sample {
        Sample {
            epoch: 1,
            generation: 1,
            tick,
            alpha,
        }
    }

    fn car(id: CityActorId, x: f64, h: f64) -> Pose {
        let (s, c) = h.sin_cos();
        Pose {
            id,
            class: FourWheelClass::Sedan,
            x,
            y: 7.,
            h,
            height: 5.,
            level: Some(0),
            paint: [1.; 4],
            vx: 10.,
            vy: 0.,
            angular_velocity: 0.,
            braking: false,
            loose: false,
            seated_after_crash: false,
            broken: 0,
            wheel_picture: None,
            transform: Transform {
                origin: [x, 7., 5.],
                axes: [[c, s, 0.], [-s, c, 0.], [0., 0., 1.]],
            },
        }
    }

    #[test]
    fn redraw_resamples_accepted_endpoints_and_reports_the_actual_lowest_id_matrix() {
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 2).unwrap();
        let first = ids.allocate().unwrap();
        let second = ids.allocate().unwrap();
        let a = car(first.id(), 10., 179_f64.to_radians());
        let b = car(first.id(), 11., -179_f64.to_radians());
        let mut h = History::default();
        let owner = Arc::new(());
        h.begin(Some(sample(5, 0.9)), &owner, &budget);
        assert_eq!(h.selected(&a, 0), a.transform.render_matrix());
        h.selected(&car(second.id(), 20., 0.), 1);
        assert_eq!(h.example(), None);
        for alpha in [0., 0.25, 0.5, 0.75, 1.] {
            h.begin(Some(sample(6, alpha)), &owner, &budget);
            h.selected(&car(second.id(), 21., 0.), 1);
            let m = h.selected(&b, 0);
            assert_eq!(m, h.selected(&b, 0));
            assert_eq!(
                h.example(),
                Some((first.id().encoded(), [11., 7.], [10. + alpha, 7.]))
            );
            assert!(m[0][0] < -0.999);
            assert!((glam::Mat4::from_cols_array_2d(&m).determinant() - 1.).abs() < 1e-5);
            if alpha == 0. {
                assert_eq!(m, a.transform.render_matrix());
            }
            if alpha == 1. {
                assert_eq!(m, b.transform.render_matrix());
            }
        }
        h.begin(Some(sample(7, 0.25)), &owner, &budget);
        assert_eq!(h.selected(&car(first.id(), 12., b.h), 0)[3][0], 11.25);
        let replacement = car(first.id(), 11.75, b.h);
        assert_eq!(
            h.selected(&replacement, 0),
            replacement.transform.render_matrix()
        );
        h.begin(Some(sample(8, 0.25)), &owner, &budget);
        assert_eq!(h.selected(&b, 0)[3][0], 11.5625);
        h.begin(Some(sample(9, 0.25)), &owner, &budget);
        assert_eq!(h.selected(&b, 0), b.transform.render_matrix());
        assert!(h.example().is_none());
    }

    #[test]
    fn motion_range_does_not_change_between_draws_of_the_same_step() {
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 1).unwrap();
        let lease = ids.allocate().unwrap();
        let mut h = History::default();
        let owner = Arc::new(());
        let a = car(lease.id(), 10., 0.);
        let b = car(lease.id(), 11., 0.);
        h.begin_view(Some(sample(5, 0.9)), &owner, &budget, [0., 7.], 10.5);
        assert!(h.eligible(&a));
        h.selected(&a, 0);
        h.begin_view(Some(sample(6, 0.1)), &owner, &budget, [0., 7.], 10.5);
        assert!(!h.eligible(&b));
        h.begin_view(Some(sample(6, 0.6)), &owner, &budget, [1., 7.], 10.5);
        assert!(!h.eligible(&b));
        h.begin_view(Some(sample(7, 0.1)), &owner, &budget, [1., 7.], 10.5);
        assert!(h.eligible(&b));
        assert_eq!(h.selected(&b, 0), b.transform.render_matrix());
        h.begin_view(Some(sample(7, 0.3)), &owner, &budget, [0., 7.], 10.5);
        assert!(h.eligible(&b));
    }

    #[test]
    fn identity_gaps_floor_changes_and_body_discontinuities_snap() {
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 1).unwrap();
        let old = ids.allocate().unwrap();
        let a = car(old.id(), 0., 0.);
        let mut row = None;
        Track::record(&mut row, &a, 1);
        let b = car(a.id, 0.1, 0.);
        let mut skipped = row;
        assert!(Track::record(&mut skipped, &b, 3).is_none());
        for invalid in [
            Pose {
                class: FourWheelClass::Van,
                ..b
            },
            Pose {
                level: Some(1),
                ..b
            },
            car(a.id, 6., 0.),
            car(a.id, 0.1, std::f64::consts::PI),
        ] {
            let mut copy = row;
            assert!(Track::record(&mut copy, &invalid, 2).is_none());
        }
        drop(old);
        let new = ids.allocate().unwrap();
        assert_eq!(new.id().slot(), a.id.slot());
        assert_ne!(new.id(), a.id);
        assert!(Track::record(&mut row, &car(new.id(), 0.2, 0.), 2).is_none());
        assert!(Source::Rapier(2, 7).follows(Source::Rapier(2, 6)));
        assert!(!Source::Rapier(2, 7).follows(Source::Rapier(1, 6)));
        assert!(!Source::Rapier(2, 7).follows(Source::Rapier(2, 5)));
        assert!(!Source::Rapier(2, 7).follows(Source::Route));
    }

    #[test]
    fn reset_hold_or_population_replacement_never_blends_preceding_motion() {
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 1).unwrap();
        let lease = ids.allocate().unwrap();
        let owner = Arc::new(());
        let replacement = Arc::new(());
        for (next, roster) in [
            (
                Some(Sample {
                    generation: 2,
                    ..sample(6, 0.5)
                }),
                &owner,
            ),
            (
                Some(Sample {
                    epoch: 2,
                    ..sample(6, 0.5)
                }),
                &owner,
            ),
            (Some(sample(6, 0.5)), &replacement),
            (Some(sample(8, 0.5)), &owner),
            (Some(sample(4, 0.5)), &owner),
            (Some(sample(6, f64::NAN)), &owner),
            (None, &owner),
        ] {
            let mut h = History::default();
            h.begin(Some(sample(5, 0.5)), &owner, &budget);
            h.selected(&car(lease.id(), 1., 0.), 0);
            h.begin(next, roster, &budget);
            assert_eq!(h.selected(&car(lease.id(), 2., 0.), 0)[3][0], 2.);
            assert_eq!(h.example(), None);
            if next.is_none() {
                h.begin(Some(sample(6, 0.5)), &owner, &budget);
                assert_eq!(h.selected(&car(lease.id(), 2., 0.), 0)[3][0], 2.);
            }
        }
    }

    #[test]
    fn charge_is_bounded_reused_and_refusal_leaves_raw_motion() {
        let owner = Arc::new(());
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 1).unwrap();
        let lease = ids.allocate().unwrap();
        let baseline = budget.usage().bytes;
        let mut h = History::default();
        h.begin(Some(sample(1, 0.5)), &owner, &budget);
        let b = h.bank.as_ref().unwrap();
        let ptr = b.rows.as_ptr();
        assert_eq!(budget.usage().bytes - baseline, b._memory.bytes());
        assert_eq!(b.rows.len(), 1024);
        h.begin(Some(sample(2, 0.5)), &owner, &budget);
        assert_eq!(h.bank.as_ref().unwrap().rows.as_ptr(), ptr);
        let poor = GraphBudget::new(GraphLimits {
            bytes: 1,
            ..GraphLimits::default()
        });
        h.begin(Some(sample(3, 0.5)), &owner, &poor);
        assert_eq!(budget.usage().bytes, baseline);
        assert_eq!(poor.usage().bytes, 0);
        let p = car(lease.id(), 1., 0.);
        assert_eq!(h.selected(&p, 0), p.transform.render_matrix());
    }
}
