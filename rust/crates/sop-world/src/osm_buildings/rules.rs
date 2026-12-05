//! Source map/roofRules.ts and geo.ts scalar decisions. Static palettes below
//! are extracted from original declarations by rust-generate-osm-building-rules.
use crate::bounded::Polygon;
include!("rules_data.rs");
pub(super) fn hash(s: &str) -> f64 {
    let mut h = 2166136261u32;
    for c in s.encode_utf16() {
        h = (h ^ u32::from(c)).wrapping_mul(16777619);
    }
    f64::from(h % 100000) / 100000.
}
pub(super) fn area(ring: &[[f64; 2]]) -> f64 {
    let mut a = 0.;
    for i in 0..ring.len() {
        let p = ring[i];
        let q = ring[(i + 1) % ring.len()];
        a += p[0] * q[1] - q[0] * p[1];
    }
    a / 2.
}
pub(super) fn footprint(rings: &Polygon) -> f64 {
    rings.iter().map(|r| area(r)).sum::<f64>().abs()
}
pub(super) fn neighborhood(origin: [f64; 2], ring: &[[f64; 2]], street: Option<&str>) -> String {
    if let Some(s) = street.filter(|s| !s.is_empty()) {
        return format!("street {s}");
    }
    let n = ring.len() as f64;
    let x = ring.iter().map(|p| p[0]).sum::<f64>() / n;
    let y = ring.iter().map(|p| p[1]).sum::<f64>() / n;
    format!(
        "{},{}",
        ((origin[0] + x) / 90.).floor(),
        ((origin[1] + y) / 90.).floor()
    )
}
fn square(ring: &[[f64; 2]]) -> bool {
    let n = ring.len();
    if n < 4 {
        return false;
    }
    for i in 0..n {
        let a = ring[i];
        let b = ring[(i + 1) % n];
        let c = ring[(i + 2) % n];
        let u = [b[0] - a[0], b[1] - a[1]];
        let v = [c[0] - b[0], c[1] - b[1]];
        let len = u[0].hypot(u[1]) * v[0].hypot(v[1]);
        let cos = (u[0] * v[0] + u[1] * v[1]) / if len == 0. { 1. } else { len };
        if cos.abs() > 0.06 {
            return false;
        }
    }
    true
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    Flat,
    Gabled,
    Hipped,
}
pub(super) fn shape(
    id: &str,
    kind: &str,
    h: f64,
    minh: f64,
    church: bool,
    rings: &Polygon,
    cell: &str,
) -> Shape {
    let ring = &rings[0];
    let area = footprint(rings);
    let storeys = (h - minh) / 3.2;
    let house = HOUSES.contains(&kind);
    let flat = if church || kind == "farm" {
        false
    } else if FLAT_KINDS.contains(&kind) || kind == "apartments" && storeys > 3.6 {
        true
    } else if area > 400. && !house {
        hash(&format!("{id}big")) < 0.85
    } else if area > 250. && ring.len() > 8 && !house {
        hash(&format!("{id}many")) < 0.6
    } else {
        let base = 0.06 + 0.3 * hash(&format!("flat{cell}")).powf(1.5);
        let p = base
            * if square(ring) { 1.6 } else { 0.7 }
            * if area > 150. { 1.2 } else { 1. }
            * if house { 0.8 } else { 1. };
        hash(&format!("{id}flat")) < p
    };
    if flat {
        Shape::Flat
    } else if rings.len() == 1 && ring.len() == 4 {
        Shape::Gabled
    } else {
        Shape::Hipped
    }
}
fn pick(u: f64) -> &'static [u32] {
    let mut t = u;
    for (weight, colours) in [
        (0.45, ROOF_TILES),
        (0.22, BROWN),
        (0.23, GREY),
        (0.1, ANTHRACITE),
    ] {
        if t < weight {
            return colours;
        }
        t -= weight;
    }
    ANTHRACITE
}
pub(super) fn pitched(id: &str, kind: &str, cell: &str, hv: f64) -> u32 {
    if kind == "farm" {
        return ROOF_TILES[(hv * 997.).floor() as usize % ROOF_TILES.len()];
    }
    if SHEDS.contains(&kind) && hash(&format!("{id}sheet")) < 0.3 {
        return SHEET[(hv * 31.).floor() as usize % SHEET.len()];
    }
    let own = pick(hash(&format!("{id}class")));
    let colours = if hash(&format!("{id}follow")) < 0.55 {
        pick(hash(&format!("dominant{cell}")))
    } else {
        own
    };
    colours[(hv * 997.).floor() as usize % colours.len()]
}
pub(super) fn flat(id: &str, hv: f64) -> (f64, u32) {
    let u = hash(&format!("{id}surface"));
    let (material, palette) = if u < 0.5 {
        (5., BITUMEN)
    } else if u < 0.78 {
        (7., GRAVEL)
    } else {
        (6., MEMBRANE)
    };
    (
        material,
        palette[(hv * 997.).floor() as usize % palette.len()],
    )
}
pub(super) fn parapet(id: &str, kind: &str, rings: &Polygon) -> Option<(Polygon, f64)> {
    if SHEDS.contains(&kind) || ["kiosk", "roof"].contains(&kind) || footprint(rings) < 60. {
        None
    } else {
        inset(rings, 0.3).map(|p| (p, 0.35 + hash(&format!("{id}parapet")) * 0.5))
    }
}
pub(super) fn inset(rings: &Polygon, t: f64) -> Option<Polygon> {
    let mut out = Vec::with_capacity(rings.len());
    for ring in rings {
        let n = ring.len();
        let normals = ring
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let q = ring[(i + 1) % n];
                let len = (q[0] - p[0]).hypot(q[1] - p[1]);
                let len = if len == 0. { 1. } else { len };
                [-(q[1] - p[1]) / len, (q[0] - p[0]) / len]
            })
            .collect::<Vec<_>>();
        let mut moved = Vec::with_capacity(n);
        for i in 0..n {
            let a = normals[(i + n - 1) % n];
            let b = normals[i];
            let d = 1. + a[0] * b[0] + a[1] * b[1];
            if d < 0.2 {
                return None;
            }
            moved.push([
                ring[i][0] + ((a[0] + b[0]) * t) / d,
                ring[i][1] + ((a[1] + b[1]) * t) / d,
            ]);
        }
        for i in 0..n {
            let p = ring[i];
            let q = ring[(i + 1) % n];
            let a = moved[i];
            let b = moved[(i + 1) % n];
            if (q[0] - p[0]) * (b[0] - a[0]) + (q[1] - p[1]) * (b[1] - a[1]) <= 0. {
                return None;
            }
        }
        out.push(moved);
    }
    Some(out)
}
pub(super) fn rgb(hex: u32) -> [f64; 3] {
    [hex >> 16, (hex >> 8) & 255, hex & 255].map(|v| {
        let c = f64::from(v) / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    })
}
/// Three.Color offsetHSL in its linear working colour space.
pub(super) fn offset(colour: [f64; 3], delta: f64) -> [f64; 3] {
    let [r, g, b] = colour;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let mut h = 0.;
    let mut s = 0.;
    let l = (min + max) / 2.;
    if min != max {
        let d = max - min;
        s = if l <= 0.5 {
            d / (max + min)
        } else {
            d / (2. - max - min)
        };
        h = if max == r {
            (g - b) / d + if g < b { 6. } else { 0. }
        } else if max == g {
            (b - r) / d + 2.
        } else {
            (r - g) / d + 4.
        };
        h /= 6.;
    }
    let l = (l + delta).clamp(0., 1.);
    if s == 0. {
        return [l; 3];
    }
    let p = if l <= 0.5 {
        l * (1. + s)
    } else {
        l + s - l * s
    };
    let q = 2. * l - p;
    let hue = |mut t: f64| {
        if t < 0. {
            t += 1.;
        }
        if t > 1. {
            t -= 1.;
        }
        if t < 1. / 6. {
            q + (p - q) * 6. * t
        } else if t < 0.5 {
            p
        } else if t < 2. / 3. {
            q + (p - q) * 6. * (2. / 3. - t)
        } else {
            q
        }
    };
    [hue(h + 1. / 3.), hue(h), hue(h - 1. / 3.)]
}
