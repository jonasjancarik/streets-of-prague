// Scalar-only source audit. Not registered in lib.rs or admitted by Canvas Draw.
// Blink arc dispatch: copyright Apple et al.; see
// rust/third_party/chromium/canvas-path-LICENSE.
// Oval iteration: Copyright 2019, 2025 Google LLC. Midpoint: Copyright 2006
// The Android Open Source Project. BSD licenses/provenance: circle-sources.json.

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    OutsideAuditDomain,
}

/// Identity transform, empty path, opaque fill, no path/mask effect, full
/// clockwise `arc(x, y, radius, 0, Math.PI * 2)`. The feature is explicit:
/// stable source metadata is not runtime observation of the browser's flag.
#[derive(Debug, PartialEq, Eq)]
pub struct Trace {
    pub cast: [u32; 3],
    /// 0: negative-radius exception; 1: zero-radius lineTo; 2: Blink two
    /// half-arcs (controls not qualified); 3: DrawArc -> Skia addOval.
    pub route: u8,
    /// Fields below are zero on routes where the source never computes them.
    pub oval: [u32; 4],
    pub degrees: [u32; 2],
    /// Move, then four (control, endpoint) pairs; close verb is implicit.
    /// Only route 3 has qualified controls. This is not a polygon.
    pub points: [[u32; 2]; 9],
    pub weights: [u32; 4],
}

pub fn trace(input: [f64; 3], arc_paint: bool) -> Result<Trace, Error> {
    // This isolated checkpoint does not implement Chromium saturated_cast's
    // NaN/overflow branches or arbitrary arc/transform semantics.
    if input.iter().any(|v| !v.is_finite() || v.abs() > 8192.0) {
        return Err(Error::OutsideAuditDomain);
    }
    let [x, y, radius] = input.map(|v| v as f32);
    let mut out = Trace {
        cast: [x.to_bits(), y.to_bits(), radius.to_bits()],
        route: 0,
        oval: [0; 4],
        degrees: [0; 2],
        points: [[0; 2]; 9],
        weights: [0; 4],
    };
    // Source checks AFTER float conversion, so a tiny negative double may
    // become -0 and take lineTo rather than throw.
    if radius < 0.0 {
        return Ok(out);
    }
    if radius == 0.0 {
        out.route = 1;
        return Ok(out);
    }
    out.route = if arc_paint && radius >= 1.0 { 3 } else { 2 };
    let [left, top, right, bottom] = [x - radius, y - radius, x + radius, y + radius];
    out.oval = [left, top, right, bottom].map(f32::to_bits);
    // CanonicalizeAngle/AdjustEndAngle leave full clockwise 0..2pi unchanged.
    // RadToDeg<float> multiplies by a float division, not a double constant.
    let radians = (std::f64::consts::PI * 2.0) as f32;
    let factor = 180.0_f32 / std::f32::consts::PI;
    out.degrees = [0.0_f32.to_bits(), (radians * factor).to_bits()];
    if out.route == 3 {
        // SkRect::centerX/Y -> sk_float_midpoint uses double addition and
        // multiplication, then rounds once. Original x/y cannot replace it.
        let cx = (0.5 * (f64::from(left) + f64::from(right))) as f32;
        let cy = (0.5 * (f64::from(top) + f64::from(bottom))) as f32;
        let oval = [[cx, top], [right, cy], [cx, bottom], [left, cy]];
        let rect = [[left, top], [right, top], [right, bottom], [left, bottom]];
        let mut index = 1;
        out.points[0] = oval[index].map(f32::to_bits);
        for i in 0..4 {
            index = (index + 1) % 4;
            out.points[i * 2 + 1] = rect[index].map(f32::to_bits);
            out.points[i * 2 + 2] = oval[index].map(f32::to_bits);
        }
        // Literal SK_ScalarRoot2Over2. Do not independently evaluate sqrt.
        out.weights = [0x3f35_04f3; 4]; // bits of source 0.707106781f
    }
    Ok(out)
}
