//! Source road multiplier on the SAME retained four public Rapier wheels.
//! Targets always derive from cold baselines; no Vec, clock or extra step.
use super::Error;
use rapier3d_f64::control::{DynamicRayCastVehicleController, WheelTuning};
use sop_core::vehicle::{PhysicalSpec, RoadConditions};
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub(super) struct Targets {
    pub conditions: RoadConditions,
    pub multiplier: f64,
    pub friction_slip: [f64; 4],
    pub side_friction_stiffness: [f64; 4],
}
pub(super) struct Tires {
    baseline_slip: [f64; 4],
    baseline_side: [f64; 4],
    last: Option<Targets>,
}
fn valid(v: f64) -> bool {
    v.is_finite() && (0. ..=super::raycast_vehicle::MAX_TUNING).contains(&v)
}
impl Tires {
    pub fn new(tuning: &[WheelTuning; 4]) -> Result<Self, Error> {
        let baseline_slip = std::array::from_fn(|i| tuning[i].friction_slip);
        let baseline_side = std::array::from_fn(|i| tuning[i].side_friction_stiffness);
        if !baseline_slip.into_iter().chain(baseline_side).all(valid) {
            return Err(Error::Invalid);
        }
        Ok(Self {
            baseline_slip,
            baseline_side,
            last: None,
        })
    }
    pub fn targets(
        &self,
        spec: PhysicalSpec,
        mut conditions: RoadConditions,
        driven: bool,
    ) -> Result<Targets, Error> {
        if ![
            conditions.wet,
            conditions.snow,
            conditions.street_snow,
        ]
        .into_iter()
        .all(|v| v.is_finite() && (0. ..=1.).contains(&v))
            || !spec.weather.is_finite() || spec.weather < 0.
        {
            return Err(Error::Invalid);
        }
        conditions.driven = driven; // actual post-boarding callback role, not prior view.
        let multiplier = conditions.multiplier(spec);
        let out = Targets {
            conditions,
            multiplier,
            friction_slip: self.baseline_slip.map(|v| v * multiplier),
            side_friction_stiffness: self.baseline_side,
        };
        Self::validate(out)?;
        Ok(out)
    }
    fn validate(target: Targets) -> Result<(), Error> {
        if !target.multiplier.is_finite()
            || target.multiplier < 0.
            || !target
                .friction_slip
                .into_iter()
                .chain(target.side_friction_stiffness)
                .all(valid)
        {
            return Err(Error::Invalid);
        }
        Ok(())
    }
    pub fn apply(
        &mut self,
        controller: &mut DynamicRayCastVehicleController,
        target: Targets,
    ) -> Result<bool, Error> {
        Self::validate(target)?;
        if controller.wheels().len() != 4 {
            return Err(Error::Backend);
        }
        let changed = controller.wheels().iter().enumerate().any(|(i, w)| {
            w.friction_slip != target.friction_slip[i]
                || w.side_friction_stiffness != target.side_friction_stiffness[i]
        });
        for (i, w) in controller.wheels_mut().iter_mut().enumerate() {
            w.friction_slip = target.friction_slip[i];
            w.side_friction_stiffness = target.side_friction_stiffness[i];
        }
        self.last = Some(target);
        Ok(changed)
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"source_road_multiplier_rapier_grip_limit","baseline_friction_slip":self.baseline_slip,"baseline_side_friction_stiffness":self.baseline_side,"applied":self.last})
    }
}
