//! A view shift exposes a strip of image tiles and may need adjacent parking
//! ground. Prefer that strip when shedding completed startup work. This code
//! only orders existing entries. It never requests a tile or pins a World.

pub(super) fn project([x, y]: [f64; 2], [vx, vy]: [f64; 2], tile: f64) -> Option<[f64; 2]> {
    let speed = vx.hypot(vy);
    if !speed.is_finite()
        || speed < 6.
        || !x.is_finite()
        || !y.is_finite()
        || !tile.is_finite()
        || tile <= 0.
    {
        return None;
    }
    let time = (tile / speed).min(12.);
    Some([x + vx * time, y + vy * time])
}

// Stable in-place insertion keeps the shared-neighbour ordering for ties
// and doesn't allocate a second list of charged tiles. MAX is a small fixed bound.
pub(super) fn prefer<T>(
    rows: &mut [T],
    current: [i32; 2],
    predicted: [i32; 2],
    key: impl Fn(&T) -> Option<[i32; 2]>,
) {
    if current == predicted {
        return;
    }
    let distance =
        |p: [i32; 2], center: [i32; 2]| p[0].abs_diff(center[0]).max(p[1].abs_diff(center[1]));
    let priority = |row: &T| {
        let Some(p) = key(row) else { return 3 };
        let now = distance(p, current);
        let future = distance(p, predicted);
        if future <= 2 && now > 2 {
            0
        } else if future <= 3
            && (future < now
                || (0..2).any(|axis| {
                    p[axis].abs_diff(current[axis]) > 2 && p[axis].abs_diff(predicted[axis]) <= 2
                }))
        {
            1
        } else {
            2
        }
    };
    for i in 1..rows.len() {
        let score = priority(&rows[i]);
        let mut j = i;
        while j > 0 && priority(&rows[j - 1]) > score {
            rows.swap(j, j - 1);
            j -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_prediction_when_stopped_or_invalid() {
        for v in [[0., 0.], [5.9, 0.], [f64::NAN, 0.], [0., f64::INFINITY]] {
            assert!(project([1., 2.], v, 250.).is_none());
        }
        assert_eq!(project([0., 0.], [0., -10.], 250.), Some([0., -120.]));
        assert_eq!(project([0., 0.], [100., 0.], 250.), Some([250., 0.]));
    }

    #[test]
    fn front_strip_then_parking_then_shared_order() {
        let mut rows = [
            Some([67, 57]),
            None,
            Some([64, 51]),
            Some([67, 51]),
            Some([69, 51]),
            Some([66, 50]),
            Some([65, 51]),
        ];
        prefer(&mut rows, [67, 54], [67, 53], |r| *r);
        assert_eq!(
            rows,
            [
                Some([67, 51]),
                Some([69, 51]),
                Some([65, 51]),
                Some([64, 51]),
                Some([66, 50]),
                Some([67, 57]),
                None
            ]
        );
        prefer(&mut rows, [67, 54], [67, 55], |r| *r);
        assert_eq!(rows[0], Some([67, 57]));
    }

    #[test]
    fn no_shift_keeps_exact_order_and_corners_are_safe() {
        let mut rows = [None, Some([i32::MIN, 0]), Some([i32::MAX, 0])];
        let before = rows;
        prefer(&mut rows, [1, 0], [1, 0], |r| *r);
        assert_eq!(rows, before);
        prefer(&mut rows, [i32::MAX - 3, 0], [i32::MAX - 2, 0], |r| *r);
        assert_eq!(rows, [Some([i32::MAX, 0]), Some([i32::MIN, 0]), None]);
    }
}
