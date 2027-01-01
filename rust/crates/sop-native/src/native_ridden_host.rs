//! Bounded native lease roster. No Car constructor, RNG, movement or world step.
use crate::{native_motion::NativeMotion, native_traffic::NativeTraffic};
use sop_core::{
    city_identity::CityActorId,
    driving::Car,
    play::Ground,
    presentation::car_transform,
    traffic::CityVehicle,
};
pub use crate::native_physics::driver::{CAPACITY,Intent,Planned};
use crate::native_physics::driver::taxi_surface;
/// Native owner assembly adds host methods without extending a foreign type.
/// The transparent wrapper retains the exact shared roster and no extra state.
#[repr(transparent)]
#[derive(Default)]
pub struct Plan(crate::native_physics::driver::Plan);
const _:()=assert!(std::mem::size_of::<Plan>()==std::mem::size_of::<crate::native_physics::driver::Plan>()
    &&std::mem::align_of::<Plan>()==std::mem::align_of::<crate::native_physics::driver::Plan>());
impl std::ops::Deref for Plan {type Target=crate::native_physics::driver::Plan;fn deref(&self)->&Self::Target{&self.0}}
impl std::ops::DerefMut for Plan {fn deref_mut(&mut self)->&mut Self::Target{&mut self.0}}
use crate::native_physics::driver::{ContactCandidate,AdmissionSupport,ParkedProbe};
// A responder returned here can be admitted again in the very same prefix.
// Decide against one immutable view, including the rider away from Original,
// aircraft and the swept contact neighbourhood of every retained controller.
// Only the existing Scene handoff may actually release a controller.
pub(super) struct FarReturns {
    ids: [Option<CityActorId>; CAPACITY],
    len: usize,
}

impl FarReturns {
    pub fn allows(&self, id: CityActorId) -> bool {
        self.ids[..self.len].contains(&Some(id))
    }
}

fn separated<'a>(
    car: &Car,
    height: Option<f64>,
    mut centres: impl Iterator<Item = [f64; 2]>,
    mut peers: impl Iterator<Item = (&'a Car, Option<f64>)>,
) -> bool {
    let reach = 32. + car.speed() / 60.;
    centres.all(|p| (car.x - p[0]).abs() > reach || (car.y - p[1]).abs() > reach)
        && !peers.any(|(other, floor)| {
            crate::native_physics::driver::contact_reachable(car, height, other, floor)
        })
}

