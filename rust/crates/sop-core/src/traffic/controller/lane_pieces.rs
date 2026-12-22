// src/lanePieces.ts, applied only to the standing-obstacle scratch lane.
// Bound the quadratic join checks independently of the 65,536-piece input cap.
pub(super) fn merge(lane: &mut [[f64; 5]]) -> usize {
    if !(3..=64).contains(&lane.len()) {
        return lane.len();
    }
    let mut start = 0;
    let mut out = 0;
    for i in 1..=lane.len() {
        let [ax, ay, _, _, at] = lane[start];
        if i < lane.len() {
            let dx = lane[i][2] - ax;
            let dy = lane[i][3] - ay;
            let len = (dx * dx + dy * dy).sqrt();
            if len > 1e-6
                && (start..i).all(|j| {
                    let x = lane[j][2] - ax;
                    let y = lane[j][3] - ay;
                    let u = x * dx + y * dy;
                    u > 0.
                        && u < len * len
                        && (x * dy - y * dx).abs() <= 0.03 * len
                        && (lane[j + 1][0] - lane[j][2]).abs() + (lane[j + 1][1] - lane[j][3]).abs()
                            < 1e-3
                })
            {
                continue;
            }
        }
        lane[out] = [ax, ay, lane[i - 1][2], lane[i - 1][3], at];
        start = i;
        out += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn joins_and_station_offsets() {
        let mut line = [[0.; 5]; 10];
        for (i, p) in line.iter_mut().enumerate() {
            let x = i as f64 * 4.;
            let y = (i % 2) as f64 * 0.01;
            *p = [x, y, x + 4., 0.01 - y, x - 5.];
        }
        let mut turn = line;
        assert_eq!(merge(&mut line), 1);
        assert_eq!(line[0], [0., 0., 40., 0., -5.]);
        for (i, p) in turn[5..].iter_mut().enumerate() {
            let y = i as f64 * 4. + 0.01;
            *p = [20., y, 20., y + 4., p[4]];
        }
        assert_eq!(merge(&mut turn), 2);
        assert_eq!(turn[1][4], 15.);
        let mut gap = [
            [0., 0., 4., 0., 0.],
            [4., 0.5, 8., 0.5, 4.],
            [8., 0.5, 12., 0.5, 8.],
        ];
        assert_eq!(merge(&mut gap), 2);
        assert_eq!(gap[1], [4., 0.5, 12., 0.5, 4.]);
        assert_eq!(merge(&mut [[0.; 5]; 65]), 65);
    }

    #[test]
    fn curve_within_three_centimetres() {
        let point = |i: usize| {
            let a = i as f64 * 4. / 600.;
            (600. * a.sin(), 600. - 600. * a.cos())
        };
        let mut curve = [[0.; 5]; 15];
        for (i, p) in curve.iter_mut().enumerate() {
            let (x, y) = point(i);
            let (u, v) = point(i + 1);
            *p = [x, y, u, v, i as f64 * 4.];
        }
        let original = curve;
        let n = merge(&mut curve);
        assert!((2..15).contains(&n));
        for [_, _, x, y, _] in original {
            assert!(curve[..n].iter().any(|&[a, b, c, d, _]| {
                let (u, v) = (c - a, d - b);
                let t = (((x - a) * u + (y - b) * v) / (u * u + v * v)).clamp(0., 1.);
                (x - a - t * u).hypot(y - b - t * v) <= 0.03 + 1e-9
            }));
        }
    }
}
