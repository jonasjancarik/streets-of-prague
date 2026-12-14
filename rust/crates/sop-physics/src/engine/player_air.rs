//! One authenticated immutable body hull, shared by all actual player Choppers.
//! Source supplies control intent; these read-only casts use the SAME Scene's
//! currently admitted static geometry. They never run another collision pipeline.
use super::{Error, Scene};
use rapier3d_f64::{
    math::{Pose, Rotation, Vector},
    parry::{
        bounding_volume::{Aabb, BoundingVolume},
        query::{NonlinearRigidMotion, cast_shapes_nonlinear},
        shape::ConvexPolyhedron,
    },
    prelude::SharedShape,
};
use sop_core::helicopter::{BodyPose, Key, Snapshot, Sweep};
use sop_world::models::{
    ModelIdentity,
    police_air::{BodySource, PreparedPoliceAir},
};
use std::mem::{size_of, size_of_val};

/// Existing cold Parry construction ceiling, separately prepaid from retained
/// Scene shapes. The authentic body has7718 inputs and a270-vertex hull.
pub(super) const COOK_BYTES: usize = 64 * 1024 * 1024;
pub(super) struct Hull {
    owner: ModelIdentity,
    shape: SharedShape,
    radius: f64,
    bytes: usize,
}
impl Hull {
    pub(super) fn query_shape(&self)->&dyn rapier3d_f64::parry::shape::Shape{self.shape.as_ref()}

