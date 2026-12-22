//! Private Windows R2 experiment. Rapier replaces solver manifolds on the next
//! solve. Preserve only actual impulses, their anchors and the two player poses.
//! No second source scheduler, body ownership, readback or gameplay clock.
use super::{Backend, ColliderHandle, DT, RigidBodyHandle, SolverPoints, Vector};
use super::super::Error;
use sop_core::city_identity::CityActorId;

pub(crate) fn enabled() -> bool {
    #[cfg(windows)]
    {
        static FLAG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *FLAG.get_or_init(|| std::env::var_os("SOP_RAPIER_SUBSTEPS").as_deref()
            == Some(std::ffi::OsStr::new("2")))
    }
    #[cfg(not(windows))]
    false
}

type Matrix = [[f64; 4]; 4];
type Pose = (Option<CityActorId>, RigidBodyHandle, Matrix);
const POINTS: usize = 2048;

// One fixed allocation per opt-in Scene. Exact contact identities still use
// both generation bits; the two slot indices only accelerate pair searches.
struct Point {
    a: ColliderHandle,
    b: ColliderHandle,
    faces: [u32; 2],
    at: [Vector; 2],
    lever: [Vector; 2],
    normal: Vector,
    impulse: f64,
    ordinal: u16,
    group: u16,
}

pub(crate) struct Split {
    points: Vec<Point>,
    poses: [Option<Pose>; 2],
    step: Option<u64>,
}

pub(crate) fn reservation() -> usize {
    if enabled() {
        size_of::<Split>() + POINTS * size_of::<Point>() + 4 * size_of::<usize>()
    } else {
        0
    }
}

impl Split {
    pub(crate) fn new() -> Box<Self> {
        Box::new(Self {
            points: Vec::with_capacity(POINTS),
            poses: [None, None],
            step: None,
        })
    }
}

fn key(a: ColliderHandle, b: ColliderHandle) -> (u32, u32) {
    let (a, b) = (a.into_raw_parts().0, b.into_raw_parts().0);
    (a.min(b), a.max(b))
}

pub(crate) struct Hit {
    pub other: ColliderHandle,
    pub point: Vector,
    pub normal: Vector,
    pub lever: Vector,
    pub other_lever: Vector,
    pub impulse: f64,
    pub face: u32,
    pub group: u16,
}

impl Point {
    fn view(&self, from: ColliderHandle) -> Hit {
        let i = usize::from(from == self.b);
        Hit {
            other: if i == 0 { self.b } else { self.a },
            point: self.at[i],
            normal: if i == 0 { self.normal } else { -self.normal },
            lever: self.lever[i],
            other_lever: self.lever[1-i],
            impulse: self.impulse,
            face: self.faces[1-i],
            group: self.group,
        }
    }
}

#[derive(Default)]
pub(crate) struct Totals {
    pub total: f64,
    pub largest: f64,
    pub closing: f64,
    pub point: Vector,
    pub impulse: Vector,
    pub normal: Vector,
    pub incoming: Vector,
    pub other_incoming: Vector,
}

impl Backend {
    /// Seed the existing single receipt for this pair with first-half
    /// observations. Use the same sealed incoming motion as the city tick.
    pub(crate) fn early_totals(
        &self, a: ColliderHandle, b: ColliderHandle,
        (va, wa): (Vector, Vector), (vb, wb): (Vector, Vector),
    ) -> Totals {
        let mut out = Totals::default();
        let mut previous = None;
        let mut sum = 0.;
        for h in self.early_hits(a,b) {
            if previous != Some(h.group) {
                previous = Some(h.group);
                sum = 0.;
            }
            let av = va + wa.cross(h.lever);
            let bv = vb + wb.cross(h.other_lever);
            out.closing = out.closing.max((av - bv).dot(h.normal).max(0.));
            out.incoming += av * h.impulse;
            out.other_incoming += bv * h.impulse;
            out.point += h.point * h.impulse;
            out.impulse += h.normal * h.impulse;
            out.total += h.impulse;
            sum += h.impulse;
            if sum > out.largest {
                out.normal = h.normal;
                out.largest = sum;
            }
        }
        out
    }

    pub(crate) fn begin_r2_tick(&mut self) {
        if let Some(s) = &mut self.split {
            s.points.clear();
            s.poses = [None, None];
            s.step = None;
            self.world.integration_parameters.dt = DT * 0.5;
        }
    }

    pub(crate) fn second_half(&self) -> bool {
        self.split.as_ref().is_some_and(|s| s.step.is_some())
    }

    pub(crate) fn midpoint(&self, step: u64, id: Option<CityActorId>, body: RigidBodyHandle)
        -> Option<Matrix>
    {
        let split = self.split.as_ref()?;
        if split.step != Some(step) { return None; }
        let (owner, handle, m) = split.poses[usize::from(id.is_some())]?;
        (owner == id && handle == body && self.world.bodies.contains(body)).then_some(m)
    }

