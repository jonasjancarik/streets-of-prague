//! Read-only contact/query selection; no actor, shape or motion authority changes.
use super::{Error, Scene, backend::Backend, driver};
use rapier3d_f64::{math::Vector, prelude::ColliderHandle};
use sop_core::driving::Car;

// An unresolved support floor may be on any deck. Retain the full
// horizontal sweep without making every ungrounded city actor a neighbour.
fn sweep_intersects(centre: Vector, known_height: bool, radius: f64, min: Vector, max: Vector) -> bool {
    let mut delta = centre - centre.clamp(min, max);
    if !known_height {
        delta.y = 0.;
    }
    delta.length_squared() <= radius * radius
}

#[cfg(test)]
mod sweep_tests {
    use super::*;
    #[test]
    fn unresolved_deck_keeps_horizontal_contact_only() {
        let min = Vector::new(1., 12., -5.);
        let max = Vector::new(4., 13., -3.);
        let centre = Vector::new(-2., 0., -4.);
        assert!(sweep_intersects(centre, false, 3., min, max));
        assert!(!sweep_intersects(centre, false, 2.99, min, max));
        assert!(!sweep_intersects(centre, true, 3., min, max));
        assert!(sweep_intersects(centre + Vector::Y * 12., true, 3., min, max));
    }
}

fn prop_relevant(
    backend: &Backend,
    collider: ColliderHandle,
    centre: Vector,
    radius: f64,
) -> Result<bool, Error> {
    let (min,max)=prop_bounds(backend,collider)?;
    Ok(sweep_intersects(centre, true, radius, min, max))
}
fn prop_bounds(backend:&Backend, collider:ColliderHandle) -> Result<(Vector,Vector),Error> {
    let collider = &backend.world.colliders[collider];
    let body = &backend.world.bodies[collider.parent().ok_or(Error::Backend)?];
    // Compose current transforms, including a just-detached/sleeping prop.
    // Collider's cached world transform may predate a current body correction.
    let pose = *body.position() * *collider.position_wrt_parent().ok_or(Error::Backend)?;
    let bounds = collider.shape().compute_aabb(&pose);
    let sweep = (2.5 * body.linvel().length()
        + body.angvel().length() * bounds.half_extents().length())
        * super::DT
        + 0.05;
    if !sweep.is_finite() {
        return Err(Error::Invalid);
    }
    Ok((bounds.mins - Vector::splat(sweep),bounds.maxs + Vector::splat(sweep)))
}

#[path = "parked_sweeps.rs"]
mod parked_sweeps;
use parked_sweeps::ParkedSweeps;

