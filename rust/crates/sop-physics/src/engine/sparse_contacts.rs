//! Sparse receipt admission for the sole pinned Rapier step. Source bodies remain
//! retained independently of the number of actual contacts in this frame.
use super::{
    Error,
    actors::{self, Key, Proxies},
    backend::{Backend, Body},
};
use rapier3d_f64::{
    math::{Pose, Vector},
    parry::bounding_volume::{Aabb, BoundingVolume},
    prelude::ColliderHandle,
};
use sop_core::city_identity::CityActorId;
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Counts {
    pub dynamic: usize,
    pub proxies: usize,
    pub solver: usize,
    pub host: usize,
    /// Included in solver's shared reservation; these perform no solver push.
    pub aircraft_queries: usize,
    pub ccd_substeps: usize,
    pub bounded_soft_sweeps: usize,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bound {
    key: Key,
    collider: ColliderHandle,
    aabb: Aabb,
}
pub(super) const BOUNDS: usize = actors::contact_capacity::CARS + 2 + actors::PROXY_CAPACITY;
pub(super) struct Budget {
    bounds: Vec<Bound>,
    allowed: Vec<[u16; 2]>,
    counts: Option<Counts>,
    stamp: Option<(u64, u64)>,
}
impl Default for Budget {
    fn default() -> Self {
        Self {
            bounds: Vec::with_capacity(BOUNDS),
            allowed: Vec::with_capacity(actors::contact_capacity::SOLVER_PAIRS),
            counts: None,
            stamp: None,
        }
    }
}
/// Pinned0.36.1/substep.rs detects contacts before each velocity solve.
/// max_ccd_substeps=1 means CCD only clamps motion with an IMMUTABLE NarrowPhase;
/// it cannot append a later solver manifold. Never change CCD to satisfy a budget.
fn config(b: &Backend) -> Result<(), Error> {
    if b.world.integration_parameters.max_ccd_substeps != 1
        || !b
            .world
            .integration_parameters
            .prediction_distance()
            .is_finite()
        || b.world.integration_parameters.prediction_distance() < 0.
    {
        return Err(Error::ForeignSource);
    }
    Ok(())
}
fn bound(b: &Backend, key: Key, body: Body, pose: Option<Pose>) -> Result<Bound, Error> {
    let aabb = collider_aabb(b, body, pose, true)?;
    Ok(Bound {
        key,
        collider: body.collider,
        aabb,
    })
}
/// Same conservative current geometry used by solver admission and read-only queries.
pub(super) fn collider_aabb(b: &Backend, body: Body, pose: Option<Pose>, primitive_only: bool) -> Result<Aabb, Error> {
    let c = &b.world.colliders[body.collider];
    let rb = &b.world.bodies[body.body];
    let body_pose = pose.unwrap_or(*rb.position());
    let position = body_pose * *c.position_wrt_parent().ok_or(Error::Backend)?;
    if primitive_only && c.shape().as_cuboid().is_none() && c.shape().as_round_cuboid().is_none() && c.shape().as_capsule().is_none() && c.shape().as_cylinder().is_none()
        && !b.bicycle_shape.as_ref().is_some_and(|s| std::sync::Arc::ptr_eq(&s.0, &c.shared_shape().0)) {
        return Err(Error::ForeignSource);
    }
    let mut aabb = c
        .shape()
        .compute_aabb(&position)
        .loosened(c.contact_skin() + b.world.integration_parameters.prediction_distance() / 2.);
    // Native rigid primitives have no deformable soft-motion margin. A future
    // configured soft-CCD sweep may turn fully and translate by at most its
    // configured maximum; enclose that entire sweep before any wheel impulses.
    let sweep = rb.soft_ccd_prediction();
    if !sweep.is_finite() || sweep < 0. {
        return Err(Error::Invalid);
    }
    if sweep > 0. {
        let radius = aabb.half_extents().length()
            + (aabb.center()
                - body_pose.transform_point(rb.mass_properties().local_mprops.local_com))
            .length();
        aabb.loosen(sweep + 2. * radius);
    }
    if !aabb.mins.is_finite() || !aabb.maxs.is_finite() {
        return Err(Error::Invalid);
    }

    Ok(aabb)
}
fn body_bound(b: &Backend, id: Option<CityActorId>, body: Body) -> Result<Bound, Error> {
    bound(b, Key::Car(id), body, None)
}
fn proxy_bounds<'a>(
    b: &'a Backend,
    p: &'a Proxies,
) -> impl Iterator<Item = Result<Bound, Error>> + 'a {
    p.budget_slots().map(|(s, body)| {
        super::RigidPose::from_matrix(s.matrix)?;
        let m = glam::DMat4::from_cols_array_2d(&s.matrix);
        let (_, q, t) = m.to_scale_rotation_translation();
        bound(
            b,
            s.key,
            body,
            Some(Pose::from_parts(
                Vector::from_array(t.to_array()),
                rapier3d_f64::math::Rotation::from_array(q.to_array()),
            )),
        )
    })
}
impl Budget {
    pub(super) fn heap_capacity_bytes() -> usize {
        BOUNDS * std::mem::size_of::<Bound>()
            + actors::contact_capacity::SOLVER_PAIRS * std::mem::size_of::<[u16; 2]>()
    }
    pub fn counts(&self) -> Option<Counts> {
        self.counts
    }
    fn measure(&self, b: &Backend, dynamic: usize, mut potential: impl FnMut([u16; 2])) -> Counts {
        let mut out = Counts {
            dynamic,
            proxies: self.bounds.len() - dynamic,
            solver: 0,
            host: 0,
            aircraft_queries: 0,
            ccd_substeps: b.world.integration_parameters.max_ccd_substeps,
            bounded_soft_sweeps: self
                .bounds
                .iter()
                .filter(|v| {
                    b.world.colliders[v.collider]
                        .parent()
                        .is_some_and(|p| b.world.bodies[p].soft_ccd_prediction() > 0.)
                })
                .count(),
        };
        for (i, a) in self.bounds.iter().take(dynamic).enumerate() {
            for (j, other) in self.bounds.iter().enumerate().skip(i + 1) {
                // Existing cached/sleeping pairs are included even when their
                // conservative AABBs ceased overlapping; no unknown pair is skipped.
                if matches!(other.key,Key::PlayerAir(_))
                    || a.aabb.intersects(&other.aabb)
                    || b.world
                        .narrow_phase
                        .contact_pair(a.collider, other.collider)
                        .is_some()
                {
                    potential([i as u16, j as u16]);
                    out.solver += 1;
                    if matches!(other.key,Key::PlayerAir(_)){out.aircraft_queries+=1;}
                    if matches!(other.key, Key::Car(Some(_))) {
                        out.host += 1;
                    }
                }
            }
        }
        // Source tests helicopter/car contacts AFTER movement. Every actual
        // car/air query pair is reserved, independent of pre-solve distance,
        // so an earlier car impulse cannot create an unreserved late pair.
        // Legacy car proxies share the same union; other kinematic pairs do
        // not participate in this query-only Source interaction.
        for (i,_) in self.bounds.iter().enumerate().skip(dynamic).filter(|(_,a)|matches!(a.key,Key::PlayerAir(_))) {
            for (j,_) in self.bounds.iter().enumerate().skip(dynamic).filter(|(_,a)|matches!(a.key,Key::Car(_))) {
                potential([i.min(j) as u16,i.max(j) as u16]);
                out.solver+=1;
                out.aircraft_queries+=1;
                if out.solver>actors::contact_capacity::SOLVER_PAIRS{return out;}
            }
        }
        out
    }
    pub fn prepare(
        &mut self,
        b: &Backend,
        p: &Proxies,
        dynamic: impl Iterator<Item = (Option<CityActorId>, Body)> + Clone,
        epoch: u64,
        sequence: u64,
    ) -> Result<bool, Error> {
        config(b)?;
        // Repeated compatibility/cold-owner preparation in the same unsolved
        // prefix reuses the exact proof. NarrowPhase cannot gain an actor pair
        // without the sole pipeline step; bindings/config are checked again.
        if self
            .validate(b, p, dynamic.clone(), epoch, sequence)
            .is_ok()
        {
            return Ok(true);
        }
        self.stamp = None;
        self.counts = None;
        self.bounds.clear();
        for (id, body) in dynamic {
            if self.bounds.len() == BOUNDS {
                return Err(Error::Limit);
            }
            self.bounds.push(body_bound(b, id, body)?);
        }
        let n = self.bounds.len();
        // Match the existing full-ID sorted dynamic readback order exactly.
        self.bounds.sort_unstable_by_key(|v| match v.key {
            Key::Car(id) => id.map_or(0, |v| v.encoded()),
            _ => unreachable!(),
        });
        for value in proxy_bounds(b, p) {
            if self.bounds.len() == BOUNDS {
                return Err(Error::Limit);
            }
            self.bounds.push(value?);
        }
        let mut allowed = std::mem::take(&mut self.allowed);
        allowed.clear();
        let counts = self.measure(b, n, |pair| {
            if allowed.len() < actors::contact_capacity::SOLVER_PAIRS {
                allowed.push(pair);
            }
        });
        self.allowed = allowed;
        self.counts = Some(counts);
        if counts.solver > actors::contact_capacity::SOLVER_PAIRS
            || counts.host > actors::contact_capacity::HOST_CAR_PAIRS
        {
            return Ok(false);
        }
        self.stamp = Some((epoch, sequence));
        Ok(true)
    }
    pub fn validate(
        &self,
        b: &Backend,
        p: &Proxies,
        dynamic: impl Iterator<Item = (Option<CityActorId>, Body)>,
        epoch: u64,
        sequence: u64,
    ) -> Result<(), Error> {
        config(b)?;
        let counts = self.counts.ok_or(Error::ForeignSource)?;
        if self.stamp != Some((epoch, sequence)) {
            return Err(Error::ForeignSource);
        }
        let mut n = 0;
        for (id, body) in dynamic {
            let v = body_bound(b, id, body)?;
            if self.bounds[..counts.dynamic]
                .binary_search_by_key(&id.map_or(0, |v| v.encoded()), |v| match v.key {
                    Key::Car(id) => id.map_or(0, |v| v.encoded()),
                    _ => unreachable!(),
                })
                .ok()
                .is_none_or(|i| self.bounds[i] != v)
            {
                return Err(Error::ForeignSource);
            }
            n += 1;
        }
        if n != counts.dynamic {
            return Err(Error::ForeignSource);
        }
        for (i, v) in proxy_bounds(b, p).enumerate() {
            if self.bounds.get(n + i) != Some(&v?) {
                return Err(Error::ForeignSource);
            }
        }
        if p.snapshots().count() != counts.proxies {
            return Err(Error::ForeignSource);
        }
        Ok(())
    }
    /// One external receipt slot per possible car pair, up to the existing
    /// sparse bank. The first solver can redirect a body toward any neighbour.
    /// The native consumer must certify spare slots before the first impulse.
    pub fn host_quote(&self, split: bool) -> Option<usize> {
        let c = self.counts?;
        if !split { return Some(c.host); }
        let proxies = self.bounds[c.dynamic..].iter()
            .filter(|v| matches!(v.key, Key::Car(Some(_)))).count();
        let all = c.dynamic * c.dynamic.saturating_sub(1) / 2 + c.dynamic * proxies;
        Some(all.min(actors::contact_capacity::HOST_CAR_PAIRS))
    }