    /// The caller treats any failure here as a terminal partial solve. Never
    /// lose an effect silently or retry an already integrated half tick.
    pub(crate) fn save_first_half(
        &mut self, step: u64, original: Option<RigidBodyHandle>,
        owned: Option<(CityActorId, RigidBodyHandle)>,
    ) -> Result<(), Error> {
        if !self.finite() { return Err(Error::BackendAt("nonfinite first Rapier substep")); }
        let split = self.split.as_mut().ok_or(Error::Backend)?;
        split.step = Some(step);
        for (owner, h) in original.map(|h| (None, h)).into_iter()
            .chain(owned.map(|(id, h)| (Some(id), h)))
        {
            let b = &self.world.bodies[h];
            let matrix = glam::DMat4::from_rotation_translation(
                glam::DQuat::from_array(b.rotation().to_array()),
                glam::DVec3::from_array(b.translation().to_array()),
            );
            split.poses[usize::from(owner.is_some())] = Some((owner,h,matrix.to_cols_array_2d()));
        }
        for pair in self.world.narrow_phase.contact_pairs() {
            let (a, b) = (pair.collider1, pair.collider2);
            let (Some(ca), Some(cb)) = (self.world.colliders.get(a), self.world.colliders.get(b))
                else { continue };
            // Sleeping pairs may retain a previous solve's impulses. No
            // dynamic participant means no new momentum transfer.
            if ![ca, cb].iter().any(|c| c.parent().is_some_and(|h| {
                let body = &self.world.bodies[h];
                body.is_dynamic() && !body.is_sleeping()
            })) { continue; }
            for m in pair.solver_manifolds() {
                let mut seen = SolverPoints::default();
                let group = split.points.len() as u16;
                for sc in &m.data.solver_contacts {
                    let i = (sc.contact_id[0] & 0x7fff_ffff) as usize;
                    if !seen.insert(i, m.points.len())? { continue; }
                    let p = &m.points[i];
                    let impulse = p.data.impulse;
                    if impulse == 0. { continue; }
                    if !impulse.is_finite() || impulse < 0. {
                        return Err(Error::BackendAt("first Rapier substep impulse"));
                    }
                    if split.points.len() == POINTS {
                        return Err(Error::BackendAt("first Rapier substep contact capacity"));
                    }
                    split.points.push(Point {
                        a, b, faces:[m.subshape1,m.subshape2], impulse, group,
                        ordinal:split.points.len() as u16,
                        normal:m.data.normal,
                        at:[ca.position().transform_point(p.local_p1), cb.position().transform_point(p.local_p2)],
                        lever:[p.data.solver_dp1,p.data.solver_dp2],
                    });
                }
            }
        }
        split.points.sort_unstable_by_key(|p| (key(p.a,p.b), p.ordinal));
        Ok(())
    }

    fn points(&self) -> &[Point] {
        self.split.as_ref().map_or(&[], |s| s.points.as_slice())
    }

    pub(crate) fn early_hits(&self, a: ColliderHandle, b: ColliderHandle)
        -> impl Iterator<Item=Hit> + '_
    {
        let points = self.points();
        let k = key(a,b);
        let start = points.partition_point(|p| key(p.a,p.b) < k);
        points[start..].iter().take_while(move |p| key(p.a,p.b) == k)
            .filter(move |p| (p.a == a && p.b == b) || (p.a == b && p.b == a))
            .map(move |p| p.view(a))
    }

