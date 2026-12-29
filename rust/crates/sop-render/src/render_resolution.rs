//! Source graphics.ts ratio(): a render target policy, never a UI/input scale.
mod credit;
pub use credit::TargetCredit;
use crate::source_scene::SourceExtent;
use anyhow::{Result, ensure};
#[derive(Clone, Copy, Debug)]
pub struct Resolution {
    scale_percent: Option<u8>,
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
            scale_percent: None,
            max_ratio,
            fixed_ratio,
        })
    }
    pub fn with_scale(mut self, percent: Option<u8>) -> Self {
        self.scale_percent = percent;
        self
    }
    pub const fn max_ratio(self) -> f64 {
        self.max_ratio
    }
    pub const fn fixed_ratio(self)->Option<f64>{self.fixed_ratio}
    /// Keep a full-size physical viewport and fit the native drawing buffer
    /// into the existing HDR, mirror and post ceilings. Reserve room for all
    /// three so a later weather change cannot invalidate the chosen size.
    /// Explicit DPR requests stay exact and retain normal admission errors.
    pub fn native_extent(
        self, display: SourceExtent, device_ratio: f64, samples: u32,
    ) -> Result<SourceExtent> {
        use crate::source_scene::{TargetQuote, validate_samples};
        validate_samples(samples)?;
        let requested = self.extent(display, device_ratio)?;
        let fits = |e| TargetQuote::new(e, samples, true, true, true);
        if self.fixed_ratio.is_some() || fits(requested).is_ok() {
            return Ok(requested);
        }
        // Search the long edge in integer pixels. The rounded-up half-size
        // mirror can exceed its own limit even when HDR fits.
        let longest = requested.width().max(requested.height());
        let candidate = |edge: u32| -> Result<SourceExtent> {
            let scale = |n: u32| {
                ((u64::from(n) * u64::from(edge) / u64::from(longest)) as u32).max(1)
            };
            Ok(SourceExtent::new(scale(requested.width()), scale(requested.height()))?
                .with_viewport(display))
        };
        let (mut lo, mut hi) = (1, longest);
        while lo < hi {
            let mid = lo + (hi - lo).div_ceil(2);
            if fits(candidate(mid)?).is_ok() {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        let fitted = candidate(lo)?;
        fits(fitted)?;
        Ok(fitted)
    }
    pub fn extent(self, display: SourceExtent, device_ratio: f64) -> Result<SourceExtent> {
        ensure!(
            device_ratio.is_finite() && device_ratio > 0.,
            "actual window pixel ratio"
        );
        if self.fixed_ratio.is_none() && let Some(percent) = self.scale_percent {
            ensure!((1..=100).contains(&percent), "Invalid render scale");
            let scale = |n: u32| ((u64::from(n) * u64::from(percent) / 100) as u32).max(1);
            return Ok(SourceExtent::new(scale(display.width()), scale(display.height()))?.with_viewport(display));
        }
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
    fn percentage_tracks_physical_pixels_across_devices_and_resizes() {
        let display = SourceExtent::new(2560, 1600).unwrap();
        for dpr in [1., 1.5, 2.] {
            let r = Resolution::new(1., None).unwrap().with_scale(Some(75));
            let size = r.extent(display, dpr).unwrap();
            assert_eq!((size.width(), size.height()), (1920, 1200));
            assert_eq!(size.viewport().width(), display.width());
            let resized = r.extent(SourceExtent::new(999, 601).unwrap(), dpr).unwrap();
            assert_eq!((resized.width(), resized.height()), (749, 450));
        }
        let fixed = Resolution::new(1., Some(1.)).unwrap().with_scale(Some(75));
        assert_eq!(fixed.extent(display, 2.).unwrap().width(), 1280);
    }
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
        assert_eq!(plain.with_canvas(display, false).gpu, plain.gpu);
        assert_eq!(plain.with_canvas(display, true).gpu, plain.gpu + 1280 * 720 * 4);
        assert_eq!(q.with_canvas(render, true).gpu, q.gpu);
        assert!(q.cpu_cold > 0);
        assert!(q.cpu_retained > 0);
    }
    #[test]
    fn native_budget_preserves_viewport_samples_and_exact_override() {
        use crate::source_scene::TargetQuote;
        let r = Resolution::new(1., None).unwrap();
        let hd = SourceExtent::new(1920, 1080).unwrap();
        assert_eq!(r.native_extent(hd, 1., 4).unwrap(), hd);
        for (w, h) in [(2560, 1440), (3840, 2160), (2160, 3840), (3441, 1441)] {
            let display = SourceExtent::new(w, h).unwrap();
            assert!(TargetQuote::new(display, 4, true, true, true).is_err());
            let scaled = r.native_extent(display, 1., 4).unwrap();
            assert_eq!(scaled.viewport(), display);
            assert!(scaled.scaled());
            TargetQuote::new(scaled, 4, true, true, true).unwrap();
            let edge = scaled.width().max(scaled.height()) + 1;
            let larger = SourceExtent::new(w * edge / w.max(h), h * edge / w.max(h)).unwrap();
            assert!(TargetQuote::new(larger, 4, true, true, true).is_err());
            let fixed = Resolution::new(1., Some(1.)).unwrap();
            assert_eq!(fixed.native_extent(display, 1., 4).unwrap(), display);
        }
        assert!(r.native_extent(hd, 1., 2).is_err());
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
