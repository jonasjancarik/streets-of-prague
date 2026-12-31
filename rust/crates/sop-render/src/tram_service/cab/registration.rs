//! Reprojection of a cross-section of the real key centres. See the three
//! photographs and limitations in docs/tram-15t-references.md.
//! Camera parameters are estimates held fixed for this regression. The
//! geometry and picking planes are the same ones the player actually uses.
use super::{Button, CENTRE, local, plate};

// U5, the right fascia crop (600,287) with size 1257×948 in the
// 1920×1440 file, inspected at 933 px wide. Register the foil against
// 18 other marks, leaving all four door buttons out of the fit.
#[test]
fn door_centres_against_the_surrounding_controls() {
    use Button::*;
    let mut sum = 0.;
    for (key, u, v) in [
        (Open, 242., 334.),
        (Close, 396., 330.),
        (First, 246., 523.),
        (Release, 398., 519.),
    ] {
        let (side, x, y, ..) = key.key();
        assert_eq!(side, 2);
        let (x, y) = (f64::from(x), f64::from(y));
        let z = 1. - 0.00011672727 * x + 0.00024808858 * y;
        let dx = (2.6724236 * x + 0.09801582 * y - 12.19985) / z - u;
        let dy = (0.02029623 * x + 2.8170597 * y - 38.17158) / z - v;
        assert!(dx.hypot(dy) < 7., "{key:?} at {dx}, {dy}");
        sum += dx * dx + dy * dy;
    }
    let rms = (0.25 * sum).sqrt();
    eprintln!("U5 door centres {rms:.2} px RMS");
    assert!(rms < 5.);
}

struct Photo {
    // Translation from camera to centre of dashboard in mm.
    translation: [f64; 3],
    // Yaw, pitch down and camera roll, in radians. Focal length in pixels.
    angles: [f64; 3],
    focal: f64,
}

impl Photo {
    fn error(&self, key: Button, [u, v]: [i32; 2]) -> f64 {
        let (side, x, y, _, _) = key.key();
        let (origin, q) = plate(side);
        let point = origin + q * local(side, x, y, key.depth());
        self.point_error(point, [u, v])
    }

    fn point_error(&self, point: glam::Vec3, [u, v]: [i32; 2]) -> f64 {
        let delta = (point - CENTRE).as_dvec3() * 1000.;
        let [x, y, z] = (delta + glam::DVec3::from(self.translation)).to_array();
        let [(sy, cy), (sp, cp), (sr, cr)] = self.angles.map(f64::sin_cos);
        let along = x * cy + z * sy;
        let right = z * cy - x * sy;
        let up = along * sp + y * cp;
        let scale = self.focal / (along * cp - y * sp);
        let dx = 960. + scale * (right * cr + up * sr) - f64::from(u);
        let dy = 720. + scale * (right * sr - up * cr) - f64::from(v);
        dx.hypot(dy)
    }
}

const WIDE: Photo = Photo {
    translation: [1275.09, -930.38, 102.55],
    angles: [0.0852, 0.5081, 0.0457],
    focal: 1385.23,
};

