//! Presentation only. The original shelter parts still define the roof,
//! lightbox, post keepers and breakable pane.
use super::{Part, Shape, source::rgb};

pub(super) fn dress(shape: Shape, mut parts: Vec<Part>) -> Vec<Part> {
    let seat = parts[2];
    if seat.a < 0.95 {
        return parts;
    }

    let roof = parts[0];
    let back = shape.back;
    let steel = 0x343b3e;
    let foot = 0x52595a;
    // Replace the single bench box inside its original plan. Nothing
    // projects into the boarding path or through the back pane.
    parts.remove(2);
    parts.reserve_exact(19);
    let mut add = |parent: Part, [u, v, lift]: [f64; 3], [a, b, h]: [f64; 3], colour| {
        let v = v * back;
        let tint = rgb(colour);
        parts.push(Part {
            x: parent.x + parent.c * u - parent.s * v,
            y: parent.y + parent.s * u + parent.c * v,
            a,
            b,
            h,
            lift,
            side: tint,
            rgb: tint,
            ..parent
        });
    };
    let width = seat.a;
    for (i, colour) in [0xa0744d, 0x94613a, 0xb07b50, 0x996c49, 0x8c5c37]
        .into_iter()
        .enumerate()
    {
        add(
            seat,
            [0., i as f64 * 0.075 - 0.161, 0.41],
            [width, 0.066, 0.04],
            colour,
        );
    }
    for sign in [-1., 1.] {
        let x = sign * (width * 0.5 - 0.165);
        add(seat, [x, 0., -0.035], [0.17, 0.32, 0.07], foot);
        add(seat, [x, 0., 0.035], [0.085, 0.115, 0.325], steel);
        add(seat, [x, 0., 0.36], [0.06, 0.37, 0.05], steel);
        add(seat, [x, 0.185, 0.37], [0.05, 0.03, 0.50], steel);
    }
    for (lift, colour) in [(0.605, 0x99603c), (0.735, 0xa7774c)] {
        add(seat, [0., 0.151, lift], [width, 0.038, 0.105], colour);
    }
    add(seat, [0., 0., 0.287], [width - 0.30, 0.055, 0.055], steel);

    // Recessed strip under the overhang and a thin folded front fascia.
    // The survey roof remains the uppermost weather and shadow surface.
    let front = -roof.b * 0.5;
    add(
        roof,
        [0., front + 0.29, 2.566],
        [roof.a - 0.28, 0.15, 0.034],
        steel,
    );
    add(
        roof,
        [0., front + 0.29, 2.555],
        [roof.a - 0.42, 0.096, 0.011],
        0xdcdad0,
    );
    add(
        roof,
        [0., front + 0.016, 2.55],
        [roof.a, 0.032, 0.05],
        0x9e3434,
    );
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stop_shelters::vertex_count;

    #[test]
    fn both_platform_sides_keep_the_survey_envelope() {
        for (length, depth) in [(2.5, 0.8), (8.132, 2.143), (16., 2.8), (32., 5.6)] {
            for back in [-1., 1.] {
                let shape = Shape {
                    x: -4379.799,
                    y: 1316.203,
                    c: 1.2_f64.cos(),
                    s: 1.2_f64.sin(),
                    back,
                    length,
                    depth,
                };
                let original = shape.parts();
                let roof = original[0];
                let seat = original[2];
                let parts = dress(shape, original.clone());
                assert_eq!(parts.len(), original.len() + 18);
                assert!(vertex_count(&parts) <= 36 * parts.len());
                for (p, old) in parts.iter().zip(
                    original
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| *i != 2)
                        .map(|(_, p)| p),
                ) {
                    assert_eq!(
                        [p.x, p.y, p.a, p.b, p.h, p.lift],
                        [old.x, old.y, old.a, old.b, old.h, old.lift]
                    );
                }
                for p in &parts[original.len() - 1..] {
                    let owner = if p.lift < 1. { seat } else { roof };
                    let (dx, dy) = (p.x - owner.x, p.y - owner.y);
                    let u = dx * p.c + dy * p.s;
                    let v = -dx * p.s + dy * p.c;
                    assert!(u.abs() + p.a / 2. <= owner.a / 2. + 1e-8);
                    assert!(v.abs() + p.b / 2. <= owner.b / 2. + 1e-8);
                    assert!(p.h > 0. && p.a > 0. && p.b > 0.);
                    assert!(p.lift + p.h <= roof.lift + 1e-8);
                }
            }
        }
    }
}
