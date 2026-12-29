//! A long city run can leave an isolated fallen sign several kilometres
//! behind all actors. A sleeping body is normally live and needs its floor.
//! Only the native streaming pass may explicitly disable such a post in
//! Rapier, retaining its two handles, shape, owner and exact resting pose.
//! A disabled post still occupies its paid slot and suppresses the upright
//! source. Restore through the same all-or-nothing support barrier as actors.

use super::{DT, Error, NATIVE_R2_PROP_CAPACITY, Prop, PropSource, Scene, actors, driver, pins};
use rapier3d_f64::prelude::{Collider, RigidBody};

pub(super) type Inactive = [bool; NATIVE_R2_PROP_CAPACITY];
type Bounds = [f64; 4]; // west, south, east, north
type Sweeps = [Bounds; NATIVE_R2_PROP_CAPACITY];
// Temporary only. Driver selection and world support reconciliation never overlap.
const _: () = assert!(
    3 * (size_of::<Sweeps>() + size_of::<Inactive>()) <= driver::CONTACT_MEMBERSHIP_SCRATCH_BYTES
);

// Warm a post well before the focus returns. This is only the outer guard.
// All current and incoming actors, including remote traffic and rail vehicles,
// also protect their own sweeps independently of the observer.
const STORE: f64 = 550.;
const RESTORE: f64 = 375.;
const ACTOR_MARGIN: f64 = 32.;
const ISOLATION: f64 = 3.;

fn overlaps([x, y, u, v]: Bounds, b: Bounds, pad: f64) -> bool {
    x <= b[2] + pad && y <= b[3] + pad && u >= b[0] - pad && v >= b[1] - pad
}

fn sweep(body: &RigidBody, collider: &Collider) -> Result<Bounds, Error> {
    let relative = collider.position_wrt_parent().ok_or(Error::Backend)?;
    let a = collider
        .shape()
        .compute_aabb(&(*body.position() * *relative));
    let radius = (a.maxs - a.mins).length() + relative.translation.length();
    let pad = 2. * DT * (body.linvel().length() + radius * body.angvel().length());
    let bounds = [
        a.mins.x - pad,
        -a.maxs.z - pad,
        a.maxs.x + pad,
        -a.mins.z + pad,
    ];
    if !bounds.into_iter().all(f64::is_finite) {
        return Err(Error::Backend);
    }
    Ok(bounds)
}

impl Prop {
    pub(super) fn detached_post(&self) -> bool {
        self.detached
            && matches!(
                self.source,
                PropSource::Sign(..) | PropSource::Pole(..) | PropSource::Lamp(..)
            )
    }
}

impl Scene {
    pub(super) fn post_suspended(&self, p: &Prop) -> bool {
        p.detached_post() && !self.backend.world.bodies[p.body.body].is_enabled()
    }