    pub(crate) fn early_contacts(&self, a: ColliderHandle) -> impl Iterator<Item=Hit> + '_ {
        self.points().iter().filter(move |p| p.a == a || p.b == a).map(move |p| p.view(a))
    }

    /// A solver impulse is already integrated over its substep. Keep both
    /// sums, even for one persistent pair. Each group is one actual manifold.
    pub(crate) fn surface_hits(&self, a: ColliderHandle, b: ColliderHandle)
        -> impl Iterator<Item=Result<Hit, Error>> + '_
    {
        let pair = self.world.narrow_phase.contact_pair(a, b);
        self.early_hits(a,b).map(Ok).chain(pair.into_iter().flat_map(move |pair| {
            let first = pair.collider1 == a;
            pair.solver_manifolds().iter().flat_map(move |m| {
                m.data.solver_contacts.iter().filter_map(move |sc| {
                    let i = (sc.contact_id[0] & 0x7fff_ffff) as usize;
                    let Some(p) = m.points.get(i) else { return Some(Err(Error::Backend)); };
                    if p.data.impulse <= 0. { return None; }
                    let (local, lever, face, normal) = if first {
                        (p.local_p1, p.data.solver_dp1, m.subshape2, m.data.normal)
                    } else {
                        (p.local_p2, p.data.solver_dp2, m.subshape1, -m.data.normal)
                    };
                    Some(Ok(Hit {
                        other:b, group:0, normal, face, impulse:p.data.impulse, lever,
                        point:self.world.colliders[a].position().transform_point(local),
                        other_lever:Vector::ZERO,
                    }))
                })
            })
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::Body;
    use super::super::super::prop_impacts::{Motion, solved};
    use rapier3d_f64::prelude::{RigidBodyBuilder, ColliderBuilder};

    #[test]
    fn rapier_substeps_apply_one_impulse_one_force_duration_and_kinematic_motion() {
        let mut b = Backend::new();
        b.world.gravity = Vector::ZERO;
        let (body, _) = b.world.insert(RigidBodyBuilder::dynamic(),
            ColliderBuilder::ball(0.25).mass(2.));
        let (proxy, _) = b.world.insert(RigidBodyBuilder::kinematic_velocity_based()
            .translation(Vector::Y * 4.).linvel(Vector::X * 6.), ColliderBuilder::ball(0.25));
        b.split = Some(Split::new());
        b.begin_r2_tick();
        assert_eq!(b.world.integration_parameters.dt, DT * 0.5);
        b.world.bodies[body].apply_impulse(Vector::X * 8., true);
        b.world.bodies[body].add_force(Vector::Z * 12., true);
        b.step();
        b.save_first_half(7, Some(body), None).unwrap();
        let mid = b.midpoint(7, None, body).unwrap();
        assert!((mid[3][0] - 4. * DT * 0.5).abs() < 1e-10);
        assert!(b.midpoint(6, None, body).is_none());
        assert!(b.midpoint(7, None, proxy).is_none());
        b.step();
        let rb = &b.world.bodies[body];
        assert!((rb.linvel().x - 4.).abs() < 1e-10);
        assert!((rb.linvel().z - 6. * DT).abs() < 1e-10);
        assert!((rb.translation().x - 4. * DT).abs() < 1e-10);
        assert!((b.world.bodies[proxy].translation().x - 6. * DT).abs() < 1e-10);
        b.begin_r2_tick();
        assert!(b.midpoint(7,None,body).is_none());
    }

    #[test]
    fn rapier_substeps_sum_one_pair_and_retain_distinct_transient_contacts() {
        for same_pair in [true, false] {
            let mut b = Backend::new();
            b.world.gravity = Vector::ZERO;
            let (body, collider) = b.world.insert(
                RigidBodyBuilder::dynamic().linvel(Vector::X * 3.),
                ColliderBuilder::ball(0.5).mass(2.).restitution(0.));
            let moving = Body { body, collider };
            let mut wall = |y| {
                let (body, collider) = b.world.insert(
                    RigidBodyBuilder::fixed().translation(Vector::new(1.,y,0.)),
                    ColliderBuilder::cuboid(0.5,0.75,0.75));
                Body { body, collider }
            };
            let a = wall(0.);
            let other = if same_pair { a } else { wall(4.) };
            let am = Motion::sample(&b, moving).unwrap();
            let raw = |b:&Backend, wall: Body| b.world.narrow_phase
                .contact_pair(moving.collider,wall.collider).unwrap().total_impulse_magnitude();
            b.split = Some(Split::new());
            b.begin_r2_tick();
            b.step();
            let first = raw(&b,a);
            assert!(first > 0.);
            b.save_first_half(1, Some(body), None).unwrap();
            // Make the second solve hit either the same collider or a
            // different collider. The first pair can disappear completely.
            let rb = &mut b.world.bodies[body];
            rb.set_translation(if same_pair {Vector::ZERO} else {Vector::Y*4.}, true);
            rb.set_linvel(Vector::X*2.,true);
            b.step();
            let second = raw(&b,other);
            assert!(second > 0.);
            let receipt = |peer| solved(&b, moving, peer, am, Motion::default()).unwrap().unwrap();
            let expected = if same_pair { first+second } else { first };
            assert!((receipt(a).impulse.x - expected).abs() < 1e-8);
            if !same_pair {
                assert!((receipt(other).impulse.x - second).abs() < 1e-8);
                assert!(receipt(a).point.y.abs() < 0.05);
                assert!((receipt(other).point.y-4.).abs() < 0.05);
            }
            assert!(b.contact_candidates(moving.collider).may_contain(a.collider));
            assert!((b.surface_hits(moving.collider,a.collider)
                .map(|hit|hit.unwrap().impulse).sum::<f64>() - expected).abs() < 1e-8);
            b.begin_r2_tick();
            assert!(b.early_hits(a.collider, moving.collider).next().is_none());
        }
    }
}