pub(super) fn far_returns(
    traffic: Option<&NativeTraffic>,
    motion: Option<&NativeMotion>,
    police: Option<&crate::native_police::State>,
    medical: Option<&crate::native_medical::State>,
    fire: Option<&crate::native_fire::State>,
    centres: impl Iterator<Item = [f64; 2]> + Clone,
    props: impl Fn(ParkedProbe<'_>) -> anyhow::Result<bool>,
) -> anyhow::Result<FarReturns> {
    let mut out = FarReturns { ids: [None; CAPACITY], len: 0 };
    for c in sources(None, motion, police, medical, fire) {
        let v = c.vehicle;
        if v.car.external_motion.is_none() || v.pavement_driver()
            || c.loose && !crate::native_physics::ridden::police_profile(&v.car)
        {
            continue;
        }
        let peers = sources(traffic, motion, police, medical, fire)
            .map(|p| p.vehicle)
            .filter(|p| p.id() != v.id() && p.car.external_motion.is_some())
            .map(|p| (&p.car, p.support.height));
        if separated(&v.car, v.support.height, centres.clone(), peers)
            && !props(ParkedProbe::new(&v.car, v.support.height))?
        {
            let Some(slot) = out.ids.get_mut(out.len) else { break };
            *slot = Some(v.id());
            out.len += 1;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod responder_returns {
    use super::*;
    use sop_core::vehicle::{self, FourWheelClass};

    #[test]
    fn retain_for_rider_aircraft_and_finite_neighbours_before_distant_return() {
        let car = |kind, x| Car::from_profile(vehicle::profile(kind, None).unwrap(), x, 0., 0.).unwrap();
        let patrol = car(FourWheelClass::Police, 0.);
        let pickup = car(FourWheelClass::Pickup, 3.49);
        let remote = [[82.4, 0.], [93.17, 0.]];
        let far = |centres: &[[f64; 2]], peers: &[(&Car, Option<f64>)]| {
            separated(&patrol, Some(0.), centres.iter().copied(), peers.iter().copied())
        };
        assert!(far(&remote, &[]));
        assert!(!far(&remote, &[(&pickup, Some(0.))]));
        assert!(far(&remote, &[(&pickup, Some(20.))]));
        for point in [[26.9, 0.], [0., 16.], [32., -32.]] {
            assert!(!far(&[remote[0], remote[1], point], &[]));
        }
    }
}

fn support_error(
    v: &CityVehicle,
    support: &mut Option<AdmissionSupport>,
    gate: &'static str,
) -> &'static str {
    *support = AdmissionSupport::new(v).ok();
    // A tile queue can be empty while a particular vehicle still lacks
    // support. Preserve the existing wait code and report the failed gate
    // without logging every retry or asking the world for additional data.
    thread_local! {
        static LAST: std::cell::Cell<Option<std::time::Instant>> =
            const { std::cell::Cell::new(None) };
    }
    LAST.with(|last| {
        if last.get().is_some_and(|t| t.elapsed().as_secs() < 5) { return; }
        last.set(Some(std::time::Instant::now()));
        tracing::info!(gate, id=?v.id(), kind=?v.car.kind(), x=v.car.x, y=v.car.y,
            level=?v.support.level, height=?v.support.height,
            region=?support.as_ref().map(|p|p.region), "R2 vehicle support wait");
    });
    "actual_ridden_vehicle_support"
}
pub fn consumer_support(v:&CityVehicle,reason:&str,support:&mut Option<AdmissionSupport>)->anyhow::Result<()>{
    if matches!(reason,"actual_legacy_consumer_support"|"actual_legacy_consumer_swept_support"){
        *support=Some(AdmissionSupport::legacy_consumer(v).map_err(|e|anyhow::anyhow!("actual consumer support envelope: {e:?}"))?);
    }Ok(())
}
// Borrow the immutable controller through both scans (including the large
// roster fallback). Only a selected lease needs an actual route lookahead.
type Candidate<'a> = ContactCandidate<'a, &'a sop_core::traffic::Agent>;
fn resolve(intent: Intent<&sop_core::traffic::Agent>) -> Intent {
    match intent {
        Intent::Traffic(agent) => Intent::Traffic(agent.motion_intent()),
        Intent::Police(c) => Intent::Police(c),
        Intent::Medical(c) => Intent::Medical(c),
        Intent::Fire(c) => Intent::Fire(c),
        Intent::Parked => Intent::Parked,
        Intent::SourceLoose => Intent::SourceLoose,
    }
}
fn sources<'a>(traffic:Option<&'a NativeTraffic>,motion:Option<&'a NativeMotion>,police:Option<&'a crate::native_police::State>,medical:Option<&'a crate::native_medical::State>,fire:Option<&'a crate::native_fire::State>)->impl Iterator<Item=Candidate<'a>>{
    traffic.into_iter().flat_map(|t|t.agents().iter().map(|a|Candidate{vehicle:a.vehicle(),intent:Some(Intent::Traffic(a)),loose:false}))
        .chain(motion.into_iter().flat_map(|m|m.loose().iter().map(|v|Candidate{vehicle:v.vehicle(),intent:if v.vehicle().source_parked_origin(){Some(Intent::Parked)}else{None},loose:true})))
        .chain(police.into_iter().flat_map(|p|p.cars().iter().map(|c|Candidate{vehicle:&c.vehicle,intent:Some(Intent::Police(c.r2_controls)),loose:false})))
        .chain(medical.into_iter().flat_map(|m|m.rigs().iter().map(|r|Candidate{vehicle:&r.vehicle,intent:Some(Intent::Medical(r.controls)),loose:false})))
        .chain(fire.into_iter().flat_map(|f|f.rigs().iter().map(|r|Candidate{vehicle:&r.vehicle,intent:Some(Intent::Fire(r.controls)),loose:false})))
}
// Use the same full-ID order as sources() for every read-only lease
// lookup. In particular, membership never needs a fresh route lookahead.
fn source_vehicle<'a>(
    id: CityActorId,
    traffic: Option<&'a NativeTraffic>,
    motion: Option<&'a NativeMotion>,
    police: Option<&'a crate::native_police::State>,
    medical: Option<&'a crate::native_medical::State>,
    fire: Option<&'a crate::native_fire::State>,
) -> Option<&'a CityVehicle> {
    traffic.and_then(|t| t.vehicle(id))
        .or_else(|| motion.and_then(|m| m.vehicle(id)))
        .or_else(|| police.and_then(|p| p.vehicle(id)))
        .or_else(|| medical.and_then(|m| m.vehicle(id)))
        .or_else(|| fire.and_then(|f| f.vehicle(id)))
}
pub fn support_current(proof:AdmissionSupport,traffic:Option<&NativeTraffic>,motion:Option<&NativeMotion>,police:Option<&crate::native_police::State>,medical:Option<&crate::native_medical::State>,fire:Option<&crate::native_fire::State>)->bool{
    source_vehicle(proof.id, traffic, motion, police, medical, fire)
        .is_some_and(|v| (proof.cpu_only() || crate::native_physics::ridden::admitted(&v.car)) && proof.matches(v))
}
#[derive(Debug)]
pub enum AdmissionError {
    Hold(&'static str),
    Fault(anyhow::Error),
}
impl From<&'static str> for AdmissionError {
    fn from(reason: &'static str) -> Self { Self::Hold(reason) }
}

#[allow(clippy::too_many_arguments,reason="Borrow the actual funded Police owner alongside unchanged finite-car/source support inputs")]
fn select(out:&mut crate::native_physics::driver::Plan,counts:&mut[usize;4],candidate:Candidate<'_>,kept:bool,contact:bool,world:&impl Ground,support:&mut Option<AdmissionSupport>,police:Option<&crate::native_police::State>)->Result<(),AdmissionError>{
    let v=candidate.vehicle;let car=&v.car;let id=v.id();
    // Each admitted owner increments exactly one of the four class counts.
    // Selection appends densely. Unused capacity cannot contain a duplicate.
    let i=counts.iter().sum::<usize>();
    if out.values[..i].iter().flatten().any(|p|p.id==id){return Err("actual_duplicate_finite_owner".into());}
    let road=car.four_wheel().is_some()&&crate::native_physics::ridden::admitted(car);
    let cop=crate::native_physics::ridden::police_profile(car);let medic=crate::native_medical::source_body(id,car);let firefighter=crate::native_fire::source_body(id,car);
    let bare=car.two_wheel().is_some()&&car.cycle_rider().is_none();
    // A scene change clears the old roster. A loose bike from that solve
    // still owes one import even if the contact that woke it has ended.
    let loose_import = candidate.loose && (contact || car.requires_external_import());
    if !kept && bare && !matches!(candidate.intent, Some(Intent::Parked)) && !loose_import {
        return Ok(());
    }
    if !(car.two_wheel().is_some()||road) {
        return Err(AdmissionError::Fault(anyhow::anyhow!("R2 unsupported road owner {id:?}")));
    }
    if !crate::native_physics::ridden::admitted(car){return Err("actual_ridden_profile_physics_unavailable".into());}
    if !kept && let Some(p) = &car.physical && let Err(error) = p.handoff(car) {
        if matches!(candidate.intent, Some(Intent::Traffic(a)) if v.requires_traffic_body() || a.requires_physical_turn()) {
            return Err(AdmissionError::Fault(anyhow::anyhow!("R2 cannot import required traffic body {id:?}: {error:?}")));
        }
        if contact {
            return Err(AdmissionError::Fault(anyhow::anyhow!("R2 cannot transfer contacting owner {id:?}: {error:?}")));
        }
        // A broad proximity request alone does not supersede the existing owner.
        return Ok(());
    }
    if !crate::native_traffic::traffic_chassis_ready(world, car){return Err(support_error(v,support,"chassis").into());}
    // Ground-fit checks are for importing a rider. A retained Rapier bike
    // can have one wheel in midair at the edge of a bridge. Retrying the
    // import against the same surface would block the very step that can
    // resolve its contacts. Keep the swept world gate above and the normal
    // finite transform, scene ownership and collider gates on every step.
    let live_cycle = kept && car.two_wheel().is_some()
        && car.external_motion.is_some_and(|motion| motion.wheel_count == 2);
    if !live_cycle && !crate::native_physics::driver::rider_level_supported(v,world) {
        return Err(support_error(v,support,"rider_level").into());
    }
    car_transform(car,&v.support,world).map_err(|_|support_error(v,support,"transform"))?;
    let police_limit=if cop{police.map_or(Ok(crate::native_physics::actors::contact_capacity::POLICE_CARS),|p|p.r2_car_admission_limit(id)).map_err(|_|"actual_police_primary_namespace")?}else{crate::native_physics::actors::contact_capacity::POLICE_CARS};
    if cop{counts[1]+=1;}else if medic{counts[2]+=1;}else if firefighter{counts[3]+=1;}else{counts[0]+=1;}
    if counts[0]>crate::native_physics::actors::contact_capacity::ROAD_PEERS||counts[1]>police_limit||counts[2]>crate::native_physics::actors::contact_capacity::MEDICAL_CARS||counts[3]>crate::native_physics::actors::contact_capacity::FIRE_CARS{return Err("actual_local_road_police_capacity".into());}
    if i==CAPACITY{return Err("actual_ridden_physics_capacity".into());}
    out.values[i]=Some(Planned{id,intent:if bare&&candidate.loose&&!kept&&!matches!(candidate.intent,Some(Intent::Parked)){Some(Intent::SourceLoose)}else{candidate.intent.map(resolve)}});Ok(())
}

#[cfg(test)]
#[test]
fn reset_reimports_a_loose_cycle_even_after_it_loses_contact() {
    use sop_core::{city_identity::CityIds, driving::ExternalMotion, network::{GraphBudget, GraphLimits}, support::Support};

    struct GroundAt(bool);
    impl Ground for GroundAt {
        fn ready(&self, _: f64, _: f64) -> bool { self.0 }
        fn ready_region(&self, _: [[f64; 2]; 2]) -> bool { self.0 }
        fn height(&self, _: f64, _: f64) -> f64 { 14. }
        fn solid(&self, _: f64, _: f64) -> bool { false }
    }

    // One of the three detached bicycles at the second Újezd travel.
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new(&budget, 1).unwrap();
    let car = Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, -4388.32, 2392.22, 1.44765).unwrap();
    let mut support = Support::default();
    support.level = Some(0);
    support.height = Some(14.);
    let mut v = CityVehicle::from_restored_cycle(&budget, &ids, car, support, "#123456").unwrap();
    assert!(v.car.cycle_rider().is_none());

