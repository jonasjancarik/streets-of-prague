//! One unconsumed Source occupied-cycle E command, shared by actual hosts.
//! Constructor choices are private until the same lease/person/box can publish.
use crate::native_player_vehicle::NativePlayerVehicle;
use crate::{
    native_crowd::{NativeCrowd, SourceBirth, SourceBirthKey, SourceBirthKind},
    native_motion::{NativeMotion, ReturnReservation},
    native_motion_bridge::cycles::NativeCycleContacts,
};
use anyhow::{Context, Result, ensure};
use sop_core::{
    city_identity::{CityActorId, CityIds},
    crowd::{Person, Wardrobe},
    driving::{
        Car,
        cycle::{
            RiderLook,
            bags::{BagColour, Carried},
        },
    },
    network::{GraphMemory, NetworkError, WalkGraph},
    play::{Game, Ground},
    random::SessionRandom,
    traffic::CityVehicle,
};
#[derive(Clone, Copy, Debug, PartialEq)]
struct Body {
    kind: sop_core::driving::VehicleKind,
    pose: [f64; 3],
    velocity: [f64; 2],
    rider: RiderLook,
    bag: Option<BagColour>,
}
impl Body {
    fn read(car: &Car) -> Result<Self> {
        ensure!(car.two_wheel().is_some(), "actual occupied cycle body");
        Ok(Self {
            kind: car.kind(),
            pose: [car.x, car.y, car.h],
            velocity: [car.vx, car.vy],
            rider: car.cycle_rider().context("actual selected rider")?,
            bag: car.courier,
        })
    }
}
struct Pending {
    birth: SourceBirth,
    key: SourceBirthKey,
    ids: CityIds,
    body: Body,
    walker: [f64; 2],
    side: Option<[f64; 2]>,
    point: Option<[f64; 2]>,
    bag: Option<[f64; 2]>,
    region: Option<[[f64; 2]; 2]>,
    random: SessionRandom,
    draws: u64,
    reservation: Option<ReturnReservation>,
    ready: bool,
    _memory: GraphMemory,
}
#[derive(Default)]
pub(crate) struct State {
    pending: Option<Box<Pending>>,
    pub last_car: Option<CityActorId>,
    pub last_person: Option<CityActorId>,
    pub last_bag: Option<u64>,
    pub takes: u64,
    pub cancels: u64,
    pub refused: u64,
}
impl State {
    pub const fn record_capacity_bytes() -> usize {
        std::mem::size_of::<Self>() + std::mem::size_of::<Pending>()
            - std::mem::size_of::<SourceBirth>()
    }
    pub fn active(&self) -> bool {
        self.pending.is_some()
    }
    pub fn key(&self) -> Option<(u64, u64)> {
        self.pending
            .as_ref()
            .map(|p| (u64::from(p.key.epoch), p.key.stamp))
    }
    pub fn car(&self) -> Option<CityActorId> {
        self.pending.as_ref().map(|p| p.key.source)
    }
    pub fn support_region(&self) -> Option<[[f64; 2]; 2]> {
        self.pending
            .as_ref()
            .and_then(|p| p.region.or(p.birth.support_region()))
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual linear primary body, Source driver credit, return owner and session cursor"
    )]
    pub fn begin(
        &mut self,
        epoch: u32,
        sequence: u64,
        vehicle: &CityVehicle,
        ids: &CityIds,
        motion: &NativeMotion,
        crowd: &mut NativeCrowd,
        contacts: &NativeCycleContacts,
        graph: &WalkGraph,
        walker: [f64; 2],
        random: &SessionRandom,
    ) -> Result<bool> {
        ensure!(
            !self.active() && epoch != 0 && sequence != 0 && vehicle.has_city_owner(ids),
            "actual cycle E namespace/phase"
        );
        let body = Body::read(&vehicle.car)?;
        if body.bag.is_some() {
            contacts.preflight_source_drop()?;
        }
        let memory = graph
            .budget()
            .reserve_memory(Self::record_capacity_bytes())?;
        let reservation = motion
            .reserve_city_control_slot(vehicle.id())
            .map_err(|e| anyhow::anyhow!("same cycle return slot: {e:?}"))?;
        let key = SourceBirthKey {
            epoch,
            stamp: sequence,
            source: vehicle.id(),
        };
        let Some(birth) = crowd.reserve_source_birth(graph, key, SourceBirthKind::Base, 0)? else {
            self.refused += 1;
            return Ok(false);
        };
        self.pending = Some(Box::new(Pending {
            birth,
            key,
            ids: ids.clone(),
            body,
            walker,
            side: None,
            point: None,
            bag: None,
            region: None,
            random: *random,
            draws: random.draws(),
            reservation: Some(reservation),
            ready: false,
            _memory: memory,
        }));
        Ok(true)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Same Source constructor, exact chosen body and real support/picture providers"
    )]
    pub fn prepare(
        &mut self,
        epoch: u32,
        sequence: u64,
        vehicle: &CityVehicle,
        world: &impl Ground,
        graph: &WalkGraph,
        crowd: &mut NativeCrowd,
        contacts: &NativeCycleContacts,
        wardrobe: Wardrobe,
        random: &SessionRandom,
        ready: &mut dyn FnMut(&Person) -> bool,
    ) -> Result<bool> {
        let p = self.pending.as_mut().context("actual cycle E command")?;
        ensure!(
            p.key.epoch == epoch
                && p.key.stamp == sequence
                && p.key.source == vehicle.id()
                && vehicle.has_city_owner(&p.ids)
                && p.body == Body::read(&vehicle.car)?
                && p.draws == random.draws(),
            "actual held cycle E body/session changed"
        );
        p.ready = false;
        p.region = None;
        let [x, y, h] = p.body.pose;
        if p.point.is_none() {
            let mut side = [-h.sin(), h.cos()];
            let off = vehicle.car.dimensions().width / 2. + 0.5;
            if (p.walker[0] - x) * side[0] + (p.walker[1] - y) * side[1] > 0. {
                side = [-side[0], -side[1]];
            }
            let mut point = [x + side[0] * off, y + side[1] * off];
            if !foot_known(world, point) {
                p.region = Some(region(point));
                return Ok(false);
            }
            if sop_core::play::foot_blocked(world, point[0], point[1]) {
                side = [-side[0], -side[1]];
                point = [x + side[0] * off, y + side[1] * off];
            }
            if !foot_known(world, point) {
                p.region = Some(region(point));
                return Ok(false);
            }
            p.side = Some(side);
            p.point = Some(point);
            if p.body.bag.is_some() {
                let off = vehicle.car.dimensions().width / 2. + 0.35;
                p.bag = Some([
                    x + side[0] * off - h.cos() * 0.4,
                    y + side[1] * off - h.sin() * 0.4,
                ]);
            }
        }
        if let Some(point) = p.bag {
            contacts.preflight_source_drop()?;
            if !world.ready(point[0], point[1]) || !world.height(point[0], point[1]).is_finite() {
                p.region = Some(region(point));
                return Ok(false);
            }
        }
        p.ready = crowd.advance_source_birth(
            &mut p.birth,
            p.key,
            graph,
            world,
            p.point.unwrap(),
            Some(p.body.rider),
            wardrobe,
            &mut || p.random.draw(),
            &mut |b| world.ready_region(b),
            ready,
        )?;
        Ok(p.ready)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Atomic same lease/person/box publication through existing owners; no second mover or clock"
    )]
    pub fn commit(
        &mut self,
        epoch: u32,
        sequence: u64,
        traffic: &mut crate::native_traffic::NativeTraffic,
        motion: &mut NativeMotion,
        player: &mut NativePlayerVehicle,
        crowd: &mut NativeCrowd,
        contacts: &mut NativeCycleContacts,
        game: &mut Game,
        world: &impl Ground,
        carried: &mut Carried,
        random: &mut SessionRandom,
    ) -> Result<CityActorId> {
        let p = self
            .pending
            .as_mut()
            .context("actual ready cycle E command")?;
        let vehicle = traffic
            .vehicle(p.key.source)
            .context("same selected Traffic cycle")?;
        ensure!(
            p.ready
                && p.key.epoch == epoch
                && p.key.stamp == sequence
                && vehicle.has_city_owner(&p.ids)
                && Body::read(&vehicle.car)? == p.body
                && random.draws() == p.draws,
            "actual ready cycle E publication changed"
        );
        let reservation = p
            .reservation
            .as_ref()
            .context("actual cycle return reservation")?;
        ensure!(
            reservation.owner().same(motion),
            "actual cycle return destination changed"
        );
        // Preflight native immediate seat BEFORE person/bag/Traffic mutation.
        player
            .preflight_cycle_entry(game, vehicle, world, sop_core::crowd::Look::SOURCE_SELF)
            .map_err(|e| anyhow::anyhow!("actual immediate cycle entry: {e:?}"))?;
        if p.body.bag.is_some() {
            contacts.preflight_source_drop()?;
        }
        let mut bag = None;
        let person = crowd.publish_source_cycle_driver(
            &mut p.birth,
            p.key,
            world,
            p.body.velocity,
            p.side.context("chosen Source side")?,
            &mut || {
                if let Some(point) = p.bag {
                    bag = Some(
                        contacts
                            .drop_source_bag(point, p.body.bag.unwrap(), p.body.pose[2], world)
                            .map_err(|_| {
                                NetworkError::Invalid("preflighted Source cycle bag publication")
                            })?,
                    );
                }
                Ok(())
            },
            &mut || p.random.draw(),
        )?;
        let mut vehicle = traffic
            .take_for_shunt(p.key.source)
            .context("preflighted same Traffic lease")?;
        vehicle
            .car
            .leave_cycle()
            .map_err(|e| anyhow::anyhow!("actual old rider release: {e:?}"))?;
        let transfer = p
            .reservation
            .take()
            .expect("actual cycle return slot checked")
            .attach(vehicle);
        if let Err(rejected) = player.adopt_restored(
            game,
            transfer,
            motion,
            world,
            sop_core::crowd::Look::SOURCE_SELF,
        ) {
            let error = player.retain_bus_refusal(rejected);
            anyhow::bail!(
                "preflighted immediate cycle entry changed; same owner retained: {error:?}"
            );
        }
        player
            .source_box_after_mount(game, carried)
            .map_err(|e| anyhow::anyhow!("same Source carried box: {e:?}"))?;
        *random = p.random;
        self.last_car = Some(p.key.source);
        self.last_person = Some(person);
        self.last_bag = bag;
        self.takes += 1;
        self.pending.take();
        Ok(person)
    }
    pub fn cancel(&mut self, crowd: &mut NativeCrowd) -> Result<()> {
        if let Some(p) = self.pending.as_mut() {
            crowd.cancel_unconsumed_cycle_birth(&mut p.birth)?;
            drop(self.pending.take());
            self.cancels += 1;
        }
        Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"record_capacity_bytes":Self::record_capacity_bytes(),"scope":self.key(),"pending":self.pending.as_ref().map(|p|serde_json::json!({"car":p.key.source,"epoch":p.key.epoch,"sequence":p.key.stamp,"ready":p.ready,"support":self.support_region(),"draws":p.random.draws()-p.draws,"record_and_cursor_bytes":p._memory.bytes()+p.birth.retained_bytes()})),"last_car":self.last_car,"last_person":self.last_person,"last_bag":self.last_bag,"takes":self.takes,"cancels":self.cancels,"refused":self.refused})
    }
}
fn region(p: [f64; 2]) -> [[f64; 2]; 2] {
    [[p[0] - 8., p[1] - 8.], [p[0] + 8., p[1] + 8.]]
}
fn foot_known(world: &impl Ground, p: [f64; 2]) -> bool {
    [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]]
        .into_iter()
        .all(|d| world.ready(p[0] + d[0], p[1] + d[1]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_traffic::{
        Candidates, Density, Frame, NativeTraffic, Profile, VehicleAdmission,
    };
    use sop_core::{network::DriveGraph, traffic::traffic_wanted, two_wheel::Kind};
    use std::cell::Cell;
    struct Flat(Cell<bool>);
    impl Ground for Flat {
        fn ready(&self, _: f64, _: f64) -> bool {
            self.0.get()
        }
        fn ready_region(&self, _: [[f64; 2]; 2]) -> bool {
            self.0.get()
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
        fn road_at(&self, _: f64, _: f64) -> Option<bool> {
            Some(false)
        }
    }
    #[test]
    fn actual_occupied_cycle_keeps_same_lease_choices_bag_and_refunds_cancel() {
        let fixture: serde_json::Value = serde_json::from_slice(include_bytes!(
            "../../../tests/fixtures/cycle_admission.json"
        ))
        .unwrap();
        for (kind, name, speed) in [(Kind::Bike, "bike", 0.), (Kind::Moto, "moto", 3.)] {
            let mut drive = DriveGraph::default();
            let _roads = drive
                .add_batch(serde_json::from_value(fixture["raws"].clone()).unwrap())
                .unwrap();
            let mut walk = WalkGraph::with_budget(drive.budget().clone());
            let people: serde_json::Value =
                serde_json::from_slice(include_bytes!("../../../tests/fixtures/crowd.json"))
                    .unwrap();
            let _walk = walk
                .add_batch(
                    serde_json::from_value(people["cases"][0]["definition"]["edges"].clone())
                        .unwrap(),
                )
                .unwrap();
            let ids = CityIds::new(drive.budget(), 1024).unwrap();
            let mut traffic = NativeTraffic::new(&drive, ids.clone(), Default::default()).unwrap();
            let world = Flat(Cell::new(true));
            let mut game = Game::default();
            game.refresh_support(&world);
            let edges = [drive.edges()[0].clone()];
            let mut offscreen = |_, _| false;
            let case = fixture["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["kind"] == name)
                .unwrap();
            let mut n = 0;
            traffic
                .initialize_vehicles(
                    &drive,
                    &world,
                    &mut Frame {
                        game: &game,
                        dt: 1. / 60.,
                        clock: 0.,
                        density: Density {
                            graphics: 1. / f64::from(traffic_wanted(0.).unwrap()),
                            country: 1.,
                            quiet: false,
                        },
                        edges: Candidates::Ready(&edges),
                        offscreen: &mut offscreen,
                        profile: Profile::NativeKnownActors,
                    },
                    &mut || {
                        let r = case["random"][n].as_f64().unwrap_or(0.5);
                        n += 1;
                        r
                    },
                    VehicleAdmission {
                        wardrobe: Default::default(),
                        spare_ejections: 7,
                    },
                    &mut |_| true,
                )
                .unwrap();
            let id = traffic.agents()[0].vehicle().id();
            let v = traffic.vehicle_mut(id).unwrap();
            assert_eq!(v.car.kind(), sop_core::driving::VehicleKind::TwoWheel(kind));
            let rider = v.car.cycle_rider().unwrap();
            v.car.courier = Some(BagColour::Parcel);
            v.car.vx = speed;
            v.car.vy = 0.;
            let at = [v.car.x, v.car.y];
            [game.walker.x, game.walker.y] = [at[0] + 1., at[1]];
            game.refresh_support(&world);
            let mut player = NativePlayerVehicle::default();
            player.prepare_original(&mut game, &world).unwrap();
            let mut motion = NativeMotion::with_graph(Default::default(), drive.budget()).unwrap();
            let mut crowd = NativeCrowd::new_with_capacity(&walk, ids.clone(), 0, 8).unwrap();
            let mut contacts = NativeCycleContacts::new(drive.budget()).unwrap();
            let mut state = State::default();
            let mut random = SessionRandom::default();
            let initial_random = random;
            let available = ids.available();
            let bytes = drive.budget().usage().bytes;
            let original = serde_json::to_value(&traffic.vehicle(id).unwrap().car).unwrap();
            let crowd_bytes = crowd.retained_bytes();
            let mut first = None;
            for _ in 0..2 {
                assert!(
                    state
                        .begin(
                            3,
                            7,
                            traffic.vehicle(id).unwrap(),
                            &ids,
                            &motion,
                            &mut crowd,
                            &contacts,
                            &walk,
                            [game.walker.x, game.walker.y],
                            &random
                        )
                        .unwrap()
                );
                world.0.set(false);
                assert!(
                    !state
                        .prepare(
                            3,
                            7,
                            traffic.vehicle(id).unwrap(),
                            &world,
                            &walk,
                            &mut crowd,
                            &contacts,
                            Default::default(),
                            &random,
                            &mut |_| true
                        )
                        .unwrap()
                );
                assert_eq!(random.draws(), 0);
                assert_eq!(traffic.agents().len(), 1);
                assert_eq!(
                    serde_json::to_value(&traffic.vehicle(id).unwrap().car).unwrap(),
                    original
                );
                world.0.set(true);
                assert!(
                    !state
                        .prepare(
                            3,
                            7,
                            traffic.vehicle(id).unwrap(),
                            &world,
                            &walk,
                            &mut crowd,
                            &contacts,
                            Default::default(),
                            &random,
                            &mut |_| false
                        )
                        .unwrap()
                );
                let chosen = state.pending.as_ref().unwrap().random.draws();
                assert!(chosen > 0);
                let chosen_person = state
                    .pending
                    .as_ref()
                    .unwrap()
                    .birth
                    .pending()
                    .unwrap()
                    .clone();
                for _ in 0..3 {
                    assert!(
                        !state
                            .prepare(
                                3,
                                7,
                                traffic.vehicle(id).unwrap(),
                                &world,
                                &walk,
                                &mut crowd,
                                &contacts,
                                Default::default(),
                                &random,
                                &mut |_| false
                            )
                            .unwrap()
                    );
                    assert_eq!(state.pending.as_ref().unwrap().random.draws(), chosen);
                    assert_eq!(random.draws(), 0);
                }
                assert!(
                    state
                        .prepare(
                            4,
                            7,
                            traffic.vehicle(id).unwrap(),
                            &world,
                            &walk,
                            &mut crowd,
                            &contacts,
                            Default::default(),
                            &random,
                            &mut |_| true
                        )
                        .is_err()
                );
                state.cancel(&mut crowd).unwrap();
                assert_eq!(ids.available(), available);
                // The first constructor measures one walk edge. Its two sides each
                // retain wall, kerb and offset samples in the shared Crowd cache.
                let stations = ((chosen_person.edge.path().length() / 3.).round() as usize + 1).max(2);
                let side_bytes = 256 + stations * 6 * std::mem::size_of::<f32>();
                assert_eq!(crowd.retained_bytes(), crowd_bytes + side_bytes);
                assert_eq!(drive.budget().usage().bytes, bytes + side_bytes);
                assert_eq!(contacts.bags().len(), 0);
                assert!(crowd.contact_people().next().is_none());
                assert_eq!(random.draw(), {
                    let mut r = initial_random;
                    r.draw()
                });
                random = initial_random;
                let identity = (chosen_person.serial, chosen_person.appearance, chosen);
                assert_eq!(*first.get_or_insert(identity), identity);
            }
            let (serial, appearance, chosen) = first.unwrap();
            assert!(
                state
                    .begin(
                        3,
                        7,
                        traffic.vehicle(id).unwrap(),
                        &ids,
                        &motion,
                        &mut crowd,
                        &contacts,
                        &walk,
                        [game.walker.x, game.walker.y],
                        &random
                    )
                    .unwrap()
            );
            assert!(
                state
                    .prepare(
                        3,
                        7,
                        traffic.vehicle(id).unwrap(),
                        &world,
                        &walk,
                        &mut crowd,
                        &contacts,
                        Default::default(),
                        &random,
                        &mut |_| true
                    )
                    .unwrap()
            );
            let retried = state.pending.as_ref().unwrap().birth.pending().unwrap();
            assert_eq!(retried.serial, serial);
            assert_eq!(retried.appearance, appearance);
            let mut carried = Carried::default();
            let person = state
                .commit(
                    3,
                    7,
                    &mut traffic,
                    &mut motion,
                    &mut player,
                    &mut crowd,
                    &mut contacts,
                    &mut game,
                    &world,
                    &mut carried,
                    &mut random,
                )
                .unwrap();
            assert!(traffic.vehicle(id).is_none());
            assert_eq!(player.city_id(), Some(id));
            assert!(ids.is_live(id) && ids.is_live(person));
            assert_eq!(
                game.car.kind(),
                sop_core::driving::VehicleKind::TwoWheel(kind)
            );
            assert_eq!(
                game.car.cycle_rider(),
                Some(RiderLook {
                    look: sop_core::crowd::Look::SOURCE_SELF,
                    seed: None
                })
            );
            assert_eq!(game.car.courier, None);
            assert_eq!(contacts.bags().len(), 1);
            assert_eq!(contacts.bags()[0].colour, BagColour::Parcel);
            let (_, p, _) = crowd
                .contact_people()
                .find(|(key, _, _)| *key == person)
                .unwrap();
            assert_eq!(p.appearance.look, rider.look);
            if speed > 2. {
                assert_eq!(p.state, sop_core::crowd::State::Down);
            } else {
                assert_eq!(p.state, sop_core::crowd::State::Flee);
                assert_eq!(p.time, 2.);
                assert_eq!(p.vx.hypot(p.vy), 5.);
            }
            assert!(random.draws() >= chosen);
            assert_eq!(state.takes, 1);
            assert_eq!(state.cancels, 2);
            assert!(!state.active());
            assert!(
                state
                    .commit(
                        3,
                        7,
                        &mut traffic,
                        &mut motion,
                        &mut player,
                        &mut crowd,
                        &mut contacts,
                        &mut game,
                        &world,
                        &mut carried,
                        &mut random
                    )
                    .is_err()
            );
            let outcome = player
                .quick_exit(
                    &mut game,
                    &mut motion,
                    &world,
                    crate::native_player_vehicle::ExitCause::Exit,
                )
                .unwrap();
            assert_eq!(outcome.vehicle, id);
            assert!(!game.driving);
            assert!(motion.vehicle(id).is_some());
            assert_eq!(player.city_id(), None);
        }
    }
}