    /// The midpoint cannot be inferred from initial velocities in a pile-up.
    /// Reuse the preallocated proof and add only genuine new candidate pairs
    /// before the second narrow phase. Preserve all first-solve reservations.
    pub fn admit_midpoint(&mut self, b: &Backend) -> Result<(), Error> {
        config(b)?;
        let host = self.host_quote(true).ok_or(Error::ForeignSource)?;
        let counts = self.counts.as_mut().ok_or(Error::ForeignSource)?;
        for v in &mut self.bounds {
            let c = b.world.colliders.get(v.collider).ok_or(Error::ForeignSource)?;
            let body = c.parent().ok_or(Error::ForeignSource)?;
            v.aabb = collider_aabb(b, Body { body, collider: v.collider }, None, true)?;
        }
        for (i, a) in self.bounds.iter().take(counts.dynamic).enumerate() {
            for (j, other) in self.bounds.iter().enumerate().skip(i + 1) {
                if !a.aabb.intersects(&other.aabb) { continue; }
                let pair = [i as u16, j as u16];
                if self.allowed.contains(&pair) { continue; }
                let car = usize::from(matches!(other.key, Key::Car(Some(_))));
                if counts.solver >= actors::contact_capacity::SOLVER_PAIRS || counts.host + car > host {
                    return Err(Error::BackendAt("Rapier midpoint contact capacity"));
                }
                self.allowed.push(pair);
                counts.solver += 1;
                counts.host += car;
            }
        }
        Ok(())
    }