#[test]
fn split_desk_tracks_both_service_car_photos() {
    use Button::*;
    let near = Photo {
        translation: [1198.06, -804.47, 60.22],
        angles: [0.0574, 0.5936, 0.0472],
        focal: 1476.53,
    };
    let wide = WIDE;
    // Two extreme switches are outside the nearer frame.
    let picks = [
        (Functions, Some([1068, 601]), [1047, 786]),
        (Ten, Some([859, 796]), [867, 959]),
        (CameraRight, Some([1062, 802]), [1044, 962]),
        (BatteryOn, Some([155, 849]), [273, 1027]),
        (Traction, Some([247, 911]), [343, 1083]),
        (SystemOff, Some([188, 942]), [297, 1107]),
        (Distress, Some([279, 822]), [371, 998]),
        (HeatMirrors, Some([394, 847]), [465, 1017]),
        (FootDown, Some([469, 808]), [527, 979]),
        (CabHalf, Some([406, 732]), [475, 913]),
        (Hazard, Some([733, 715]), [758, 888]),
        (CabDoorClose, Some([653, 778]), [686, 946]),
        (ShadeDown, Some([1191, 797]), [1156, 956]),
        (Open, Some([1333, 742]), [1279, 903]),
        (Close, Some([1394, 751]), [1327, 913]),
        (First, Some([1321, 805]), [1268, 963]),
        (Release, Some([1380, 813]), [1315, 973]),
        (Sander, Some([1292, 670]), [1239, 844]),
        (RailTwo, Some([1353, 658]), [1289, 833]),
        (Automatic, Some([1451, 775]), [1375, 934]),
        (PointThrow, Some([1551, 797]), [1460, 950]),
        (Wash, Some([1518, 862]), [1436, 1007]),
        (Emergency, None, [1829, 1174]),
        (Rescue, None, [126, 1189]),
    ];
    let mut sum = 0.;
    let mut count = 0;
    for (key, a, b) in picks {
        for (photo, point) in [(&near, a), (&wide, Some(b))] {
            let Some(point) = point else { continue };
            let error = photo.error(key, point);
            assert!(error < 40., "{key:?} at {point:?}: {error:.1} px");
            sum += error * error;
            count += 1;
        }
    }
    let rms = (sum / f64::from(count)).sqrt();
    eprintln!("{count} key centres, {rms:.2} px RMS");
    assert!(rms < 17.5, "{rms:.2} px RMS");

    // Repeat the near view with the actual inspection detent. This point
    // must also fit behind the headrest, inside the cab, with a level roll.
    // Use a 2/3 scale reproduction of U7 at 1280 × 960.
    use super::{Panel, lever, view};
    let mut camera = sop_core::Camera {
        eye: [0.; 3],
        target: [0.; 3],
        up: [0.; 3],
        fov: 55.,
        near: 0.02,
    };
    view::apply(
        &mut camera,
        glam::DMat4::from_translation(view::SEATED),
        view::REAR,
        0.,
        0.,
    );
    let (p, v) = camera.matrices(4. / 3.);
    let panel = Panel {
        switches: Default::default(),
        clip: p * v,
        lever: p * v * lever(-1., 0.),
        size: [1280., 960.],
        footrest: 2,
        dispatch: false,
        calling: false,
        insets: false,
    };
    let mut sq = 0.;
    let mut hits = 0;
    for (key, pos, _) in picks {
        if let Some([a, b]) = pos {
            let [x, y] = panel
                .centre(key)
                .unwrap_or_else(|| panic!("missing {key:?}"));
            let error = (x - f64::from(a) / 1.5).hypot(y - f64::from(b) / 1.5);
            assert!(error < 26., "{key:?} at {x:.1}, {y:.1}: {error:.1} px");
            assert_eq!(panel.hit(x, y), Some(key));
            sq += error * error;
            hits += 1;
        }
    }
    let rms = (sq / f64::from(hits)).sqrt();
    eprintln!("{hits} key centres over the seat at 1280 × 960, {rms:.2} px RMS");
    assert_eq!(hits, 22);
    // U7 shows the dark rim at the left return. The inner switch
    // itself is hidden behind the tube. Its near lip gets its own hit.
    let [x, y] = panel.centre(RailRelease).unwrap();
    assert!((x - 825.).hypot(y - 583.) < 12.);
    let [u, v] = panel.centre(RailAnnounce).unwrap();
    assert!(u > x + 24.);
    for (key, a, b) in [(RailRelease, x, y), (RailAnnounce, u, v)] {
        let pressed = Panel {
            switches: super::Switches {
                pressed: key as u32 + 1,
                pressure: 1.,
                ..Default::default()
            },
            ..panel
        };
        assert_eq!(pressed.hit(a, b), Some(key));
        let shift = pressed.plane(key).w_axis - panel.plane(key).w_axis;
        let delta = panel.clip.inverse() * shift;
        assert!((delta.length() - 0.003).abs() < 1e-6);
    }
    assert!(rms < 12., "{rms:.2} px RMS");
}

#[test]
fn forward_view_clears_the_moulding_at_the_measured_heights() {
    // Intersection of the actual red profile with the driver's vertical
    // plane. Use triangle edges, including the long faces between mitres.
    // Front-section dimensions and seat are from the game's 15T bank.
    use super::{UNIQUE, VERTICES, fill, view};
    let mut buffer = vec![bytemuck::Zeroable::zeroed(); VERTICES];
    let (start, count) = fill(&mut buffer)[0];
    let (points, tail) = buffer.split_at(UNIQUE);
    let indices: &[u16] = bytemuck::cast_slice(tail);
    let o = view::datum([3.835, 1.21, -0.34]);
    let eye = o + view::SEATED;
    let mut gradient = f64::INFINITY;
    for t in indices[start as usize..(start + count) as usize].chunks_exact(3) {
        let v = |n: usize| &points[usize::from(t[n])];
        if v(0).glow != 6. {
            continue;
        }
        let p = |n: usize| o + glam::Vec3::from(v(n).position).as_dvec3();
        for j in 0..3 {
            let (a, b) = (p(j), p((j + 1) % 3));
            if (a.z > eye.z) == (b.z > eye.z) {
                continue;
            }
            let edge = a.lerp(b, (eye.z - a.z) / (b.z - a.z)) - eye;
            if edge.x > 0. {
                gradient = gradient.min(-edge.y / edge.x);
            }
        }
    }
    // Hájková (2015), table 10 and figure 43. Metres above rail level.
    for (d, expected) in [(0.05, 1.60), (0.77, 1.40), (1., 1.33), (2., 1.05)] {
        let boundary = eye.y - gradient * (10.75 / 2. + d - eye.x);
        eprintln!("cab sight line {d} m ahead, {boundary:.3} m above rail");
        assert!((boundary - expected).abs() < 0.015, "{d} m: {boundary}");
    }
}