    /// Build a private proposal. No mutation if the union of footprints fails.
    pub(super) fn stream_posts(
        &self,
        [x, y]: [f64; 2],
        input: &actors::Inputs,
        primary: [Option<pins::Footprint>; 2],
    ) -> Result<Inactive, Error> {
        if !x.is_finite() || !y.is_finite() {
            return Err(Error::Invalid);
        }
        let world = &self.backend.world;
        let mut idle = [false; NATIVE_R2_PROP_CAPACITY];
        if !self.props.iter().any(Prop::detached_post) {
            return Ok(idle);
        }
        let mut footprints = [[0.; 4]; NATIVE_R2_PROP_CAPACITY];
        let count = self.props.len();
        let mut candidates = 0;
        for (i, prop) in self.props.iter().enumerate() {
            let b = &world.bodies[prop.body.body];
            let bounds = sweep(b, &world.colliders[prop.body.collider])?;
            footprints[i] = bounds;
            // The fixing receipt is consumed when damage is charged.
            // Its city actor ID remains as attribution after NPC impacts.
            // That ID alone carries no outstanding solver work.
            if !prop.detached_post() || !b.is_dynamic() || prop.pending_fixing.is_some() {
                continue;
            }
            // Rapier may clear the sleep flag when a disabled body's old
            // floor is removed. It cannot integrate that disabled body.
            if b.is_enabled()
                && (!b.is_sleeping()
                    || b.linvel().length_squared() != 0.
                    || b.angvel().length_squared() != 0.)
            {
                continue;
            }
            let reach = if b.is_enabled() { STORE } else { RESTORE };
            if !overlaps(bounds, [x, y, x, y], reach) {
                idle[i] = true;
                candidates += 1;
            }
        }
        if candidates == 0 {
            return Ok(idle);
        }

        // Never split a pile or freeze an object which might support another.
        // Include sleeping, fixed and already disabled props in this test.
        let footprints = &footprints[..count];
        for (i, a) in footprints.iter().enumerate() {
            if idle[i]
                && footprints
                    .iter()
                    .enumerate()
                    .any(|(j, b)| i != j && overlaps(*a, *b, ISOLATION))
            {
                idle[i] = false;
                candidates -= 1;
            }
        }
        if candidates == 0 {
            return Ok(idle);
        }

        let mut cover = |area| {
            for (i, bounds) in footprints.iter().enumerate() {
                if idle[i] && overlaps(*bounds, area, ACTOR_MARGIN) {
                    idle[i] = false;
                    candidates -= 1;
                }
            }
            candidates == 0
        };

        // Current physical owners, including sleeping car bodies, moving
        // trees and kinematics still in the process of handing off a lease.
        for (handle, body) in world.bodies.iter() {
            if !body.is_enabled()
                || body.is_fixed()
                || self.props.iter().any(|p| p.body.body == handle)
            {
                continue;
            }
            for ch in body.colliders() {
                if cover(sweep(body, &world.colliders[*ch])?) {
                    return Ok(idle);
                }
            }
        }
        // Incoming sweeps may have no body yet, e.g. a newly streamed tram.
        for f in primary
            .into_iter()
            .flatten()
            .chain(self.r2_walker_support)
            .chain(
                self.r2_ridden_footprints
                    .iter()
                    .map_while(Option::as_ref)
                    .map(|(_, f)| *f),
            )
            .chain(
                self.r2_rail_footprints
                    .iter()
                    .map_while(Option::as_ref)
                    .copied(),
            )
            .chain(self.r2.as_ref().and_then(|r| r.shore_pin()))
        {
            if cover(f.bounds) {
                return Ok(idle);
            }
        }
        for snapshot in input.iter() {
            let a = snapshot.query_aabb(world.integration_parameters.prediction_distance())?;
            if cover([a.mins.x, -a.maxs.z, a.maxs.x, -a.mins.z]) {
                break;
            }
        }
        Ok(idle)
    }