    pub fn contains(&self, source: Option<CityActorId>, key: Key) -> bool {
        let a = self.bounds.iter().position(|v| v.key == Key::Car(source));
        let other = self.bounds.iter().position(|v| v.key == key);
        a.zip(other)
            .is_some_and(|(a, b)| self.allowed.contains(&[a.min(b) as u16, a.max(b) as u16]))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use rapier3d_f64::{math::Vector, prelude::*};
    use sop_core::{
        city_identity::CityIds,
        network::{GraphBudget, GraphLimits},
    };
    #[test]
    fn rapier_substeps_admit_contact_started_after_first_solve() {
        let graph=GraphBudget::new(GraphLimits::default());
        let ids=CityIds::new(&graph,1).unwrap();
        let lease = ids.allocate().unwrap();
        let mut b=Backend::new();
        b.world.gravity = Vector::ZERO;
        b.split = Some(super::super::backend::substeps::Split::new());
        let (body,collider) = b.world.insert(
            RigidBodyBuilder::dynamic().linvel(Vector::X*24.),
            ColliderBuilder::cuboid(0.5,0.5,0.5).mass(1000.));
        let mut input=actors::Inputs::default();
        let key = Key::Car(Some(lease.id()));
        input.push(actors::Snapshot {
            key, primitive:actors::Primitive::Box{half:[0.5;3],offset:[0.;3]},
            matrix:glam::DMat4::from_translation(glam::DVec3::new(1.1,0.,0.)).to_cols_array_2d(),
            velocity:[0.;3],angular_velocity:[0.;3],mass:1000.,
        }).unwrap();
        let mut proxies=Proxies::default();
        proxies.prepare(&mut b,&input).unwrap();
        let mut proof=Budget::default();
        assert!(proof.prepare(&b, &proxies, [(None,Body{body,collider})].into_iter(),1,1).unwrap());
        assert_eq!(proof.host_quote(false),Some(0));
        assert_eq!(proof.host_quote(true),Some(1));
        assert!(!proof.contains(None,key));
        b.begin_r2_tick();
        proxies.before(&mut b,&input).unwrap();
        b.step();
        b.save_first_half(1,Some(body),None).unwrap();
        proof.admit_midpoint(&b).unwrap();
        assert!(proof.contains(None,key));
        b.step();
        proxies.after(&b,collider,Vector::X*24.,Vector::ZERO).unwrap();
        assert_eq!(proxies.contacts().count(),1);
        assert!(proxies.contacts().all(|c|c.key==key && c.impulse[0]>0.));
    }

    #[test]
    fn actual_air_car_query_product_shares_sparse_budget_and_refuses_before_solve(){
        let graph=GraphBudget::new(GraphLimits::default());let ids=CityIds::new(&graph,1024).unwrap();let leases=(0..1024).map(|_|ids.allocate().unwrap()).collect::<Vec<_>>();
        let mut input=actors::Inputs::default();for (i,lease) in leases.iter().enumerate(){input.push(actors::Snapshot{key:Key::Car(Some(lease.id())),primitive:actors::Primitive::Box{half:[1.;3],offset:[0.;3]},matrix:glam::DMat4::from_translation(glam::DVec3::new(i as f64*20.,0.,0.)).to_cols_array_2d(),velocity:[0.;3],angular_velocity:[0.;3],mass:1000.}).unwrap();}
        let air=|n|actors::Snapshot{key:Key::PlayerAir(sop_core::helicopter::Key::new(1,n).unwrap()),primitive:actors::Primitive::Cylinder{radius:1.3,half_height:1.5,offset:1.5},matrix:glam::DMat4::from_translation(glam::DVec3::new(0.,100.,n as f64*30.)).to_cols_array_2d(),velocity:[0.;3],angular_velocity:[0.;3],mass:0.};
        for n in 1..=32{input.push(air(n)).unwrap();}let mut b=Backend::new();let mut proxies=Proxies::default();proxies.prepare(&mut b,&input).unwrap();let mut proof=Budget::default();
        assert!(proof.prepare(&b,&proxies,std::iter::empty(),1,1).unwrap());let count=proof.counts().unwrap();assert_eq!((count.solver,count.aircraft_queries,count.host),(32768,32768,0));proof.validate(&b,&proxies,std::iter::empty(),1,1).unwrap();
        input.push(air(33)).unwrap();proxies.prepare(&mut b,&input).unwrap();let before=proxies.budget_slots().map(|(_,body)|b.pose(body)).collect::<Vec<_>>();let old_pairs=b.world.contact_pairs().count();
        assert!(!proof.prepare(&b,&proxies,std::iter::empty(),1,1).unwrap());assert_eq!(proof.counts().unwrap().aircraft_queries,32769);assert!(proof.validate(&b,&proxies,std::iter::empty(),1,1).is_err());
        assert_eq!(before,proxies.budget_slots().map(|(_,body)|b.pose(body)).collect::<Vec<_>>());assert_eq!(old_pairs,b.world.contact_pairs().count());assert_eq!(input.iter().filter(|s|matches!(s.key,Key::Car(_))).count(),1024);
    }
    #[test]
    fn captured_79_owner_sparse_admission_and_dense_refusal_keep_one_step() {
        let Some(path) = std::env::var_os("SOP_R2_ROAD_CAPTURE") else {
            eprintln!("actual R40 capture required for this bounded replay");
            return;
        };
        std::thread::Builder::new().name("sparse-road-1MiB".into()).stack_size(1024*1024).spawn(move||{
            let j:serde_json::Value=serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();let s=&j["last"];
            let rows=s["traffic"]["poses"].as_array().unwrap().iter().chain(s["traffic"]["cycle_poses"].as_array().unwrap())
                .chain(s["motion"]["poses"].as_array().unwrap()).chain(s["motion"]["cycle_poses"].as_array().unwrap()).collect::<Vec<_>>();
            assert_eq!(rows.len(),79);let slot=|v:&serde_json::Value|v["id"]["slot"].as_u64().unwrap() as usize;
            let budget=GraphBudget::new(GraphLimits::default());let ids=CityIds::new(&budget,1024).unwrap();
            let max=rows.iter().map(|v|slot(v)).max().unwrap();let mut leases=(0..=max).map(|_|Some(ids.allocate().unwrap())).collect::<Vec<_>>();
            for row in &rows{let n=slot(row);let generation=row["id"]["generation"].as_u64().unwrap();for _ in 1..generation{drop(leases[n].take());leases[n]=Some(ids.allocate().unwrap());}assert_eq!(leases[n].as_ref().unwrap().id().generation() as u64,generation);}
            let mut b=Backend::new();let mut body=Vec::new();
            for row in &rows{
                let id=leases[slot(row)].as_ref().unwrap().id();
                let t:&serde_json::Value=&row["transform"];let get=|v:&serde_json::Value|std::array::from_fn(|i|v[i].as_f64().unwrap());
                let p=sop_core::presentation::Transform{origin:get(&t["origin"]),axes:std::array::from_fn(|i|get(&t["axes"][i]))};
                let m=p.render_matrix_f64();let(_,q,at)=m.to_scale_rotation_translation();
                // Conservative primitive-query replay of the captured identities
                // and exact poses. This is not a real Prague floor/drive receipt.
                let h=Vector::new(8.,3.,3.);
                let (rb,c)=b.world.insert(RigidBodyBuilder::dynamic().pose(Pose::from_parts(Vector::from_array(at.to_array()),rapier3d_f64::math::Rotation::from_array(q.to_array()))).ccd_enabled(true),
                    ColliderBuilder::cuboid(h.x,h.y,h.z).mass(1100.));
                body.push((Some(id),Body{body:rb,collider:c}));
            }
            body.sort_unstable_by_key(|v|v.0.unwrap().encoded());
            let mut proxies=Proxies::default();let input=actors::Inputs::default();proxies.prepare(&mut b,&input).unwrap();
            let mut admission=Budget::default();assert!(admission.prepare(&b,&proxies,body.iter().copied(),2,8234).unwrap());
            let count=admission.counts().unwrap();assert_eq!(count.dynamic,79);assert!(count.host>0&&count.host<1653);
            let before=body.iter().map(|v|b.pose(v.1)).collect::<Vec<_>>();
            admission.validate(&b,&proxies,body.iter().copied(),2,8234).unwrap();
            b.step();assert!(b.finite());assert_ne!(before,body.iter().map(|v|b.pose(v.1)).collect::<Vec<_>>());
            let mut actual=0;
            for(i,(source,a))in body.iter().copied().enumerate(){let am=super::super::prop_impacts::Motion::default();
                for(other,peer)in body.iter().skip(i+1).copied(){proxies.dynamic_pair_from(&b,source,other.unwrap(),a,peer,am,am,1100.).unwrap();}}
            for hit in proxies.contacts(){assert!(admission.contains(hit.source,hit.key));actual+=1;}
            assert!(actual>0&&actual<=count.solver);proxies.acknowledge();
            assert!(admission.validate(&b,&proxies,body.iter().copied(),2,8234).is_err(),"an old pose/stamp cannot authorize another solve");
            eprintln!("captured79 conservative query replay: potential={count:?} actual={actual} handles/leases={}",body.len());
            // The real controller cold bank must survive a readiness retry
            // before its first readback exists, without creating another body.
            let birth_graph=GraphBudget::new(GraphLimits::default());let birth_ids=CityIds::new(&birth_graph,4).unwrap();
            let car=sop_core::driving::Car::from_profile(sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Sedan,None).unwrap(),1.,2.,0.).unwrap();
            let mut v=sop_core::traffic::CityVehicle::from_restored_four_wheel(&birth_graph,&birth_ids,car,Default::default(),"#123456").unwrap();
            let mut cold=Backend::new();let mut riders=super::super::ridden::Riders::default();
            let matrix=glam::DMat4::from_translation(glam::dvec3(1.,0.,-2.)).to_cols_array_2d();
            {let mut prepared=super::super::ridden::empty_prepared();prepared[0]=Some(super::super::ridden::Prepared{vehicle:&v,matrix,intent:None});
                riders.prepare(&mut cold,&prepared,3,0,&[]).unwrap();riders.prepare(&mut cold,&prepared,3,0,&[]).unwrap();}
            assert!(v.car.external_motion.is_none());assert_eq!(cold.world.bodies.len(),1);let handle=riders.bodies().next().unwrap().1.body;
            v.car.x+=1.;{let mut changed=super::super::ridden::empty_prepared();changed[0]=Some(super::super::ridden::Prepared{vehicle:&v,matrix,intent:None});assert!(riders.prepare(&mut cold,&changed,3,0,&[]).is_err());}v.car.x-=1.;
            {let mut moving=super::super::ridden::empty_inputs();moving[0]=Some(super::super::ridden::Input{vehicle:&mut v,matrix,intent:None});riders.update(&mut cold,&mut moving,Default::default()).unwrap();cold.step();riders.publish(&cold,&mut moving,3).unwrap();}
            assert_eq!(v.car.external_motion.unwrap().sequence,1);assert_eq!(riders.bodies().next().unwrap().1.body,handle);assert!(riders.slots.iter().flatten().all(|v|v.birth.is_none()));
            // Dense resource refusal is BEFORE a wheel/control/Source callback.
            // No contact, body or logical entity is omitted to make the bank fit.
            let mut dense=Backend::new();let mut packed=Vec::new();
            for (id,_)in body.iter().copied().take(59){let(rb,c)=dense.world.insert(RigidBodyBuilder::dynamic(),ColliderBuilder::cuboid(1.,1.,1.).mass(1000.));packed.push((id,Body{body:rb,collider:c}));}
            let frozen=packed.iter().map(|v|dense.pose(v.1)).collect::<Vec<_>>();let old_pairs=dense.world.contact_pairs().count();
            let mut rejected=Budget::default();assert!(!rejected.prepare(&dense,&Proxies::default(),packed.iter().copied(),2,1).unwrap());
            assert_eq!(rejected.counts().unwrap().host,1711);assert!(rejected.validate(&dense,&Proxies::default(),packed.iter().copied(),2,1).is_err());
            assert_eq!(old_pairs,dense.world.contact_pairs().count());assert_eq!(frozen,packed.iter().map(|v|dense.pose(v.1)).collect::<Vec<_>>());
        }).unwrap().join().unwrap();
    }
}
