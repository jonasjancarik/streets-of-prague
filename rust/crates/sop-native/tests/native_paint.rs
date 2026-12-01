#[path = "../src/lighting.rs"]
#[allow(dead_code)]
mod lighting;
use sop_app::progress::Progress;
use sop_core::{Camera, clock::PragueTime, play::View};
use sop_render::source_scene::SourceExtent;
#[test]
fn actual_shared_progress_winter_summer_snow_and_unavailable_keep_packet_semantics() {
    let mut p = Progress::new(
        PragueTime {
            day: 1,
            seconds: 43200.,
        },
        335.,
    )
    .unwrap();
    let winter = lighting::paint_input(&p).unwrap();
    assert_eq!(winter.bare(), 1.);
    assert_eq!(winter.cover(), 0.);
    let camera = Camera {
        eye: [0., 15., 0.],
        target: [10., 15., 0.],
        up: [0., 1., 0.],
        fov: 55.,
        near: 0.2,
    };
    let extent = SourceExtent::new(960, 640).unwrap();
    let sky = lighting::sky(&p, View::Eye, 0., camera).unwrap();
    let old = lighting::sky_frame(&sky, camera, extent, 0.3).unwrap();
    let before = old.native_window_frame().unwrap().uniform_bytes().to_vec();
    assert!(old.native_paint_input().is_none());
    let paint = lighting::sky_frame_with_paint(&sky, camera, extent, 0.3, Some(winter)).unwrap();
    let after = paint.native_window_frame().unwrap().uniform_bytes();
    assert_eq!(&before[..28], &after[..28]);
    assert_eq!(f32::from_le_bytes(after[28..32].try_into().unwrap()), 1.);
    assert_eq!(paint.native_paint_input(), Some(winter));
    p.season_day = 190.;
    assert_eq!(lighting::paint_input(&p).unwrap().bare(), 0.);
    p.weather = sop_core::weather::Weather::new(
        Some(sop_core::weather::Kind::Snow),
        p.clock.t,
        sop_core::season::Season::at(190.).unwrap(),
        11,
    )
    .unwrap();
    assert_eq!(lighting::paint_input(&p).unwrap().bare(), 1.);
    p.season_day = f64::NAN;
    assert!(lighting::paint_input(&p).is_err());
    let fallback =
        lighting::sky_frame_with_paint(&sky, camera, extent, 0.3, lighting::paint_input(&p).ok())
            .unwrap();
    assert!(fallback.native_paint_input().is_none());
    assert_eq!(
        fallback.native_window_frame().unwrap().uniform_bytes(),
        before
    );
}