// Direct picks on U7 and 9326. There is more parallax and uncertainty
// below the APEX than on the main desk, especially at the bottom of K.
#[test]
fn lower_rack_matches_both_pictures_and_the_pickable_fascia() {
    use super::{DMat4, Panel, lever, view};
    use Button::*;
    let keys = [
        (ClimatePower, [1102., 763.], [699., 438.]),
        (ClimateMode, [1117., 775.], [705., 445.]),
        (ClimateFresh, [1160., 804.], [721., 467.]),
        (ClimateUp, [1193., 829.], [736., 495.]),
        (SalonLamps, [1120., 827.], [701., 492.]),
        (SalonAuto, [1161., 861.], [717., 521.]),
        (CollectorUp, [1108., 863.], [692., 523.]),
        (CollectorDown, [1132., 883.], [703., 544.]),
        (OisReset, [1147., 938.], [707., 586.]),
    ];
    for (rear, size, stop) in [
        (true, [1280., 960.], view::REAR),
        (false, [1024., 682.], view::SIDE),
    ] {
        let mut camera = sop_core::Camera {
            eye: [0.; 3],
            target: [0.; 3],
            up: [0.; 3],
            fov: 55.,
            near: 0.02,
        };
        view::apply(
            &mut camera,
            DMat4::from_translation(view::SEATED),
            stop,
            0.,
            0.,
        );
        let (p, v) = camera.matrices((size[0] / size[1]) as f32);
        let panel = Panel {
            switches: Default::default(),
            clip: p * v,
            lever: p * v * lever(-1., 0.),
            size,
            footrest: 2,
            dispatch: false,
            calling: false,
            insets: false,
        };
        let mut err = 0.;
        let mut count = 0;
        for (key, u, k) in keys {
            let [a, b] = if rear { u } else { k };
            let [x, y] = panel
                .centre(key)
                .unwrap_or_else(|| panic!("missing {key:?}"));
            err += (x - a).powi(2) + (y - b).powi(2);
            if panel.hit(x, y) == Some(key) {
                count += 1;
            }
        }
        let rms = (err / keys.len() as f64).sqrt();
        eprintln!("9 rack keys at {size:?}, {rms:.2} px RMS, {count} picked");
        assert!(rms < if rear { 25. } else { 43. });
        assert_eq!(count, keys.len());
    }
}

// Hand picks in Jan Vašíček's 1024 × 682 view from the door of car 9326.
// Use the actual third wheel stop and the pointer transform. A mismatch
// between the photography and in-game view cannot pass via a second camera.
#[test]
fn door_view_of_9326_projects_the_real_controls() {
    use super::{DMat4, Panel, lever, view};
    use Button::*;
    let picks = [
        (BatteryOn, [64, 136]),
        (BatteryOff, [67, 150]),
        (Standby, [85, 171]),
        (HeatFoot, [203, 155]),
        (CabHalf, [199, 113]),
        (HeatGlass, [159, 162]),
        (HeatMirrors, [176, 158]),
        (CabDoorClose, [314, 161]),
        (Hazard, [337, 129]),
        (Dipped, [347, 157]),
        (Day, [392, 80]),
        (Functions, [486, 100]),
        (Ten, [374, 187]),
        (CameraRight, [466, 205]),
        (Reset, [490, 122]),
        (Trip, [475, 180]),
        (ShadeDown, [528, 214]),
        (RailTwo, [617, 146]),
        (Open, [601, 191]),
        (Close, [626, 200]),
        (First, [588, 227]),
        (Release, [613, 237]),
        (Automatic, [651, 217]),
        (PointThrow, [695, 236]),
        (Wash, [672, 270]),
        (Emergency, [823, 380]),
    ];
    let mut camera = sop_core::Camera {
        eye: [0.; 3],
        target: [0.; 3],
        up: [0.; 3],
        fov: 55.,
        near: 0.02,
    };
    view::apply(
        &mut camera,
        DMat4::from_translation(view::SEATED),
        view::SIDE,
        0.,
        0.,
    );
    let (p, v) = camera.matrices(1024. / 682.);
    let panel = Panel {
        switches: Default::default(),
        clip: p * v,
        lever: p * v * lever(-1., 0.),
        size: [1024., 682.],
        footrest: 2,
        dispatch: false,
        calling: false,
        insets: false,
    };
    let mut sum = 0.;
    for (key, [a, b]) in picks {
        let [x, y] = panel
            .centre(key)
            .unwrap_or_else(|| panic!("missing {key:?}"));
        let error = (x - f64::from(a)).hypot(y - f64::from(b));
        assert!(error < 20., "{key:?} at {x:.1}, {y:.1}: {error:.1} px");
        assert_eq!(panel.hit(x, y), Some(key));
        sum += error * error;
    }
    let rms = (sum / picks.len() as f64).sqrt();
    eprintln!("{} key centres on 9326, {rms:.2} px RMS", picks.len());
    assert!(rms < 11., "{rms:.2} px RMS");
    check_apex(panel);
}

