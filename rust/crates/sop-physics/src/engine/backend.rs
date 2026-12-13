//! Private Rapier plumbing. Gameplay IDs, source admission and support leases
//! belong to Scene; no renderer, clock, source save or second movement solver.
use rapier3d_f64::{
    math::{Pose, Rotation, Vector},
    prelude::*,
};

pub(super) const DT: f64 = 1. / 60.;
/// Pinned Rapier0.36.1 contact_clustering.rs admits255 actual points per
/// merged solver manifold. A solver contact ID names one of those points,
/// not one of32 bits. No allocation or retained Scene capacity is added.
#[derive(Default)]
pub(super) struct SolverPoints([u64; 4]);
impl SolverPoints {
    pub fn insert(&mut self,index:usize,points:usize)->Result<bool,super::Error>{
        if points>255||index>=points{return Err(super::Error::Backend);}
        let word=&mut self.0[index/64];let bit=1u64<<(index%64);
        let fresh=*word&bit==0;*word|=bit;Ok(fresh)
    }
}
#[derive(Clone, Copy)]
pub(super) struct Body {
    pub body: RigidBodyHandle,
    pub collider: ColliderHandle,
}
pub(super) struct Backend {
    pub(super) world: PhysicsWorld,
    pub(super) bicycle_shape: Option<SharedShape>,
    pub(super) source_revision:u64,
    solve_timing: bool,
    solve_count: u64,
    solve_ms: f64,
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Contact {
    pub point: [f64; 3],
    /// Points from the first requested collider toward the second.
    pub normal: [f64; 3],
}
impl Backend {
    pub fn new() -> Self {
        let mut world = PhysicsWorld::new();
        world.integration_parameters.dt = DT;
        Self { world,bicycle_shape:None,source_revision:0,solve_timing:false,solve_count:0,solve_ms:0. }
    }
    pub(super) fn set_solve_timing(&mut self,enabled:bool){self.solve_timing=enabled;}
    pub(super) fn solve_timing(&self)->(bool,u64,f64){(self.solve_timing,self.solve_count,self.solve_ms)}
    pub(super) fn source_changed(&mut self){self.source_revision=self.source_revision.checked_add(1).expect("Scene geometry revision exhausted");}
    pub fn insert_static(&mut self, collider: Collider) -> ColliderHandle {
        self.source_changed();
        self.world.insert_collider(collider, None)
    }
    pub fn remove_static(&mut self, collider: ColliderHandle) {
        self.source_changed();
        self.world.remove_collider(collider);
    }
    pub fn insert_bin(&mut self, half: [f64; 3], centre: [f64; 3], rotation: [f64; 4]) -> Body {
        self.insert_prop(half, centre, rotation, super::bins::MASS)
    }
    pub fn insert_prop(&mut self, half: [f64; 3], centre: [f64; 3], rotation: [f64; 4], mass:f64) -> Body {
        self.source_changed();
        let (body, collider) = self.world.insert(
            RigidBodyBuilder::fixed().pose(pose(centre, rotation)),
            ColliderBuilder::cuboid(half[0], half[1], half[2])
                .mass(mass)
                .friction(0.7)
                .restitution(0.25)
                .active_collision_types(
                    ActiveCollisionTypes::default() | ActiveCollisionTypes::KINEMATIC_FIXED,
                ),
        );
        Body { body, collider }
    }
    pub fn insert_hatch_proxy(&mut self, half: [f64; 3]) -> Body {
        let (body, collider) = self.world.insert(
            RigidBodyBuilder::kinematic_position_based().enabled(false),
            ColliderBuilder::cuboid(half[0], half[1], half[2]).active_collision_types(
                ActiveCollisionTypes::default() | ActiveCollisionTypes::KINEMATIC_FIXED,
            ),
        );
        Body { body, collider }
    }
    pub fn proxy(&mut self, proxy: Body, from: ([f64; 3], [f64; 4]), to: ([f64; 3], [f64; 4])) {
        let body = &mut self.world.bodies[proxy.body];
        body.set_enabled(true);
        body.set_position(pose(from.0, from.1), true);
        body.set_next_kinematic_position(pose(to.0, to.1));
    }
    pub fn disable_proxy(&mut self, proxy: Body) {
        self.world.bodies[proxy.body].set_enabled(false);
    }
    /// Game-rule preflight only. Never run CollisionPipeline against the live
    /// PhysicsWorld here: it consumes modified-body/type/enable flags without
    /// registering those bodies in PhysicsPipeline's active islands.
    pub fn standing_contact(&self, first: Body, second: Body) -> Result<Option<Contact>, ()> {
        let a = &self.world.colliders[first.collider];
        let b = &self.world.colliders[second.collider];
        // Compose actual current body and collider-local transforms. The
        // cached collider world pose may predate the just-set proxy snapshot.
        let at = *self.world.bodies[first.body].position() * *a.position_wrt_parent().ok_or(())?;
        let bt = *self.world.bodies[second.body].position() * *b.position_wrt_parent().ok_or(())?;
        rapier3d_f64::parry::query::contact(&at, a.shape(), &bt, b.shape(), 0.)
            .map(|c| {
                c.filter(|c| c.dist <= 0.).map(|c| Contact {
                    point: c.point1.to_array(),
                    normal: c.normal1.to_array(),
                })
            })
            .map_err(|_| ())
    }
    pub fn contact(&self, first: Body, second: Body) -> Option<Contact> {
        let pair = self
            .world
            .narrow_phase
            .contact_pair(first.collider, second.collider)?;
        let (manifold, point) = pair.find_deepest_contact()?;
        if point.dist > 0. {
            return None;
        }
        let normal = manifold.data.normal
            * if pair.collider1 == first.collider {
                1.
            } else {
                -1.
            };
        let point = self.world.colliders[pair.collider1]
            .position()
            .transform_point(point.local_p1);
        Some(Contact {
            point: point.to_array(),
            normal: normal.to_array(),
        })
    }
    pub fn detach(&mut self, prop: Body) {
        self.source_changed();
        self.world.bodies[prop.body].set_body_type(RigidBodyType::Dynamic, true);
    }
    pub fn step(&mut self) {
        self.step_with_sources(&[]);
    }
    pub(super) fn step_with_sources(&mut self,chunks:&[super::Chunk]) {
        self.source_changed();
        let started=self.solve_timing.then(std::time::Instant::now);
        self.world.step_with_events(&super::bridge_opening::Hooks{chunks},&());
        if let Some(started)=started {
            self.solve_ms+=started.elapsed().as_secs_f64()*1000.;
            self.solve_count=self.solve_count.saturating_add(1);
        }
    }
    pub fn pose(&self, prop: Body) -> ([f64; 3], [f64; 4]) {
        let body = &self.world.bodies[prop.body];
        (body.translation().to_array(), body.rotation().to_array())
    }
    pub fn velocity(&self, prop: Body) -> [f64; 3] {
        self.world.bodies[prop.body].linvel().to_array()
    }
    pub fn angular_velocity(&self, prop: Body) -> [f64; 3] {
        self.world.bodies[prop.body].angvel().to_array()
    }
    pub fn sleeping(&self, prop: Body) -> bool {
        self.world.bodies[prop.body].is_sleeping()
    }
    pub fn remove(&mut self, prop: Body) {
        if self.world.bodies[prop.body].is_fixed(){self.source_changed();}
        self.world.remove_body(prop.body);
    }
    pub fn finite(&self) -> bool {
        self.world.bodies.iter().all(|(_, b)| {
            b.translation().is_finite()
                && b.rotation().is_finite()
                && b.linvel().is_finite()
                && b.angvel().is_finite()
        })
    }
    #[cfg(test)]
    fn sleep(&mut self, prop: Body) {
        self.world.bodies[prop.body].sleep();
    }
}
fn pose(position: [f64; 3], rotation: [f64; 4]) -> Pose {
    Pose::from_parts(Vector::from_array(position), Rotation::from_array(rotation))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn floor(world: &mut Backend) -> ColliderHandle {
        // Explicit primitive fixture, not a Prague-source receipt.
        world.insert_static(
            ColliderBuilder::trimesh(
                vec![
                    Vector::new(-20., 0., -20.),
                    Vector::new(-20., 0., 20.),
                    Vector::new(20., 0., -20.),
                    Vector::new(20., 0., 20.),
                ],
                vec![[0, 1, 2], [2, 1, 3]],
            )
            .unwrap()
            .build(),
        )
    }
    #[test]
    fn rapier_owns_fall_and_sleep_without_render_or_game_clock() {
        let mut world = Backend::new();
        let support = floor(&mut world);
        let body = world.insert_bin([0.3, 0.5, 0.3], [0., 3., 0.], [0., 0., 0., 1.]);
        world.detach(body);
        for _ in 0..600 {
            world.step();
        }
        assert!(world.finite());
        let (point, _) = world.pose(body);
        assert!(point[1] > 0.45 && point[1] < 0.55);
        assert!(world.sleeping(body));
        let held = world.pose(body);
        // A paused host does not call step; GPU lifetime has no API here.
        assert_eq!(held, world.pose(body));
        world.remove(body);
        world.remove_static(support);
    }
    #[test]
    fn legacy_proxy_does_not_acquire_dynamic_motion_authority() {
        let mut world = Backend::new();
        floor(&mut world);
        let proxy = world.insert_hatch_proxy([1., 0.5, 0.5]);
        let prop = world.insert_bin([0.3, 0.5, 0.3], [0., 0.5, 0.], [0., 0., 0., 1.]);
        world.detach(prop);
        for n in 0..180 {
            let x = -3. + n as f64 * DT * 2.;
            world.proxy(
                proxy,
                ([x, 0.55, 0.], [0., 0., 0., 1.]),
                ([x + DT * 2., 0.55, 0.], [0., 0., 0., 1.]),
            );
            world.step();
            assert!((world.pose(proxy).0[0] - x - DT * 2.).abs() < 1e-8);
        }
        assert!(world.pose(prop).0[0] > 0.4 && world.finite());
        world.sleep(prop);
        assert!(world.sleeping(prop));
        world.disable_proxy(proxy);
    }
    #[test]
    fn standing_prop_is_fixed_even_when_kinematic_contact_is_detected() {
        let mut world = Backend::new();
        floor(&mut world);
        let proxy = world.insert_hatch_proxy([1., 0.5, 0.5]);
        let prop = world.insert_bin([0.3, 0.5, 0.3], [0., 0.5, 0.], [0., 0., 0., 1.]);
        let original = world.pose(prop);
        world.proxy(
            proxy,
            ([-1.2, 0.5, 0.], [0., 0., 0., 1.]),
            ([-1.2 + DT, 0.5, 0.], [0., 0., 0., 1.]),
        );
        let contact = world
            .standing_contact(proxy, prop)
            .unwrap()
            .expect("explicit kinematic/fixed collision case");
        assert!(contact.normal[0] > 0.9);
        assert!(!super::super::bins::detaches(1.));
        world.step();
        assert_eq!(world.pose(prop), original);
        assert!(!super::super::bins::detaches(super::super::bins::TOUGH));
    }
    #[test]
    fn unchanged_proxy_does_not_prevent_natural_sleep_or_motion_wakeup() {
        let mut world = Backend::new();
        floor(&mut world); // Explicit fixture, not a Prague support claim.
        let proxy = world.insert_hatch_proxy([1., 0.5, 0.5]);
        let prop = world.insert_bin([0.3, 0.5, 0.3], [0., 0.5, 0.], [0., 0., 0., 1.]);
        let parked = ([-1.3, 0.5, 0.], [0., 0., 0., 1.]);
        world.proxy(proxy, parked, parked);
        assert!(world.standing_contact(proxy, prop).unwrap().is_some());
        // Same boundary as Scene: pure query first, fixed→dynamic, then one
        // PhysicsPipeline step consumes enable/type flags and owns islands.
        world.detach(prop);
        world.step();
        for _ in 0..600 {
            world.proxy(proxy, parked, parked);
            world.step();
        }
        assert!(world.finite());
        assert!(
            world.sleeping(prop),
            "exact quiescent proxy must permit natural sleep"
        );
        let clear = ([-5., 0.5, 0.], [0., 0., 0., 1.]);
        for _ in 0..600 {
            world.proxy(proxy, clear, clear);
            world.step();
        }
        assert!(
            world.sleeping(prop),
            "clear quiescent proxy must permit natural sleep"
        );
        world.proxy(proxy, parked, ([-1.1, 0.5, 0.], [0., 0., 0., 1.]));
        world.step();
        assert!(
            !world.sleeping(prop),
            "genuine moving proxy must wake contacting body"
        );
    }
    #[test]
    fn pure_knock_query_uses_current_body_and_collider_local_pose() {
        let mut world = Backend::new();
        floor(&mut world);
        let proxy = world.insert_hatch_proxy([1., 0.5, 0.5]);
        let prop = world.insert_bin([0.3, 0.5, 0.3], [0., 0.5, 0.], [0., 0., 0., 1.]);
        let parked = ([-3., 0.5, 0.], [0., 0., 0., 1.]);
        world.proxy(proxy, parked, parked);
        assert!(world.standing_contact(proxy, prop).unwrap().is_none());
        world.world.colliders[proxy.collider].set_translation_wrt_parent(Vector::new(2., 0., 0.));
        let contact = world.standing_contact(proxy, prop).unwrap().unwrap();
        assert!(contact.normal[0] > 0.9 && contact.point.iter().all(|v| v.is_finite()));
        let before = world.pose(prop);
        world.step(); // Actual enabled/type/local-pose changes still reach physics.
        assert_eq!(before, world.pose(prop)); // Query did not detach/move standing prop.
    }
}

#[cfg(test)]
mod solver_point_bounds {
    #[test]
    fn all_pinned_solver_cluster_indices_are_visited_once() {
        let mut seen = super::SolverPoints::default();
        for i in 0..255 { assert!(seen.insert(i, 255).unwrap()); }
        for i in 0..255 { assert!(!seen.insert(i, 255).unwrap()); }
        assert!(seen.insert(255, 255).is_err());
        assert!(seen.insert(256, 255).is_err());
        assert!(seen.insert(0, 256).is_err());
        assert_eq!(std::mem::size_of::<super::SolverPoints>(), 32);
        assert_eq!(std::mem::size_of::<super::super::Error>(), 24);
    }
}
