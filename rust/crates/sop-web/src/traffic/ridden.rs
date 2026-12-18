//! Browser ownership adapter to the SAME finite Source closure and controller.
//! No vehicle/lease constructor, movement or replacement physics runs here.
use super::shared::NativeTraffic;
use anyhow::{Context, Result, ensure};
use sop_app::road_motion::NativeMotion;
use sop_core::{
    city_identity::CityActorId,
    driving::Car,
    network::{GraphBudget, GraphMemory},
    play::Ground,
    traffic::CityVehicle,
};
use sop_physics::{
    Scene,
    driver::{self, AdmissionSupport, ContactCandidate, Intent, Plan, Planned},
    ridden,
};
use std::mem::size_of;
pub(crate) struct State {
    pub plan: Plan,
    pub support: Option<AdmissionSupport>,
    old: Vec<CityActorId>,
    _memory: GraphMemory,
}
pub(super) fn sources<'a>(
    traffic: &'a NativeTraffic,
    motion: &'a NativeMotion,
    police:Option<&'a crate::native_police::State>,
) -> impl Iterator<Item = ContactCandidate<'a>> {
    sources_with_agent(traffic, motion, police).map(|(candidate, _)| candidate)
}
fn sources_with_agent<'a>(
    traffic: &'a NativeTraffic,
    motion: &'a NativeMotion,
    police: Option<&'a crate::native_police::State>,
) -> impl Iterator<Item = (ContactCandidate<'a>, Option<&'a sop_core::traffic::Agent>)> {
    traffic
        .agents()
        .iter()
        .map(|a| (ContactCandidate {
            vehicle: a.vehicle(),
            intent: Some(Intent::Traffic(a.motion_intent())),
            loose: false,
        }, Some(a)))
        .chain(motion.loose().iter().map(|v| (ContactCandidate {
            vehicle: v.vehicle(),
            intent: None,
            loose: true,
        }, None)))
        .chain(police.into_iter().flat_map(|p|p.cars()).map(|c|(ContactCandidate{vehicle:&c.vehicle,intent:Some(Intent::Police(c.r2_controls)),loose:false}, None)))
}
pub(super) fn vehicle<'a>(id:CityActorId,traffic:&'a NativeTraffic,motion:&'a NativeMotion,police:Option<&'a crate::native_police::State>)->Option<&'a CityVehicle>{traffic.vehicle(id).or_else(||motion.vehicle(id)).or_else(||police?.vehicle(id))}
pub(super) fn matrix(v: &CityVehicle, world: &impl Ground) -> Result<[[f64; 4]; 4]> {
    if let Some(source)=&v.car.physical{
        let frame=source.handoff(&v.car).map_err(|e|anyhow::anyhow!("traffic actual Source handoff: {e:?}"))?;
        return Ok(sop_core::presentation::Transform{origin:frame.origin,axes:frame.axes}.render_matrix_f64().to_cols_array_2d());
    }
    Ok(
        sop_core::presentation::car_transform(&v.car, &v.support, world)
            .map_err(|e| anyhow::anyhow!("traffic actual body picture: {e:?}"))?
            .render_matrix_f64()
            .to_cols_array_2d(),
    )
}
impl State {
    pub fn new(budget: &GraphBudget) -> Result<Box<Self>> {
        // Both pointer-rich borrowed tables are temporary, sequential users of
        // this paid scratch. The Plan/retained-ID bank itself stays resident.
        let bytes = size_of::<Self>()
            + driver::CAPACITY
                * (size_of::<Option<Planned>>()
                    + size_of::<Option<CityActorId>>()
                    + size_of::<CityActorId>()
                    + size_of::<Option<ridden::Input<'static>>>()
                        .max(size_of::<Option<ridden::Prepared<'static>>>()));
        let memory = budget.reserve_memory(bytes)?;
        let mut old = Vec::new();
        old.try_reserve_exact(driver::CAPACITY)?;
        Ok(Box::new(Self {
            plan: Default::default(),
            support: None,
            old,
            _memory: memory,
        }))
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Existing complete finite/primary/proxy body closure over borrowed authoritative owners"
    )]
    pub fn prepare(
        &mut self,
        scene: &Scene,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        police:Option<&crate::native_police::State>,
        owned: Option<CityActorId>,
        centres: [[f64; 2]; 2],
        primaries: [Option<(&Car, f64)>; 2],
        world: &impl Ground,
    ) -> Result<bool> {
        self.support = None;
        self.old.clear();
        for id in scene.r2_ridden_ids() {
            ensure!(
                self.old.len() < driver::CAPACITY,
                "same retained finite car envelope"
            );
            self.old.push(id);
        }
        self.plan.values.fill(None);
        self.plan.retired.fill(None);
        let mut counts = 0usize;
        let required = |c: &ContactCandidate<'_>| {
            matches!(c.intent, Some(Intent::Traffic(_))) && (c.vehicle.requires_traffic_body()
                || traffic.agents().iter().find(|a| a.vehicle().id() == c.vehicle.id())
                    .is_some_and(|a| a.requires_physical_turn()))
        };
        let select = |out: &mut Plan,
                      c: ContactCandidate<'_>,
                      kept: bool,
                      contact: bool,
                      counts: &mut usize,
                      support: &mut Option<AdmissionSupport>|
         -> Result<(), String> {
            let v = c.vehicle;
            let car = &v.car;
            let bare = car.two_wheel().is_some() && car.cycle_rider().is_none();
            if !kept && bare && !(contact && c.loose) {
                return Ok(());
            }
            if !sop_physics::ridden::admitted(car) {
                return Err("actual traffic profile unavailable".into());
            }
            if !kept && car.physical.as_ref().is_some_and(|p| p.handoff(car).is_err()) {
                if required(&c) {
                    return Err("unreconciled required traffic body".into());
                }
                return Ok(());
            }
            if !super::shared::traffic_footprint_ready(world, car)
                || !sop_core::play::native_car::ready(car, world, 1. / 60.)
                || !driver::rider_level_supported(v, world)
                || matrix(v, world).is_err()
            {
                *support = AdmissionSupport::new(v).ok();
                return Err("actual traffic body support".into());
            }
            *counts += 1;
            if *counts > sop_physics::actors::contact_capacity::ROAD_PEERS
                || out.len() == driver::CAPACITY
            {
                return Err("actual local traffic finite envelope".into());
            }
            let i = out.len();
            out.values[i] = Some(Planned {
                id: v.id(),
                intent: if bare && c.loose && !kept {
                    Some(Intent::SourceLoose)
                } else {
                    c.intent
                },
            });
            Ok(())
        };
        let result = (|| -> Result<(), String> {
            for (c, agent) in sources_with_agent(traffic, motion, police) {
                let v = c.vehicle;
                if Some(v.id()) == owned {
                    continue;
                }
                let kept = self.old.contains(&v.id());
                let near = centres.into_iter().any(|at| {
                    (v.car.x - at[0]).abs() <= 16. + v.car.speed() / 60.
                        && (v.car.y - at[1]).abs() <= 16. + v.car.speed() / 60.
                });
                if kept
                    || agent.is_some_and(|a| v.requires_traffic_body() || a.requires_physical_turn())
                    || near
                        && (v.car.cycle_rider().is_some()
                            || v.car.four_wheel().is_some() && c.intent.is_some())
                {
                    select(
                        &mut self.plan,
                        c,
                        kept,
                        false,
                        &mut counts,
                        &mut self.support,
                    )?;
                }
            }
            self.plan.admit_contacts(
                || sources(traffic, motion,police),
                owned,
                primaries,
                |p, c| select(p, c, false, true, &mut counts, &mut self.support),
            )?;
            let mut n = 0;
            for id in self.old.iter().copied() {
                if Some(id) == owned || self.plan.contains(id) {
                    continue;
                }
                if !traffic.retired_before_contacts(id)&&!police.is_some_and(|p|p.retired_before_contacts(id)) {
                    return Err("actual finite Traffic provider disappeared".into());
                }
                self.plan.retired[n] = Some(id);
                n += 1;
            }
            Ok(())
        })();
        match result {
            Ok(()) => Ok(true),
            Err(_) if self.support.is_some() => Ok(false),
            Err(e) => anyhow::bail!("{e}"),
        }
    }
    pub fn prepared<'a>(
        &self,
        traffic: &'a NativeTraffic,
        motion: &'a NativeMotion,
        police:Option<&'a crate::native_police::State>,
        world: &impl Ground,
    ) -> Result<ridden::PreparedInputs<'a>> {
        let mut out = Vec::new();
        out.try_reserve_exact(self.plan.len())?;
        for p in self.plan.values.iter().flatten() {
            let v = vehicle(p.id,traffic,motion,police)
                .context("actual finite car owner absent")?;
            out.push(Some(ridden::Prepared {
                vehicle: v,
                matrix: matrix(v, world)?,
                intent: p.intent,
            }));
        }
        Ok(out)
    }
    pub fn borrow<'a>(
        &self,
        traffic: &'a mut NativeTraffic,
        motion: &'a mut NativeMotion,
        police:Option<&'a mut crate::native_police::State>,
        world: &impl Ground,
        owned: Option<CityActorId>,
    ) -> Result<(ridden::Inputs<'a>, Option<&'a mut CityVehicle>)> {
        let mut out = std::iter::repeat_with(|| None)
            .take(self.plan.len())
            .collect::<ridden::Inputs<'a>>();
        let mut loose_owned = None;
        for v in traffic.vehicles_mut().chain(motion.vehicles_mut()).chain(police.into_iter().flat_map(|p|p.cars_mut()).map(|c|&mut c.vehicle)) {
            if Some(v.id()) == owned {
                ensure!(loose_owned.is_none(), "actual owned body alias");
                loose_owned = Some(v);
                continue;
            }
            if let Some((i, p)) = self
                .plan
                .values
                .iter()
                .enumerate()
                .find_map(|(i, p)| p.filter(|p| p.id == v.id()).map(|p| (i, p)))
            {
                ensure!(out[i].is_none(), "actual finite duplicate owner");
                let matrix = matrix(v, world)?;
                out[i] = Some(ridden::Input {
                    vehicle: v,
                    matrix,
                    intent: p.intent,
                });
            }
        }
        ensure!(
            out.iter().flatten().count() == self.plan.len(),
            "actual finite lease disappeared before solve"
        );
        Ok((out, loose_owned))
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Existing complete finite/primary/proxy body closure over borrowed authoritative owners"
    )]
    pub fn proxies(
        &mut self,
        scene: &Scene,
        epoch: u64,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        police:Option<&crate::native_police::State>,
        owned: Option<CityActorId>,
        primaries: [Option<(&Car, f64)>; 2],
        world: &impl Ground,
        input: &mut sop_physics::actors::Inputs,
    ) -> Result<bool> {
        for candidate in sources(traffic, motion,police) {
            let v = candidate.vehicle;
            if Some(v.id()) == owned || self.plan.contains(v.id()) {
                continue;
            }
            let finite = primaries
                .into_iter()
                .flatten()
                .map(|(c, h)| (c, Some(h)))
                .chain(self.plan.ids().filter_map(|id| {
                    sources(traffic, motion,police)
                        .find(|c| c.vehicle.id() == id)
                        .map(|c| (&c.vehicle.car, c.vehicle.support.height))
                }));
            if !driver::proxy_relevant(&v.car, v.support.height, finite)
                && !scene
                    .r2_prop_proxy_relevant(epoch, &v.car, v.support.height)
                    .map_err(|e| anyhow::anyhow!("actual prop relevance: {e:?}"))?
            {
                continue;
            }
            if !super::shared::traffic_footprint_ready(world, &v.car)
                || !sop_core::play::native_car::ready(&v.car, world, 1. / 60.)
            {
                self.support = Some(
                    AdmissionSupport::new(v)
                        .map_err(|e| anyhow::anyhow!("actual proxy support request: {e:?}"))?,
                );
                return Ok(false);
            }
            let held = traffic.actor_held(v.id())
                ||police.is_some_and(|p|p.cars().iter().any(|c|c.vehicle.id()==v.id()&&c.held))
                || motion
                    .loose()
                    .iter()
                    .any(|a| a.vehicle().id() == v.id() && a.held());
            input
                .push(sop_physics::actors::Snapshot {
                    key: sop_physics::actors::Key::Car(Some(v.id())),
                    primitive: sop_physics::actors::Primitive::car_chassis(&v.car),
                    matrix: matrix(v, world)?,
                    velocity: if held {
                        [0.; 3]
                    } else {
                        [v.car.vx, 0., -v.car.vy]
                    },
                    angular_velocity: if held { [0.; 3] } else { [0., v.car.w, 0.] },
                    mass: v.car.mass(),
                })
                .map_err(|e| anyhow::anyhow!("actual traffic proxy union: {e:?}"))?;
        }
        Ok(true)
    }
}