    let admit = |v: &CityVehicle, loose, contact, ready| {
        let mut plan = Plan::default();
        let mut request = None;
        let candidate = Candidate { vehicle: v, intent: None, loose };
        let mut counts = [0; 4];
        let result = select(&mut plan, &mut counts, candidate, false, contact, &GroundAt(ready), &mut request, None);
        if !ready {
            assert!(matches!(result, Err(AdmissionError::Hold("actual_ridden_vehicle_support"))));
            assert_eq!(request.unwrap().id, v.id());
            assert!(plan.ids().next().is_none());
            return false;
        }
        result.unwrap();
        assert!(request.is_none());
        let Some(p) = plan.values[0] else { return false };
        assert_eq!(p.id, v.id());
        assert_eq!(counts, [1, 0, 0, 0]);
        assert!(matches!(p.intent, Some(Intent::SourceLoose)));
        true
    };
    assert!(!admit(&v, true, false, true));
    assert!(admit(&v, true, true, true));
    v.car.origin = [v.car.x, v.car.y, 14.478];
    v.car.external_motion = Some(ExternalMotion {
        owner: 3, sequence: 1440, linear_velocity: [0.; 3], angular_velocity: [0.; 3],
        wheel_rotation: [0.; 4], wheel_steering: [0.; 4], wheel_contact: [true, true, false, false],
        suspension_length: [0.04, 0.04, 0., 0.], up: 1., sleeping: true, wheel_count: 2,
    });
    assert!(!admit(&v, true, false, true));
    let id = Some(v.id());
    let stop = v.car.prepare_external_stop(&budget, id, 3, 4, Some(0.478)).unwrap();
    v.car.apply_external_stop(stop, id, 3, 4).unwrap();
    assert!(v.car.stopped_external_matches(id, 4));
    assert!(admit(&v, true, false, true));
    assert!(!admit(&v, false, false, true));
    assert!(!admit(&v, true, false, false));
    // Admission does not claim a readback. The solver still owns that step.
    assert!(v.car.stopped_external_matches(id, 4));
}

