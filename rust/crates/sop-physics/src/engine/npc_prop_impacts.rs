//! NPC semantic outcomes streamed from genuine solved pairs. Rapier is the only mover.
use super::{
    Error, Prop,
    backend::{Backend, Body},
    prop_impacts::{self, PROP_CAPACITY, Receipt},
};
#[cfg(test)]
use super::prop_impacts::Rule;
use sop_core::{city_identity::CityActorId, driving::Car};
pub const ACTORS: usize = super::actors::contact_capacity::CARS;
pub const SEMANTIC: usize = 2 * PROP_CAPACITY;
pub const AUDIO_CAPACITY: usize = SEMANTIC + 3 * ACTORS;
#[derive(Clone, Copy)]
pub struct Intrinsic {
    pub body: CityActorId,
    pub records: [Option<sop_core::driving::motion::Impact>; 2],
    pub(super) damage_before: f64,
    pub(super) damage_after: f64,
}
#[derive(Clone, Copy, serde::Serialize)]
pub struct Event {
    pub contact: Receipt,
    pub damage_before: f64,
    pub damage_after: f64,
}
/// Private construction, no Clone: actual effects are consumed once per Scene step.
pub struct Batch {
    epoch: u64,
    sequence: u64,
    outcomes: Box<[Option<Event>]>,
    len: usize,
    walls: Box<[Option<Event>]>,
    intrinsic: Box<[Option<Intrinsic>]>,
}
impl Batch {
    pub fn intrinsic(&self)->impl Iterator<Item=&Intrinsic>{self.intrinsic.iter().flatten()}
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn sequence(&self) -> u64 {
        self.sequence
    }
    pub fn events(&self) -> impl Iterator<Item = &Event> {
        self.outcomes[..self.len]
            .iter()
            .flatten().chain(self.walls.iter().flatten())
    }
    pub fn prop_key(&self, row: u32) -> u64 {
        (self.epoch << 32) | 0x8000_0000 | u64::from(row)
    }
}
pub(super) struct Effects {
    outcomes: Box<[Option<Event>]>,
    len: usize,
    walls: Box<[Option<Event>; ACTORS]>,
    intrinsic: Box<[Option<Intrinsic>; ACTORS]>,
    last: Option<Event>,
    pending: bool,
    current: (u64, u64),
    last_semantic: Option<(u64, u64, Event)>,
    contacts: u64,
    notices: u64,
    quiet: u64,
    damage: f64,
}
impl Default for Effects {
    fn default() -> Self {
        Self::new(super::BASE_PROP_CAPACITY)
    }
}
impl Effects {
    pub(super) fn new(props: usize) -> Self {
        assert!(props <= PROP_CAPACITY);
        Self {
            outcomes: vec![None; 2 * props].into_boxed_slice(),
            len: 0,
            walls: vec![None; ACTORS].into_boxed_slice().try_into().unwrap_or_else(|_|panic!("fixed Source owner length")),
            intrinsic: vec![None; ACTORS].into_boxed_slice().try_into().unwrap_or_else(|_|panic!("fixed Source owner length")),
            last: None,
            pending: false,
            current: (0, 0),
            last_semantic: None,
            contacts: 0,
            notices: 0,
            quiet: 0,
            damage: 0.,
        }
    }
}
impl Effects {
    pub(super) const fn heap_capacity_bytes()->usize{ACTORS*(std::mem::size_of::<Option<Event>>()+std::mem::size_of::<Option<Intrinsic>>())}
    pub fn preflight(&self, car: &Car, count: usize, speed: f64) -> Result<(), Error> {
        if self.pending {
            return Err(Error::ForeignSource);
        }
        if count > self.outcomes.len() / 2
            || !speed.is_finite()
            || speed < 0.
            || !car.damage.is_finite()
            || !(car.damage + speed * 2. * (PROP_CAPACITY + 3) as f64).is_finite()
            || !(self.damage + speed * 2. * (PROP_CAPACITY * ACTORS + 3*ACTORS) as f64).is_finite()
            || [self.contacts, self.notices, self.quiet]
                .into_iter()
                .any(|n| {
                    n.checked_add((PROP_CAPACITY * ACTORS + 3*ACTORS) as u64)
                        .is_none()
                })
            || car.damage_state().is_some_and(|s| {
                s.version()
                    .checked_add((PROP_CAPACITY + 3) as u64)
                    .is_none()
            })
        {
            return Err(Error::Limit);
        }
        Ok(())
    }
    pub fn begin(&mut self, epoch: u64, sequence: u64) {
        self.current = (epoch, sequence);
        self.walls.fill(None);
        self.intrinsic.fill(None);
        self.len = 0;
    }
    pub fn finish(&mut self) {
        self.pending = true;
    }
    pub fn acknowledge_empty(&mut self) -> Result<(), Error> {
        if self.len != 0 || self.walls.iter().any(Option::is_some) || self.intrinsic.iter().any(Option::is_some) {
            return Err(Error::ForeignSource);
        }
        self.pending = false;
        Ok(())
    }
    pub fn pending(&self) -> bool {
        self.pending
    }
    pub fn take(&mut self, epoch: u64, sequence: u64) -> Result<Batch, Error> {
        if !self.pending {
            return Err(Error::ForeignSource);
        }
        self.pending = false;
        Ok(Batch {
            epoch,
            sequence,
            outcomes: self.outcomes[..self.len].into(),
            len: self.len,
            walls: drain_rows(&self.walls[..]),
            intrinsic: drain_rows(&self.intrinsic[..]),
        })
    }
    pub fn intrinsic(&mut self,slot:usize,body:CityActorId,records:[Option<sop_core::driving::motion::Impact>;2],damage_before:f64,damage_after:f64)->Result<(),Error>{
        if slot>=ACTORS||self.intrinsic[slot].is_some()||self.intrinsic.iter().flatten().any(|e|e.body==body){return Err(Error::ForeignSource);}
        sop_core::play::native_car::Impacts::from_records(records).map_err(|_|Error::Invalid)?;
        if records.iter().all(Option::is_none){return Ok(());}
        self.damage+=damage_after-damage_before;self.notices+=records.iter().flatten().count() as u64;
        self.intrinsic[slot]=Some(Intrinsic{body,records,damage_before,damage_after});Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn contact(
        &mut self,
        b: &mut Backend,
        prop: &mut Prop,
        id: CityActorId,
        car: &mut Car,
        body: Body,
        am: prop_impacts::Motion,
        bm: prop_impacts::Motion,
        sequence: u64,
        wall: &mut Option<Event>,
    ) -> Result<Option<super::Knock>, Error> {
        let before = car.damage;
        let Some(applied) =
            prop_impacts::apply_contact(b, prop, Some(id), car, body, am, bm, sequence)?
        else {
            return Ok(None);
        };
        let event = Event {
            contact: applied.receipt,
            damage_before: before,
            damage_after: car.damage,
        };
        self.contacts += 1;
        self.damage += event.contact.damage;
        self.last = Some(event);
        if event.contact.rule.detachment() || event.contact.notice.is_some() {
            // One fixing owner and one global cooldown-controlled against notice per prop.
            if self.len == self.outcomes.len() {
                return Err(Error::Limit);
            }
            self.outcomes[self.len] = Some(event);
            self.len += 1;
            self.last_semantic = Some((self.current.0, self.current.1, event));
            self.notices += u64::from(event.contact.notice.is_some());
        } else {
            self.quiet += 1;
        }
        if applied.wall.is_some()
            && wall.is_none_or(|old| event.contact.closing_speed > old.contact.closing_speed)
        {
            *wall = Some(event);
        }
        Ok(applied.knock)
    }
    pub fn finish_car(
        &mut self,
        slot: usize,
        car: &mut Car,
        wall: Option<Event>,
    ) -> Result<(), Error> {
        let Some(mut event) = wall else { return Ok(()) };
        let tough = match car.kind() {
            sop_core::driving::VehicleKind::FourWheel(_) => {
                car.four_wheel().ok_or(Error::Invalid)?.toughness
            }
            sop_core::driving::VehicleKind::TwoWheel(k) => {
                sop_core::two_wheel::profile(k).spec().toughness
            }
        };
        let damage = (event.contact.closing_speed - tough).max(0.) * super::r2::impact_scale(car);
        event.damage_before = car.damage;
        car.damage += damage;
        event.damage_after = car.damage;
        event.contact.damage = damage;
        car.knock_dent(
            event.contact.point[0],
            -event.contact.point[2],
            event.contact.closing_speed,
            None,
        )
        .map_err(|_| Error::Invalid)?;
        event.contact.heard = event.contact.closing_speed;
        event.contact.notice = Some(prop_impacts::Notice {
            by_prop: false,
            speed: event.contact.closing_speed,
            mass: car.mass(),
        });
        self.damage += damage;
        self.notices += 1;
        self.last = Some(event);
        self.walls[slot] = Some(event);
        self.last_semantic = Some((self.current.0, self.current.1, event));
        Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"source_npc_bin_rules_same_scene","pending":self.pending,"contacts":self.contacts,"notices":self.notices,"quiet":self.quiet,"damage":self.damage,"last":self.last,"last_semantic":self.last_semantic.map(|(epoch,sequence,event)|serde_json::json!({"epoch":epoch,"sequence":sequence,"event":event})),"semantic":self.outcomes[..self.len].iter().chain(self.walls.iter()).flatten().collect::<Vec<_>>(),"intrinsic":self.intrinsic.iter().flatten().map(|e|serde_json::json!({"body":e.body,"damage_before":e.damage_before,"damage_after":e.damage_after,"records":e.records.iter().flatten().map(|r|serde_json::json!({"kind":format!("{:?}",r.kind),"speed":r.speed,"point":[r.x,r.y],"mass":r.mass})).collect::<Vec<_>>()})).collect::<Vec<_>>(),"intrinsic_capacity":ACTORS,"semantic_capacity":self.outcomes.len()+3*ACTORS,"source_bike_toughness":sop_core::two_wheel::profile(sop_core::two_wheel::Kind::Bike).spec().toughness,"source_moto_toughness":sop_core::two_wheel::profile(sop_core::two_wheel::Kind::Moto).spec().toughness,"quiet_policy":"applied_to_real_car_counted_and_last_only"})
    }
}
#[cfg(test)]
pub(super) fn capacity_bytes() -> usize {
    std::mem::size_of::<Effects>() + drained_capacity_bytes(super::BASE_PROP_CAPACITY)
}
// Preserve slot order. Copy a bounded slice once, without geometric Vec
// growth, an extra allocation on resize, or copying empty trailing slots.
fn drain_rows<T: Copy>(rows: &[Option<T>]) -> Box<[Option<T>]> {
    let n = rows.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
    rows[..n].into()
}
pub(super) fn drained_capacity_bytes(props: usize) -> usize {
    // Two semantic arrays (live and drained), one drained wall/intrinsic
    // pair. Effects::heap_capacity_bytes already charges the live pair.
    2 * std::mem::size_of::<Batch>() + 4 * props * std::mem::size_of::<Option<Event>>()
        + Effects::heap_capacity_bytes() + std::mem::size_of::<Event>() + std::mem::size_of::<Intrinsic>()
}
/// Existing actual Home/cooker case calls this with the SAME complete Source
/// receipt. Initial velocity/placement are explicit CPU fixture inputs, not an
/// ordinary-control or city-population acceptance claim.
#[cfg(test)]
pub(super) fn exercise_scene_fixture(
    tile: &sop_world::tile_job::PreparedTile,
    assets: std::sync::Arc<super::bins::Assets>,
    receipt: &std::sync::Arc<sop_world::native_bins::Receipt>,
) {
    use super::{CookLimits, Cooked, Limits, Scene, actors, bins, ridden};
    use sop_core::{
        city_identity::CityIds, driving::Controls, network::GraphBudget, support::Support,
        traffic::CityVehicle,
    };
    use sop_world::streaming::{Ticket, TileId};
    let mut scene = Scene::new(
        9,
        tile.world.index.clone(),
        assets.clone(),
        Limits {
            shape_bytes: 94 * 1024 * 1024,
            ..Default::default()
        },
    )
    .unwrap();
    let ticket = Ticket {
        tile: TileId(2, 1),
        generation: 1,
    };
    scene.expect(9, ticket).unwrap();
    scene
        .install(
            9,
            ticket,
            Cooked::prepare(
                tile.physics.as_ref().unwrap().as_ref().unwrap(),
                CookLimits::default(),
                || false,
            )
            .unwrap(),
        )
        .unwrap();
    scene
        .add_bin(
            9,
            bins::Seed::from_receipt(receipt.clone(), 905, &assets).unwrap(),
        )
        .unwrap();
    let centre = scene.backend.pose(scene.props[0].body).0;
    let mut hatch = Car::new(1., -179., std::f64::consts::FRAC_PI_2);
    let mut hs = Support::default();
    hs.track(&*tile.world, hatch.x, hatch.y);
    let mut car = Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, 0., 0., std::f64::consts::FRAC_PI_2).unwrap();
    car.x = centre[0] - assets.half()[0] - car.dimensions().width / 2. - 0.045;
    car.y = -centre[2];
    let budget = GraphBudget::new(Default::default());
    let ids = CityIds::new(&budget, 4).unwrap();
    let mut support = Support::default();
    support.track(&*tile.world, car.x, car.y);
    let mut vehicle =
        CityVehicle::from_restored_cycle(&budget, &ids, car, support, "#12AbEF").unwrap();
    vehicle.car.vx = 6.;
    vehicle
        .car
        .seat_cycle(sop_core::crowd::Look::SOURCE_SELF)
        .unwrap();
    let id = vehicle.id();
    let input = actors::Inputs::default();
    let mut detachment = None;
    let mut handle = None;
    let mut prior_damage = 0.;
    for _ in 0..120 {
        let pose = |c: &Car, s: &Support| {
            sop_core::presentation::car_transform(c, s, &*tile.world)
                .unwrap()
                .render_matrix_f64()
                .to_cols_array_2d()
        };
        let hm = pose(&hatch, &hs);
        let bm = pose(&vehicle.car, &vehicle.support);
        let intent = Some(super::driver::Intent::Traffic(sop_core::traffic::MotionIntent {
            target: [vehicle.car.x, vehicle.car.y+4.],
            heading: std::f64::consts::FRAC_PI_2,
            speed: if detachment.is_none() { 6. } else { 0. },
            braking: detachment.is_some(),
        }));
        let mut prepared = super::ridden::empty_prepared();
        prepared[0] = Some(ridden::Prepared {
            vehicle: &vehicle,
            matrix: bm,
            intent,
        });
        scene.set_r2_ridden_footprints(&prepared).unwrap();
        scene.prepare_r2(9, &hatch, hm, &input).unwrap();
        scene.prepare_r2_ridden(9, &prepared, &[]).unwrap();
        let status = scene.r2_status();
        let observed = status["ridden_bikes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == serde_json::to_value(id).unwrap())
            .unwrap();
        let raw = observed["body_handle"].as_array().unwrap();
        let body = rapier3d_f64::dynamics::RigidBodyHandle::from_raw_parts(
            raw[0].as_u64().unwrap() as u32,
            raw[1].as_u64().unwrap() as u32,
        );
        if let Some(old) = handle {
            assert_eq!(body, old);
        }
        handle = Some(body);
        assert!((scene.backend.world.bodies[body].mass() - 90.).abs() < 1e-10);
        let mut bodies = super::ridden::empty_inputs();
        bodies[0] = Some(ridden::Input {
            vehicle: &mut vehicle,
            matrix: bm,
            intent,
        });
        let before = scene.steps();
        scene
            .run_r2_pair_ridden(
                9,
                &mut hatch,
                Some(Controls {
                    handbrake: true,
                    ..Default::default()
                }),
                None,
                &input,
                Default::default(),
                &mut bodies,
            )
            .unwrap();
        assert_eq!(scene.steps(), before + 1);
        assert!(vehicle.car.speed() < 20.);
        assert!(ids.is_live(id));
        let player = scene.take_r2_prop_impacts(9).unwrap();
        assert!(
            player.records().all(|p| p.body != Some(id)),
            "NPC cannot use player batch"
        );
        if !scene.r2_status()["npc_prop_impacts"]["semantic"]
            .as_array()
            .unwrap()
            .is_empty()
        {
            assert!(
                scene.acknowledge_r2(9).is_err(),
                "unconsumed NPC effects cannot disappear"
            );
        }
        assert!(scene.take_r2_npc_prop_impacts(8).is_err());
        let batch = scene.take_r2_npc_prop_impacts(9).unwrap();
        assert_eq!((batch.epoch(), batch.sequence()), (9, scene.steps()));
        for e in batch.events() {
            let r = &e.contact;
            assert_eq!(r.body, Some(id));
            assert_eq!(r.row, 905);
            assert_eq!(r.source_digest, receipt.source_digest());
            assert!(r.impulse_to_prop.iter().map(|n| n * n).sum::<f64>() > 0.);
            assert!((e.damage_after - e.damage_before - r.damage).abs() < 1e-10);
            if matches!(r.rule, Rule::Detachment) {
                assert!(detachment.is_none());
                let speed = r.fixing_speed.unwrap();
                assert!(speed > 2.5);
                assert!(vehicle.car.two_wheel().is_some());
                assert!((r.damage - speed * 0.05 * 0.5).abs() < 1e-10,
                    "cycle bin damage {} at fixing speed {}", r.damage, speed);
                detachment = Some(*e);
            }
        }
        assert!(scene.take_r2_npc_prop_impacts(9).is_err());
        scene.acknowledge_r2(9).unwrap();
        assert!(vehicle.car.damage >= prior_damage);
        prior_damage = vehicle.car.damage;
        hs.track(&*tile.world, hatch.x, hatch.y);
        vehicle
            .support
            .track(&*tile.world, vehicle.car.x, vehicle.car.y);
    }
    if detachment.is_none(){eprintln!("NPC fixture absent: binCentre={centre:?} binHalf={:?} bikeXYH={:?} pose={:?} npc={}",assets.half(),[vehicle.car.x,vehicle.car.y,vehicle.car.h],vehicle.car.origin,scene.r2_status()["npc_prop_impacts"]);}
    let event = detachment.expect("same-Scene actual Source NPC bin contact absent");
    assert!(event.contact.first_fixed_response || event.contact.fixing_speed.is_some());
    assert!(scene.props[0].detached);
    eprintln!(
        "actual NPC bin same-Scene records={} shapes={} sourceRow={} damage={} closing={}",
        scene.status().owned_bytes,
        scene.status().shape_reservation_bytes,
        event.contact.row,
        event.contact.damage,
        event.contact.closing_speed
    );
    assert!(scene.status().owned_bytes < super::R2_OWNER_RECORD_BYTES);
    drop(scene);
    assert!(ids.is_live(id));
    drop(vehicle);
    assert!(!ids.is_live(id));
}

