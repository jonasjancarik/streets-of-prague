// Copyright 2019 the V8 project authors. BSD terms retained under
// rust/third_party/v8/LICENSE. Finite Node v24.22.3 FastMathHypot only.
pub(crate) fn hypot2(a: f64, b: f64) -> f64 {
    let max = a.abs().max(b.abs());
    if max == 0. {
        return 0.;
    }
    let a = a.abs() / max;
    let b = b.abs() / max;
    (a * a + b * b).sqrt() * max
}
pub(crate) fn hypot3(values: [f64; 3]) -> f64 {
    let max = values.into_iter().map(f64::abs).fold(0., f64::max);
    if max == 0. {
        return 0.;
    }
    let [a, b, c] = values.map(|v| v.abs() / max);
    let pa = a * a;
    let pb = b * b;
    let compensation = (pa + pb) - pa - pb;
    let pc = c * c - compensation;
    (pa + pb + pc).sqrt() * max
}
