//! Unchanged pure Original-Hatch picture input shared by actual hosts.
use anyhow::Result;
#[cfg(not(target_arch = "wasm32"))]
use sop_app::mvp::Mvp;
use sop_render::hatch::HatchAppearance;
/// Copy logical inputs before extraction. Wheel phase does not derive from the
/// Physical render-origin shift, nor does it mutate the simulation Car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HatchInput {
    pub(super) position: [f64; 2],
    pub(super) heading: f64,
    pub(super) steering: f64,
    pub(super) travel: [f64; 4],
    pub(super) lamps: u32,
    pub(super) source_paint: Option<[f32; 3]>,
    pub(super) dents: sop_render::near_city_cars::dents::Dents,
    pub(super) external: Option<sop_core::driving::ExternalMotion>,
    pub(super) accepted_phase: Option<f64>,
}
impl HatchInput {
    #[cfg(windows)]
    pub(crate) fn sample_wheels(&mut self, phase: [f64; 4], angles: [f64; 4], travel: [f64; 4], steer: f64) {
        if let Some(e) = self.external.as_mut() {
            self.accepted_phase = Some(e.wheel_rotation[0]);
            e.wheel_rotation = phase;
            e.wheel_steering = angles;
            self.travel = travel;
            self.steering = steer;
        }
    }
    pub fn with_source_paint(mut self, paint: Option<&str>) -> Result<Self> {
        self.source_paint = paint
            .map(|p| HatchAppearance::from_hex(p, self.lamps).map(|p| p.linear))
            .transpose()?;
        Ok(self)
    }
    pub fn damage_picture(self) -> sop_render::near_city_cars::dents::Dents {
        self.dents
    }
    /// Where the Original Hatch is and its lamp flags (Source CarPool.areaOf input).
    pub fn area_input(self) -> ([f64; 2], u32) {
        (self.position, self.lamps)
    }
    /// The same flags with the body's kind of area packed above them.
    pub fn with_packed_lamps(mut self, packed: u32) -> Result<Self> {
        let (flags, _) = sop_render::car_environment::frame::unpack_area(packed);
        anyhow::ensure!(
            packed < sop_render::car_environment::frame::PACKED_LIMIT
                && flags == self.lamps % sop_render::car_environment::frame::AREA_STEP,
            "Original Hatch area packing"
        );
        self.lamps = packed;
        Ok(self)
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn appearance(self, mvp: &Mvp) -> Result<HatchAppearance> {
        Ok(match self.source_paint {
            Some(linear) => HatchAppearance {
                linear,
                lamps: self.lamps,
            },
            None => HatchAppearance::from_hex(&mvp.car_paint, self.lamps)?,
        })
    }

    pub fn from_game(game: &sop_core::play::Game, night: bool) -> Self {
        Self::from_body(&game.car, game.driving, night)
    }
    pub fn from_body(car: &sop_core::driving::Car, driven: bool, night: bool) -> Self {
        let on = car.burnt != Some(true) && night && (driven || car.speed() >= 0.5);
        Self {
            position: [car.x, car.y],
            heading: car.h,
            steering: car.steer,
            travel: car.travel,
            external: car.external_motion,
            accepted_phase: None,
            source_paint: None,
            dents: sop_render::near_city_cars::dents::Dents::from_car(car),
            lamps: if car.burnt == Some(true) { 128 } else { 0 }
                + u32::from(car.damage_state().map_or(0, |d| d.broken()))
                + if on { 16 } else { 0 }
                + if car.braking && driven {
                    64
                } else if on {
                    32
                } else {
                    0
                },
        }
    }
}
