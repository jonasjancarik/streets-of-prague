//! One actual controlled city body, sharing the existing immutable close bank.
//! CPU wheel/plate state survives GPU recreation and never advances gameplay.
use super::*;
use crate::hatch::HatchAppearance;
use glam::DMat4;
use sop_world::models::avatar::{AvatarDriverSeats, AvatarSeat};

#[derive(Clone, Copy, PartialEq)]
pub struct DrivenInput {
    pub dents:dents::Dents,
    pub external:Option<sop_core::driving::ExternalMotion>,
    pub id: CityActorId,
    pub class: FourWheelClass,
    pub model: DMat4,
    pub paint: [f32; 4],
    pub lamps: u32,
    pub position: [f64; 2],
    pub heading: f64,
    pub steering: f64,
    pub travel: [f64; 4],
    pub doors: [f32; 4],
    pub occupied: bool,
    pub seated: bool,
    pub forward_speed: f64,
}
pub struct ControlledMotion {
    owner: ModelIdentity,
    id: CityActorId,
    class: FourWheelClass,
    motion: Option<HatchMotion>,
    near: bool,
}
pub struct DrivenInstance {
    pub(super) owner: ModelIdentity,
    pub(super) instance: Instance,
    pub(super) pose: Option<HatchPose>,
    pub(super) motion: Option<HatchMotion>,
    pub(super) camera: CameraUniform,
    pub(super) view: NearView,
    pub(super) input: DrivenInput,
    pub(super) external:crate::hatch::ExternalWheels,
}
impl ControlledMotion {
    pub fn new(
        source: &PreparedNearTraffic,
        id: CityActorId,
        class: FourWheelClass,
    ) -> Result<Self> {
        ensure!(source.get(class).is_some(), "actual controlled body absent");
        Ok(Self {
            owner: source.identity(),
            id,
            class,
            motion: None,
            near: false,
        })
    }
    pub fn id(&self) -> CityActorId {
        self.id
    }
    pub fn registration(&self) -> Option<u32> {
        self.motion.map(|m| m.registration())
    }
    pub fn external_history(&self)->bool{self.motion.is_some_and(|m|m.external_offset().is_some())}
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
    }
    pub fn prepare(
        &mut self,
        source: &PreparedNearTraffic,
        camera: Camera,
        aspect: f32,
        view: NearView,
        input: DrivenInput,
    ) -> Result<DrivenInstance> {
        self.prepare_picture(source, camera, aspect, view, input, None)
    }
    /// The displayed rotation may fall between solves. The history passed
    /// back to the city must still end on the same step as input.position.
    pub fn prepare_picture(
        &mut self,
        source: &PreparedNearTraffic,
        camera: Camera,
        aspect: f32,
        view: NearView,
        input: DrivenInput,
        accepted_phase: Option<f64>,
    ) -> Result<DrivenInstance> {
        ensure!(source.owns(&self.owner), "controlled motion model replaced");
        ensure!(
            input.id == self.id && input.class == self.class,
            "controlled motion body/lease changed"
        );
        view.validate()?;
        input.dents.validate()?;
        ensure!(
            !input.seated || input.occupied,
            "seated body must be occupied"
        );
        if let Some(id) = view.cockpit {
            ensure!(
                id == input.id
                    && input.occupied
                    && input.seated
                    && input.class.ordinary(),
                "cockpit body/occupied/seated proof mismatch"
            );
        }
        let body = source.get(self.class).context("controlled body missing")?;
        let uniform = CameraUniform::new(camera, aspect);
        ensure!(
            input.model.is_finite()
                && uniform
                    .view_projection
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite()),
            "controlled camera/model invalid"
        );
        let instance = Instance {
            id: self.id,
            class: self.class,
            model: input.model.as_mat4().to_cols_array_2d(),
            paint: input.paint,
            lamps: input.lamps,
            position: input.position,
            heading: input.heading,
            forward_speed: input.forward_speed,
            occupied: input.occupied,
            angular_velocity: 0.,
            wheel_picture: None,
        };
        super::super::validate_instance(super::super::Instance {
            class: self.class,
            model: instance.model,
            paint: instance.paint,
        })?;
        ensure!(
            input.paint[3] == 1.
                && input
                    .position
                    .iter()
                    .chain([&input.heading, &input.steering, &input.forward_speed])
                    .chain(input.travel.iter())
                    .all(|v| v.is_finite())
                && input.lamps < crate::car_environment::frame::PACKED_LIMIT,
            "controlled motion input invalid"
        );
        ensure!(
            input
                .doors
                .iter()
                .all(|v| v.is_finite() && (0. ..=1.1).contains(v)),
            "controlled door input invalid"
        );
        let basis = instance.model;
        for a in 0..3 {
            for b in a..3 {
                let dot = (0..3).map(|k| basis[a][k] * basis[b][k]).sum::<f32>();
                ensure!(
                    (dot - if a == b { 1. } else { 0. }).abs() < 0.001,
                    "controlled model must be rigid"
                );
            }
        }
        let reach = f64::from(view.reach.max(24.)) * if self.near { 1.15 } else { 1. };
        let near = view.street
            && (input.position[0] - camera.eye[0]).powi(2)
                + (input.position[1] + camera.eye[2]).powi(2)
                < reach * reach;
        ensure!(
            view.cockpit.is_none() || near,
            "cockpit body is not actual near packet"
        );
        let mut motion = self.motion;
        let mut external=crate::hatch::ExternalWheels::default();
        let pose = if near {
            if motion.is_none() {
                motion = Some(HatchMotion::from_mounts(
                    &body.wheel_mounts,
                    input.position,
                )?);
            }
            let m = motion.as_mut().unwrap();
            let(wheels,actual)=super::actual_wheels(m,input.external,input.position,input.heading,input.steering,input.travel)?;external=actual;
            if let Some(phase) = accepted_phase {
                ensure!(input.external.is_some(), "sampled wheel requires a physical readback");
                m.retain_external_phase(phase)?;
            }
            Some(HatchPose::new(
                instance.model,
                HatchAppearance {
                    linear: [input.paint[0], input.paint[1], input.paint[2]],
                    lamps: input.lamps,
                },
                input.doors,
                wheels,
            )?)
        } else {
            None
        };
        self.motion = motion;
        self.near = near;
        Ok(DrivenInstance {
            owner: self.owner.clone(),
            instance,
            pose,
            motion,
            camera: uniform,
            view,
            input,
            external,
        })
    }
}
impl DrivenInstance {
    pub(crate) fn check_cockpit(&self, view: NearView) -> Result<()> {
        ensure!(
            view.cockpit == Some(self.id())
                && self.view.cockpit == view.cockpit
                && view.street
                && self.input.occupied
                && self.input.seated
                && self.input.class.ordinary()
                && self.near(),
            "cockpit foreign/transition/unready controlled packet"
        );
        Ok(())
    }
    /// Actual retained source wheel/plate packet, without advancing any clock.
    pub fn pose(&self) -> Option<HatchPose> {
        self.pose
    }
    /// Exact accepted Source lamp+area word, without a new picture/query.
    pub fn packed_lamps(&self)->u32{self.instance.lamps}
    pub fn external_wheels(&self)->Option<crate::hatch::ExternalWheels>{self.input.external.map(|_|self.external)}
    pub fn id(&self) -> CityActorId {
        self.instance.id
    }
    pub fn near(&self) -> bool {
        self.pose.is_some()
    }
    pub fn registration(&self) -> Option<u32> {
        self.motion.map(|m| m.registration())
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
    }
    pub fn matches_body(&self, id: CityActorId, class: FourWheelClass, input: DrivenInput) -> bool {
        self.id() == id && self.instance.class == class && self.input == input
    }
    /// Actual source SeatedDrivers.put + CarPool.seatPlayer. No donor actor/Look.
    pub fn seat(
        &self,
        source: &PreparedNearTraffic,
        seats: &AvatarDriverSeats,
    ) -> Result<Option<AvatarSeat>> {
        ensure!(source.owns(&self.owner), "controlled seat model replaced");
        if !self.near() {
            return Ok(None);
        }
        let l = &source
            .get(self.instance.class)
            .context("controlled cabin absent")?
            .cabin_layout;
        ensure!(l.len() >= 11, "controlled cabin layout incomplete");
        Ok(Some(AvatarSeat {
            seat: seats.put_at(
                [l[9] - 0.14, l[3] + 0.205, -l[10], l[5]],
                self.registration().context("controlled plate absent")?,
                false,
                self.input.model,
                Some(self.input.dents.seat(l[9]-0.14,l[3]+0.205,-l[10],l[5])?),
            )?,
            door: [0.; 2],
            elapsed: 0.,
            duration: 0.62,
        }))
    }
}
/// Cold model/SELF-cabin readiness without a fabricated camera or registration.
/// Both source donor parities must fit before a candidate can commit its save.
pub fn preflight_seat(
    source: &PreparedNearTraffic,
    seats: &AvatarDriverSeats,
    class: FourWheelClass,
    model: DMat4,
) -> Result<()> {
    let l = &source
        .get(class)
        .context("actual controlled cabin absent")?
        .cabin_layout;
    ensure!(l.len() >= 11, "actual controlled cabin incomplete");
    for parity in 0..2 {
        seats.put_at(
            [l[9] - 0.14, l[3] + 0.205, -l[10], l[5]],
            parity,
            false,
            model,
            None,
        )?;
    }
    Ok(())
}
impl Renderer {
    /// Validate the installed model, renderer, scene and device generation for a
    /// cold candidate without fabricating a currently published actor.
    pub fn check_near_city_source(&self, source: &PreparedNearTraffic) -> Result<()> {
        let ready = self
            .near_city_cars
            .as_ref()
            .context("near body bank absent")?;
        ready.check(self)?;
        ensure!(ready.owns(source), "near motion source replaced");
        Ok(())
    }
    /// Cold role return/recreation: restore actual history, without publishing an
    /// actor or fabricating its pose. The host retains its genuine scene/lease
    /// owner until this succeeds; a source-model token is not a gameplay lease.
    pub fn restore_near_city_motion(
        &mut self,
        source: &PreparedNearTraffic,
        motion: &ControlledMotion,
    ) -> Result<()> {
        self.check_near_city_source(source)?;
        ensure!(source.owns(&motion.owner), "returned motion model replaced");
        self.near_city_cars
            .as_mut()
            .unwrap()
            .frame
            .restore_motion(motion)
    }
    /// Cold role transfer snapshots the existing actual CityId visual identity.
    pub fn near_city_motion(
        &self,
        source: &PreparedNearTraffic,
        id: CityActorId,
    ) -> Result<Option<ControlledMotion>> {
        self.check_near_city_source(source)?;
        let ready = self
            .near_city_cars
            .as_ref()
            .context("near body bank absent")?;
        Ok(ready.frame.retained(id)
            .map(|h| ControlledMotion {
                owner: source.identity(),
                id,
                class: h.class,
                motion: h.motion,
                near: h.near,
            }))
    }
}
impl Frame {
    fn restore_motion(&mut self, motion: &ControlledMotion) -> Result<()> {
        ensure!(
            !self.pending,
            "history restore cannot overlap pending frame"
        );
        let next = History {
            id: motion.id,
            class: motion.class,
            near: motion.near,
            motion: motion.motion,
        };
        match self.history.binary_search_by_key(&motion.id.slot(), |h| h.id.slot()) {
            Ok(at) => {
                let old = &self.history[at];
                if old.id == motion.id {
                    ensure!(old.class == motion.class, "returned history class changed");
                } else {
                    ensure!(old.id.generation() < motion.id.generation(),
                        "stale returned history generation");
                }
                self.history[at] = next;
            }
            Err(at) => {
                ensure!(self.history.len() < MAX_INSTANCES, "returned history capacity");
                self.history.insert(at, next);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{
        city_identity::CityIds,
        network::{GraphBudget, GraphLimits},
    };
    #[test]
    #[ignore = "requires existing actual source near-traffic cache; CPU only"]
    fn actual_sedan_controlled_pose_seat_history_and_full_capacity_updates() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let public = std::env::var_os("SOP_NATIVE_PUBLIC")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| root.join("public"));
        let cache =
            std::fs::read(
                std::env::var_os("SOP_NEAR_TRAFFIC_CACHE")
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(|| root.join(".codex-attachments/cache/near-traffic-v1.bin")),
            ).unwrap();
        let cars = std::fs::read(public.join("cars.glb")).unwrap();
        let source = PreparedNearTraffic::decode(&cache, &cars).unwrap();
        let seats = AvatarDriverSeats::prepare(
            &std::fs::read(public.join("car-drivers.glb")).unwrap(),
        )
        .unwrap();
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), MAX_INSTANCES).unwrap();
        let mut leases: Vec<_> = (0..MAX_INSTANCES)
            .map(|_| ids.allocate().unwrap())
            .collect();
        let id = leases[0].id();
        let camera = Camera {
            eye: [0., 2., 8.],
            target: [0., 1., 0.],
            up: [0., 1., 0.],
            fov: 60.,
            near: 0.1,
        };
        let view = NearView {
            cockpit: None,
            street: true,
            reach: 12.,
        };
        let mut visual = ControlledMotion::new(&source, id, FourWheelClass::Sedan).unwrap();
        assert!(visual.registration().is_none());
        let mut input = DrivenInput {
            dents:Default::default(),external:None,
            id,
            class: FourWheelClass::Sedan,
            model: DMat4::from_translation(glam::DVec3::new(1., 0., 8.)),
            paint: [0.2, 0.3, 0.4, 1.],
            lamps: 48,
            position: [1., -8.],
            heading: 0.,
            steering: 0.2,
            occupied: true,
            seated: true,
            forward_speed: 0.,
            travel: [0.03, 0., 0.01, -0.01],
            doors: [0.6, 0., 0., 0.],
        };
        preflight_seat(&source, &seats, FourWheelClass::Sedan, input.model).unwrap();
        let packet = visual.prepare(&source, camera, 1.5, view, input).unwrap();
        assert!(packet.near() && packet.pose.unwrap().roll[3] < 0.);
        assert_eq!(packet.pose.unwrap().doors, input.doors);
        assert_ne!(packet.pose.unwrap().level, [0., 0., 0., 1.]);
        assert_ne!(packet.pose.unwrap().shift, [0.; 4]);
        let l = &source.get(FourWheelClass::Sedan).unwrap().cabin_layout;
        let expected = seats
            .put_at(
                [l[9] - 0.14, l[3] + 0.205, -l[10], l[5]],
                packet.registration().unwrap(),
                false,
                input.model,
                None,
            )
            .unwrap();
        assert_eq!(
            packet.seat(&source, &seats).unwrap().unwrap().seat,
            expected
        );
        assert!(packet.matches_body(id, FourWheelClass::Sedan, input));
        let mounts = std::array::from_fn(|i| source.get(CLASSES[i]).unwrap().wheel_mounts);
        let others: Vec<_> = leases[1..]
            .iter()
            .map(|l| Instance {
                id: l.id(),
                class: FourWheelClass::Hatch,
                model: glam::Mat4::IDENTITY.to_cols_array_2d(),
                paint: [0.4, 0.3, 0.2, 1.],
                lamps: 0,
                position: [0., 0.],
                heading: 0.,
                forward_speed: 0.,
                occupied: true,
                angular_velocity: 0.,
                wheel_picture: None,
            })
            .collect();
        let mut frame = Frame::new();
        let bytes = frame.cpu_bytes();
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for n in 0..32 {
            input.position[0] = 1. + f64::from(n) * 0.01;
            input.model = DMat4::from_translation(glam::DVec3::new(input.position[0], 0., 8.));
            let p = visual.prepare(&source, camera, 1.5, view, input).unwrap();
            let (s, r) = frame
                .prepare_with_player(camera, view, &mounts, &others, Some(&p), false)
                .unwrap();
            frame.commit(s, r, p.camera);
            frame.player = Some(id);
            assert_eq!(s.candidates, MAX_INSTANCES);
            assert_eq!(frame.tagged.iter().filter(|t| t.id == id).count(), 1);
            p.seat(&source, &seats).unwrap();
        }
        assert_eq!(crate::city_cars::tests::ALLOCS.replace(None), Some(0));
        assert_eq!(frame.cpu_bytes(), bytes);
        let plate = visual.registration();
        let cockpit = NearView {
            cockpit: Some(id),
            ..view
        };
        visual
            .prepare(&source, camera, 1.5, cockpit, input)
            .unwrap()
            .check_cockpit(cockpit)
            .unwrap();
        for (invalid, body) in [
            (
                NearView {
                    cockpit: Some(leases[1].id()),
                    ..view
                },
                input,
            ),
            (
                NearView {
                    street: false,
                    ..cockpit
                },
                input,
            ),
            (
                cockpit,
                DrivenInput {
                    seated: false,
                    ..input
                },
            ),
            (
                cockpit,
                DrivenInput {
                    occupied: false,
                    ..input
                },
            ),
            (
                cockpit,
                DrivenInput {
                    position: [1000., 1000.],
                    ..input
                },
            ),
        ] {
            let before = (
                visual.registration(),
                visual.near,
                visual.motion.map(|m| m.registration()),
            );
            assert!(visual.prepare(&source, camera, 1.5, invalid, body).is_err());
            assert_eq!(
                before,
                (
                    visual.registration(),
                    visual.near,
                    visual.motion.map(|m| m.registration())
                )
            );
        }
        let duplicate = Instance {
            id,
            class: FourWheelClass::Sedan,
            ..others[0]
        };
        let p = visual.prepare(&source, camera, 1.5, view, input).unwrap();
        assert!(
            frame
                .prepare_with_player(camera, view, &mounts, &[duplicate], Some(&p), false)
                .is_err()
        );
        assert_eq!(frame.status.candidates, MAX_INSTANCES);
        let other_source = PreparedNearTraffic::decode(&cache, &cars).unwrap();
        assert!(
            visual
                .prepare(&other_source, camera, 1.5, view, input)
                .is_err()
        );
        assert!(p.seat(&other_source, &seats).is_err());
        let mut bad = input;
        bad.doors[0] = f32::NAN;
        assert!(visual.prepare(&source, camera, 1.5, view, bad).is_err());
        assert_eq!(visual.registration(), plate);
        let overhead = visual
            .prepare(
                &source,
                camera,
                1.5,
                NearView {
                    cockpit: None,
                    street: false,
                    ..view
                },
                input,
            )
            .unwrap();
        assert!(!overhead.near() && overhead.seat(&source, &seats).unwrap().is_none());
        assert_eq!(overhead.registration(), plate);
        // Same immutable asset + retained CPU state can prepare a fresh GPU bank
        // frame without resetting wheels/plate. No device is invoked here.
        let restored = visual.prepare(&source, camera, 1.5, view, input).unwrap();
        let mut recreated = Frame::new();
        let (s, r) = recreated
            .prepare_with_player(camera, view, &mounts, &[], Some(&restored), false)
            .unwrap();
        recreated.commit(s, r, restored.camera);
        assert_eq!(restored.registration(), plate);
        assert_eq!(recreated.status.near, 1);
        let mut returned = Frame::new();
        crate::city_cars::tests::ALLOCS.set(Some(0));
        returned.restore_motion(&visual).unwrap();
        assert_eq!(returned.status.candidates, 0);
        assert!(
            returned.tagged.is_empty() && returned.packed.is_empty() && returned.ids.is_empty()
        );
        let (s, r) = returned
            .prepare(camera, view, &mounts, &[restored.instance])
            .unwrap();
        returned.commit(s, r, restored.camera);
        let allocations = crate::city_cars::tests::ALLOCS.replace(None);
        assert_eq!(allocations, Some(0));
        assert_eq!(returned.status.candidates, 1);
        assert_eq!(returned.packed[0].roll[3].abs(), plate.unwrap() as f32);
        assert_eq!(
            &returned.packed[0].roll[..2],
            &restored.pose.unwrap().roll[..2]
        );
        println!(
            "controlled-motion CPU={} fixed-picture CPU={} shared near GPU addition=0",
            visual.retained_bytes(),
            restored.retained_bytes()
        );
        drop(leases.remove(0));
        let replacement = ids.allocate().unwrap();
        let newer =
            ControlledMotion::new(&source, replacement.id(), FourWheelClass::Sedan).unwrap();
        let mut lifetime = Frame::new();
        lifetime.restore_motion(&newer).unwrap();
        assert!(lifetime.restore_motion(&visual).is_err());
        assert_eq!(lifetime.history[0].id, replacement.id());
    }
}