/// Synthetic audio-receiver fixture, not a physical encounter receipt.
#[cfg(test)]
#[allow(dead_code,reason="Canonical cfg(test) fixture consumed by Native audio carriers; shared CPU crate does not host audio")]
pub(crate) fn audio_fixture(epoch: u64, sequence: u64, id: CityActorId) -> Batch {
    let source = prop_impacts::audio_fixture(epoch, sequence, false);
    let mut r = *source.records().next().unwrap();
    r.body = Some(id);
    r.damage = r.fixing_speed.unwrap() * 0.05 * 0.5;
    r.notice.as_mut().unwrap().mass = 90.;
    let mut e = Effects::default();
    e.outcomes[0] = Some(Event {
        contact: r,
        damage_before: 0.,
        damage_after: r.damage,
    });
    e.len = 1;
    e.finish();
    e.take(epoch, sequence).unwrap()
}

#[cfg(test)]
#[allow(dead_code,reason="Canonical cfg(test) fixture consumed by Native audio carriers; shared CPU crate does not host audio")]
pub(crate) fn intrinsic_audio_fixture(epoch:u64,sequence:u64,id:CityActorId)->Batch{
    use sop_core::driving::motion::{Impact,ImpactKind};
    let mut effects=Effects::default();effects.begin(epoch,sequence);
    effects.intrinsic(0,id,[Some(Impact{kind:ImpactKind::Car,speed:5.,x:1.,y:2.,mass:1450.}),Some(Impact{kind:ImpactKind::Wall,speed:4.,x:2.,y:3.,mass:1450.})],0.,4.).unwrap();
    effects.finish();effects.take(epoch,sequence).unwrap()
}