#[cfg(test)]
#[test]
fn retained_rider_can_step_with_a_wheel_off_the_bridge() {
    use sop_core::{city_identity::CityIds, driving::ExternalMotion, network::{GraphBudget, GraphLimits}, support::Support};
    // Wilsonova, controller 22:289 at step 4012. The rear wheel remains
    // in contact just beyond the end of the declared level 1 mask.
    const X: f64 = -1999.7805197922244;
    const Y: f64 = 3008.0133997439552;
    const DECK: f64 = 19.97484638870182;
    struct Bridge(bool);
    impl Ground for Bridge {
        fn height(&self, x: f64, _: f64) -> f64 {
            // Fitted ground under rear, centre and front respectively.
            if x < X { 19.724810573252604 } else if x == X { 19.683898004746485 } else { 19.6765438377357 }
        }
        fn solid(&self, _: f64, _: f64) -> bool { false }
        fn ready(&self, _: f64, _: f64) -> bool { self.0 }
        fn ready_region(&self, _: [[f64; 2]; 2]) -> bool { self.0 }
        fn raw_level_height(&self, x: f64, _: f64, level: i32) -> f64 {
            if level != 1 || x < X { f64::NAN } else if x == X { DECK } else { 19.987588301172224 }
        }
    }
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new(&budget, 1).unwrap();
    let car = Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, X, Y, 0.7938560736359022).unwrap();
    let mut support = Support::default();
    support.level = Some(1);
    support.height = Some(DECK);
    let mut v = CityVehicle::from_restored_cycle(&budget, &ids, car, support, "#123456").unwrap();
    v.car.seat_cycle(sop_core::crowd::Look::SOURCE_SELF).unwrap();
    let step = |v: &CityVehicle, kept, ready| {
        let mut plan = Plan::default();
        let mut request = None;
        let candidate = Candidate { vehicle: v, intent: None, loose: false };
        match select(&mut plan, &mut [0; 4], candidate, kept, false, &Bridge(ready), &mut request, None) {
            Ok(()) => { assert_eq!(plan.ids().next(), Some(v.id())); assert!(request.is_none()); true }
            Err(AdmissionError::Hold("actual_ridden_vehicle_support")) => {
                assert_eq!(request.unwrap().id, v.id());
                false
            }
            Err(other) => panic!("unexpected admission error {other:?}"),
        }
    };
    assert!(!step(&v, false, true));
    assert!(!step(&v, true, true));
    v.car.origin = [X, Y, 19.956018357890564];
    v.car.external_motion = Some(ExternalMotion {
        owner: 2, sequence: 4012, linear_velocity: [0.; 3], angular_velocity: [0.; 3],
        wheel_rotation: [0.; 4], wheel_steering: [0.; 4], wheel_contact: [false, true, false, false],
        suspension_length: [0.045, 0.0363559, 0., 0.], up: 0.916, sleeping: false, wheel_count: 2,
    });
    assert!(!step(&v, false, true));
    assert!(!step(&v, true, false));
    assert!(step(&v, true, true));
}
fn retired_source(id:CityActorId,traffic:Option<&NativeTraffic>,police:Option<&crate::native_police::State>,medical:Option<&crate::native_medical::State>,fire:Option<&crate::native_fire::State>)->bool {
    fire.is_some_and(|p|p.retired_before_contacts(id))||traffic.is_some_and(|t|t.retired_before_contacts(id))||police.is_some_and(|p|p.retired_before_contacts(id))||medical.is_some_and(|p|p.retired_before_contacts(id))
}
impl Plan {
    /// Existing Source retirement witnesses may precede the next collider cook.
    /// No missing-ID, liveness-only or distance shortcut grants retirement.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn source_retirements(traffic:Option<&NativeTraffic>,motion:Option<&NativeMotion>,police:Option<&crate::native_police::State>,medical:Option<&crate::native_medical::State>,fire:Option<&crate::native_fire::State>,retained:impl Iterator<Item=CityActorId>,owned:Option<CityActorId>)->Result<[Option<CityActorId>;CAPACITY],(&'static str,CityActorId)>{
        let mut retired=[None;CAPACITY];let mut len=0;
        for id in retained {
            if Some(id)==owned||source_vehicle(id,traffic,motion,police,medical,fire).is_some(){continue;}
            if !retired_source(id,traffic,police,medical,fire){return Err(("actual_ridden_owner_disappeared",id));}
            if len==CAPACITY{return Err(("actual_ridden_physics_capacity",id));}
            retired[len]=Some(id);len+=1;
        }
        Ok(retired)
    }
    #[allow(clippy::too_many_arguments)] // The existing bounded owners remain separately borrowed.
    pub fn prepare(
        &mut self,
        traffic: Option<&NativeTraffic>,
        motion: Option<&NativeMotion>,
        police: Option<&crate::native_police::State>,
        medical:Option<&crate::native_medical::State>,
        fire:Option<&crate::native_fire::State>,
        retained: impl Iterator<Item = CityActorId>,
        owned: Option<CityActorId>,
        stalled_driver: Option<CityActorId>,
        centres: impl IntoIterator<Item=[f64;2]>+Clone,
        primaries: [Option<(&Car,f64)>;2],
        world: &impl Ground,
        support:&mut Option<AdmissionSupport>,
        props: impl Fn(ParkedProbe<'_>) -> anyhow::Result<bool>,
    ) -> Result<(), AdmissionError> {
        *support=None;
        let mut old = [None; CAPACITY];
        let mut retained_len=0;
        for (i, id) in retained.enumerate() {
            if i == CAPACITY {
                return Err("actual_ridden_physics_capacity".into());
            }
            old[i] = Some(id);
            retained_len=i+1;
        }
        // The two funded rosters alternate only on acceptance. Each producer
        // writes a dense prefix (also on partial failure), so only that prefix
        // needs clearing on reuse. Preserve the tail of empty slots.
        let out = &mut self.0;
        for slot in out.values.iter_mut().take_while(|slot| slot.is_some()) { *slot = None; }
        for slot in out.retired.iter_mut().take_while(|slot| slot.is_some()) { *slot = None; }
        let mut counts=[0usize;4];
        for candidate in sources(traffic,motion,police,medical,fire){
            let v=candidate.vehicle;let id=v.id();
            if Some(id)==owned{continue;}
            let near=centres.clone().into_iter().any(|at|(v.car.x-at[0]).abs()<=16.+v.car.speed()/60.&&(v.car.y-at[1]).abs()<=16.+v.car.speed()/60.);
            let kept=old[..retained_len].contains(&Some(id));
            // Take the sealed collection truck and any returning patrol
            // into the next solve even outside the camera square.
            let required = !kept && matches!(candidate.intent, Some(Intent::Traffic(a))
                if v.requires_traffic_body() || a.requires_physical_turn());
            // The stopped driver's obligation is still a loose-body brake.
            // Admit the same lease to the ordinary support and contact
            // checks before the clearance controller can command a pedal.
            let stalled = Some(id) == stalled_driver && candidate.loose
                && candidate.intent.is_none() && v.crashed_driver()
                && crate::native_physics::ridden::admitted(&v.car);
            let initial=required||stalled||v.car.requires_external_import()||v.pavement_driver()||matches!(candidate.intent,Some(Intent::Parked))||near&&(v.car.cycle_rider().is_some()||crate::native_physics::ridden::responder_profile(&v.car)||(v.car.four_wheel().is_some()&&crate::native_physics::ridden::admitted(&v.car)&&candidate.intent.is_some()));
            // A detached body can travel beyond every primary. Seed the
            // same transitive closure before any legacy proxy is collected.
            let contact = !kept && props(ParkedProbe::new(&v.car, v.support.height))
                .map_err(AdmissionError::Fault)?;
            if kept || initial || contact {
                select(out,&mut counts,candidate,kept,contact,world,support,police)?;
            }
        }
        // Primary bodies and every already-selected finite body seed the SAME
        // bounded contact closure. Retained peers can leave the primary16m
        // square; an overlapping real lease must not become an infinite proxy.
        out.admit_resident_contacts(||sources(traffic,motion,police,medical,fire),owned,primaries,|out,candidate|select(out,&mut counts,candidate,false,true,world,support,police))?;
        let mut n = 0;
        let planned=counts.iter().sum::<usize>();
        for id in old[..retained_len].iter().flatten().copied() {
            if Some(id) == owned || out.values[..planned].iter().flatten().any(|p|p.id==id) {
                continue;
            }
            if !retired_source(id,traffic,police,medical,fire) {
                return Err("actual_ridden_owner_disappeared".into());
            }
            out.retired[n] = Some(id);
            n += 1;
        }
        // Only a hired passenger cab has this order. Sample once after
        // contact closure, never in the repeated selection scans.
        for agent in traffic.into_iter().flat_map(|t| t.agents()).filter(|a| a.taxi_order().is_some()) {
            if let Some(planned) = out.values[..planned].iter_mut().flatten().find(|p| p.id == agent.vehicle().id())
                && let Some(Intent::Traffic(intent)) = &mut planned.intent
            {
                taxi_surface::approach(agent, world, intent);
            }
        }
        Ok(())
    }
}
pub fn matrix(
    car: &Car,
    support: &sop_core::support::Support,
    world: &impl Ground,
) -> anyhow::Result<[[f64; 4]; 4]> {
    if car.four_wheel().is_some()&&let Some(physical)=&car.physical {
        let frame=physical.handoff(car).map_err(|e|anyhow::anyhow!("R2 police Source handoff: {e:?}"))?;
        return Ok(sop_core::presentation::Transform{origin:frame.origin,axes:frame.axes}.render_matrix_f64().to_cols_array_2d());
    }
    Ok(car_transform(car, support, world)
        .map_err(|e| anyhow::anyhow!("R2 ridden pose: {e:?}"))?
        .render_matrix_f64()
        .to_cols_array_2d())
}