    /// Only after Pins accepts the complete replacement. An uninstalled
    /// demand still blocks the very next solve through Error::Support.
    pub(super) fn apply_post_residency(&mut self, inactive: &Inactive) {
        for (i, p) in self.props.iter().enumerate() {
            if p.detached_post()
                && inactive[i] == self.backend.world.bodies[p.body.body].is_enabled()
            {
                self.backend.source_changed();
                self.backend.world.bodies[p.body.body].set_enabled(!inactive[i]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Body, Limits, MapIndex, NATIVE_R2_SOURCE_CHUNKS, SceneMemoryProfile, TileId, bins,
    };
    use super::*;
    use rapier3d_f64::{math::Vector, prelude::ColliderBuilder};
    use std::sync::{Arc, Weak};

    fn city(required: usize) -> Scene {
        let map = serde_json::json!({
            "format":2, "area":"long-run", "built":"test",
            "size":[16000,250], "origin":[0,0], "tile":250, "cols":64, "rows":1,
            "tiles":(0..64).map(|i|[i,0,0]).collect::<Vec<_>>(), "terrain":{"n":2,"step":250}
        });
        let index = Arc::new(MapIndex::decode(&serde_json::to_vec(&map).unwrap()).unwrap());
        let bins = sop_world::models::furniture_bins::PreparedBins::prepare().unwrap();
        let assets = Arc::new(bins::Assets::prepare(Arc::new(bins)).unwrap());
        Scene::new_with_memory_profile(
            1,
            index,
            assets,
            Limits {
                chunks: required,
                props: NATIVE_R2_PROP_CAPACITY,
                ..Limits::default()
            },
            SceneMemoryProfile::NativeFullCityCache49,
        )
        .unwrap()
    }

    /// Physical fixture only. Source authentication remains in the ordinary
    /// lamp, pole and sign tests and is mandatory before a real scene step.
    fn fallen(s: &mut Scene, x: f64) -> Body {
        let body =
            s.backend
                .insert_prop([0.72, 0.12, 0.15], [x, 0.12, -125.], [0., 0., 0., 1.], 22.);
        s.backend.detach(body);
        s.backend.world.bodies[body.body].sleep();
        s.props.push(Prop {
            row: None,
            home: TileId((x / 250.) as i32, 0),
            digest: [1; 32],
            body,
            detached: true,
            heard_step: None,
            spills: 0,
            spill_level: None,
            pending_fixing: None,
            pending_fixing_by: None,
            source: PropSource::Sign(Weak::new(), None),
        });
        body
    }

    fn request(s: &mut Scene, x: f64) -> Result<(), Error> {
        s.prepare_r2_streamed_support(1, None, None, [x, 125.], &actors::Inputs::default())
    }

    #[test]
    fn sixty_two_fallen_posts_fit_on_a_long_run_and_pin_again_on_return() {
        let mut s = city(NATIVE_R2_SOURCE_CHUNKS);
        let x = |i| 125. + 250. * f64::from(i);
        for i in 0..62 {
            fallen(&mut s, x(i));
        }
        let first = s.props[0].body;
        let pose = s.backend.pose(first);
        assert!(matches!(s.prepare_pins(None, None), Err(Error::Limit)));
        assert!(s.props.iter().all(|p| !s.post_suspended(p)));
        assert!(matches!(request(&mut s, x(61)), Err(Error::Support(_))));
        assert_eq!(s.support_demands().count(), 3);
        assert_eq!(s.status().suspended_posts, 59);
        assert!(!s.pins.requires(TileId(0, 0)));
        assert!(s.pins.requires(TileId(61, 0)));
        // A subsequent retirement refresh cannot repin disabled handles.
        s.refresh_source_retirement_support(1).unwrap();
        assert_eq!(s.support_demands().count(), 3);
        assert_eq!(request(&mut s, x(0)), Err(Error::Support(TileId(0, 0))));
        assert!(s.pins.requires(TileId(0, 0)));
        assert_eq!(s.support_demands().count(), 2);
        assert_eq!(s.props[0].body.body, first.body);
        assert_eq!(s.props[0].body.collider, first.collider);
        assert_eq!(s.backend.pose(first), pose);
        assert_eq!(s.props.len(), 62);
    }

    #[test]
    fn paid_npc_impacts_release_their_floor_but_unpaid_fixings_stay_live() {
        let budget = sop_core::network::GraphBudget::new(sop_core::network::GraphLimits::default());
        let ids = sop_core::city_identity::CityIds::new(&budget, 1).unwrap();
        let lease = ids.allocate().unwrap();
        let mut s = city(NATIVE_R2_SOURCE_CHUNKS);
        for i in 0..62 {
            let x = 125. + 250. * f64::from(i);
            fallen(&mut s, x);
            // sign_posts::contact consumes pending_fixing without erasing
            // the identity of the vehicle that originally knocked it down.
            s.props[i as usize].pending_fixing_by = Some(lease.id());
        }
        let witness = super::super::backend::Contact {
            point: [125., 0., -125.],
            normal: [1., 0., 0.],
        };
        s.props[0].pending_fixing = Some((14., witness));
        let current = 125. + 250. * 61.;
        assert!(matches!(request(&mut s, current), Err(Error::Support(_))));
        assert!(!s.post_suspended(&s.props[0]));
        assert!(s.pins.requires(TileId(0, 0)));
        assert_eq!(s.status().suspended_posts, 58);
        s.props[0].pending_fixing = None;
        assert!(matches!(request(&mut s, current), Err(Error::Support(_))));
        assert!(s.post_suspended(&s.props[0]));
        assert_eq!(s.props[0].pending_fixing_by, Some(lease.id()));
        assert!(!s.pins.requires(TileId(0, 0)));
        assert_eq!(s.status().suspended_posts, 59);
    }

    #[test]
    fn refusing_a_wake_keeps_the_accepted_footprints_and_enabled_flags() {
        let mut s = city(1);
        let first = fallen(&mut s, 125.);
        let other = fallen(&mut s, 875.);
        assert_eq!(request(&mut s, 125.), Err(Error::Support(TileId(0, 0))));
        s.set_r2_walker_support(Some(([125., 125.], [0., 0.])))
            .unwrap();
        assert_eq!(request(&mut s, 875.), Err(Error::Limit));
        assert!(s.backend.world.bodies[first.body].is_enabled());
        assert!(!s.backend.world.bodies[other.body].is_enabled());
        assert!(s.pins.requires(TileId(0, 0)));
        assert_eq!(s.support_demands().count(), 1);
    }

    #[test]
    fn awake_bodies_piles_and_incoming_remote_actors_always_get_support() {
        let mut s = city(8);
        let moving = fallen(&mut s, 125.);
        s.backend.world.bodies[moving.body].set_linvel(Vector::X, true);
        fallen(&mut s, 375.);
        fallen(&mut s, 376.);
        fallen(&mut s, 625.);
        fallen(&mut s, 875.);
        fallen(&mut s, 1125.);
        s.set_r2_walker_support(Some(([625., 125.], [0., 0.])))
            .unwrap();
        let mut input = actors::Inputs::default();
        input
            .push_walking(actors::Snapshot {
                key: actors::Key::Walker,
                primitive: actors::Primitive::Capsule {
                    radius: 0.31,
                    half_segment: 0.55,
                    offset: 0.9,
                },
                matrix: glam::DMat4::from_translation(glam::DVec3::new(875., 0., -125.))
                    .to_cols_array_2d(),
                velocity: [0.; 3],
                angular_velocity: [0.; 3],
                mass: 0.,
            })
            .unwrap();
        assert!(matches!(
            s.prepare_r2_streamed_support(1, None, None, [3000., 125.], &input),
            Err(Error::Support(_))
        ));
        for i in 0..4 {
            assert!(s.pins.requires(TileId(i, 0)));
        }
        assert!(!s.pins.requires(TileId(4, 0)));
        assert_eq!(s.status().suspended_posts, 1);
        assert_eq!(
            s.prepare_r2_streamed_support(2, None, None, [1125., 125.], &input),
            Err(Error::Epoch)
        );
        assert_eq!(s.status().suspended_posts, 1);
    }

    #[test]
    fn rapier_freezes_exact_pose_then_hits_the_same_collider_after_reentry() {
        let mut s = city(4);
        let post = fallen(&mut s, 125.);
        let pose = s.backend.pose(post);
        let order = s.backend.world.bodies[post.body].user_data;
        let floor = || {
            ColliderBuilder::cuboid(5., 0.5, 5.)
                .translation(Vector::new(125., -0.5, -125.))
                .build()
        };
        let ground = s.backend.insert_static(floor());
        s.backend.step();
        s.backend.world.bodies[post.body].sleep();
        let settled = s.backend.pose(post);
        request(&mut s, 1200.).unwrap();
        s.backend.step();
        assert!(!s.backend.world.colliders[post.collider].is_enabled());
        s.backend.remove_static(ground);
        for _ in 0..60 {
            s.backend.step();
        }
        assert_eq!(s.backend.pose(post), settled);
        assert_eq!(s.backend.world.bodies[post.body].user_data, order);
        // Hysteresis keeps the disabled body out of the solver at 400 m.
        request(&mut s, 525.).unwrap();
        assert!(s.post_suspended(&s.props[0]));
        assert_eq!(request(&mut s, 495.), Err(Error::Support(TileId(0, 0))));
        assert_eq!(s.backend.pose(post), settled);
        s.backend.insert_static(floor());
        let ball = s
            .backend
            .world
            .insert(
                rapier3d_f64::prelude::RigidBodyBuilder::dynamic()
                    .translation(Vector::new(125., 2., -125.)),
                ColliderBuilder::ball(0.20).mass(10.),
            )
            .1;
        let mut hit = false;
        for _ in 0..80 {
            s.backend.step();
            hit |= s.backend.world.contact_pairs_with(post.collider).any(|p| {
                (p.collider1 == ball || p.collider2 == ball) && p.has_any_active_contact()
            });
        }
        assert!(hit);
        assert!(s.backend.world.colliders[post.collider].is_enabled());
        assert!((s.backend.pose(post).0[1] - pose.0[1]).abs() < 0.03);
    }
}
