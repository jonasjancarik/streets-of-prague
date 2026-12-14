//! Parked admission and handback share the same frozen tram geometry.
use sop_core::trams::SECTION;
pub(super) const HALF_WIDTH: f64 = crate::native_motion::trams::BODY_RADIUS;
pub(super) const ROOF_LIMIT: f64 = 5.;
const HALF_LENGTH: f64 = SECTION / 2.;
const _: () = assert!(super::ALONG[6] + HALF_WIDTH <= HALF_LENGTH);
const _: () = assert!(
    HALF_LENGTH * HALF_LENGTH + ROOF_LIMIT * ROOF_LIMIT + HALF_WIDTH * HALF_WIDTH
        < super::PARKING_REACH * super::PARKING_REACH
);

/// Both the seven Source disks and the pitched Rapier box fit this rectangle.
/// The matrix is yaw * pitch, so even the highest roof corner stays inside
/// the lateral band. Pitch can project roof height along the section. The
/// isotropic margin covers the entire car and both sweeps (a curved tram's
/// velocity follows its middle section). Keep the existing grade union.
#[inline]
pub(super) fn reachable(dx: f64, dy: f64, yaw: f64, margin: f64) -> bool {
    if !margin.is_finite() || !dx.is_finite() || !dy.is_finite() || !yaw.is_finite() {
        return true;
    }
    if dx.abs() > super::PARKING_REACH + margin || dy.abs() > super::PARKING_REACH + margin {
        return false;
    }
    let (sin, cos) = yaw.sin_cos();
    let side = (dy * cos - dx * sin).abs() - HALF_WIDTH;
    if side > margin {
        return false;
    }
    let along = (dx * cos + dy * sin).abs() - HALF_LENGTH.hypot(ROOF_LIMIT);
    along.max(0.).powi(2) + side.max(0.).powi(2) <= margin * margin
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_source_disk_and_pitched_box_corner_survive_swept_admission() {
        for yaw in [-3.1_f64, -1.57, 0., 0.39, 2.6] {
            let (s, c) = yaw.sin_cos();
            for speed in [-18.0_f64, 0., 12.] {
                let car = 2.85;
                let travel = speed / 60.;
                let margin = car + 2.5 * travel.abs() + 0.05;
                let check = |x: f64, y: f64| {
                    for theta in 0..24 {
                        let (u, v) = (theta as f64 * std::f64::consts::TAU / 24.).sin_cos();
                        // Different heading for a curved tram, including reverse.
                        assert!(reachable(
                            c * x - s * y + u * car + travel,
                            s * x + c * y + v * car,
                            yaw,
                            margin
                        ));
                    }
                };
                for d in super::super::ALONG {
                    for a in 0..36 {
                        let (t, r) = (a as f64 * std::f64::consts::TAU / 36.).sin_cos();
                        check(d + r * HALF_WIDTH, t * HALF_WIDTH);
                    }
                }
                for pitch in [-1.4_f64, -0.78, -0.07, 0., 0.1, 0.77, 1.4] {
                    let rotation = glam::DMat4::from_rotation_z(pitch);
                    for x in [-HALF_LENGTH, HALF_LENGTH] {
                        for h in [0., ROOF_LIMIT] {
                            for z in [-HALF_WIDTH, HALF_WIDTH] {
                                let p = rotation.transform_point3(glam::dvec3(x, h, z));
                                check(p.x, -p.z);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn side_bays_can_stay_dormant_but_crossings_and_sweeps_cannot() {
        let margin = 3.;
        assert!(!reachable(0., 6.8, 0., margin));
        assert!(reachable(0., 6.8, std::f64::consts::FRAC_PI_2, margin));
        assert!(reachable(0., 4.25, 0., margin));
        assert!(reachable(0., 4.8, 0., margin + 0.6));
        assert!(reachable(0., 6.8, f64::NAN, margin));
    }
}
