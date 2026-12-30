use super::*;
pub(super) type Geometry = crate::ground_subdivision::Geometry;
fn validate(g: &Geometry, m: &mut Meter<'_>) -> Result<()> {
    m.work((g.positions.len() + g.indices.len()) as u64)?;
    ensure!(
        g.positions.len() <= 32768 && g.indices.len() <= 196608,
        "static tram input geometry bound"
    );
    m.phase(g.retained_bytes() + 1024 * 1024)
}
pub(super) fn ribbons(
    lines: &[&[[f64; 2]]],
    bands: &[[f64; 2]],
    across: bool,
    m: &mut Meter<'_>,
) -> Result<Geometry> {
    joined_ribbons(lines, bands, across, None, m)
}
pub(super) fn joined_ribbons(
    lines: &[&[[f64; 2]]],
    bands: &[[f64; 2]],
    across: bool,
    joints: Option<&joints::Joints>,
    m: &mut Meter<'_>,
) -> Result<Geometry> {
    let n = lines
        .iter()
        .filter(|l| l.len() >= 2)
        .map(|l| l.len() * 2 * bands.len())
        .sum::<usize>();
    ensure!(n <= 32768, "static tram ribbon corners");
    m.phase(n * 32 + n * 3 * size_of::<usize>() + 1024 * 1024)?;
    let mut g = Geometry {
        extra: Some(Vec::new()),
        ..Default::default()
    };
    g.positions.try_reserve_exact(n)?;
    g.extra.as_mut().unwrap().try_reserve_exact(n)?;
    g.indices.try_reserve_exact(n * 3)?;
    for &pts in lines.iter().filter(|l| l.len() >= 2) {
        for &[from, to] in bands {
            let mut inside = sop_core::network::offset_line(pts, from);
            let mut outside = sop_core::network::offset_line(pts, to);
            if let Some(joints) = joints {
                for j in [0, pts.len() - 1] {
                    let p = pts[j];
                    let normal = sop_core::network::offset_point(pts, j, 1.);
                    let (axis, _) = joints.at(p, [normal[0] - p[0], normal[1] - p[1]], m)?;
                    inside[j] = [p[0] + from * axis[0], p[1] + from * axis[1]];
                    outside[j] = [p[0] + to * axis[0], p[1] + to * axis[1]];
                }
            }
            let dx = pts[1][0] - pts[0][0];
            let dy = pts[1][1] - pts[0][1];
            let d = dx.hypot(dy);
            let mut along = (pts[0][0] * dx + pts[0][1] * dy) / if d == 0. { 1. } else { d };
            for j in 0..pts.len() {
                m.work(1)?;
                if j > 0 {
                    along += (pts[j][0] - pts[j - 1][0]).hypot(pts[j][1] - pts[j - 1][1]);
                }
                let i = g.positions.len();
                g.positions.extend([
                    [inside[j][0], 0., -inside[j][1]],
                    [outside[j][0], 0., -outside[j][1]],
                ]);
                g.extra
                    .as_mut()
                    .unwrap()
                    .extend(if across { [0., 1.] } else { [along, along] });
                if j > 0 {
                    if to > from {
                        g.indices.extend([i - 2, i - 1, i, i - 1, i + 1, i]);
                    } else {
                        g.indices.extend([i - 2, i, i - 1, i - 1, i, i + 1]);
                    }
                }
            }
        }
    }
    validate(&g, m)?;
    Ok(g)
}
pub(super) fn polygons(polys: &[crate::bounded::Polygon], m: &mut Meter<'_>) -> Result<Geometry> {
    let n = polys.iter().flatten().map(Vec::len).sum::<usize>();
    ensure!(n <= 8192, "static tram polygon corners");
    m.work(n as u64)?;
    m.phase(n * 128 + 1024 * 1024)?;
    let p = crate::drape::Geometry::polygons(polys)?;
    let g = Geometry {
        positions: p.points.into_iter().map(|p| [p[0], 0., -p[1]]).collect(),
        indices: p.indices,
        extra: None,
    };
    validate(&g, m)?;
    Ok(g)
}
pub(super) fn ribbon(pts: &[[f64; 2]], sides: &[[f64; 2]], m: &mut Meter<'_>) -> Result<Geometry> {
    ensure!(
        pts.len() == sides.len() && pts.len() <= 8192,
        "static tram deck ribbon corners"
    );
    let right = offset_by(pts, &sides.iter().map(|s| s[0]).collect::<Vec<_>>());
    let left = offset_by(pts, &sides.iter().map(|s| -s[1]).collect::<Vec<_>>());
    let mut g = Geometry::default();
    g.positions.try_reserve_exact(pts.len() * 2)?;
    g.indices
        .try_reserve_exact(pts.len().saturating_sub(1) * 6)?;
    for (r, l) in right.iter().zip(&left) {
        g.positions.extend([[r[0], 0., -r[1]], [l[0], 0., -l[1]]]);
    }
    for i in 0..pts.len().saturating_sub(1) {
        g.indices
            .extend([2 * i, 2 * i + 1, 2 * i + 3, 2 * i, 2 * i + 3, 2 * i + 2]);
    }
    validate(&g, m)?;
    Ok(g)
}
pub(super) fn offset_by(pts: &[[f64; 2]], dist: &[f64]) -> Vec<[f64; 2]> {
    pts.iter()
        .enumerate()
        .map(|(i, p)| {
            let a = pts[i.saturating_sub(1)];
            let b = pts[(i + 1).min(pts.len() - 1)];
            let len = (b[0] - a[0]).hypot(b[1] - a[1]);
            let len = if len == 0. { 1. } else { len };
            [
                p[0] + (b[1] - a[1]) / len * dist[i],
                p[1] - (b[0] - a[0]) / len * dist[i],
            ]
        })
        .collect()
}
