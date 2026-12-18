//! Source startmap.nameAt: a 48 CSS px square intersects the transparent
//! 24 px stroke. Rank the resulting features by their nearest vertex.
use anyhow::Result;
use sop_render::navigation_map::{Frame, rect};

/// Source startmap sets maxBounds from the first Prague ring, padded
/// geographically. Coordinates here are Web Mercator world fractions.
#[derive(Clone, Copy)]
pub(super) struct Bounds {
    lo: [f64; 2],
    hi: [f64; 2],
}

impl Bounds {
    fn world([lon, lat]: [f64; 2]) -> [f64; 2] {
        [
            lon / 360.,
            lat.to_radians().tan().asinh() / std::f64::consts::TAU,
        ]
    }

    pub(super) fn new(ring: &[f64]) -> Self {
        let mut lo = [180., 90.];
        let mut hi = [-180., -90.];
        for p in ring.as_chunks::<2>().0 {
            for i in 0..2 {
                lo[i] = p[i].min(lo[i]);
                hi[i] = p[i].max(hi[i]);
            }
        }
        Self {
            lo: Self::world([lo[0] - 0.25, lo[1] - 0.15]),
            hi: Self::world([hi[0] + 0.25, hi[1] + 0.15]),
        }
    }

    pub(super) fn constrain(
        self,
        projection: &sop_world::geo::LocalProjection,
        rect: sop_render::navigation_map::Rect,
        centre: [f64; 2],
        half_height: f64,
        latitude: f64,
    ) -> Result<([f64; 2], f64, f64)> {
        let ll = projection.to_lon_lat(centre[0], centre[1])?;
        let old = Self::world(ll);
        let mut at = old;
        let aspect = f64::from(rect.width) / f64::from(rect.height);
        let radius = |latitude: f64| 40_075_016.685_578_49 * latitude.to_radians().cos();
        let wanted = half_height / radius(latitude);
        let width = (self.hi[0] - self.lo[0]) * 0.5;
        let height = (self.hi[1] - self.lo[1]) * 0.5;
        let h = wanted.min(width / aspect).min(height);
        for (i, r) in [h * aspect, h].into_iter().enumerate() {
            let a = self.lo[i] + r;
            let b = self.hi[i] - r;
            at[i] = if a >= b {
                (self.lo[i] + self.hi[i]) * 0.5
            } else {
                old[i].clamp(a, b)
            };
        }
        // Keep sub-pixel drags stable. A centre already in bounds does not
        // need a projection round trip to apply a zoom constraint.
        if at == old {
            return Ok((
                centre,
                if h == wanted && ll[1] == latitude {
                    half_height
                } else {
                    h * radius(ll[1])
                },
                ll[1],
            ));
        }
        let lat = (at[1] * std::f64::consts::TAU).sinh().atan().to_degrees();
        Ok((
            projection.to_local(at[0] * 360., lat)?,
            h * radius(lat),
            lat,
        ))
    }
}

pub(super) fn zoom_centre(frame: Frame, pixel: [f64; 2], next: f64) -> Result<[f64; 2]> {
    let Some(anchor) = frame.point(pixel)? else {
        return Ok(frame.centre);
    };
    let shift = 1. - next / frame.half_height;
    Ok(std::array::from_fn(|i| {
        frame.centre[i] + (anchor[i] - frame.centre[i]) * shift
    }))
}

pub(super) fn initial_extent(height: f32, dpr: f32, latitude: f64) -> f64 {
    let metres_at_15 = 40_075_016.685_578_49 * latitude.to_radians().cos() / (512. * 32768.);
    0.5 * f64::from(height) / f64::from(dpr) * metres_at_15
}

