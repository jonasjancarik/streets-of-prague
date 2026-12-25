use crate::{street_lamps::Pool, tram_wires::Beams};

/// Keep four nearest headlights with a fifth distance as a soft cutoff.
/// The vehicle list includes short red tails and radial beacons. Neither
/// should light the wires above the road.
pub(super) fn nearest(eye: [f64; 3], dark: f32, cars: &[Pool], trams: &[Pool]) -> Beams {
    let [x, y, z] = eye.map(|v| v as f32);
    let mut ranked = [(64. * 64., None); 5];
    // Only the highest shadow preset carries the exact height of the lens.
    // On other presets use each vehicle family's ordinary lamp elevation.
    for (p, fallback) in cars
        .iter()
        .map(|p| (p, 0.75))
        .chain(trams.iter().map(|p| (p, 0.9)))
    {
        if !matches!(p.at[3], 1. | 3.) || p.shape[2] < 8. {
            continue;
        }
        let d2 = (p.at[0] - x).powi(2) + (p.at[1] - z).powi(2);
        if d2 >= ranked[4].0 {
            continue;
        }
        let i = ranked.partition_point(|(d, _)| *d <= d2);
        ranked.copy_within(i..4, i + 1);
        ranked[i] = (d2, Some((p, fallback)));
    }
    let limit = ranked[4].0.sqrt();
    std::array::from_fn(|i| {
        let (d2, Some((p, fallback))) = ranked[i] else {
            return [0.; 12];
        };
        let weight = dark * ((limit - d2.sqrt()) * 0.25).clamp(0., 1.);
        let [dx, dz, length, width] = p.shape;
        let [r, g, b, height] = p.colour;
        let height = if height > 0. { height } else { fallback };
        [
            p.at[0] - x,
            p.at[2] + height - y,
            p.at[1] - z,
            weight,
            dx,
            dz,
            length,
            width,
            r,
            g,
            b,
            0.,
        ]
    })
}

#[test]
fn wire_glints_only_take_live_beams_and_fade_before_replacement() {
    let beam = |x, kind, length| Pool {
        at: [x, 5., 200., kind],
        shape: [1., 0., length, 4.],
        colour: [2., 1.8, 1.4, 0.75],
    };
    let eye = [2., 201.75, 5.];
    let lights = [
        beam(3., 1., 3.5),
        beam(2., 2., 24.),
        beam(22., 1., 24.),
        beam(21., 3., 24.),
        beam(7., 1., 22.),
        beam(9., 1., 16.),
        beam(5., 1., 24.),
    ];
    assert_eq!(nearest(eye, 1., &lights[..2], &[]), [[0.; 12]; 4]);
    let picked = nearest(eye, 0.8, &lights, &[]);
    assert_eq!(picked.map(|b| b[0]), [3., 5., 7., 19.]);
    assert_eq!(picked[0][1], -1.);
    assert_eq!(picked[0][3], 0.8);
    assert_eq!(picked[3][3], 0.2);
    let mut tram = beam(4., 1., 28.);
    tram.colour[3] = 0.;
    let with_tram = nearest(eye, 1., &lights, &[tram, beam(2., 0., 6.)]);
    assert_eq!(with_tram.map(|b| b[0]), [2., 3., 5., 7.]);
    assert!((with_tram[0][1] + 0.85).abs() < 0.0001);
    assert_eq!(with_tram[0][6], 28.);
}
