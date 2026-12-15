//! Bounded Source car.ts blow rows. These are pictures of the actual body;
//! physics and saved damage remain owned by Core.
use sop_core::{
    damage::{Blow, DentState},
    driving::Car,
};

#[repr(C)]
#[derive(
    Clone, Copy, Debug, Default, PartialEq, serde::Serialize, bytemuck::Pod, bytemuck::Zeroable,
)]
pub struct Dents {
    rows: [[[f32; 4]; 2]; 8],
}
const _: () = assert!(size_of::<Dents>() == 256 && sop_core::damage::CAPACITY == 8);
impl Dents {
    pub fn from_car(car: &Car) -> Self {
        let mut out = Self::default();
        if car
            .four_wheel()
            .is_some_and(|c| c.class.ordinary()||c.class.heavy_road()||matches!(c.class,sop_core::vehicle::FourWheelClass::Police|sop_core::vehicle::FourWheelClass::Bus|sop_core::vehicle::FourWheelClass::Minibus|sop_core::vehicle::FourWheelClass::Ambulance|sop_core::vehicle::FourWheelClass::Fire))
            && let Some(state) = car.damage_state()
        {
            for (row, b) in out.rows.iter_mut().zip(state.blows()) {
                *row = [
                    [
                        b.x as f32,
                        b.y as f32,
                        b.z as f32,
                        if b.landed { -b.r as f32 } else { b.r as f32 },
                    ],
                    [b.dx as f32, b.dy as f32, b.dz as f32, b.depth as f32],
                ];
            }
        }
        out
    }
    pub(super) fn active(&self)->bool { self.rows[0][1][3]>0. }
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.rows.iter().flatten().flatten().all(|v| v.is_finite())
                && self.rows.iter().all(|[p, d]| p[3] != 0. || d[3] == 0.),
            "Source blow row cannot be represented in Float32"
        );
        Ok(())
    }
    pub fn seat(self, x: f64, pelvis: f64, z: f64, roof: f64) -> anyhow::Result<[f64; 2]> {
        self.validate()?;
        if self.rows[0][1][3] <= 0. {
            return Ok([0., 1.]);
        }
        let mut blows = [Blow::default(); 8];
        let mut len = 0;
        for [p, d] in self.rows {
            if p[3] != 0. {
                blows[len] = Blow {
                    x: p[0] as f64,
                    y: p[1] as f64,
                    z: p[2] as f64,
                    r: (p[3].abs() as f64).min(1.4),
                    dx: d[0] as f64,
                    dy: d[1] as f64,
                    dz: d[2] as f64,
                    depth: (d[3] as f64).min(0.4),
                    landed: p[3] < 0.,
                };
                len += 1;
            }
        }
        // Float32 is the same draw-row representation used by Source DENT_MAP.
        // Direction rounding is normalized for Core's validated CPU evaluator.
        for b in &mut blows[..len] {
            let l = b.dx.hypot(b.dy).hypot(b.dz);
            if l > 0. {
                b.dx /= l;
                b.dy /= l;
                b.dz /= l;
            }
        }
        let state = DentState::from_saved(Some(&blows[..len]), 0, false)
            .map_err(|e| anyhow::anyhow!("Source draw blows: {e:?}"))?;
        let side = if z == 0. { -1. } else { z.signum() };
        let mut inward = 0_f64;
        let mut y = pelvis;
        while y <= pelvis + 0.6 {
            inward = inward.max(-side * state.displacement(x + 0.3, y, z + side * 0.25)[2]);
            y += 0.15;
        }
        Ok([
            inward,
            1. + state.displacement(x, roof, z)[1].min(0.) / roof,
        ])
    }
}
#[cfg(test)]
#[path="impact_tests.rs"]
mod impact_tests;
pub(crate) const WGSL: &str = concat!(include_str!("dents.wgsl"), include_str!("impact.wgsl"));
