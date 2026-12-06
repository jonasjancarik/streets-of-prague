//! Source graphics.ts ratio(): a render target policy, never a UI/input scale.
mod credit;
pub use credit::TargetCredit;
use crate::source_scene::SourceExtent;
use anyhow::{Result, ensure};
#[derive(Clone, Copy, Debug)]
pub struct Resolution {
    max_ratio: f64,
    fixed_ratio: Option<f64>,
}
impl Resolution {
    pub fn new(max_ratio: f64, fixed_ratio: Option<f64>) -> Result<Self> {
        ensure!(
            max_ratio.is_finite() && max_ratio > 0.,
            "Source maxRatio must be finite and positive"
        );
        let fixed_ratio = fixed_ratio.filter(|r| *r != 0.);
        ensure!(
            fixed_ratio.is_none_or(|r| r.is_finite() && r > 0.),
            "Source dpr must be finite and positive"
        );
        Ok(Self {
            max_ratio,
            fixed_ratio,
        })
    }
    pub const fn max_ratio(self) -> f64 {
        self.max_ratio
    }
    pub const fn fixed_ratio(self)->Option<f64>{self.fixed_ratio}
    pub fn extent(self, display: SourceExtent, device_ratio: f64) -> Result<SourceExtent> {
        ensure!(
            device_ratio.is_finite() && device_ratio > 0.,
            "actual window pixel ratio"
        );
        let ratio = self.fixed_ratio.unwrap_or(device_ratio.min(self.max_ratio));
        // The actual native drawing-buffer size is already canonical at device DPR.
        // Avoid a divide/multiply round-off creating an unintended one-pixel scale.
        if ratio == device_ratio {
            return Ok(display.with_viewport(display));
        }
        let scaled = |n: u32| -> Result<u32> {
            let p = (f64::from(n) / device_ratio * ratio).floor();
            ensure!(
                p.is_finite() && p <= f64::from(u32::MAX),
                "Source target extent overflow"
            );
            Ok((p as u32).max(1))
        };
        Ok(
            SourceExtent::new(scaled(display.width())?, scaled(display.height())?)?
                .with_viewport(display),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_target_quote_includes_encoded_canvas_and_both_resource_phases() {
        use crate::source_scene::TargetQuote;
        let display = SourceExtent::new(1280, 720).unwrap();
        let render = Resolution::new(0.75, None)
            .unwrap()
            .extent(display, 1.)
            .unwrap();
        let q = TargetQuote::new(render, 4, true, true, true).unwrap();
        let pixels = u64::from(render.width()) * u64::from(render.height());
        assert_eq!(
            q.gpu,
            pixels * (8 + 4 * 12 + 4)
                + crate::source_post::post_target_bytes([render.width(), render.height()], true)
                    .unwrap()
                + crate::source_post::BLUR_BUFFER_BYTES
                + crate::source_mirror::target_bytes([render.width(), render.height()], 4).unwrap()
        );
        let plain = TargetQuote::new(display, 4, false, false, false).unwrap();
        assert_eq!(plain.gpu, 1280 * 720 * 56);
        assert!(q.cpu_cold > 0);
        assert!(q.cpu_retained > 0);
    }
    #[test]
    fn source_ratio_preserves_physical_viewport_and_fixed_override() {
        let display = SourceExtent::new(1921, 1081).unwrap();
        for ratio in [0.75, 1., 1.5, 2., 3.] {
            let size = Resolution::new(ratio, None)
                .unwrap()
                .extent(display, 2.)
                .unwrap();
            assert_eq!(size.width(), (1921f64 / 2. * ratio.min(2.)).floor() as u32);
            assert_eq!(size.viewport(), display);
            assert_eq!(size.aspect().to_bits(), display.aspect().to_bits());
        }
        for dpr in [1.25, 1.5, 1.75, 2.] {
            assert_eq!(
                Resolution::new(3., None)
                    .unwrap()
                    .extent(display, dpr)
                    .unwrap(),
                display
            );
        }
        assert_eq!(
            Resolution::new(0.75, Some(3.))
                .unwrap()
                .extent(display, 2.)
                .unwrap()
                .width(),
            2881
        );
        assert_eq!(
            Resolution::new(3., Some(0.))
                .unwrap()
                .extent(display, 2.)
                .unwrap(),
            display
        );
        assert!(Resolution::new(-1., None).is_err());
        assert!(Resolution::new(2., Some(f64::NAN)).is_err());
    }
}
