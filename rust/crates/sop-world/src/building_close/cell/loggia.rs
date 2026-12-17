//! Source cellShape loggia: genuine room, rear door/glazing and front guard.
use super::*;
fn solid(s: &mut Shape, face: &[V], back: f64, front: f64, ao: f64, kind: i32) -> Result<()> {
    s.ring(face, face, back, front, ao, kind);
    s.fill(face, &[], front, ao, kind)
}
pub(super) fn shape(layer: usize, bay: f64, storey: f64, mw: f64) -> Result<Shape> {
    let region = tables()
        .openings
        .get(layer)
        .and_then(|r| r.first())
        .context("Source loggia mouth")?;
    ensure!(region.len() >= 4, "Source loggia opening");
    let (x0, y0, x1, y1) = (region[0], region[1], region[2], region[3]);
    let l = (bay - mw) / 2. + x0 / 256. * mw;
    let r = (bay - mw) / 2. + x1 / 256. * mw;
    let b = (1. - y1 / 512.) * storey;
    let t = (1. - y0 / 512.) * storey;
    let rear = -0.92;
    let mouth = rect(l, b, r, t);
    let mut s = Shape::default();
    s.fill(
        &rect(0., 0., bay, storey),
        std::slice::from_ref(&mouth),
        0.,
        1.,
        0,
    )?;
    s.ring(&mouth, &mouth, 0., rear, 0.83, 14);
    s.fill(&mouth, &[], rear, 0.69, 14)?;
    let span = r - l;
    let left = l + span * 0.09;
    let right = r - span * 0.09;
    let mullion = l + span * 0.38;
    let head = t - 0.27;
    let foot = b + 0.06;
    let sill = b + 0.79;
    let frame = vec![
        [left, foot],
        [mullion, foot],
        [mullion, sill],
        [right, sill],
        [right, head],
        [left, head],
    ];
    let door = rect(left + 0.055, foot + 0.10, mullion - 0.027, head - 0.055);
    let light = rect(mullion + 0.027, sill + 0.055, right - 0.055, head - 0.055);
    s.ring(&frame, &frame, rear, rear + 0.055, 0.85, 15);
    s.fill(
        &frame,
        &[door.clone(), light.clone()],
        rear + 0.055,
        0.9,
        15,
    )?;
    for pane in [door, light] {
        s.ring(&pane, &pane, rear + 0.055, rear + 0.025, 0.88, 15);
        s.fill(&pane, &[], rear + 0.025, 1., 16)?;
    }
    let guard = storey * (1. - 319. / 512.);
    if layer == 123 {
        let bars = (span / 0.14).ceil() as usize;
        for i in 1..bars {
            let x = l + i as f64 * span / bars as f64;
            solid(
                &mut s,
                &rect(x - 0.014, b + 0.045, x + 0.014, guard),
                -0.055,
                -0.025,
                0.92,
                15,
            )?;
        }
    } else {
        let sheet = rect(l, b + 0.045, r, guard);
        solid(&mut s, &sheet, -0.075, -0.025, 0.94, 5)?;
        let reversed = sheet.into_iter().rev().collect::<Vec<_>>();
        s.fill(&reversed, &[], -0.075, 0.78, 14)?;
    }
    solid(
        &mut s,
        &rect(l, guard - 0.018, r, guard + 0.022),
        -0.075,
        0.012,
        1.,
        15,
    )?;
    if layer == 125 {
        for portion in [1. / 3., 2. / 3.] {
            let x = l + span * portion;
            solid(
                &mut s,
                &rect(x - 0.012, guard, x + 0.012, t),
                -0.07,
                -0.035,
                0.96,
                15,
            )?;
        }
        solid(&mut s, &rect(l, t - 0.035, r, t), -0.07, -0.025, 0.98, 15)?;
    }
    solid(&mut s, &rect(0., 0., bay, b + 0.04), -0.01, 0.075, 0.98, 14)?;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authored_loggia_layers_keep_real_room_and_existing_materials() {
        for layer in [28, 122, 123, 125] {
            let shape = shape(layer, 3.6, 2.8, 3.6f64.min(tables().f_street_width[layer])).unwrap();
            assert!(shape.tris.len() < 8192);
            assert!(shape.tris.iter().all(|t| {
                t.flight.is_none()
                    && t.p
                        .iter()
                        .all(|p| [p.x, p.y, p.z, p.light].into_iter().all(f64::is_finite))
            }));
            for kind in [0, 14, 15, 16] {
                assert!(shape.tris.iter().any(|t| t.kind == kind));
            }
            assert_eq!(
                shape
                    .tris
                    .iter()
                    .flat_map(|t| &t.p)
                    .map(|p| p.z)
                    .fold(f64::INFINITY, f64::min),
                -0.92
            );
            assert!(
                shape
                    .tris
                    .iter()
                    .filter(|t| t.kind == 16)
                    .flat_map(|t| &t.p)
                    .all(|p| p.z == -0.92 + 0.025)
            );
            assert_eq!(
                shape.tris.iter().any(|t| t.kind == 5),
                layer != 123,
                "only Source barred guard is open"
            );
        }
    }
}
