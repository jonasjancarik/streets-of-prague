//! Read-only contact/query selection; no actor, shape or motion authority changes.
use super::{Error, Scene, backend::Backend, driver};
use rapier3d_f64::{math::Vector, prelude::ColliderHandle};
use sop_core::driving::Car;

fn prop_relevant(
    backend: &Backend,
    collider: ColliderHandle,
    centre: Vector,
    radius: f64,
) -> Result<bool, Error> {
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
    let closest = centre.clamp(
        bounds.mins - Vector::splat(sweep),
        bounds.maxs + Vector::splat(sweep),
    );
    Ok((centre - closest).length_squared() <= radius * radius)
}

impl Scene {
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


// Proposed mission cars have no body yet. This query borrows the same canonical
// chassis and current accepted Scene geometry; it never installs or steps one.
impl Scene {
    pub fn check_car_placement_region(&self,epoch:u64,bounds:[[f64;2];2])->Result<(),Error>{
        self.check_epoch(epoch)?;
        if !self.r2_budget||self.r2.as_ref().is_none_or(|r|r.pending){return Err(Error::ForeignSource);}
        if bounds.into_iter().flatten().any(|n|!n.is_finite())||bounds[0][0]>bounds[1][0]||bounds[0][1]>bounds[1][1]{return Err(Error::Invalid);}
        let lo=[((bounds[0][0]+self.map.origin[0])/self.map.tile).floor()as i64,((bounds[0][1]+self.map.origin[1])/self.map.tile).floor()as i64];
        let hi=[((bounds[1][0]+self.map.origin[0])/self.map.tile).floor()as i64,((bounds[1][1]+self.map.origin[1])/self.map.tile).floor()as i64];
        if hi[0]-lo[0]>2||hi[1]-lo[1]>2{return Err(Error::Limit);}
        if lo.into_iter().any(|n|n<0)||hi[0]>=i64::from(self.map.cols)||hi[1]>=i64::from(self.map.rows){return Err(Error::Outside(bounds[0]));}
        for i in lo[0]..=hi[0]{for j in lo[1]..=hi[1]{
            let tile=sop_world::streaming::TileId(i as u32,j as u32);
            let centre=[(i as f64+0.5)*self.map.tile-self.map.origin[0],(j as f64+0.5)*self.map.tile-self.map.origin[1]];
            if self.pins.at(centre)==Some(tile)&&!self.chunks.iter().any(|c|c.ticket.tile==tile&&self.expected.contains(&c.ticket)){return Err(Error::Support(tile));}
        }}Ok(())
    }
    pub fn car_placement_clear(&self, epoch: u64, car: &Car, matrix: [[f64; 4]; 4]) -> Result<bool, Error> {
        use rapier3d_f64::{math::{Pose, Rotation}, parry::{bounding_volume::BoundingVolume, shape::Cuboid}};
        self.check_epoch(epoch)?;
        if !self.r2_budget || self.r2.as_ref().is_none_or(|r| r.pending) { return Err(Error::ForeignSource); }
        let snapshot = crate::native_r2_host::car_snapshot(crate::native_motion::Key::Foreground, car, matrix, true);
        let bounds = snapshot.query_aabb(0.)?;
        let super::actors::Primitive::Box { half, offset } = snapshot.primitive else { return Err(Error::Invalid); };
        let model = glam::DMat4::from_cols_array_2d(&matrix);
        let (scale, rotation, _) = model.to_scale_rotation_translation();
        if (scale - glam::DVec3::ONE).abs().max_element() > 1e-8 { return Err(Error::Invalid); }
        let centre = model.transform_point3(glam::DVec3::from_array(offset));
        let pose = Pose::from_parts(Vector::from_array(centre.to_array()), Rotation::from_array(rotation.to_array()));
        let shape = Cuboid::new(Vector::from_array(half));
        self.check_car_placement_region(epoch,[[bounds.mins.x,-bounds.maxs.z],[bounds.maxs.x,-bounds.mins.z]])?;
        for (handle, collider) in self.backend.world.colliders.iter() {
            if !collider.is_enabled() || collider.is_sensor() { continue; }
            let at = if let Some(parent)=collider.parent() {
                let body=&self.backend.world.bodies[parent];
                if !body.is_enabled() { continue; }
                *body.position() * *collider.position_wrt_parent().ok_or(Error::Backend)?
            } else { *collider.position() };
            if !bounds.intersects(&collider.shape().compute_aabb(&at)) { continue; }
            if let Some(contact)=rapier3d_f64::parry::query::contact(&pose,&shape,&at,collider.shape(),0.).map_err(|_|Error::Backend)? {
                if contact.dist>0. { continue; }
                // Only shallow support at the underside is allowed. A side,
                // wall, root/post proxy or deep terrain penetration is occupied.
                let support=super::raycast_vehicle::support_collider(handle,collider)
                    && contact.normal1.y < -0.7 && contact.dist >= -0.01
                    && contact.point1.y <= bounds.mins.y+0.02;
                if !support { return Ok(false); }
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
        backend.world.bodies[prop.body]
            .set_body_type(rapier3d_f64::prelude::RigidBodyType::Dynamic, true);
        backend.world.bodies[prop.body].sleep();
        assert!(prop_relevant(&backend, prop.collider, centre, radius).unwrap());
        assert!(!prop_relevant(&backend, prop.collider, centre + Vector::X * 16., radius).unwrap());
    }
}