fn check_apex(mut panel: super::Panel) {
    use Button::*;
    // Real picture corners clockwise from the top left. U12 coordinates
    // are at 1280 × 960, K at the native 1024 × 682. Read the actual quad.
    let u12 = [[1074, 636], [1167, 687], [1133, 752], [1043, 699]];
    let k = [[772., 241.], [822., 291.], [772., 356.], [728., 302.]];
    let mut mesh = vec![bytemuck::Zeroable::zeroed(); super::VERTICES];
    super::fill(&mut mesh);
    let mut count = 0;
    let (mut front, mut side) = (0., 0.);
    for v in mesh[..super::UNIQUE].iter().filter(|v| v.glow == 2.) {
        let i = match v.uv {
            [0., 0.] => 0,
            [1., 0.] => 1,
            [1., 1.] => 2,
            [0., 1.] => 3,
            _ => panic!("APEX uv"),
        };
        let p = glam::Vec3::from(v.position);
        let err = WIDE.point_error(p, u12[i].map(|n| (3 * n + 1) / 2)) / 1.5;
        let q = panel.clip * p.as_dvec3().extend(1.);
        let dx = (1. + q.x / q.w) * 512. - k[i][0];
        let dy = (1. - q.y / q.w) * 341. - k[i][1];
        front += err * err;
        side += dx * dx + dy * dy;
        count += 1;
    }
    assert_eq!(count, 4);
    let (front, side) = ((front / 4.).sqrt(), (side / 4.).sqrt());
    eprintln!("APEX corners U12 {front:.2} px, K {side:.2} px RMS");
    assert!(front < 10. && side < 16.);
    for key in [
        ApexDispatch,
        ApexMenu,
        ApexAnnounce,
        ApexStop,
        ApexDestination,
        ApexTraffic,
        ApexVehicle,
        ApexOperations,
    ] {
        panel.dispatch = matches!(key, ApexTraffic | ApexVehicle | ApexOperations);
        let (facet, x, y, w, h) = key.key();
        assert_eq!(facet, 3);
        assert!(
            2 * (x - 145).abs() + w <= 156 && 2 * (y - 125).abs() + h <= 118,
            "outside glass: {key:?}"
        );
        let [x, y] = panel.centre(key).unwrap();
        assert_eq!(panel.hit(x, y), Some(key));
    }
}

