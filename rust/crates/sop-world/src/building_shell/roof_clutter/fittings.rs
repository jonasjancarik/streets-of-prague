//! Chimneys, roof windows, dormers, dishes, sweeps' walkways, snow guards, gutters and aerials as one
//! 80-byte instance each. The shapes are shared by the whole city (sop-render's
//! roof_fittings, made by assets/roof-fittings/build.py); native_roof_fittings.wgsl reads
//! the instance. The plain blocks of the city model stay underneath and cast the shadows.
use super::*;
pub(super) const CHIMNEY: usize = 0;
pub(super) const WINDOW: usize = 1;
pub(super) const DORMER: usize = 2;
pub(super) const DISH: usize = 3;
pub(super) const WALKWAY: usize = 4;
pub(super) const GUARD: usize = 5;
pub(super) const GUTTER: usize = 6;
pub(super) const AERIAL: usize = 7;
/// Metres a side of the ground one draw covers.
const CELL: f64 = 128.;
/// Far enough for the ridge of a single slope to lie beyond everything on it.
const BEYOND: f64 = 50.;

/// The roof round a point: ridge height, ridge along z, fall towards -z and towards +z.
pub(super) type Roof = [f64; 4];

pub(super) struct Fitting {
    pub kind: usize,
    pub at: V,
    pub axis: V,
    pub tint: V,
    pub half: [f64; 2],
    pub roof: Roof,
    pub seed: f64,
    pub parts: u32,
    pub wear: f64,
}

/// A single plane through `y` at z = 0 that falls by `fall` a metre towards +z.
pub(super) fn slope(y: f64, fall: f64) -> Roof {
    let z = -BEYOND * fall.signum();
    [y + BEYOND * fall.abs(), z, fall.abs(), fall.abs()]
}

/// Two planes (height at z = 0, rise along z), one on either side, or whichever is there.
pub(super) fn ridge(minus: Option<[f64; 2]>, plus: Option<[f64; 2]>) -> Option<Roof> {
    let (m, p) = match (minus, plus) {
        (Some(m), Some(p)) => (m, p),
        (Some(m), None) => (m, [m[0], -m[1].abs()]),
        (None, Some(p)) => ([p[0], p[1].abs()], p),
        (None, None) => return None,
    };
    if (m[1] - p[1]).abs() < 0.05 {
        return Some(slope(p[0], -p[1]));
    }
    let z = (p[0] - m[0]) / (m[1] - p[1]);
    let falls = [m[1], -p[1]];
    // A valley, or planes that meet far away: take the nearer side for both.
    if falls.iter().any(|f| *f < 0.) || z.abs() > 5. {
        return Some(slope(p[0], -p[1]));
    }
    Some([p[0] + p[1] * z, z, falls[0], falls[1]])
}

/// Which flues are open, potted or lined, and what else a stack carries.
pub(super) fn stack_parts(half: f64, height: f64, old: bool, r: &dyn Fn(f64) -> f64) -> (u32, usize) {
    let head = if old || r(22.) < 0.5 { 1 } else { 2 };
    let flues = if half > 0.5 { 3 } else { 2 };
    let (crown, pot, liner) = if flues == 3 { (4, 7, 12) } else { (3, 5, 10) };
    let mut parts = 1 << head | 1 << crown;
    let mut topped = 0;
    let pick = r(23.);
    if pick < 0.78 {
        let share = if pick < 0.30 { 0.12 } else { 0.62 };
        let first = if pick < 0.52 { pot } else { liner };
        for i in 0..flues {
            if r(30. + i as f64) < share {
                parts |= 1 << (first + i);
                topped += 1;
            }
        }
    } else if pick < 0.96 {
        // A sheet hood, or a slab on short legs.
        parts |= 1 << if pick < 0.84 { 15 } else { 19 };
    }
    if height > 1.05 && r(24.) < 0.45 {
        parts |= 1 << 16;
    }
    if r(25.) < 0.10 {
        parts |= 1 << 17;
    }
    (parts, topped)
}

pub(super) fn brick(u: f64) -> V {
    rgb([0x8b4a36, 0x7c4433, 0x94553d, 0x6f4236][(u * 4.).floor().min(3.) as usize])
}

