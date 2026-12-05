//! Inactive current source scene grade. No frame target, output pass or light.
use crate::lighting::SourceLightingSnapshot;
use anyhow::{Result, ensure};
pub const WGSL: &str = include_str!("../../../shaders/grade.wgsl");
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GradeUniform {
    /// Exposure already contains source 0.52 gain; LOOK enabled, padding 0/0.
    control: [f32; 4],
    /// LOOK shadow RGB, saturation.
    shadow: [f32; 4],
    /// LOOK light RGB, contrast.
    light: [f32; 4],
}
impl GradeUniform {
    /// Explicitly the shipping current filmic curve; optional old URL grade is
    /// not an accepted selection and must not silently map to this constructor.
    pub fn current_from_snapshot(s: &SourceLightingSnapshot, look_enabled: bool) -> Result<Self> {
        let values = [
            s.exposure,
            s.look.shadow[0],
            s.look.shadow[1],
            s.look.shadow[2],
            s.look.sat,
            s.look.light[0],
            s.look.light[1],
            s.look.light[2],
            s.look.contrast,
        ];
        ensure!(
            values
                .iter()
                .all(|&x| x.is_finite() && (x as f32).is_finite() && (x == 0. || (x as f32) != 0.)),
            "grade state not representable as finite/nonzero f32"
        );
        ensure!(
            s.look
                .shadow
                .into_iter()
                .chain(s.look.light)
                .all(|x| x >= 0.)
                && s.look.sat >= 0.
                && s.look.contrast >= -0.5,
            "grade LOOK outside source producer domain"
        );
        Ok(Self {
            control: [s.exposure as f32, f32::from(look_enabled), 0., 0.],
            shadow: [
                s.look.shadow[0] as f32,
                s.look.shadow[1] as f32,
                s.look.shadow[2] as f32,
                s.look.sat as f32,
            ],
            light: [
                s.look.light[0] as f32,
                s.look.light[1] as f32,
                s.look.light[2] as f32,
                s.look.contrast as f32,
            ],
        })
    }
    /// Source LOOK follows the accepted graphics input; exposure/curve comes
    /// from that same sky snapshot, while screen fade stays independent.
    pub fn with_look(mut self,on:bool)->Self{self.control[1]=f32::from(on);self}
    /// Native equivalent of the Source CSS black fade after canvas/HUD.
    /// Existing grade and normal frames are unchanged; padding z carries alpha.
    pub fn with_screen_fade(mut self,alpha:f32)->Result<Self>{
        ensure!(alpha.is_finite()&&(0. ..=1.).contains(&alpha),"screen fade alpha");self.control[2]=alpha;Ok(self)
    }
    pub fn screen_fade(&self)->f32{self.control[2]}
    /// The actual Source toneMappingExposure (negative: curve off) for post thresholds.
    pub fn exposure(&self)->f32{self.control[0]}
    pub fn bytes(&self) -> &[u8] {
        bytemuck::bytes_of(self)
    }
    pub const fn upload_bytes(&self) -> u64 {
        48
    }
}
