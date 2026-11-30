//! Frozen every-pixel gates. No exclusions or candidate-dependent thresholds.
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
pub fn half(bits: u16) -> f64 {
    let sign = if bits & 0x8000 == 0 { 1. } else { -1. };
    let e = (bits >> 10) & 31;
    let m = bits & 1023;
    if e == 0 {
        sign * f64::from(m) * 2f64.powi(-24)
    } else if e == 31 {
        if m == 0 {
            sign * f64::INFINITY
        } else {
            f64::NAN
        }
    } else {
        sign * (1. + f64::from(m) / 1024.) * 2f64.powi(i32::from(e) - 15)
    }
}
fn ordered(b: u16) -> i32 {
    if b & 0x8000 != 0 {
        0x8000 - i32::from(b & 0x7fff)
    } else {
        0x8000 + i32::from(b)
    }
}
fn number(v: &Value, k: &str) -> Result<f64> {
    v[k].as_f64().with_context(|| format!("frozen gate {k}"))
}
pub fn raw(kind: &str, source: &[u8], native: &[u8], gates: &Value) -> Result<Value> {
    let hdr = kind == "hdr";
    let stride = if hdr { 2 } else { 4 };
    ensure!(
        source.len() == 128 * 128 * 4 * stride && native.len() == source.len(),
        "all pixels/raw extent required"
    );
    let mut failures = 0usize;
    let mut first = None;
    let mut max_abs = 0f64;
    let mut max_half = 0i32;
    let mut coverage = 0;
    let read = |bytes: &[u8], c: usize| {
        if hdr {
            half(u16::from_le_bytes(
                bytes[c * 2..c * 2 + 2].try_into().unwrap(),
            ))
        } else {
            f64::from(f32::from_le_bytes(
                bytes[c * 4..c * 4 + 4].try_into().unwrap(),
            ))
        }
    };
    for p in 0..128 * 128 {
        let alpha = read(source, p * 4 + 3);
        if alpha != 0. {
            coverage += 1;
        }
        for c in 0..4 {
            let k = p * 4 + c;
            let a = read(source, k);
            let b = read(native, k);
            let diff = (a - b).abs();
            if diff.is_finite() {
                max_abs = max_abs.max(diff);
            }
            let mut ok = a.is_finite() && b.is_finite();
            if c == 3 || alpha == 0. || kind == "coverage" || kind == "emissive" {
                ok &= a == b;
            } else if hdr {
                let s = u16::from_le_bytes(source[k * 2..k * 2 + 2].try_into().unwrap());
                let n = u16::from_le_bytes(native[k * 2..k * 2 + 2].try_into().unwrap());
                let steps = (ordered(s) - ordered(n)).abs();
                max_half = max_half.max(steps);
                ok &= steps
                    <= gates["hdr"]["maximum_ordered_half_steps"]
                        .as_i64()
                        .context("half gate")? as i32
                    && diff
                        <= number(&gates["hdr"], "absolute")?
                            + number(&gates["hdr"], "relative")? * a.abs();
            } else {
                let name = if kind == "depth_ao" {
                    if c == 0 {
                        "depth"
                    } else if c == 1 {
                        "sky_ao"
                    } else {
                        "exact"
                    }
                } else {
                    kind
                };
                if name == "exact" {
                    ok &= a == b;
                } else {
                    let g = &gates["diagnostics"][name];
                    ok &= diff <= number(g, "absolute")? + number(g, "relative")? * a.abs();
                }
            }
            if !ok {
                failures += 1;
                if first.is_none() {
                    first = Some(
                        json!({"x":p%128,"y":p/128,"channel":c,"source":a,"native":b,"absolute":diff}),
                    );
                }
            }
        }
    }
    Ok(
        json!({"pass":failures==0,"failed_components":failures,"first":first,"maximum_absolute":max_abs,"maximum_ordered_half_steps":max_half,"source_covered_pixels":coverage,"compared_pixels":16384}),
    )
}
pub fn encoded(source: &[u8], native: &[u8], gates: &Value) -> Result<Value> {
    ensure!(
        source.len() == 65536 && native.len() == source.len(),
        "all encoded pixels"
    );
    let limit = gates["encoded"]["maximum_rgb_byte_difference"]
        .as_u64()
        .context("frozen encoded gate")?;
    let mut bad = 0;
    let mut max = [0u8; 4];
    for (k, (&a, &b)) in source.iter().zip(native).enumerate() {
        let d = a.abs_diff(b);
        max[k % 4] = max[k % 4].max(d);
        if (k % 4 == 3 || source[k / 4 * 4 + 3] == 0) && d != 0
            || k % 4 != 3 && u64::from(d) > limit
        {
            bad += 1;
        }
    }
    Ok(
        json!({"pass":bad==0,"failed_components":bad,"maximum_byte_difference":max,"compared_pixels":16384}),
    )
}