pub struct Borrowed<'a> {
    pub riders: crate::native_physics::ridden::Inputs<'a>,
    pub loose_owned: Option<&'a mut CityVehicle>,
}
#[allow(clippy::too_many_arguments,reason="Actual linear Traffic, loose and responder owners remain separately borrowed")]
pub fn borrow<'a>(
    plan: &Plan,
    traffic: Option<&'a mut NativeTraffic>,
    motion: Option<&'a mut NativeMotion>,
    police: Option<&'a mut crate::native_police::State>,
    medical:Option<&'a mut crate::native_medical::State>,
    fire:Option<&'a mut crate::native_fire::State>,
    world: &impl Ground,
    owned: Option<CityActorId>,
) -> anyhow::Result<Borrowed<'a>> {
    let mut out = Borrowed {
        riders: std::iter::repeat_with(||None).take(plan.len()).collect(),
        loose_owned: None,
    };
    let slot = plan.slot_lookup();
    let mut insert = |v: &'a mut CityVehicle| -> anyhow::Result<()> {
        if Some(v.id()) == owned {
            anyhow::ensure!(out.loose_owned.is_none(), "duplicate owned lease");
            out.loose_owned = Some(v);
            return Ok(());
        }
        if let Some(i) = slot(v.id()) {
            let p = plan.values[i].as_ref().expect("borrowed roster slot");
            anyhow::ensure!(out.riders[i].is_none(), "duplicate ridden lease");
            let matrix = matrix(&v.car, &v.support, world)?;
            out.riders[i] = Some(crate::native_physics::ridden::Input {
                vehicle: v,
                matrix,
                intent: p.intent,
            });
        }
        Ok(())
    };
    if let Some(t) = traffic {
        for v in t.vehicles_mut() {
            insert(v)?;
        }
    }
    if let Some(m) = motion {
        for v in m.vehicles_mut() {
            insert(v)?;
        }
    }
    if let Some(p)=police{for c in p.cars_mut(){insert(&mut c.vehicle)?;}}
    if let Some(m)=medical{for r in m.rigs_mut(){insert(&mut r.vehicle)?;}}
    if let Some(f)=fire{for r in f.rigs_mut(){insert(&mut r.vehicle)?;}}
    anyhow::ensure!(
        out.riders.iter().flatten().count() == plan.len(),
        "actual ridden lease disappeared before Scene"
    );
    Ok(out)
}