/// Source fits the first ring with 24 CSS pixels of padding, then limits the
/// scale to zoom 9 through 18.5 irrespective of window size or device density.
pub(super) fn fit(
    r: sop_render::navigation_map::Rect,
    dpr: f32,
    ring: &[sop_render::minimap::Segment],
) -> ([f64; 2], f64) {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for s in ring {
        for i in 0..2 {
            lo[i] = lo[i].min(f64::from(s.a[i]));
            hi[i] = hi[i].max(f64::from(s.a[i]));
        }
    }
    let centre = std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5);
    let extent = ((hi[0] - lo[0]) / f64::from((r.width - 48. * dpr).max(1.)))
        .max((hi[1] - lo[1]) / f64::from((r.height - 48. * dpr).max(1.)));
    (centre, extent * f64::from(r.height) * 0.5)
}
pub(super) fn range(height: f32, dpr: f32, lat: f64) -> [f64; 2] {
    let base = initial_extent(height, dpr, lat);
    [base / 2f64.powf(3.5), base * 64.]
}

pub(super) fn radius(frame: Frame) -> Result<f64> {
    let r = rect(frame.width, frame.height, frame.dpr)?;
    Ok(24. * frame.half_height * 2. * f64::from(frame.dpr) / f64::from(r.height))
}

fn intersects([x, y]: [f64; 2], [u, v]: [f64; 2], r: f64) -> bool {
    let (dx, dy) = (u - x, v - y);
    let far = r * 1.5;
    if x.min(u) > far || x.max(u) < -far || y.min(v) > far || y.max(v) < -far {
        return false;
    }
    let cap = |a: f64, b: f64| (a.abs() - r).max(0.).hypot((b.abs() - r).max(0.)) <= r * 0.5;
    if cap(x, y) || cap(u, v) {
        return true;
    }
    // A crossing segment separates neither x, y nor its own normal from
    // the square. For near misses test each corner against the stroke.
    let cross = x * dy - y * dx;
    if x.min(u) <= r
        && x.max(u) >= -r
        && y.min(v) <= r
        && y.max(v) >= -r
        && cross.abs() <= r * (dx.abs() + dy.abs())
    {
        return true;
    }
    let l2 = dx * dx + dy * dy;
    if l2 == 0. {
        return false;
    }
    for a in [-r, r] {
        for b in [-r, r] {
            let t = ((a - x) * dx + (b - y) * dy) / l2;
            if (0. ..=1.).contains(&t) && (x + t * dx - a).hypot(y + t * dy - b) <= r * 0.5 {
                return true;
            }
        }
    }
    false
}