    pub fn bytes(&self) -> usize {
        self.bytes
    }
    pub fn radius(&self) -> f64 {
        self.radius
    }
    fn prepare(source: &PreparedPoliceAir, body: &BodySource) -> Result<Self, Error> {
        if !body.owned_by(source) || !(4..=8192).contains(&body.points().len()) {
            return Err(Error::ForeignSource);
        }
        let mut points = Vec::new();
        points
            .try_reserve_exact(body.points().len())
            .map_err(|_| Error::Limit)?;
        if points.capacity() != body.points().len() {
            return Err(Error::Limit);
        }
        let mut radius = 0_f64;
        for point in body.points() {
            let point = Vector::from_array(*point);
            if !point.is_finite() {
                return Err(Error::Invalid);
            }
            radius = radius.max(point.length());
            points.push(point);
        }
        if !(0. ..=10.).contains(&radius) || radius == 0. {
            return Err(Error::Limit);
        }
        let hull = ConvexPolyhedron::from_convex_hull(&points).ok_or(Error::Invalid)?;
        // Pinned Parry's convex producer uses eight retained Vecs. Public
        // adjacency slices omit edges_adj_to_vertex; it has the same number
        // of entries as faces_adj_to_vertex. Two times lengths conservatively
        // covers producer Vec growth;4096 covers allocator/Arc metadata.
        let arrays = size_of_val(hull.points())
            + size_of_val(hull.vertices())
            + size_of_val(hull.edges())
            + size_of_val(hull.faces())
            + size_of_val(hull.vertices_adj_to_face())
            + size_of_val(hull.edges_adj_to_face())
            + 2 * size_of_val(hull.faces_adj_to_vertex());
        let bytes = size_of::<ConvexPolyhedron>() + 2 * arrays + 4096;
        if bytes
            .checked_add(points.capacity() * size_of::<Vector>())
            .is_none_or(|n| n > COOK_BYTES)
        {
            return Err(Error::Limit);
        }
        Ok(Self {
            owner: source.identity(),
            shape: SharedShape::new(hull),
            radius,
            bytes,
        })
    }
}
pub(super) fn pose(value: BodyPose) -> Result<Pose, Error> {
    if !value
        .point
        .into_iter()
        .chain([value.heading, value.pitch, value.roll])
        .all(f64::is_finite)
    {
        return Err(Error::Invalid);
    }
    let rotation =
        glam::DQuat::from_euler(glam::EulerRot::YZX, value.heading, value.pitch, value.roll);
    Ok(Pose::from_parts(
        Vector::new(value.point[0], value.point[2], -value.point[1]),
        Rotation::from_array(rotation.to_array()),
    ))
}
impl Scene {
    pub fn player_air_geometry_revision(&self) -> u64 {
        self.backend.source_revision
    }
    pub fn player_air_relevant(
        &self,
        epoch: u64,
        sequence: u64,
        key: Key,
        point: [f64; 2],
    ) -> Result<bool, Error> {
        self.check_epoch(epoch)?;
        if u64::from(key.epoch()) != epoch {
            return Err(Error::ForeignSource);
        }
        self.person_queries
            .as_ref()
            .ok_or(Error::ForeignSource)?
            .unknown_relevant(
                &self.backend,
                point,
                4.,
                self.r2
                    .as_ref()
                    .and_then(|r| r.player_air_body(key))
                    .map(|b| b.collider),
                epoch,
                sequence,
            )
    }
    /// Full Source body intent, not a velocity override after the solver. The
    /// cylinder is a query-only primitive; static casts use the real body hull.
    pub fn player_air_query(
        key: Key,
        from: Snapshot,
        to: Snapshot,
    ) -> Result<super::actors::Snapshot, Error> {
        if !from.validate() || !to.validate() {
            return Err(Error::Invalid);
        }
        Ok(super::actors::Snapshot {
            key: super::actors::Key::PlayerAir(key),
            primitive: super::actors::Primitive::Cylinder {
                radius: 1.3,
                half_height: 1.5,
                offset: 1.5,
            },
            matrix: glam::DMat4::from_rotation_translation(
                glam::DQuat::from_rotation_y(from.heading),
                glam::DVec3::new(from.point[0], from.z, -from.point[1]),
            )
            .to_cols_array_2d(),
            velocity: [
                (to.point[0] - from.point[0]) / super::DT,
                (to.z - from.z) / super::DT,
                -(to.point[1] - from.point[1]) / super::DT,
            ],
            angular_velocity: [0., (to.heading - from.heading) / super::DT, 0.],
            mass: 0.,
        })
    }
    pub fn player_air_readback(
        &self,
        epoch: u64,
        sequence: u64,
        key: Key,
        expected: Snapshot,
    ) -> bool {
        let Some(r) = &self.r2 else {
            return false;
        };
        if epoch != self.epoch
            || u64::from(key.epoch()) != epoch
            || !r.pending_sequence(sequence)
            || sequence != self.steps
            || !expected.validate()
        {
            return false;
        }
        let Some(body) = r.player_air_body(key) else {
            return false;
        };
        let rigid = &self.backend.world.bodies[body.body];
        let expected_position = Vector::new(expected.point[0], expected.z, -expected.point[1]);
        let expected_rotation = glam::DQuat::from_rotation_y(expected.heading);
        (rigid.translation() - expected_position).length_squared() < 1e-14
            && glam::DQuat::from_array(rigid.rotation().to_array())
                .dot(expected_rotation)
                .abs()
                > 1. - 1e-10
    }
    pub const fn player_air_cook_bytes() -> usize {
        COOK_BYTES
    }
    pub fn player_air_body_ready(
        &self,
        epoch: u64,
        source: &PreparedPoliceAir,
        body: &BodySource,
    ) -> bool {
        self.epoch == epoch
            && self
                .player_air_hull
                .as_ref()
                .is_some_and(|h| source.owns(&h.owner) && body.owned_by(source))
    }
    /// State validates the real same-cache COOK_BYTES permit before calling.
    /// GPU-only recovery reuses this owner and cannot rebuild/reset flight.
    pub fn prepare_player_air_body(
        &mut self,
        epoch: u64,
        source: &PreparedPoliceAir,
        body: &BodySource,
    ) -> Result<(), Error> {
        self.prepare_player_air_body_funded(epoch,source,body,None)
    }
    pub fn prepare_player_air_body_funded(&mut self,epoch:u64,source:&PreparedPoliceAir,body:&BodySource,funding:super::ShapeFunding<'_>)->Result<(),Error>{
        self.check_epoch(epoch)?;
        if let Some(old) = &self.player_air_hull {
            return if source.owns(&old.owner) && body.owned_by(source) {
                Ok(())
            } else {
                Err(Error::ForeignSource)
            };
        }
        if !self.r2_budget || self.r2.as_ref().is_some_and(|r| r.pending) {
            return Err(Error::ForeignSource);
        }
        let hull = Hull::prepare(source, body)?;
        let target=self.status().shape_reservation_bytes.checked_add(hull.bytes).ok_or(Error::Limit)?;
        let shape_credit=if let Some((cache,scope))=funding{self.pending_shape_credit(cache,scope,target)?}else{None};
        if self
            .status()
            .shape_reservation_bytes
            .checked_add(hull.bytes)
            .is_none_or(|n| n > self.limits.shape_bytes+shape_credit.as_ref().map_or(0,|p|p.bytes()))
        {
            return Err(Error::Limit);
        }
        self.retain_shape_credit(shape_credit);
        self.player_air_hull = Some(Box::new(hull));
        self.trim_shape_credit();
        Ok(())
    }
    pub fn cast_player_air(
        &self,
        epoch: u64,
        key: Key,
        from: BodyPose,
        to: BodyPose,
    ) -> Result<Option<Sweep>, Error> {
        self.check_epoch(epoch)?;
        if u64::from(key.epoch()) != epoch
            || !self.r2_budget
            || self.r2.as_ref().is_some_and(|r| r.pending)
        {
            return Err(Error::ForeignSource);
        }
        let hull = self.player_air_hull.as_ref().ok_or(Error::ForeignSource)?;
        let start = pose(from)?;
        let end = pose(to)?;
        self.cast_air_static(epoch, hull.shape.as_ref(), hull.radius, start, end, None)
    }
    pub fn cast_flight_person(
        &self,
        epoch: u64,
        from: &super::actors::Snapshot,
        to: &super::actors::Snapshot,
        support: Option<f64>,
    ) -> Result<Option<Sweep>, Error> {
        use super::actors::{Key as ActorKey, Primitive};
        if from.key != ActorKey::Walker
            || to.key != ActorKey::Walker
            || from.primitive != to.primitive
            || from.mass != 0.
            || to.mass != 0.
        {
            return Err(Error::ForeignSource);
        }
        super::RigidPose::from_matrix(from.matrix)?;
        super::RigidPose::from_matrix(to.matrix)?;
        let Primitive::Capsule {
            radius,
            half_segment,
            offset,
        } = from.primitive
        else {
            return Err(Error::ForeignSource);
        };
        if !radius.is_finite()
            || radius <= 0.
            || radius > 1.
            || !half_segment.is_finite()
            || !(0. ..=3.).contains(&half_segment)
            || !offset.is_finite()
        {
            return Err(Error::Invalid);
        }
        let shape = rapier3d_f64::parry::shape::Capsule::new_y(half_segment, radius);
        let convert = |matrix: &[[f64; 4]; 4]| {
            let (_, q, t) = glam::DMat4::from_cols_array_2d(matrix).to_scale_rotation_translation();
            Pose::from_parts(
                Vector::from_array((t + q * glam::DVec3::new(0., offset, 0.)).to_array()),
                Rotation::from_array(q.to_array()),
            )
        };
        self.cast_air_static(
            epoch,
            &shape,
            radius + half_segment + offset.abs(),
            convert(&from.matrix),
            convert(&to.matrix),
            support,
        )
    }
    /// Only a genuine solver impulse on this exact flight request may
    /// replace its free-flight prediction. The host checks the resulting
    /// endpoint against the same pending step before accepting any motion.
    pub fn flight_contact_motion(&self,epoch:u64,sequence:u64,input:&super::actors::Snapshot)
        ->Option<([f64;3],[f64;3])>{
        self.check_epoch(epoch).ok()?;
        let r=self.r2.as_ref()?;
        if !r.pending_sequence(sequence)||sequence!=self.steps{return None;}
        let (source,body)=r.walker_body()?;
        if source.key!=input.key || source.primitive!=input.primitive || input.mass!=0.
            || source.matrix!=input.matrix || source.velocity!=input.velocity || source.angular_velocity!=input.angular_velocity {
            return None;
        }
        let world=&self.backend.world;
        if !world.contact_pairs_with(body.collider).any(|p|p.solver_manifolds().iter().any(|m|
            m.points.iter().any(|p|p.data.impulse.is_finite() && p.data.impulse>0.))) {return None;}
        let rb=&world.bodies[body.body];
        (rb.is_dynamic()&&rb.translation().is_finite()&&rb.linvel().is_finite())
            .then(||(rb.translation().to_array(),rb.linvel().to_array()))
    }
    pub fn flight_person_readback(
        &self,
        epoch: u64,
        sequence: u64,
        expected: &super::actors::Snapshot,
    ) -> bool {
        if self.check_epoch(epoch).is_err() || expected.key != super::actors::Key::Walker {
            return false;
        }
        let Some(r) = &self.r2 else {
            return false;
        };
        if !r.pending_sequence(sequence) || sequence != self.steps {
            return false;
        }
        let Some((source, body)) = r.walker_body() else {
            return false;
        };
        if source.primitive != expected.primitive {
            return false;
        }
        let rb = &self.backend.world.bodies[body.body];
        let (_, rotation, translation) =
            glam::DMat4::from_cols_array_2d(&expected.matrix).to_scale_rotation_translation();
        (rb.translation() - Vector::from_array(translation.to_array())).length_squared() < 1e-14
            && glam::DQuat::from_array(rb.rotation().to_array())
                .dot(rotation)
                .abs()
                > 1. - 1e-10
    }
    fn cast_air_static(
        &self,
        epoch: u64,
        shape: &dyn rapier3d_f64::parry::shape::Shape,
        radius: f64,
        start: Pose,
        end: Pose,
        support: Option<f64>,
    ) -> Result<Option<Sweep>, Error> {
        self.check_epoch(epoch)?;
        if !self.r2_budget
            || self.r2.as_ref().is_some_and(|r| r.pending)
            || !radius.is_finite()
            || radius <= 0.
            || support.is_some_and(|h| !h.is_finite())
        {
            return Err(Error::ForeignSource);
        }
        let radius = Vector::splat(radius);
        // This swept sphere encloses every intermediate attitude of the actual
        // hull. It is only a conservative candidate test, never a collider.
        let region = Aabb::new(
            start.translation.min(end.translation) - radius,
            start.translation.max(end.translation) + radius,
        );
        let lo = [
            ((region.mins.x + self.map.origin[0]) / self.map.tile).floor() as i64,
            ((-region.maxs.z + self.map.origin[1]) / self.map.tile).floor() as i64,
        ];
        let hi = [
            ((region.maxs.x + self.map.origin[0]) / self.map.tile).floor() as i64,
            ((-region.mins.z + self.map.origin[1]) / self.map.tile).floor() as i64,
        ];
        if hi[0] - lo[0] > 2 || hi[1] - lo[1] > 2 {
            return Err(Error::Limit);
        }
        for i in lo[0]..=hi[0] {
            for j in lo[1]..=hi[1] {
                if i<i64::from(i32::MIN)||j<i64::from(i32::MIN)||i>i64::from(i32::MAX)||j>i64::from(i32::MAX)
                {
                    continue;
                }
                let tile = sop_world::streaming::TileId(i as i32, j as i32);
                if !self.map.contains_tile(tile){continue;}
                // Known absent/outside Source tiles contain no static body. Indexed
                // missing geometry is a demand/hold, never evidence of clear sky.
                let centre = [
                    (i as f64 + 0.5) * self.map.tile - self.map.origin[0],
                    (j as f64 + 0.5) * self.map.tile - self.map.origin[1],
                ];
                if self.pins.at(centre) == Some(tile)
                    && !self
                        .chunks
                        .iter()
                        .any(|c| c.ticket.tile == tile && self.expected.contains(&c.ticket))
                {
                    return Err(Error::Support(tile));
                }
            }
        }
        let delta = glam::DQuat::from_array(end.rotation.to_array())
            * glam::DQuat::from_array(start.rotation.to_array()).inverse();
        let angular = Vector::from_array(delta.to_scaled_axis().to_array());
        let motion = NonlinearRigidMotion::new(
            start,
            Vector::ZERO,
            end.translation - start.translation,
            angular,
        );
        let mut closest: Option<Sweep> = None;
        for (_, collider) in self.backend.world.colliders.iter() {
            if !collider.is_enabled()
                || collider.is_sensor()
                || (collider.user_data >> 64)
                    == u128::from(super::raycast_vehicle::SOURCE_ROOT_PROXY_TAG)
            {
                continue;
            }
            let at = if let Some(parent) = collider.parent() {
                let body = &self.backend.world.bodies[parent];
                if !body.is_fixed() || !body.is_enabled() {
                    continue;
                }
                *body.position() * *collider.position_wrt_parent().ok_or(Error::Backend)?
            } else {
                *collider.position()
            };
            if !region.intersects(&collider.shape().compute_aabb(&at)) {
                continue;
            }
            let hit = cast_shapes_nonlinear(
                &motion,
                shape,
                &NonlinearRigidMotion::constant_position(at),
                collider.shape(),
                0.,
                1.,
                // Source pads place the model origin at their actual surface,
                // not at a hull support offset. Permit separation from initial
                // support overlap; a closing/re-entering sweep still blocks.
                false,
            )
            .map_err(|_| Error::Backend)?;
            if let Some(hit) = hit {
                let normal = at.rotation * hit.normal2;
                // A canonical Source landing deliberately places the actor's
                // origin on its authenticated floor. The conservative capsule
                // can extend slightly below it; that actual upward support
                // contact is permitted, while walls/other heights still cast.
                if support.is_some_and(|h| {
                    normal.y > 0.7 && (at.transform_point(hit.witness2).y - h).abs() < 0.05
                }) {
                    continue;
                }
                let candidate = Sweep {
                    fraction: hit.time_of_impact,
                    normal: [normal.x, -normal.z, normal.y],
                };
                if !candidate.fraction.is_finite() || !normal.is_finite() {
                    return Err(Error::Backend);
                }
                if closest.is_none_or(|old| candidate.fraction < old.fraction) {
                    closest = Some(candidate);
                }
            }
        }
        Ok(closest)
    }
}

#[cfg(test)]
#[path="player_air_tests.rs"]
mod tests;
