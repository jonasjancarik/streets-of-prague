//! Source road multiplier on the SAME retained four public Rapier wheels.
//! Targets always derive from cold baselines; no Vec, clock or extra step.
use super::Error;
use rapier3d_f64::control::{DynamicRayCastVehicleController, WheelTuning};
use sop_core::vehicle::{PhysicalSpec, RoadConditions};
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub(super) struct Targets {
    pub driver: sop_core::vehicle::DriverTune,
    pub wheel_count:u8,
    pub conditions: RoadConditions,
    pub multiplier: f64,
    pub friction_slip: [f64; 4],
    pub side_friction_stiffness: [f64; 4],
}
impl Targets {
    /// Rapier 0.36 scales propulsion and the tire limit by dt, but its
    /// lateral solver removes 0.2 * stiffness of the contact slip per wheel.
    /// For small pure lateral slip the wheels see a common initial velocity.
    /// Match its remaining fraction across two solves: (1 - k_half)^2 =
    /// 1 - k. Actual contacts, chassis roll and saturation still use Rapier.
    pub(super) fn for_solve(mut self, dt: f64) -> Self {
        if dt == super::DT * 0.5 {
            for side in &mut self.side_friction_stiffness {
                let k = 0.2 * f64::from(self.wheel_count) * *side;
                *side /= 1. + (1. - k).max(0.).sqrt();
            }
        }
        self
    }

    /// Only the two primary slots can hold player commands, never the rider
    /// roster. Scale the already damage-adjusted wheels, not the retained
    /// baseline. A negative wet coefficient cannot be a Rapier grip limit.
    pub fn player(mut self, car: &sop_core::driving::Car, tune: sop_core::vehicle::DriverTune) -> Result<Self, Error> {
        if !self.conditions.driven || tune == Default::default() { return Ok(self); }
        let (weather, grip) = match car.kind() {
            sop_core::driving::VehicleKind::FourWheel(_) => {
                let spec = car.four_wheel().ok_or(Error::Invalid)?.physical_spec;
                // Preserve the native dry baseline and use PhysicalHandling's
                // actual limited coefficient for the change in grip.
                let mu = |v: f64| (1.02 * v / 8.5).clamp(0.85, 1.1);
                (spec.weather, mu(spec.grip * tune.grip) / mu(spec.grip))
            }
            sop_core::driving::VehicleKind::TwoWheel(kind) =>
                (sop_core::two_wheel::profile(kind).spec().weather, tune.grip),
        };
        let road = self.conditions.multiplier_for_weather(weather * tune.weather).max(0.);
        if self.multiplier <= 0. { return Err(Error::Invalid); }
        let scale = grip * road / self.multiplier;
        self.friction_slip = self.friction_slip.map(|v| v * scale);
        self.multiplier = road;
        self.driver = tune;
        Tires::validate(self)?;
        Ok(self)
    }
}
pub(super) struct Tires {
    wheel_count:u8,
    baseline_slip: [f64; 4],
    baseline_side: [f64; 4],
    last: Option<Targets>,
}
fn valid(v: f64) -> bool {
    v.is_finite() && (0. ..=super::raycast_vehicle::MAX_TUNING).contains(&v)
}
impl Tires {
    pub fn new(tuning: &[WheelTuning; 4]) -> Result<Self, Error> {Self::new_count(tuning,4)}
    pub fn new_count(tuning:&[WheelTuning;4],wheel_count:u8)->Result<Self,Error>{
        if !matches!(wheel_count,2|4){return Err(Error::Invalid);}
        let baseline_slip = std::array::from_fn(|i| if i<usize::from(wheel_count){tuning[i].friction_slip}else{0.});
        let baseline_side = std::array::from_fn(|i| if i<usize::from(wheel_count){tuning[i].side_friction_stiffness}else{0.});
        if !baseline_slip.into_iter().chain(baseline_side).all(valid) {
            return Err(Error::Invalid);
        }
        Ok(Self {
            wheel_count,
            baseline_slip,
            baseline_side,
            last: None,
        })
    }
    pub fn targets(
        &self,
        spec: PhysicalSpec,
        conditions: RoadConditions,
        driven: bool,
    ) -> Result<Targets, Error> {self.targets_weather(spec.weather,conditions,driven)}
    pub fn targets_weather(&self,weather:f64,mut conditions:RoadConditions,driven:bool)->Result<Targets,Error>{
        if ![
            conditions.wet,
            conditions.snow,
            conditions.street_snow,
        ]
        .into_iter()
        .all(|v| v.is_finite() && (0. ..=1.).contains(&v))
            || !weather.is_finite() || weather < 0.
        {
            return Err(Error::Invalid);
        }
        conditions.driven = driven; // actual post-boarding callback role, not prior view.
        let multiplier = conditions.multiplier_for_weather(weather);
        let out = Targets {
            driver: Default::default(),
            wheel_count:self.wheel_count,
            conditions,
            multiplier,
            friction_slip: self.baseline_slip.map(|v| v * multiplier),
            side_friction_stiffness: self.baseline_side,
        };
        Self::validate(out)?;
        Ok(out)
    }
    fn validate(target: Targets) -> Result<(), Error> {
        if (usize::from(target.wheel_count)..4).any(|i|target.friction_slip[i]!=0.||target.side_friction_stiffness[i]!=0.) || !matches!(target.wheel_count,2|4) || !target.multiplier.is_finite()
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
        if target.wheel_count!=self.wheel_count || controller.wheels().len() != usize::from(self.wheel_count) {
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
        serde_json::json!({"wheel_count":self.wheel_count,"profile":"source_road_multiplier_rapier_grip_limit","baseline_friction_slip":self.baseline_slip,"baseline_side_friction_stiffness":self.baseline_side,"applied":self.last})
    }
}