#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_drain_keeps_slot_order_holes_and_live_rows_independent() {
        let mut rows = [None; ACTORS];
        assert!(drain_rows(&rows).is_empty());
        rows[87] = Some(2);
        rows[0] = Some(1);
        let first = drain_rows(&rows);
        assert_eq!(first.len(), 88);
        rows[0] = None;
        rows[ACTORS - 1] = Some(3);
        let next = drain_rows(&rows);
        assert_eq!(next.len(), ACTORS);
        assert_eq!(first.iter().flatten().copied().collect::<Vec<_>>(), [1, 2]);
        assert_eq!(next.iter().flatten().copied().collect::<Vec<_>>(), [2, 3]);
    }

    #[test]
    fn npc_prop_record_preflight_measures_production_types() {
        let prior = 1_030_290usize;
        let extra = capacity_bytes();
        eprintln!(
            "NPC prop Receipt={} Event={} Effects={} drainedBatch={} transient={} extra={} projectedHome={} priorHeadroom={}",
            std::mem::size_of::<Receipt>(),
            std::mem::size_of::<Event>(),
            std::mem::size_of::<Effects>(),
            std::mem::size_of::<Batch>(),
            std::mem::size_of::<Event>(),
            extra,
            prior + extra,
            1024 * 1024 - prior
        );
        // Preserve the measured old1MiB refusal; the selected2MiB owner share
        // remains inside the unchanged96MiB Scene and768MiB cache.
        assert!(prior + extra > 1024 * 1024);
        assert!(prior + extra < 2 * 1024 * 1024);
    }
}