impl Scene {
    /// A dormant parked car cannot create a fixed/fixed contact. Retain every
    /// dynamic/kinematic prop, including sleeping ones, as an activation seed.
    pub fn r2_parked_prop_relevant(&self,epoch:u64,car:&Car,height:Option<f64>)->Result<bool,Error>{
        self.check_epoch(epoch)?;
        let radius = driver::contact_radius(car);
        let height = car.external_motion.map(|_| car.origin[2]).or(height);
        let centre = Vector::new(car.x, height.unwrap_or_default(), -car.y);
        if !radius.is_finite() || !centre.is_finite() {
            return Err(Error::Invalid);
        }
        for p in &self.props {
            if self.backend.world.bodies[p.body.body].is_fixed() {
                continue;
            }
            let (min, max) = prop_bounds(&self.backend, p.body.collider)?;
            if sweep_intersects(centre, height.is_some(), radius, min, max) {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// One immutable Scene borrow for a whole parked roster. Store actual
    /// dynamic sweeps in traversal order. Larger scenes use the full scalar
    /// query, never a clipped subset. No reference survives the next solve.
    pub fn parked_prop_queries(&self,epoch:u64)->impl Fn(driver::ParkedProbe<'_>)->Result<bool,Error>+'_ {
        let sweeps=ParkedSweeps::capture(&self.backend,self.props.iter().map(|p|p.body));
        move |probe|{
            let (car,height)=(probe.car(),probe.height());
            let Some(sweeps)=&sweeps else{return self.r2_parked_prop_relevant(epoch,car,height);};
            self.check_epoch(epoch)?;
            let Some(h)=car.external_motion.map(|_|car.origin[2]).or(height)else{return self.r2_parked_prop_relevant(epoch,car,height);};
            let radius=probe.radius();
            if !radius.is_finite()||!h.is_finite(){return Err(Error::Invalid);}
            let centre=Vector::new(car.x,h,-car.y);
            sweeps.relevant(centre,radius)
        }
    }
    pub fn r2_prop_proxy_relevant(
        &self,
        epoch: u64,
        car: &Car,
        height: Option<f64>,
    ) -> Result<bool, Error> {
        self.check_epoch(epoch)?;
        let radius = driver::contact_radius(car);
        if !radius.is_finite() {
            return Err(Error::Invalid);
        }
        let Some(height) = car.external_motion.map(|_| car.origin[2]).or(height) else {
            return Ok(true);
        };
        if !height.is_finite() {
            return Err(Error::Invalid);
        }
        let centre = Vector::new(car.x, height, -car.y);
        // Fixed props admit genuine kinematic/fixed knock contacts too. Keep all
        // retained props, not only visible, awake or already-detached objects.
        for prop in &self.props {
            if prop_relevant(&self.backend, prop.body.collider, centre, radius)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}


// Proposed Source cars borrow the actual canonical chassis and accepted
// Scene geometry. The ordinary pre-solve API keeps its pending guard.
pub struct SealedPlacement<'a> {
    scene: &'a Scene,
    stamp: (u64, u64),
}
impl SealedPlacement<'_> {
    fn current(&self) -> Result<(), Error> {
        self.scene.check_sealed_placement(self.stamp)
    }
    pub fn region(&self, bounds: [[f64; 2]; 2]) -> Result<(), Error> {
        self.current()?;
        self.scene.placement_region_geometry(bounds, false)
    }
    pub fn mission_region(&self, bounds: [[f64; 2]; 2]) -> Result<(), Error> {
        self.current()?;
        self.scene.placement_region_geometry(bounds, true)
    }
    pub fn clear(&self, car: &Car, matrix: [[f64; 4]; 4]) -> Result<bool, Error> {
        self.current()?;
        self.scene.placement_geometry(car, matrix, true)
    }
    /// Current far Source owners need no Scene collider to remain real peers.
    /// Borrow their actual canonical body and full motion without installing,
    /// stepping or consuming any receipt. The host authenticates the full ID.
    pub fn car_peer_clear(&self,car:&Car,matrix:[[f64;4];4],other:&Car,other_matrix:[[f64;4];4])->Result<bool,Error>{
        use rapier3d_f64::parry::{bounding_volume::BoundingVolume,shape::{Cuboid,Shape}};
        self.current()?;
        let(shape,pose,_)=car_query_shape(car,matrix)?;
        let(peer,at,peer_bounds)=car_query_shape(other,other_matrix)?;
        let(centre,linear,angular)=if let Some(motion)=other.external_motion{
            if motion.owner!=self.stamp.0||motion.sequence!=self.stamp.1{return Err(Error::ForeignSource);}
            (glam::DVec3::from_array(other.origin),glam::DVec3::from_array(motion.linear_velocity),glam::DVec3::from_array(motion.angular_velocity))
        }else if let Some(physical)=&other.physical{
            let(p,v,w)=physical.query_motion(other).ok_or(Error::ForeignSource)?;
            (glam::DVec3::from_array(p),glam::DVec3::from_array(v),glam::DVec3::from_array(w))
        }else{(glam::DVec3::new(other_matrix[3][0],-other_matrix[3][2],other_matrix[3][1]),glam::DVec3::new(other.vx,other.vy,0.),glam::DVec3::new(0.,0.,other.w))};
        if !centre.is_finite()||!linear.is_finite()||!angular.is_finite(){return Err(Error::Invalid);}
        let offset=(peer_bounds.center()-Vector::new(centre.x,centre.z,-centre.y)).length();
        let sweep=placement_sweep(linear.length(),angular.length(),offset+peer_bounds.half_extents().length());
        if !sweep.is_finite(){return Err(Error::Invalid);}
        let expanded=Cuboid::new(shape.half_extents+Vector::splat(sweep));
        if !expanded.compute_aabb(&pose).intersects(&peer_bounds){return Ok(true);}
        Ok(rapier3d_f64::parry::query::contact(&pose,&expanded,&at,&peer,0.).map_err(|_|Error::Backend)?.is_none_or(|contact|contact.dist>0.))
    }
}
fn placement_sweep(linear:f64,angular:f64,radius:f64)->f64{(2.5*linear+angular*radius)*super::DT}
fn car_query_shape(car:&Car,matrix:[[f64;4];4])->Result<(rapier3d_f64::parry::shape::Cuboid,rapier3d_f64::math::Pose,rapier3d_f64::parry::bounding_volume::Aabb),Error>{
    use rapier3d_f64::{math::{Pose,Rotation},parry::shape::{Cuboid,Shape}};
    super::RigidPose::from_matrix(matrix)?;
    let super::actors::Primitive::Box{half,offset}=super::actors::Primitive::car_chassis(car)else{return Err(Error::Invalid)};
    let model=glam::DMat4::from_cols_array_2d(&matrix);let(scale,rotation,_)=model.to_scale_rotation_translation();
    if (scale-glam::DVec3::ONE).abs().max_element()>1e-8{return Err(Error::Invalid);}
    let centre=model.transform_point3(glam::DVec3::from_array(offset));
    let pose=Pose::from_parts(Vector::from_array(centre.to_array()),Rotation::from_array(rotation.to_array()));
    let shape=Cuboid::new(Vector::from_array(half));let bounds=shape.compute_aabb(&pose);Ok((shape,pose,bounds))
}
impl Scene {
    fn check_sealed_placement(&self, stamp: (u64, u64)) -> Result<(), Error> {
        self.check_epoch(stamp.0)?;
        if !self.r2_budget
            || stamp.1 == 0
            || !self.r2_pending_contacts()
            || self.r2_contacts_stamp()? != stamp
        {
            return Err(Error::ForeignSource);
        }
        Ok(())
    }
    /// A borrowed read-only capability for THIS sole solve. It cannot install,
    /// step, acknowledge or consume a contact, and cannot survive a Scene borrow.
    pub fn sealed_placement(&self, stamp: (u64, u64)) -> Result<SealedPlacement<'_>, Error> {
        self.check_sealed_placement(stamp)?;
        Ok(SealedPlacement { scene: self, stamp })
    }
    pub fn check_mission_search_region(
        &self,
        epoch: u64,
        bounds: [[f64; 2]; 2],
    ) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        if !self.r2_budget || self.r2.as_ref().is_none_or(|r| r.pending) {
            return Err(Error::ForeignSource);
        }
        self.placement_region_geometry(bounds, true)
    }
    // A mission search can span a permanent gap. Only its indexed cells
    // can require a chunk. Concrete shapes always use the strict path.
    fn placement_region_geometry(&self, bounds: [[f64; 2]; 2], search: bool) -> Result<(), Error> {
        if bounds.into_iter().flatten().any(|n| !n.is_finite())
            || bounds[0][0] > bounds[1][0]
            || bounds[0][1] > bounds[1][1]
        {
            return Err(Error::Invalid);
        }
        let lo = [
            ((bounds[0][0] + self.map.origin[0]) / self.map.tile).floor() as i64,
            ((bounds[0][1] + self.map.origin[1]) / self.map.tile).floor() as i64,
        ];
        let hi = [
            ((bounds[1][0] + self.map.origin[0]) / self.map.tile).floor() as i64,
            ((bounds[1][1] + self.map.origin[1]) / self.map.tile).floor() as i64,
        ];
        if hi[0] - lo[0] > 2 || hi[1] - lo[1] > 2 {
            return Err(Error::Limit);
        }
        if lo.into_iter().chain(hi).any(|n|n<i64::from(i32::MIN)||n>i64::from(i32::MAX))
        {
            return Err(Error::Outside(bounds[0]));
        }
        for i in lo[0]..=hi[0] {
            for j in lo[1]..=hi[1] {
                let tile = sop_world::streaming::TileId(i as i32, j as i32);
                if self.pins.tile_interior(tile).and_then(|p| self.pins.at(p)) != Some(tile) {
                    if search { continue; }
                    return Err(Error::Outside(bounds[0]));
                }
                if !self
                        .chunks
                        .iter()
                        .any(|c| c.ticket.tile == tile && self.expected.contains(&c.ticket))
                {
                    return Err(Error::Support(tile));
                }
            }
        }
        Ok(())
    }
    pub fn car_placement_clear(
        &self,
        epoch: u64,
        car: &Car,
        matrix: [[f64; 4]; 4],
    ) -> Result<bool, Error> {
        self.check_epoch(epoch)?;
        if !self.r2_budget || self.r2.as_ref().is_none_or(|r| r.pending) {
            return Err(Error::ForeignSource);
        }
        self.placement_geometry(car, matrix, false)
    }
    fn placement_geometry(
        &self,
        car: &Car,
        matrix: [[f64; 4]; 4],
        sealed: bool,
    ) -> Result<bool, Error> {
        use rapier3d_f64::{
            parry::{
                bounding_volume::BoundingVolume,
                shape::{Cuboid, Shape},
            },
        };
        let(shape,pose,bounds)=car_query_shape(car,matrix)?;
        self.placement_region_geometry([
            [bounds.mins.x, -bounds.maxs.z],
            [bounds.maxs.x, -bounds.mins.z],
        ], false)?;
        for (handle, collider) in self.backend.world.colliders.iter() {
            if !collider.is_enabled() {
                continue;
            }
            // PlayerAir's physical body is query-only, rather than a solved
            // collider. Use its authenticated real hull, never its coarse sensor.
            let air = sealed
                && collider.is_sensor()
                && self.r2.as_ref().is_some_and(|r|r.player_air_collider(handle));
            if collider.is_sensor() && !air {
                continue;
            }
            let parent = collider.parent().map(|h| &self.backend.world.bodies[h]);
            if parent.is_some_and(|b| !b.is_enabled()) {
                continue;
            }
            let at = if let Some(body) = parent {
                if air {
                    *body.position()
                } else {
                    *body.position() * *collider.position_wrt_parent().ok_or(Error::Backend)?
                }
            } else {
                *collider.position()
            };
            let peer: &dyn Shape = if air {
                self.player_air_hull
                    .as_ref()
                    .ok_or(Error::ForeignSource)?
                    .query_shape()
            } else {
                collider.shape()
            };
            let peer_bounds = peer.compute_aabb(&at);
            let sweep = if sealed {
                parent.map_or(0., |b| {
                    let offset = (peer_bounds.center() - b.translation()).length();
                    placement_sweep(b.linvel().length(),b.angvel().length(),offset+peer_bounds.half_extents().length())
                })
            } else {
                0.
            };
            if !sweep.is_finite() {
                return Err(Error::Invalid);
            }
            let expanded = Cuboid::new(shape.half_extents + Vector::splat(sweep));
            let expanded_bounds = expanded.compute_aabb(&pose);
            if !expanded_bounds.intersects(&peer_bounds) {
                continue;
            }
            if let Some(contact) =
                rapier3d_f64::parry::query::contact(&pose, &expanded, &at, peer, 0.)
                    .map_err(|_| Error::Backend)?
            {
                if contact.dist > 0. {
                    continue;
                }
                // Only genuine shallow underside support is free. Expanding a
                // moving peer never turns its intrusion into allowed support.
                let support = sweep == 0.
                    && !air
                    && super::raycast_vehicle::support_collider(handle, collider)
                    && contact.normal1.y < -0.7
                    && contact.dist >= -0.01
                    && contact.point1.y <= bounds.mins.y + 0.02;
                if !support {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::vehicle::{self, BodyStyle, FourWheelClass};

    #[test]
    fn captured_manual_tram_proxies_keep_real_contacts_and_prop_queries() {
        // R33 receipt1796337171773-25272, actual finite Police41:g1 and
        // legacy Hatch13:g3/Estate76:g1. The old16m satellite included all3.
        let cop = Car::from_profile(
            vehicle::profile_with_style(FourWheelClass::Police, BodyStyle::PoliceCity, None)
                .unwrap(),
            -4363.890306944491,
            2397.4151930355993,
            0.462103577691096,
        )
        .unwrap();
        let hatch = Car::new(-4361.217072992434, 2394.829378057764, 3.1772347823506806);
        let estate = Car::from_profile(
            vehicle::profile(FourWheelClass::Estate, None).unwrap(),
            -4355.445968525971,
            2396.0759046718154,
            3.1744493366423887,
        )
        .unwrap();
        let finite = [(&cop, Some(12.308528833952982))];
        assert!(!driver::proxy_relevant(
            &hatch,
            Some(12.296225893293132),
            std::iter::empty()
        ));
        assert!(driver::proxy_relevant(
            &hatch,
            Some(12.296225893293132),
            finite
        ));
        assert!(!driver::proxy_relevant(
            &estate,
            Some(12.300460835533732),
            finite
        ));

        // A real retained prop can still require the otherwise-irrelevant car.
        // Fixed -> dynamic -> sleeping uses the SAME physical collider/query.
        let mut backend = Backend::new();
        let assets = super::super::bins::Assets::prepare(std::sync::Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap();
        let foot = Vector::new(estate.x, 12.300460835533732, -estate.y);
        let prop = backend.insert_prop(
            assets.half(),
            (foot + Vector::from_array(assets.centre())).to_array(),
            [0., 0., 0., 1.],
            super::super::bins::MASS,
        );
        let centre = Vector::new(estate.x, 12.300460835533732, -estate.y);
        let radius = driver::contact_radius(&estate);
        assert!(prop_relevant(&backend, prop.collider, centre, radius).unwrap());
        let fixed=ParkedSweeps::capture(&backend,std::iter::once(prop)).unwrap();
        assert!(!fixed.relevant(centre,radius).unwrap());
        backend.world.bodies[prop.body]
            .set_body_type(rapier3d_f64::prelude::RigidBodyType::Dynamic, true);
        backend.world.bodies[prop.body].sleep();
        let sleeping=ParkedSweeps::capture(&backend,std::iter::once(prop)).unwrap();
        for offset in 0..80{
            let at=centre+Vector::X*(offset as f64/10.);
            assert_eq!(sleeping.relevant(at,radius),prop_relevant(&backend,prop.collider,at,radius));
        }
        assert!(ParkedSweeps::capture(&backend,std::iter::repeat_n(prop,64)).is_some());
        let cap = super::super::NATIVE_R2_PROP_CAPACITY;
        let dense = ParkedSweeps::capture(&backend,std::iter::repeat_n(prop,cap)).unwrap();
        assert_eq!(dense.relevant(centre,radius), Ok(true));
        assert!(ParkedSweeps::capture(&backend,std::iter::repeat_n(prop,cap+1)).is_none());
        assert!(prop_relevant(&backend, prop.collider, centre, radius).unwrap());
        assert!(!prop_relevant(&backend, prop.collider, centre + Vector::X * 16., radius).unwrap());
    }
}
