//! Source marker.ts. World and screen pictures share the same target and
//! measured player distance. A job and a picked destination can coexist.
use sop_core::Camera;

#[derive(Clone, Copy, Debug)]
pub struct Destination {
    pub at: [f64; 3],
    pub distance: f64,
    pub contact: bool,
    pub clock: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Edge {
    pub viewport: [u32; 2],
    pub pixel: [i32; 2],
    pub degrees: i16,
    pub distance: Distance,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Distance {
    Metres(u32),
    TenthsKm(u32),
}

impl Destination {
    fn valid(self) -> bool {
        self.at
            .into_iter()
            .chain([self.distance, self.clock])
            .all(f64::is_finite)
            && self.distance >= 0.
            && self.clock >= 0.
    }
    pub(super) fn stage(self, index: usize, u: &mut super::Uniform) {
        if !self.valid() {
            return;
        }
        let d = if self.contact {
            ((self.distance - 5.) / 18.).clamp(0., 1.)
        } else {
            1.
        };
        let [x, y, z] = self.at.map(|v| v as f32);
        let height = 2.12 + 1.48 * d + (self.clock * 3.).sin() * (0.08 + 0.22 * d);
        u.model[1 + index] = [x, y, z, height as f32];
        u.model[3][index] = (0.13 + 0.87 * d) as f32;
        u.lamps[1][index] = ((0.26 + (self.clock * 4.).sin() * 0.06) * d) as f32;
    }
    pub(crate) fn edge(self, camera: Camera, [w, h]: [u32; 2]) -> Option<Edge> {
        if !self.valid() || w == 0 || h == 0 {
            return None;
        }
        let (projection, view) = camera.matrices(w as f32 / h as f32);
        let [x, y, z] = self.at;
        let p = projection * view * glam::DVec4::new(x, y + 2., z, 1.);
        if !p.is_finite() {
            return None;
        }
        // project/flip as in Three. At the eye plane use the finite
        // projected direction without dividing by zero.
        let behind = p.w <= 0. || p.z > p.w;
        let sign = if p.w > 0. && behind { -1. } else { 1. };
        if !behind && p.x.abs() < 0.92 * p.w && p.y.abs() < 0.88 * p.w {
            return None;
        }
        let k = p.x.abs().max(p.y.abs());
        let scale = if k == 0. { 1. } else { sign / k };
        let (sx, sy) = (p.x * scale, p.y * scale);
        let (w, h) = (w as f64, h as f64);
        let pixel = [
            ((sx * 0.5 + 0.5) * w).min(w - 54.).max(54.).round() as i32,
            ((-sy * 0.5 + 0.5) * h).min(h - 84.).max(84.).round() as i32,
        ];
        let degrees = ((sx * w).atan2(sy * h).to_degrees() + 0.5).floor() as i16;
        let d = self.distance;
        let distance = if self.contact && d < 20. {
            Distance::Metres(d.ceil() as u32)
        } else if d < 1000. {
            Distance::Metres((d / 10.).round() as u32 * 10)
        } else {
            // marker.ts applies toFixed(1) to the binary64 kilometre value.
            // If multiplying by ten rounded onto a half, retain the exact
            // side of that midpoint (e.g. 1150 m displays as 1.1 km).
            let km = d / 1000.;
            let scaled = km * 10.;
            let down = scaled.fract() == 0.5 && km.mul_add(10., -scaled) < 0.;
            Distance::TenthsKm(if down { scaled.floor() } else { scaled.round() } as u32)
        };
        Some(Edge {
            viewport: [w as u32, h as u32],
            pixel,
            degrees,
            distance,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn goal(x: f64, z: f64) -> Destination {
        Destination {
            at: [x, 0., z],
            distance: x.hypot(z),
            contact: false,
            clock: 0.,
        }
    }
    fn edge(g: Destination) -> Option<Edge> {
        g.edge(
            Camera {
                eye: [0., 2., 0.],
                target: [0., 2., -1.],
                up: [0., 1., 0.],
                fov: 90.,
                near: 0.1,
            },
            [800, 600],
        )
    }
    #[test]
    fn projection_distinguishes_behind_both_sides_and_front() {
        assert_eq!(edge(goal(0., -50.)), None);
        assert_eq!(edge(goal(40., -2.)).unwrap().pixel, [746, 300]);
        assert_eq!(edge(goal(-40., 2.)).unwrap().degrees, -90);
        assert_eq!(edge(goal(40., 2.)).unwrap().degrees, 90);
        let mut g = goal(16.1, 0.);
        assert_eq!(edge(g).unwrap().distance, Distance::Metres(20));
        g.contact = true;
        assert_eq!(edge(g).unwrap().distance, Distance::Metres(17));
        assert_eq!(
            edge(goal(1250., 0.)).unwrap().distance,
            Distance::TenthsKm(13)
        );
    }
    #[test]
    fn decimal_kilometre_labels_follow_source_to_fixed_at_midpoints() {
        for (i, tenth) in [11, 11, 13, 14, 14, 16, 16, 18, 19, 19]
            .into_iter()
            .enumerate()
        {
            let at = 1050. + i as f64 * 100.;
            for (d, expected) in [
                (at.next_down(), 10 + i as u32),
                (at, tenth),
                (at.next_up(), 11 + i as u32),
            ] {
                let mut g = goal(50., 0.);
                g.distance = d;
                assert_eq!(edge(g).unwrap().distance, Distance::TenthsKm(expected));
            }
        }
    }
    #[test]
    fn near_handoff_drops_only_its_column_and_keeps_the_taxi_and_pin() {
        let taxi = super::super::TaxiMarker {
            position: [3., 1., 2.],
            clock: 0.,
            near: true,
        };
        let mut u = taxi.uniform().unwrap();
        let mut job = goal(4., 0.);
        job.contact = true;
        job.stage(0, &mut u);
        goal(2., -80.).stage(1, &mut u);
        assert_eq!(u.model[0], [3., 1., 2., 3.4]);
        assert_eq!(u.model[1], [4., 0., 0., 2.12]);
        assert_eq!(u.model[2], [2., 0., -80., 3.6]);
        assert_eq!(u.model[3], [0.13, 1., 0., 0.]);
        assert_eq!(u.lamps[1], [0., 0.26, 0., 0.]);
        assert_eq!(u.lamps[0][3], 0.45);
    }
    #[test]
    fn marker_and_lamp_shader_share_a_valid_layout() {
        let module = wgpu::naga::front::wgsl::parse_str(super::super::SHADER).unwrap();
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
    }
}