pub(super) fn distance(points: &[[f64; 2]], at: [f64; 2], r: f64) -> Option<f64> {
    let relative = |p: [f64; 2]| [p[0] - at[0], p[1] - at[1]];
    points
        .windows(2)
        .any(|s| intersects(relative(s[0]), relative(s[1]), r))
        .then(|| {
            points
                .iter()
                .map(|&p| {
                    let [x, y] = relative(p);
                    x.hypot(y)
                })
                .fold(f64::INFINITY, f64::min)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn padded_city_limits_constrain_the_whole_view_at_each_edge() {
        let map = sop_world::geo::LocalProjection::new([14.2, 49.9, 14.7, 50.2]).unwrap();
        let bounds = Bounds::new(&[14.2, 49.9, 14.7, 49.9, 14.7, 50.2, 14.2, 50.2]);
        assert_eq!(bounds.lo, Bounds::world([14.2 - 0.25, 49.9 - 0.15]));
        assert_eq!(bounds.hi, Bounds::world([14.7 + 0.25, 50.2 + 0.15]));
        for (w, h, dpr) in [(960, 640, 1.), (640, 960, 1.), (3440, 1440, 2.)] {
            let r = rect(w, h, dpr).unwrap();
            let aspect = f64::from(r.width) / f64::from(r.height);
            for (lon, lat) in [(13., 49.), (16., 49.), (13., 51.), (16., 51.)] {
                let centre = map.to_local(lon, lat).unwrap();
                for extent in [235., range(r.height, dpr, 50.)[1]] {
                    let ([x, y], size, north) =
                        bounds.constrain(&map, r, centre, extent, 50.).unwrap();
                    let at = Bounds::world(map.to_lon_lat(x, y).unwrap());
                    let radius = size / (40_075_016.685_578_49 * north.to_radians().cos());
                    for (i, half) in [aspect * radius, radius].into_iter().enumerate() {
                        let edge = if [lon < 14., lat < 50.][i] {
                            bounds.lo[i] + half
                        } else {
                            bounds.hi[i] - half
                        };
                        assert!((edge - at[i]).abs() < 1e-12);
                    }
                    if extent == 235. {
                        assert!(
                            (size / initial_extent(r.height, dpr, north)
                                - extent / initial_extent(r.height, dpr, 50.))
                            .abs()
                                < 1e-10
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn wheel_keeps_the_street_under_the_cursor_even_for_a_burst_before_paint() {
        let mut f = Frame {
            owner: 1,
            width: 960,
            height: 640,
            dpr: 1.,
            half_height: 235.,
            centre: [12., 34.],
            road_centre: [12., 34.],
            me: [0.; 2],
            heading: 0.,
            selected: None,
        };
        let p = [690., 240.];
        let at = f.point(p).unwrap().unwrap();
        for next in [160., 100., 100., 235.] {
            f.centre = zoom_centre(f, p, next).unwrap();
            f.half_height = next;
            let v = f.point(p).unwrap().unwrap();
            assert!((v[0] - at[0]).hypot(v[1] - at[1]) < 1e-8);
        }
        assert_eq!(zoom_centre(f, [-1., 0.], 110.).unwrap(), f.centre);
        assert!(zoom_centre(f, [f64::NAN, 0.], 110.).is_err());
    }
    #[test]
    fn street_hit_radius_tracks_css_pixels_at_both_zoom_limits() {
        for (width, height, dpr) in [(320, 240, 1.), (641, 961, 1.5), (3440, 1440, 2.)] {
            for half_height in range(height as f32, dpr, 50.) {
                let frame = Frame {
                    owner: 1, width, height, dpr, half_height,
                    centre: [-4119.27, 2219.78], road_centre: [0.; 2],
                    me: [0.; 2], heading: 0., selected: None,
                };
                let pixel = [0.37 * f64::from(width), 0.41 * f64::from(height)];
                let point = frame.point(pixel).unwrap().unwrap();
                let back = frame.pixel(point).unwrap();
                assert!((back[0] - pixel[0]).hypot(back[1] - pixel[1]) < 1e-8);
                let world = |x: f64, y: f64| {
                    let scale = f64::from(dpr);
                    frame.point([pixel[0] + x * scale, pixel[1] + y * scale]).unwrap().unwrap()
                };
                let hit = |y| distance(&[world(-40., y), world(40., y)], point, radius(frame).unwrap());
                // Source uses a 24 CSS px half-square and half a 24 px stroke.
                assert!(hit(35.99).is_some());
                assert!(hit(36.01).is_none());
            }
        }
    }
    #[test]
    fn hit_area_and_vertex_order_are_separate() {
        let hit = |a, b| distance(&[a, b], [0.; 2], 24.);
        let cross = hit([-200., 0.], [200., 0.]).unwrap();
        assert_eq!(cross, 200.);
        assert!(hit([5., 35.], [80., 35.]).unwrap() < cross);
        assert!(hit([-60., 36.1], [60., 36.1]).is_none());
        assert!(hit([35., 35.], [40., 40.]).is_none());
        assert!(hit([24., 39.], [39., 24.]).is_some());
        assert!(hit([24., 42.], [42., 24.]).is_none());
        assert_eq!(hit([1., 0.], [1., 0.]), Some(1.));
    }
    #[test]
    fn open_at_zoom_fifteen_and_keep_css_scale() {
        let h = initial_extent(470., 1., 50.);
        assert_eq!(h, initial_extent(940., 2., 50.));
        assert!((359. ..362.).contains(&h));
        let [near, far] = range(470., 1., 50.);
        assert!((31. ..33.).contains(&near) && (22_000. ..24_000.).contains(&far));
        let ring = [[0., 0.], [36_000., 0.], [36_000., 30_000.], [0., 30_000.]]
            .map(|a| sop_render::minimap::Segment { a, b: a });
        let (centre, extent) = fit(rect(960, 640, 1.).unwrap(), 1., &ring);
        assert_eq!(centre, [18_000., 15_000.]);
        assert!((16_215. ..16_217.).contains(&extent));
    }
}
