//! Source postermap.ts and startmap.ts, ordered from minor casings to the pin.
pub const LAYERS: usize = 8;
pub const LIMITS: usize = 6;
pub const MARKS: usize = 7;

pub fn zoom(css_per_metre: f64, latitude: f64) -> f32 {
    // MapLibre uses 512 CSS pixels across the world at z0.
    (css_per_metre * 40_075_016.685_578_49 * latitude.to_radians().cos() / 512.).log2() as f32
}

pub fn styles(z: f32) -> [(f32, [f32; 4]); LAYERS] {
    let grow = |from: f32, a: f32, to: f32, b: f32| {
        let scale = |t| 1.5_f32.powf(t - from) - 1.;
        a + (b - a) * (scale(z.clamp(from, to)) / scale(to))
    };
    let rgb = |r: f32, g: f32, b: f32, a| [r / 255., g / 255., b / 255., a];
    let ink = |a| rgb(20., 13., 12., a);
    let red = rgb(200., 36., 29., 1.);
    let fade = ((z - 12.) / 1.5).clamp(0., 1.);
    [
        (grow(12., 1., 18., 18.), rgb(191., 174., 146., fade)),
        (grow(12., 0.5, 18., 15.), rgb(250., 246., 238., fade)),
        (grow(10., 2.2, 18., 27.), ink(0.6)),
        (grow(10., 1.2, 18., 23.), rgb(255., 250., 240., 1.)),
        (grow(9., 1.6, 18., 30.), ink(1.)),
        (grow(9., 1., 18., 26.), red),
        (grow(9., 2., 16., 5.), red),
        (0., ink(1.)),
    ]
}

#[test]
fn css_zoom_and_source_stops() {
    assert!((zoom(1., 50.) - zoom(0.5, 50.) - 1.).abs() < 0.00001);
    assert_eq!(styles(10.)[0].1[3], 0.);
    assert_eq!(styles(12.75)[1].1[3], 0.5);
    assert_eq!(styles(13.5)[0].1[3], 1.);
    assert_eq!(styles(16.)[LIMITS].0, 5.);
    assert_eq!(
        styles(19.).map(|s| s.0),
        [18., 15., 27., 23., 30., 26., 5., 0.]
    );
    assert!((styles(15.)[0].0 - (1. + 17. / (1. + 1.5_f32.powi(3)))).abs() < 0.00001);
}
