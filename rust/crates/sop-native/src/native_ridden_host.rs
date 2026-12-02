//! Bounded native lease roster. No Car constructor, RNG, movement or world step.
use crate::{native_motion::NativeMotion, native_traffic::NativeTraffic};
use sop_core::{
    city_identity::CityActorId,
    driving::{Car, VehicleKind},
    play::{Ground, native_car},
    presentation::car_transform,
    traffic::{CityVehicle, MotionIntent},
};
pub const CAPACITY: usize = 41;
#[derive(Clone, Copy)]
pub struct Planned {
    pub id: CityActorId,
    pub intent: Option<MotionIntent>,
}
pub struct Plan {
    pub values: [Option<Planned>; CAPACITY],
    pub retired: [Option<CityActorId>; CAPACITY],
}
const _:()=assert!(std::mem::size_of::<Plan>()<=CAPACITY*80);
impl Default for Plan {
    fn default() -> Self {
        Self {
            values: [None; CAPACITY],
            retired: [None; CAPACITY],
        }
    }
}
impl Plan {
    pub fn contains(&self, id: CityActorId) -> bool {
        self.values.iter().flatten().any(|p| p.id == id)
    }
    pub fn ids(&self) -> impl Iterator<Item = CityActorId> + '_ {
        self.values.iter().flatten().map(|p| p.id)
    }
    pub fn len(&self) -> usize {
        self.values.iter().flatten().count()
    }
    pub fn prepare(
        traffic: Option<&NativeTraffic>,
        motion: Option<&NativeMotion>,
        retained: impl Iterator<Item = CityActorId>,
        owned: Option<CityActorId>,
        centres: [[f64; 2]; 2],
        world: &impl Ground,
    ) -> Result<Self, &'static str> {
        let mut old = [None; CAPACITY];
        for (i, id) in retained.enumerate() {
            if i == CAPACITY {
                return Err("actual_ridden_physics_capacity");
            }
            old[i] = Some(id);
        }
        let mut out = Self::default();
        let mut len = 0;
        let mut consider =
            |v: &CityVehicle, intent: Option<MotionIntent>| -> Result<(), &'static str> {
                let id = v.id();
                if Some(id) == owned {
                    return Ok(());
                }
                let near = centres.into_iter().any(|p| {
                    (v.car.x - p[0]).abs() <= 16. + v.car.speed() / 60.
                        && (v.car.y - p[1]).abs() <= 16. + v.car.speed() / 60.
                });
                let kept = old.contains(&Some(id));
                let sedan=matches!(v.car.kind(),VehicleKind::FourWheel(sop_core::vehicle::FourWheelClass::Sedan)) && CityVehicle::supported_player_four_wheel(&v.car) && v.car.physical.is_none();
                if !kept && !(near && (v.car.cycle_rider().is_some() || (sedan && intent.is_some()))) {
                    return Ok(());
                }
                if !(matches!(v.car.kind(),VehicleKind::TwoWheel(_)) || sedan) {
                    return Err("actual_ridden_profile_physics_unavailable");
                }
                if !crate::native_traffic::traffic_footprint_ready(world, &v.car)
                    || !native_car::ready(&v.car, world, 1. / 60.)
                {
                    return Err("actual_ridden_vehicle_support");
                }
                if v.car.cycle_rider().is_some() && v.support.level != Some(0) {
                    return Err("actual_rider_level_support");
                }
                car_transform(&v.car, &v.support, world)
                    .map_err(|_| "actual_ridden_vehicle_support")?;
                if len == CAPACITY {
                    return Err("actual_ridden_physics_capacity");
                }
                out.values[len] = Some(Planned {
                    id,
                    intent: if v.car.cycle_rider().is_some() || sedan {
                        intent
                    } else {
                        None
                    },
                });
                len += 1;
                Ok(())
            };
        if let Some(t) = traffic {
            for a in t.agents() {
                consider(a.vehicle(), Some(a.motion_intent()))?;
            }
        }
        if let Some(m) = motion {
            for v in m.loose() {
                consider(v.vehicle(), None)?;
            }
        }
        let mut n = 0;
        for id in old.into_iter().flatten() {
            if Some(id) == owned || out.contains(id) {
                continue;
            }
            if !traffic.is_some_and(|t| t.retired_before_contacts(id)) {
                return Err("actual_ridden_owner_disappeared");
            }
            out.retired[n] = Some(id);
            n += 1;
        }
        Ok(out)
    }
    pub fn centres<'a>(
        &'a self,
        traffic: Option<&'a NativeTraffic>,
        motion: Option<&'a NativeMotion>,
    ) -> impl Iterator<Item = [f64; 2]> + 'a {
        self.ids().filter_map(move |id| {
            traffic
                .and_then(|t| t.vehicle(id))
                .or_else(|| motion.and_then(|m| m.vehicle(id)))
                .map(|v| [v.car.x, v.car.y])
        })
    }
}
pub fn matrix(
    car: &Car,
    support: &sop_core::support::Support,
    world: &impl Ground,
) -> anyhow::Result<[[f64; 4]; 4]> {
    Ok(car_transform(car, support, world)
        .map_err(|e| anyhow::anyhow!("R2 ridden pose: {e:?}"))?
        .render_matrix_f64()
        .to_cols_array_2d())
}

pub struct Borrowed<'a> {
    pub riders: crate::native_physics::ridden::Inputs<'a>,
    pub loose_owned: Option<&'a mut CityVehicle>,
}
pub fn borrow<'a>(
    plan: &Plan,
    traffic: Option<&'a mut NativeTraffic>,
    motion: Option<&'a mut NativeMotion>,
    world: &impl Ground,
    owned: Option<CityActorId>,
) -> anyhow::Result<Borrowed<'a>> {
    let mut out = Borrowed {
        riders: std::array::from_fn(|_| None),
        loose_owned: None,
    };
    let mut insert = |v: &'a mut CityVehicle| -> anyhow::Result<()> {
        if Some(v.id()) == owned {
            anyhow::ensure!(out.loose_owned.is_none(), "duplicate owned lease");
            out.loose_owned = Some(v);
            return Ok(());
        }
        if let Some((i, p)) = plan
            .values
            .iter()
            .enumerate()
            .find_map(|(i, p)| p.filter(|p| p.id == v.id()).map(|p| (i, p)))
        {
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
    world: &impl Ground,
) -> anyhow::Result<crate::native_physics::ridden::PreparedInputs<'a>> {
    let mut out = std::array::from_fn(|_| None);
    for (i, p) in plan.values.iter().enumerate() {
        if let Some(p) = p {
            let v = traffic
                .and_then(|t| t.vehicle(p.id))
                .or_else(|| motion.and_then(|m| m.vehicle(p.id)))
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
