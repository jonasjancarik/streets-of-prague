//! Source portable light-frame and genuine instance records; no device/driver.
use super::SIZE;
use anyhow::{Result, ensure};
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Model {
    pub matrix: [[f32; 4]; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Pool {
    pub at: [f32; 4],
    pub shape: [f32; 4],
    pub colour: [f32; 4],
}
impl Pool {
    /// Maximum reach of a tram light in the ground-light atlas, in metres.
    pub const TRAM_REACH: f32 = 32.;

    pub fn valid_tram_light(&self) -> bool {
        [0., 1., 2., 3.].contains(&self.at[3])
            && self.shape[2] > 0. && self.shape[2] <= Self::TRAM_REACH
            && self.shape[3] > 0. && self.shape[3] <= 8.
            && self.colour.iter().all(|v| (0. ..=8.).contains(v))
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Glow {
    pub at: [f32; 4],
    pub colour: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Uniform {
    pub box_xz: [f32; 4],
    pub control: [f32; 4],
    pub shadow: [f32; 4],
    pub near: [f32; 4],
    pub close: [crate::lamp_shadows::close::Slot;3],
    pub roi: [f32;4],
    pub selected: [i32;4],
}
#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub(crate) uniform: Uniform,
    pub(crate) map_size:u32,
    pub(crate) close_ms:f64,
    pub(crate) close_epoch:u32,
    pub(crate) close_rows:[u32;3],
}
impl Input {
    #[allow(clippy::too_many_arguments,reason="Source three posed slots and same-map frame authority")]
    pub fn with_close(mut self, slots:[crate::lamp_shadows::close::Slot;3], roi:Option<[f64;2]>, ordinals:[i32;3],now_ms:f64,epoch:u32,rows:[u32;3])->Result<Self>{
        ensure!(ordinals.into_iter().all(|i|i==-1||(0..6000).contains(&i)),"Source CLOSE actual pool ordinals");
        ensure!(bytemuck::cast_slice::<crate::lamp_shadows::close::Slot,f32>(&slots).iter().all(|v|v.is_finite())&&roi.is_none_or(|p|p.into_iter().all(f64::is_finite)),"Source CLOSE finite complete frame");
        ensure!((0..3).all(|i|(ordinals[i]>=0)==(rows[i]!=u32::MAX)&&(0. ..=1.).contains(&slots[i].dir[3])),"Source CLOSE row/pool/weight coherence");
        self.uniform.close=slots;
        self.uniform.selected=[ordinals[0],ordinals[1],ordinals[2],-1];
        self.uniform.roi=roi.map_or([0.;4],|p|[p[0]as f32,-p[1]as f32,8.,1.]);
        ensure!(now_ms.is_finite(),"Source CLOSE current wall time");self.close_ms=now_ms;self.close_epoch=epoch;self.close_rows=rows;
        Ok(self)
    }
    pub fn with_shadows(mut self, level: u8, eye: Option<([f64; 3], [f64; 2])>) -> Result<Self> {
        ensure!(level <= 3, "Source lamplight tier");
        let texel = 2. / self.uniform.box_xz[2].min(self.uniform.box_xz[3]) / self.map_size as f32;
        self.uniform.shadow = [
            f32::from(level),
            1.5 * texel,
            f32::from(level > 0),
            1.5 * 40. / (self.map_size as f32 * 0.5),
        ];
        self.uniform.near = [0.; 4];
        if level >= 2
            && let Some((eye, ahead)) = eye
        {
            ensure!(
                eye.into_iter().chain(ahead).all(f64::is_finite),
                "Source lamplight actual eye/ahead"
            );
            let length = ahead[0].hypot(ahead[1]);
            let direction = if length > 0.001 {
                ahead.map(|v| v / length)
            } else {
                [0.; 2]
            };
            // lamps.ts targetNear is two square maps side by side. Keep the
            // sampling grid fixed between texel crossings, including west of zero.
            let step = 40. / (f64::from(self.map_size) * 0.5);
            let snap = |x: f64| (((x / step + 0.5).floor()) * step) as f32;
            self.uniform.near = [
                snap(eye[0] + direction[0] * 12.),
                snap(eye[2] - direction[1] * 12.),
                1. / 20.,
                1.,
            ];
        }
        Ok(self)
    }
    pub fn from_source(
        point: [f64; 2],
        radius: f64,
        overhead_box: Option<[f64; 2]>,
        reference: f64,
        on: f64,
        seconds: f64,
        high: bool,
    ) -> Result<Self> {
        Self::from_source_with_size(point,radius,overhead_box,reference,on,seconds,high,SIZE)
    }
    #[allow(clippy::too_many_arguments,reason="Actual Source frame and admitted texture size")]
    pub fn from_source_with_size(
        point: [f64; 2],
        radius: f64,
        overhead_box: Option<[f64; 2]>,
        reference: f64,
        on: f64,
        seconds: f64,
        high: bool,
        map_size:u32,
    ) -> Result<Self> {
        ensure!(matches!(map_size,1024|2048),"Source lamp map size");
        ensure!(
            point
                .into_iter()
                .chain([radius, reference, on, seconds])
                .all(f64::is_finite)
                && radius > 0.
                && radius <= 3000.
                && (0. ..=1.).contains(&on),
            "lamp actual frame"
        );
        let half = overhead_box.unwrap_or([radius; 2]).map(|n| n + 20.);
        ensure!(
            half.into_iter()
                .all(|n| n.is_finite() && n > 20. && n <= 4000.),
            "lamp actual map extent"
        );
        let texel = half.map(|n| 2. * n / f64::from(map_size));
        // JS Math.round ties towards +infinity, including negative positions.
        let round = |n: f64| (n + 0.5).floor();
        let uniform = Uniform {
            box_xz: [
                (round(point[0] / texel[0]) * texel[0]) as f32,
                (round(-point[1] / texel[1]) * texel[1]) as f32,
                (1. / half[0]) as f32,
                (1. / half[1]) as f32,
            ],
            control: [
                reference as f32,
                on as f32,
                floodlights_at(seconds)? as f32,
                f32::from(high),
            ],
            shadow: [0.; 4],
            near: [0.; 4],
            close: [crate::lamp_shadows::close::Slot::default();3],
            roi:[0.;4],selected:[-1;4],
        };
        ensure!(
            // The trailing selected slots are i32 ordinals; -1 is a valid
            // unused slot, whose bits must never be interpreted as a float.
            bytemuck::cast_slice::<u8, f32>(
                &bytemuck::bytes_of(&uniform)[..std::mem::offset_of!(Uniform, selected)],
            )
                .iter()
                .all(|v| v.is_finite()),
            "lamp frame f32"
        );
        Ok(Self { uniform,map_size,close_ms:0.,close_epoch:0,close_rows:[u32::MAX;3] })
    }
}

/// Same source lamps.ts floodlightsAt; one actual Scene clock supplied by caller.
pub fn floodlights_at(seconds:f64)->Result<f64>{ensure!(seconds.is_finite(),"Source floodlights finite clock");let seconds=seconds.rem_euclid(86400.);Ok(if seconds>=43200.{1.}else{(1.-seconds/3600.*6.).clamp(0.,1.)})}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn open_reference_and_near_grid_follow_source_tiers() {
        for size in [1024, 2048] {
            let frame = Input::from_source_with_size([0.;2],100.,None,0.,1.,0.,true,size).unwrap();
            let step = 80. / f64::from(size);
            let eye = Some(([-12. - 1.5 * step, 0., 2.49 * step], [1., 0.]));
            for level in 0..=3 {
                let input = frame.with_shadows(level, eye).unwrap();
                assert_eq!(input.uniform.shadow[2], f32::from(level > 0));
                if level >= 2 {
                    assert_eq!(input.uniform.near, [-step as f32, (2. * step) as f32, 0.05, 1.]);
                    assert_eq!(input.with_shadows(level, None).unwrap().uniform.near, [0.;4]);
                } else {
                    assert_eq!(input.uniform.near, [0.;4]);
                }
            }
        }
    }

    #[test]
    fn current_frame_keeps_integer_empty_slots_and_rejects_float_overflow() {
        let input = Input::from_source([-4191.708683119387, 2248.0276864637276], 118.85, None, 100., 0., 43200., true).unwrap();
        assert_eq!(input.uniform.selected, [-1; 4]);
        let small=Input::from_source_with_size([-4191.708683119387,2248.0276864637276],118.85,None,100.,0.,43200.,true,1024).unwrap();
        assert_eq!(small.map_size,1024);
        assert_eq!(small.with_shadows(2,None).unwrap().uniform.shadow[3],2.*input.with_shadows(2,None).unwrap().uniform.shadow[3]);
        assert!(Input::from_source_with_size([0.;2],100.,None,0.,0.,43200.,false,1536).is_err());

        let slots = [crate::lamp_shadows::close::Slot::default(); 3];
        assert!(input.with_shadows(3, None).unwrap().with_close(slots, None, [-1; 3], 0., 2, [u32::MAX; 3]).is_ok());
        assert!(input.with_close(slots, None, [6000, -1, -1], 0., 2, [1, u32::MAX, u32::MAX]).is_err());
        assert!(Input::from_source([0.; 2], 100., None, f64::MAX, 1., 0., false).is_err());
    }
}
