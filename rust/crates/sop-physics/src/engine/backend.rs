//! Private Rapier plumbing. Gameplay IDs, source admission and support leases
//! belong to Scene; no renderer, clock, source save or second movement solver.
use rapier3d_f64::{
    math::{Pose, Rotation, Vector},
    prelude::*,
};

mod candidates;
pub(super) mod substeps;
pub(super) use candidates::{Bounds as FixingBounds,Candidates};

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
    // Source Math.random for looseFurniture spin, independent of the
    // main.ts seeded stream (population, spill, debris, fire and missions).
    pub(super) spin_seed:u32,
    pub(super) split: Option<Box<substeps::Split>>,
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
        Self { world,bicycle_shape:None,source_revision:0,spin_seed:0xa341_316c,split:None,solve_timing:false,solve_count:0,solve_ms:0. }
    }
    pub(super) fn set_solve_timing(&mut self,enabled:bool){self.solve_timing=enabled;}
    pub(super) fn solve_timing(&self)->(bool,u64,f64){(self.solve_timing,self.solve_count,self.solve_ms)}
    pub(super) fn source_changed(&mut self){self.source_revision=self.source_revision.checked_add(1).expect("Scene geometry revision exhausted");}
    pub fn insert_static(&mut self, collider: Collider) -> ColliderHandle {
        self.source_changed();
        self.world.insert_collider(collider, None)
    }
    pub(super) fn shift_tree(&mut self, handle: ColliderHandle, rise: f64) {
        self.source_changed();
        let collider = &mut self.world.colliders[handle];
        collider.set_translation(collider.translation() + Vector::new(0., rise, 0.));
        self.publish_tree(handle);
    }
    pub(super) fn publish_tree(&mut self, handle: ColliderHandle) {
        use rapier3d_f64::parry::bounding_volume::BoundingVolume;
        let aabb = self.world.colliders[handle].compute_aabb();
        // Loss of support wakes via Rapier's modified/removed pair pass.
        // For new overlaps that pass can be too late for the first solve.
        // Visit only sleeping dynamic shapes for the conservative wake.
        let area = aabb.loosened(self.world.integration_parameters.prediction_distance());
        for (_, c) in self.world.colliders.iter() {
            let Some(parent) = c.parent() else { continue };
            let b = &self.world.bodies[parent];
            if b.is_dynamic() && b.is_sleeping() && c.is_enabled()
                && area.intersects(&c.compute_aabb())
            {
                self.world.bodies[parent].wake_up(true);
            }
        }
        self.world.broad_phase.set_aabb(
            &self.world.integration_parameters,
            handle,
            aabb,
        );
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
        self.fixing_contact(first,second,0.)
    }
    /// The solver can stop a car just short of an upright pole. Only a
    /// verified closing sweep inside its prediction margin may break a
    /// fixing before overlap. Static clearance by itself is never a hit.
    pub fn post_contact(&self, first:Body, second:Body)->Result<Option<Contact>,()> {
        self.fixing_contact(first,second,self.world.integration_parameters.prediction_distance())
    }
    fn fixing_contact(&self, first:Body,second:Body,margin:f64)->Result<Option<Contact>,()> {
        use rapier3d_f64::parry::query::{contact,cast_shapes,ShapeCastOptions};
        let a = &self.world.colliders[first.collider];
        let b = &self.world.colliders[second.collider];
        // Compose actual current body and collider-local transforms. The
        // cached collider world pose may predate the just-set proxy snapshot.
        let at = *self.world.bodies[first.body].position() * *a.position_wrt_parent().ok_or(())?;
        let bt = *self.world.bodies[second.body].position() * *b.position_wrt_parent().ok_or(())?;
        let Some(c)=contact(&at,a.shape(),&bt,b.shape(),margin).map_err(|_|())? else {return Ok(None)};
        if c.dist<=0. {
            return Ok(Some(Contact{point:c.point1.to_array(),normal:c.normal1.to_array()}));
        }
        let v=self.world.bodies[first.body].linvel();
        if margin<=0. || v.dot(c.normal1)*DT<c.dist {return Ok(None);}
        let options=ShapeCastOptions{max_time_of_impact:DT,..Default::default()};
        let Some(hit)=cast_shapes(&at,v,a.shape(),&bt,Vector::ZERO,b.shape(),options).map_err(|_|())?
            else {return Ok(None)};
        Ok(Some(Contact{
            point: (at.transform_point(hit.witness1)+v*hit.time_of_impact).to_array(),
            normal: (at.rotation*hit.normal1).to_array(),
        }))
    }
    // The narrow phase can still hold an edge after its counterpart
    // has retired. Only the exact two live generations own a contact.
    pub(super) fn live_contacts(&self, handle: ColliderHandle)
        -> impl Iterator<Item = (&ContactPair, &Collider)> + '_
    {
        self.world.narrow_phase.contact_pairs_with(handle).filter_map(move |pair| {
            let other = if pair.collider1 == handle {
                pair.collider2
            } else if pair.collider2 == handle {
                pair.collider1
            } else {
                return None;
            };
            self.world.colliders.get(handle)?;
            self.world.colliders.get(other).map(|collider| (pair, collider))
        })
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
    pub(super) fn detach_reshaped_post(&mut self, prop: Body) {
        // Rapier 0.36.1 caches minimum CCD thickness on collider attachment.
        // set_shape and mass recomputation alone leave the wider standing
        // proxy's threshold. Rebind the same centred collider before solving.
        // No physics step or observer can see an unparented collider.
        let world = &mut self.world;
        debug_assert_eq!(world.colliders[prop.collider].position_wrt_parent(), Some(&Pose::IDENTITY));
        world.colliders.set_parent(prop.collider, None, &mut world.bodies);
        world.colliders.set_parent(prop.collider, Some(prop.body), &mut world.bodies);
        self.detach(prop);
        self.world.bodies[prop.body].recompute_mass_properties_from_colliders(&self.world.colliders);
    }
    pub fn detach(&mut self, prop: Body) {
        self.source_changed();
        // Stable identity and insertion order for looseFurniture.each. The
        // geometry revision advances once per detach, including reshaped posts.
        let body=&mut self.world.bodies[prop.body];
        body.user_data=u128::from(self.source_revision);
        body.set_body_type(RigidBodyType::Dynamic, true);
    }
    pub(super) fn spin_draw(seed:&mut u32)->f64{
        *seed^=*seed<<13;
        *seed^=*seed>>17;
        *seed^=*seed<<5;
        f64::from(*seed)/4294967296.
    }
    // Source launch and loosen set a random angular velocity increment on
    // the upright box. Apply its angular impulse once, at physical release.
    pub(super) fn car_spin(&mut self,prop:&super::Prop,speed:f64)->Result<(),super::Error>{
        let scale=match prop.source{
            super::PropSource::Pole(..)|super::PropSource::Lamp(..)=>0.5*0.3,
            super::PropSource::Sign(ref s,_) if s.upgrade().is_some_and(|p|p.signal_id().is_some())=>0.5*0.3,
            super::PropSource::Sign(..)|super::PropSource::Board(..)=>0.7*0.3,
            super::PropSource::Bench(..)|super::PropSource::Bin(_)=>0.6,
        };
        let half=self.world.colliders[prop.body.collider].shape().as_cuboid().ok_or(super::Error::Backend)?.half_extents;
        let rb=&mut self.world.bodies[prop.body.body];
        if !rb.is_dynamic() || !speed.is_finite() || speed<=0. {return Err(super::Error::Backend);}
        let inertia=prop.mass()*(half.x*half.x+half.z*half.z)/3.;
        let yaw=(Self::spin_draw(&mut self.spin_seed)-0.5)*speed*scale;
        rb.apply_torque_impulse(Vector::Y*(inertia*yaw),true);
        Ok(())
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
    // The standing proxy is a half-metre-radius compound. The thinner
    // detached body must retain both Rapier handles and its original mass.
    fn standing_post(world: &mut Backend, at: [f64; 3], rotation: [f64; 4]) -> Body {
        let (body, collider) = world.world.insert(
            RigidBodyBuilder::fixed().pose(pose(at, rotation)),
            ColliderBuilder::new(SharedShape::compound(vec![
                (Pose::IDENTITY, SharedShape::cylinder(1.7, 0.5)),
            ])).mass(25.),
        );
        world.step();
        Body { body, collider }
    }

    fn release_post(world: &mut Backend, body: Body, half: [f64; 3]) {
        let collider = &mut world.world.colliders[body.collider];
        collider.set_shape(SharedShape::cuboid(half[0], half[1], half[2]));
        collider.set_mass(25.);
        world.detach_reshaped_post(body);
        let rb = &world.world.bodies[body.body];
        assert_eq!(rb.colliders(), &[body.collider]);
        assert!((rb.mass() - 25.).abs() < 1e-10);
    }

    #[test]
    fn released_sign_cannot_cross_a_facade_between_solves() {
        // Thin side of Prague group 20 and the minimum Source half-width.
        for half in [0.07080078125, 0.05] {
            let mut world = Backend::new();
            let wall = ColliderBuilder::trimesh(
                vec![
                    Vector::new(0., -5., -5.), Vector::new(0., 5., -5.),
                    Vector::new(0., -5., 5.), Vector::new(0., 5., 5.),
                ],
                vec![[0, 2, 1], [1, 2, 3]],
            ).unwrap().build();
            world.insert_static(wall);
            let body = standing_post(&mut world, [-0.105, 2., 0.], [0., 0., 0., 1.]);
            release_post(&mut world, body, [half, 1.71, 0.2475]);
            let j = 1.15 * (16. * 0.7) / (1. / 1300. + 1. / 25.);
            world.world.bodies[body.body].apply_impulse(Vector::new(j, j * 0.04, 0.), true);
            assert!(world.velocity(body)[0] * DT > 0.105 + half);
            for _ in 0..12 {
                world.step();
                assert!(world.pose(body).0[0] < 0., "sign escaped the wall, half={half}");
            }
        }
    }
    #[test]
    fn falling_thin_props_cannot_cross_the_support_mesh_between_ticks() {
        // Fallen 52_58 sign dimensions, then a thinner board. A one-tick
        // fall can exceed the full thickness before the next discrete test.
        let s = std::f64::consts::FRAC_1_SQRT_2;
        for half in [[0.07080078125, 1.7099995613098145, 0.24749755859375], [0.05, 0.7, 0.3]] {
            for height in [1.71, 2.12, 3.4, 4.5, 5.2, 6.4, 8.0] {
                let mut world = Backend::new();
                floor(&mut world);
                let body = standing_post(&mut world, [2., height, 1.], [0., 0., s, s]);
                release_post(&mut world, body, half);
                for tick in 0..240 {
                    world.step();
                    let y = world.pose(body).0[1];
                    assert!(y > 0., "height={height} tick={tick} y={y} half={half:?}");
                }
                assert!((world.pose(body).0[1] - half[0]).abs() < 0.01);
            }
        }
    }
    #[test]
    fn static_changes_wake_support_and_new_contacts_only() {
        for mode in 0..4 {
            let mut world = Backend::new();
            floor(&mut world);
            let mut block = world.insert_static(
                ColliderBuilder::cuboid(0.6, 0.5, 0.6)
                    .translation(Vector::new(0., if mode >= 2 { -0.8 } else { 0.5 }, 0.))
                    .build(),
            );
            let mut resting = |x| {
                let body = world.insert_bin([0.3, 0.5, 0.3], [x, 2., 0.], [0., 0., 0., 1.]);
                world.detach(body);
                body
            };
            let near = resting(0.);
            let remote = resting(8.);
            for _ in 0..600 { world.step(); }
            assert!(world.sleeping(near) && world.sleeping(remote));
            let original = world.pose(near).0[1];
            let held = world.pose(remote);
            match mode {
                0 => world.remove_static(block),
                1 => world.shift_tree(block, -1.3),
                2 => world.shift_tree(block, 0.45),
                _ => {
                    block = world.insert_static(ColliderBuilder::cuboid(0.6, 0.5, 0.6)
                        .translation(Vector::new(0., -0.35, 0.)).build());
                    world.publish_tree(block);
                }
            }
            world.step();
            if mode >= 2 {
                let pair = world.world.narrow_phase.contact_pair(block, near.collider).unwrap();
                assert!(pair.has_any_active_contact() && pair.total_impulse().length() > 0.);
            }
            assert!(!world.sleeping(near), "missing contact wake {mode}");
            for _ in 0..120 {
                assert!(world.sleeping(remote));
                assert_eq!(world.pose(remote), held);
                world.step();
            }
            let rise = world.pose(near).0[1] - original;
            assert!(if mode >= 2 { rise > 0.1 } else { rise < -0.9 }, "{mode}: {rise}");
        }
    }
    #[test]
    fn retired_contact_never_aliases_a_new_collider_before_the_next_solve() {
        let mut world = Backend::new();
        let support = floor(&mut world);
        let body = world.insert_bin([0.3, 0.5, 0.3], [0., 0.5, 0.], [0., 0., 0., 1.]);
        world.detach(body);
        for _ in 0..8 { world.step(); }
        assert!(world.live_contacts(body.collider).any(|(pair, other)|
            other.parent().is_none() && pair.has_any_active_contact()));
        world.remove_static(support);
        assert!(world.live_contacts(body.collider).next().is_none());
        let next = floor(&mut world);
        assert_ne!(support, next);
        assert!(world.live_contacts(body.collider).next().is_none());
        world.step();
        assert!(world.live_contacts(body.collider).any(|(pair, _)|
            pair.collider1 == next || pair.collider2 == next));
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

#[cfg(test)]
#[test]
fn car_release_spins_the_existing_box_once_without_linear_work() {
    use super::{Prop,PropSource};
    use sop_world::models::furniture_solids::Family;
    for family in [Family::BikeStand,Family::Metal,Family::Planter] {
        let mut b=Backend::new();
        let body=b.insert_prop([0.24,0.65,0.83],[2.,1.,0.],[0.,0.,0.,1.],family.policy().0);
        let prop=Prop{row:None,home:sop_world::streaming::TileId(0,0),digest:[0;32],body,detached:true,
            heard_step:None,spills:0,spill_level:None,pending_fixing:None,pending_fixing_by:None,
            source:PropSource::Bench(std::sync::Weak::new(),family)};
        let mut expected=b.spin_seed;
        let omega=(Backend::spin_draw(&mut expected)-0.5)*7.5*0.6;
        b.detach(body);
        let key=b.world.bodies[body.body].user_data;
        b.car_spin(&prop,7.5).unwrap();
        assert_eq!(b.spin_seed,expected);
        assert_eq!(b.world.bodies[body.body].user_data,key);
        assert_eq!(b.velocity(body),[0.;3]);
        assert!((b.angular_velocity(body)[1]-omega).abs()<1e-10);
    }
}
