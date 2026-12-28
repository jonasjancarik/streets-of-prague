//! Reprojection of a cross-section of the real key centres. See the two
//! 1920 × 1440 images and limitations in docs/tram-15t-references.md.
//! Camera parameters are estimates held fixed for this regression. The
//! geometry and picking planes are the same ones the player actually uses.
use super::{Button, CENTRE, local, plate};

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

#[test]
fn split_desk_tracks_both_service_car_photos() {
    use Button::*;
    let near = Photo {
        translation: [1198.06, -804.47, 60.22],
        angles: [0.0574, 0.5936, 0.0472],
        focal: 1476.53,
    };
    let wide = Photo {
        translation: [1275.09, -930.38, 102.55],
        angles: [0.0852, 0.5081, 0.0457],
        focal: 1385.23,
    };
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
}