pub fn prepared<'a>(
    plan: &Plan,
    traffic: Option<&'a NativeTraffic>,
    motion: Option<&'a NativeMotion>,
    police: Option<&'a crate::native_police::State>,
    medical:Option<&'a crate::native_medical::State>,
    fire:Option<&'a crate::native_fire::State>,
    world: &impl Ground,
) -> anyhow::Result<crate::native_physics::ridden::PreparedInputs<'a>> {
    let mut out = std::iter::repeat_with(||None).take(plan.len()).collect::<crate::native_physics::ridden::PreparedInputs>();
    for (i, p) in plan.values.iter().enumerate() {
        if let Some(p) = p {
            let v = source_vehicle(p.id, traffic, motion, police, medical, fire)
                .ok_or_else(|| anyhow::anyhow!("R2 prepared lease absent"))?;
            out[i] = Some(crate::native_physics::ridden::Prepared {
                vehicle: v,
                matrix: matrix(&v.car, &v.support, world)?,
                intent: p.intent,
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod source_retirement_tests {
    use super::*;
    use sop_core::{city_identity::CityIds,network::DriveGraph,support::Support,vehicle::{self,FourWheelClass}};
    #[test]
    fn pavement_controller_is_deferred_until_selected_and_keeps_source_target() {
        struct Flat;
        impl Ground for Flat {
            fn ready(&self,_:f64,_:f64)->bool{true}
            fn height(&self,_:f64,_:f64)->f64{0.}
            fn solid(&self,_:f64,_:f64)->bool{false}
        }
        crate::native_traffic::pavement_cache_tests::parked_arrival(|traffic,_,_,id| {
            let agent = &traffic.agents()[0];
            let expected = agent.motion_intent();
            let candidate = sources(Some(traffic),None,None,None,None).next().unwrap();
            assert!(matches!(candidate.intent,Some(Intent::Traffic(a)) if std::ptr::eq(a,agent)));
            let mut plan = Plan::default();
            let banks = (plan.values.as_ptr(), plan.retired.as_ptr());
            for owned in [None, Some(id)] {
                plan.prepare(Some(traffic),None,None,None,None,
                    std::iter::empty(),owned,None,[],[None;2],&Flat,&mut None,|_|Ok(false)).unwrap();
                assert_eq!(banks, (plan.values.as_ptr(), plan.retired.as_ptr()));
                if owned.is_some() {
                    assert!(plan.is_empty());
                } else {
                    let row = plan.values[0].unwrap();
                    assert_eq!(row.id,id);
                    let Some(Intent::Traffic(actual)) = row.intent else { panic!("missing controls") };
                    assert_eq!(serde_json::to_value(actual).unwrap(),serde_json::to_value(expected).unwrap());
                }
            }
            assert_eq!(traffic.release_agents_for_arrival().unwrap(),1);
        });
    }
    #[test]
    fn pre_admission_retirement_requires_exact_source_fullid_witness(){
        let graph=DriveGraph::default();let ids=CityIds::new(graph.budget(),4).unwrap();
        let mut traffic=NativeTraffic::new(&graph,ids.clone(),crate::native_traffic::Limits{agents:4,..Default::default()}).unwrap();
        let make=||CityVehicle::from_restored_four_wheel(graph.budget(),&ids,Car::from_profile(vehicle::profile(FourWheelClass::Van,None).unwrap(),0.,0.,0.).unwrap(),Support::default(),"#123456").unwrap();
        let first=make();let old=first.id();traffic.mark_source_loose_retired(&first).unwrap();drop(first);
        let second=make();let id=second.id();assert_eq!(id.slot(),old.slot());assert_ne!(id.generation(),old.generation());
        let retired=Plan::source_retirements(Some(&traffic),None,None,None,None,std::iter::once(old),None).unwrap();assert_eq!(retired[0],Some(old));
        assert!(Plan::source_retirements(Some(&traffic),None,None,None,None,std::iter::once(id),None).is_err(),"reused numeric slot is not retired fullID witness");
        assert!(Plan::source_retirements(Some(&traffic),None,None,None,None,std::iter::once(old),Some(old)).unwrap().iter().all(Option::is_none),"current player owner survives a historical witness");
    }
}

// Surveyed lights can sit on the swept path where the line through a
// junction cuts across a kerb. Preview the actual pole and drivable strip
// before the bumper reaches it. No change to speed, route, or body state.
fn signal_clearance(side: f64, half_width: f64, road: impl Fn(f64)->bool) -> Option<f64> {
    let clearance = half_width + 0.4;
    if side.abs() >= clearance { return None; }
    let preferred = if side >= 0. { -1. } else { 1. };
    // The survey pole can stand behind the kerb. A single tangent pass
    // can put the outer wheel on pavement even on a wide carriageway.
    // Probe half-mask-cell increments, nearest side first. Retain the
    // existing lateral limit and reject strips straddling a refuge.
    let samples = (2. * half_width / 0.25).ceil() as usize;
    for sign in [preferred, -preferred] {
        for step in 0..=12 {
            let centre = sign * (clearance + f64::from(step) * 0.25);
            let correction = side + centre;
            if correction.abs() > 3.2 {
                break;
            }
            if road(centre - sign * half_width) && road(centre + sign * half_width)
                && road(centre)
                && (1..samples).all(|i| road(centre - half_width + 2. * half_width * i as f64 / samples as f64))
            {
                return Some(correction);
            }
        }
    }
    None
}

#[cfg(feature="rapier-physics")]
impl Plan {
    pub fn clear_signal_posts(
        &mut self, traffic: &NativeTraffic, world: &impl Ground,
        signals: &crate::native_signal_placement::State,
        detached: impl Fn(u32)->anyhow::Result<bool>,
    ) -> anyhow::Result<()> {
        for planned in self.values.iter_mut().flatten() {
            let Some(Intent::Traffic(intent)) = &mut planned.intent else { continue; };
            if intent.speed <= 0. {continue;}
            let Some(v)=traffic.vehicle(planned.id) else {continue;};
            let car=&v.car;
            if car.four_wheel().is_none() || v.support.level.or(v.support.road_level).unwrap_or(0)!=0 {continue;}
            let size=car.dimensions();
            let half=size.length*0.5;
            let reach=half+(size.length+car.speed()*0.5).clamp(6.,16.);
            let (s,c)=intent.heading.sin_cos();
            let mut nearest=reach;
            let mut shift=0.;
            for pole in signals.nearby_poles([car.x,car.y],reach+4.) {
                let [x,y]=pole.point;
                let along=(x-car.x)*c+(y-car.y)*s;
                if pole.bridge || along < -half || along >= nearest {continue;}
                let side=(x-intent.target[0])*s-(y-intent.target[1])*c;
                let Some(offset)=signal_clearance(side,size.width*0.5,|d|world.road_at(x+d*s,y-d*c)==Some(true)) else {continue;};
                if detached(pole.id)? {continue;}
                // Ramp into the pass, hold the strip alongside the post,
                // then release as the rear axle clears the junction.
                let approach=((reach-along)/(reach-half)).clamp(0.,1.);
                let release=((along+half)/half).clamp(0.,1.);
                shift=offset*approach*release;
                nearest=along;
            }
            intent.target[0]+=s*shift;
            intent.target[1]-=c*shift;
        }
        Ok(())
    }
}

#[test]
fn signal_clearance_requires_a_complete_drivable_strip() {
    assert_eq!(signal_clearance(0.5,1.2,|x|x<0.),Some(0.5-1.6));
    assert_eq!(signal_clearance(0.5,1.2,|x|x>0.),Some(0.5+1.6));
    assert_eq!(signal_clearance(0.5,1.2,|x|x.abs()<2.),None);
    assert_eq!(signal_clearance(2.,1.2,|_|true),None);
    // Deployed beta 51_60, approach to the post at (-4382.9, 2127.5).
    let shift = signal_clearance(0.5, 1.2, |x| x <= -0.7).unwrap();
    assert!((shift + 1.6).abs() < 1e-12);
    assert_eq!(signal_clearance(0.5, 1.2, |x| (-3.3..=-0.7).contains(&x) && !(-1.9..-1.4).contains(&x)), None);
}