/// One chunk per kind and cell. An instance fills the two vertex records of a facade
/// chunk; its three indices are all nought, so that a pass which doesn't know the kind
/// draws nothing.
pub(super) fn chunks(list: &[Fitting]) -> Vec<StoneChunk> {
    let mut cells = std::collections::BTreeMap::<(usize, i64, i64), Vec<&Fitting>>::new();
    for f in list {
        let cell = [f.at[0], f.at[2]].map(|v| (v / CELL).floor() as i64);
        cells.entry((f.kind, cell[0], cell[1])).or_default().push(f);
    }
    let mut out = Vec::new();
    for row in cells.values().flat_map(|row| row.chunks(8192)) {
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        for f in row {
            let reach = f.half[0].max(f.half[1]) + 1.9;
            for i in 0..3 {
                bounds[0][i] = bounds[0][i].min((f.at[i] - reach) as f32);
                bounds[1][i] = bounds[1][i].max((f.at[i] + reach) as f32);
            }
        }
        out.push(StoneChunk {
            vertices: row
                .iter()
                .map(|f| Vertex {
                    position: f.at.map(|v| v as f32),
                    normal: f.axis.map(|v| v as f32),
                    color: f.tint.map(|v| v as f32),
                    uv: f.half.map(|v| v as f32),
                })
                .collect(),
            attributes: row
                .iter()
                .map(|f| FacadeVertex {
                    facade: f.roof.map(|v| v as f32),
                    detail: [f.seed as f32, f.parts as f32, f.kind as f32, f.wear as f32],
                    sky: 1.,
                })
                .collect(),
            indices: vec![0; row.len() * 3],
            bounds,
            visibility: crate::Visibility::default(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn height(r: Roof, z: f64) -> f64 {
        r[0] - if z > r[1] { r[3] } else { r[2] } * (z - r[1]).abs()
    }
    #[test]
    fn flashing_follows_the_ridge_or_the_single_slope() {
        // The ridge 0.3 m to one side, the slopes unlike.
        let r = ridge(Some([9.7, 1.]), Some([10.24, -0.8])).unwrap();
        assert!((r[1] - 0.3).abs() < 1e-9 && (r[0] - 10.).abs() < 1e-9);
        assert!((height(r, -1.) - 8.7).abs() < 1e-9 && (height(r, 1.) - 9.44).abs() < 1e-9);
        for fall in [0.7, -0.7] {
            let r = slope(5., fall);
            for z in [-0.5, 0., 0.5] {
                assert!((height(r, z) - (5. - fall * z)).abs() < 1e-9);
            }
        }
        assert!(ridge(None, None).is_none());
        let gable = ridge(None, Some([4., -0.6])).unwrap();
        assert!((height(gable, 1.) - 3.4).abs() < 1e-9);
    }
    #[test]
    fn a_stack_has_one_head_one_crown_and_only_its_own_flues() {
        for i in 0..400 {
            let half = 0.25 + 0.4 * hash(f64::from(i), 1., 2.);
            let (parts, topped) = stack_parts(half, 1.4, false, &|k| hash(f64::from(i), 7., k));
            assert_eq!((parts >> 1 & 3u32).count_ones(), 1);
            assert_eq!((parts >> 3 & 3u32).count_ones(), 1);
            let three = parts >> 4 & 1 == 1;
            let other = if three { 0b11 << 5 | 0b11 << 10 } else { 0b111 << 7 | 0b111 << 12 };
            assert_eq!(parts & other, 0);
            assert_eq!((parts >> 5 & 0x3ff).count_ones() as usize, topped);
        }
    }
    #[test]
    fn a_pass_that_does_not_know_the_kind_draws_nothing() {
        let f = |kind, x| Fitting { kind, at: [x, 5., -3.], axis: [1., 0., 0.], tint: [0.5; 3], half: [0.4, 0.3], roof: slope(0., 1.), seed: 0.5, parts: 10, wear: 0. };
        let made = chunks(&[f(CHIMNEY, 1.), f(CHIMNEY, 2.), f(WINDOW, 1.), f(CHIMNEY, 400.)]);
        assert_eq!(made.len(), 3);
        for c in &made {
            assert!(c.indices.iter().all(|i| *i == 0) && c.indices.len() == c.vertices.len() * 3);
            assert!(c.attributes.iter().all(|a| a.detail[2] == c.attributes[0].detail[2]));
        }
        assert_eq!(made.iter().map(|c| c.vertices.len()).sum::<usize>(), 4);
    }
}