#[test]
fn parked_controller_matches_both_photos_and_both_ends_remain_live() {
    use super::{BELL, DMat4, FLASH_Z, Panel, lever, view};
    for (zoom, size, wanted) in [
        (view::REAR, [1280., 960.], [[276., 644.], [371., 647.]]),
        (view::SIDE, [1024., 682.], [[130., 197.], [179., 210.]]),
    ] {
        let mut camera = sop_core::Camera {
            eye: [0.; 3],
            target: [0.; 3],
            up: [0.; 3],
            fov: 55.,
            near: 0.02,
        };
        view::apply(
            &mut camera,
            DMat4::from_translation(view::SEATED),
            zoom,
            0.,
            0.,
        );
        let (p, v) = camera.matrices(size[0] as f32 / size[1] as f32);
        let panel = Panel {
            switches: Default::default(),
            clip: p * v,
            lever: p * v * lever(-1., 0.),
            size,
            footrest: 2,
            dispatch: false,
            calling: false,
            insets: false,
        };
        let mut previous = None;
        let mut sum = 0.;
        for (z, [u, v]) in [FLASH_Z, BELL.z].into_iter().zip(wanted) {
            let at = panel
                .lever
                .project_point3(glam::dvec3(0., BELL.y.into(), z.into()));
            let x = (1. + at.x) * size[0] * 0.5;
            let y = (1. - at.y) * size[1] * 0.5;
            let error = (x - u).hypot(y - v);
            assert!(
                error < 19.,
                "parked controller at {x:.1}, {y:.1}: {error:.1} px"
            );
            sum += error * error;
        }
        let rms = (sum * 0.5).sqrt();
        eprintln!("parked grip at {} x {}, {rms:.2} px RMS", size[0], size[1]);
        for key in [Button::Flash, Button::Grip, Button::Bell] {
            let [x, y] = panel.centre(key).unwrap();
            assert_eq!(panel.hit(x, y), Some(key));
            if let Some(a) = previous {
                assert!(x > a + 10.);
            }
            previous = Some(x);
        }
    }
}

// The stock plinth reaches 0.70 m above rail. On the lower stops it
// used to cut through the adjustable footboard and cover the pedal cups.
#[test]
fn all_footboard_stops_clear_the_cab_floor() {
    use super::{DECK, HEEL, LIFT_STEP, PEDAL_TOP, PLATE_HALF, TOE, TREAD, pedal, tread, view};
    let base = view::datum([3.835, 1.21, -0.34]).y as f32;
    assert!(base + DECK > 0.70);
    for notch in 0..=4 {
        let travel = (notch as f32 - 2.) * LIFT_STEP;
        let board = TREAD + travel;
        assert!(board - 2. * PLATE_HALF > DECK + 0.06);
        // Keep the high toe below the rubber upper stops and the far
        // lower edge clear of the return on the fixed stainless sheet.
        assert!(tread(TOE).y + travel < -0.719);
        for right in [true, false] {
            let (at, q) = pedal(right);
            assert!(at.x > HEEL + 0.027 && at.x < TOE - 0.027 && at.z.abs() < 0.318 - 0.027);
            let normal = q * glam::Vec3::Y;
            assert!(TOE - normal.x * PLATE_HALF * 2. < 0.985);
            let above = |p: glam::Vec3| (p - tread(HEEL)).dot(normal);
            assert!(above(at).abs() < 1e-6);
            assert!(above(at + normal * (PEDAL_TOP - 0.008)) > 0.014);
        }
    }
}

#[test]
fn both_plungers_align_with_the_pictures_and_follow_every_lift_stop() {
    use super::{DMat4, Panel, lever, view};
    // The positions of the adjustable footboards in the photos are
    // unknown. Compare the upper and lower stops as plausible settings.
    let mut total = 0.;
    for (zoom, size, notch, targets, limit) in [
        (
            view::REAR,
            [1280., 960.],
            4,
            [[577., 745.], [748., 749.]],
            14.,
        ),
        (
            view::SIDE,
            [1024., 682.],
            0,
            [[413., 388.], [531., 426.]],
            31.,
        ),
    ] {
        let mut camera = sop_core::Camera {
            eye: [0.; 3],
            target: [0.; 3],
            up: [0.; 3],
            fov: 55.,
            near: 0.02,
        };
        view::apply(
            &mut camera,
            DMat4::from_translation(view::SEATED),
            zoom,
            0.,
            0.,
        );
        let (p, v) = camera.matrices((size[0] / size[1]) as f32);
        let mut last = [f64::INFINITY; 2];
        for footrest in 0..=4 {
            let panel = Panel {
                switches: Default::default(),
                clip: p * v,
                lever: p * v * lever(-1., 0.),
                size,
                footrest,
                dispatch: false,
                calling: false,
                insets: false,
            };
            for (i, key) in [Button::SandPedal, Button::BellPedal]
                .into_iter()
                .enumerate()
            {
                let [x, y] = panel.centre(key).unwrap();
                assert_eq!(panel.hit(x, y), Some(key));
                assert!(last[i] > y + 9., "{footrest} {key:?} {y}");
                last[i] = y;
                if footrest == notch {
                    let [u, w] = targets[i];
                    let error = (x - u).hypot(y - w);
                    eprintln!("pedal {key:?} in {size:?} at {x:.1}, {y:.1}, gap {error:.1}");
                    assert!(error < limit, "{key:?} at {x:.1},{y:.1}");
                    total += error * error;
                }
            }
        }
    }
    assert!((total / 4.).sqrt() < 19.);
}
