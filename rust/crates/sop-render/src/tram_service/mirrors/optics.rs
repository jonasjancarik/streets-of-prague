//! Kovoplast Z 600 insert, part 2318. See docs/tram-15t-references.md.
//! The rear pass captures the cone of directions needed by this eye.
//! The mirror fragment then traces the ray of each point on the sphere.
use crate::tram_service::cab::{glance, mirror_plane};
use glam::{DMat3, DVec2, DVec3, dvec2};

const RADIUS: f64 = 1.9;
const HALF: DVec2 = dvec2(glance::WIDTH * 0.5, glance::HEIGHT * 0.5);

#[derive(Clone, Copy)]
pub(super) struct Lens {
    /// Virtual viewpoint behind the insert, in cab space. The near
    /// plane excludes geometry between this viewpoint and the glass.
    pub viewpoint: DVec3,
    pub near: f64,
    pub axis: DVec3,
    /// Eye relative to the centre, in the tangent frame of the glass.
    pub eye: DVec3,
    pub normal_y: f64,
    /// Half axes of the stationary surround, in the moving glass frame.
    pub aperture: [DVec3; 2],
    /// Horizontal and vertical tangents of the enclosing half angles.
    pub span: DVec2,
}

fn reflection(eye: DVec3, xy: DVec2) -> (DVec3, DVec3) {
    let z = (RADIUS * RADIUS - xy.length_squared()).sqrt();
    let radius = xy.extend(z);
    let point = radius - DVec3::Z * RADIUS;
    let normal = radius / RADIUS;
    let incident = (point - eye).normalize();
    (point, incident - 2. * incident.dot(normal) * normal)
}

#[cfg(test)]
fn surface_ray(eye: DVec3, xy: DVec2) -> DVec3 {
    reflection(eye, xy).1
}

fn projected(ray: DVec3, forward: DVec3, vertical: DVec3) -> DVec2 {
    let right = forward.cross(vertical).normalize();
    let up = right.cross(forward);
    dvec2(ray.dot(right), ray.dot(up)) / ray.dot(forward)
}

impl Lens {
    pub fn new(side: usize, trim: [f64; 2], observer: DVec3) -> Self {
        let (centre, normal) = mirror_plane(side, trim);
        let right = DVec3::Y.cross(normal).normalize();
        let basis = DMat3::from_cols(right, normal.cross(right), normal);
        let inverse = basis.transpose();
        let aperture = if trim == [0.; 2] {
            [DVec3::X * HALF.x, DVec3::Y * HALF.y]
        } else {
            // The adjustment motor turns the insert about its centre.
            // Neither the gasket nor the ABS head moves with it.
            let fixed = mirror_plane(side, [0.; 2]).1;
            let x = DVec3::Y.cross(fixed).normalize();
            [inverse * x * HALF.x, inverse * fixed.cross(x) * HALF.y]
        };
        let mut eye = inverse * (observer - centre);
        // An inspection camera can pass through the vehicle. Only a
        // seated eye in front of this face is a valid optical observer.
        if eye.z < 0.24 {
            eye = inverse * (crate::tram_service::cab::view::SEATED - centre);
        }
        let axis = reflection(eye, DVec2::ZERO).1;
        let vertical = inverse * DVec3::Y;
        let mut span = DVec2::ZERO;
        // A ray leaves its own point on the curved insert. For the one
        // rear pass, fit a common virtual viewpoint behind the glass on
        // the central ray. Minimise sum |(point + q*axis) × ray|² for the
        // four corners, using the rays already needed for the frustum.
        // This keeps the central ray exact at every distance and removes
        // most of the near-platform parallax from a centre-only camera.
        let (mut numerator, mut denominator) = (0., 0.);
        let mut nearest = 0_f64;
        // The driver sees the rectangle obliquely. The extremal rays
        // for the two axes can be in different corners. Keep a small
        // guard around the rectangle for bilinear taps and refraction.
        for x in [-HALF.x, HALF.x] {
            for y in [-HALF.y, HALF.y] {
                let (point, ray) = reflection(eye, dvec2(x, y));
                let tangent = axis.cross(ray);
                numerator -= point.cross(ray).dot(tangent);
                denominator += tangent.length_squared();
                nearest = nearest.min(point.dot(axis));
                span = span.max(projected(ray, axis, vertical).abs());
            }
        }
        let q = numerator / denominator;
        let axis = basis * axis;
        Self {
            viewpoint: centre - q * axis,
            near: (q + nearest - 0.004).max(0.09),
            axis,
            eye,
            normal_y: normal.y,
            aperture,
            span: span * 1.03 + DVec2::splat(0.003),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tram_service::cab::view::SEATED;
    use glam::dvec3;

    #[test]
    fn sight_through_the_fixed_lip_hits_the_tilted_sphere_before_reflection() {
        use crate::tram_service::cab::wing;
        use glam::Vec3;
        for side in 0..2 {
            let mount = wing(side, 0.5, 0.5);
            for pan in [-0.096, 0., 0.096] {
                for tilt in [-0.096, 0., 0.096] {
                    let n = mirror_plane(side, [pan, tilt]).1;
                    let right = DVec3::Y.cross(n).normalize();
                    let basis = DMat3::from_cols(right, n.cross(right), n);
                    for lift in [-0.04, 0., 0.04] {
                        let observer = SEATED + DVec3::Y * lift;
                        let lens = Lens::new(side, [pan, tilt], observer);
                        let [across, up] = lens.aperture;
                        let eye = lens.eye.as_vec3();
                        let radius = RADIUS as f32;
                        let relative = eye + Vec3::Z * radius;
                        let (mut visible, mut samples) = (0, 0);
                        for row in -12..=12 {
                            for col in -8..=8 {
                                let (u, v) = (col as f64 / 8.5, row as f64 / 12.5);
                                let opening = across * u + up * v;
                                let fixed = wing(side, 0.5 + u * 0.5, 0.5 - v * 0.5);
                                assert!((mount + basis * opening - fixed).length() < 1e-10);
                                // The shader interpolates the opening, then solves
                                // the near root in f32. Check its incident line
                                // and surface point independently in cab space.
                                let dir = (opening.as_vec3() - eye).normalize();
                                let closest = -relative.dot(dir);
                                let h2 =
                                    radius * radius - relative.length_squared() + closest * closest;
                                assert!(h2 > 0.);
                                let hit = (eye + dir * (closest - h2.sqrt())).as_dvec3();
                                let (point, ray) = reflection(lens.eye, hit.truncate());
                                assert!((point - hit).length() < 0.00001);
                                let sight = (fixed - observer).normalize();
                                let toward = (mount + basis * point - observer).normalize();
                                assert!(sight.distance(toward) < 0.00001);
                                // The six millimetre seal covers the outer border.
                                if inset(HALF * dvec2(u, v)) <= 0.006 {
                                    continue;
                                }
                                samples += 1;
                                if inset(hit.truncate()) > 0. {
                                    visible += 1;
                                    let uv = projected(basis * ray, lens.axis, DVec3::Y);
                                    assert!(uv.abs().cmplt(lens.span).all());
                                }
                            }
                        }
                        // Keep at least 97% of the opening even at either motor stop.
                        assert!(
                            samples > 350 && 100 * visible >= 97 * samples,
                            "{side} {pan} {tilt} {lift}: {visible}/{samples}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn spherical_glass_bounds_every_ray_and_reverses_the_horizontal_axis_once() {
        for side in 0..2 {
            for x in [-0.192, 0., 0.192] {
                for y in [-0.192, 0., 0.192] {
                    for seat in [-0.04, 0., 0.04] {
                        let lens = Lens::new(side, [x, y], SEATED + DVec3::Y * seat);
                        let eye = lens.eye;
                        // Reconstruct the camera basis exactly as in the fragment.
                        let sy = lens.normal_y;
                        let vertical = dvec3(0., (1. - sy * sy).sqrt(), sy);
                        let forward = dvec3(-eye.x, -eye.y, eye.z).normalize();
                        let project =
                            |xy| projected(surface_ray(eye, xy), forward, vertical) / lens.span;
                        assert!(project(DVec2::ZERO).length() < 1e-10);
                        for v in -12..=12 {
                            let mut last = 2.;
                            for u in -8..=8 {
                                let xy = HALF * dvec2(u as f64 / 8., v as f64 / 12.);
                                let uv = project(xy);
                                assert!(
                                    uv.abs().max_element() < 1.,
                                    "{side} {x} {y} {seat} {xy} {uv}"
                                );
                                assert!(uv.x < last);
                                last = uv.x;
                            }
                        }
                        assert!(project(dvec2(0., HALF.y)).y > 0.67);
                        assert!(project(dvec2(0., -HALF.y)).y < -0.67);
                    }
                }
            }
        }
    }

    #[test]
    fn platform_parallax_is_bounded_across_the_whole_adjustment_range() {
        for side in 0..2 {
            for x in [-0.192, 0., 0.192] {
                for y in [-0.192, 0., 0.192] {
                    for seat in [-0.04, 0., 0.04] {
                        let lens = Lens::new(side, [x, y], SEATED + DVec3::Y * seat);
                        let centre = mirror_plane(side, [x, y]).0;
                        let q = centre.distance(lens.viewpoint);
                        assert!((0.55..0.71).contains(&q));
                        assert!((centre - lens.viewpoint - q * lens.axis).length() < 1e-10);
                        let axis = surface_ray(lens.eye, DVec2::ZERO);
                        let (mut total, mut original) = (0., 0.);
                        for v in -12..=12 {
                            for u in -8..=8 {
                                let xy = HALF * dvec2(u as f64 / 8., v as f64 / 12.);
                                let (p, r) = reflection(lens.eye, xy);
                                // The distance from a point on the true ray to
                                // the rendered ray is independent of depth.
                                let rel = p + axis * q;
                                assert!(rel.dot(axis) > lens.near);
                                let error = rel.cross(r).length_squared();
                                assert!(error < 0.05_f64.powi(2));
                                total += error;
                                original += p.cross(r).length_squared();
                            }
                        }
                        assert!(total < original * 0.17_f64.powi(2));
                    }
                }
            }
        }
    }

    fn inset(xy: DVec2) -> f64 {
        let q = xy.abs() - HALF + DVec2::splat(0.019);
        0.019 - q.max(DVec2::ZERO).length() - q.max_element().min(0.)
    }

    #[test]
    fn straight_platform_sight_lines_to_all_six_exchanges_clear_the_far_seal() {
        use crate::tram_service::cab::view;
        // Front section centre and driver mount in tram-services-v2.bin.
        // On straight track each gate in native_tram_passengers::thresholds
        // is 1.60 m from the centreline. Also check 25 cm farther out.
        let datum = DVec3::X * ((31.4 - 10.75) * 0.5) + view::datum([3.835, 1.21, -0.34]);
        let (_, normal) = mirror_plane(1, [0.; 2]);
        let right = DVec3::Y.cross(normal).normalize();
        let inverse = DMat3::from_cols(right, normal.cross(right), normal).transpose();
        for lift in [-0.04, -0.02, 0., 0.02, 0.04] {
            let lens = Lens::new(1, [0.; 2], SEATED + DVec3::Y * lift);
            for door in [13.175, 7.375, 1.55, -1.95, -7.475, -13.275] {
                for height in [1.42, 1.7, 1.98] {
                    for side in [1.6, 1.85] {
                        let target = dvec3(door, height, side) - datum;
                        let ray = (target - lens.viewpoint).normalize();
                        assert!(
                            projected(ray, lens.axis, DVec3::Y)
                                .abs()
                                .cmplt(lens.span)
                                .all()
                        );
                        // Invert the shader. The specular normal bisects the
                        // sight line and the ray towards this door. Locate the
                        // reflection and intersect the sight line with the lip.
                        let wanted = inverse * ray;
                        let mut hit = DVec3::ZERO;
                        for _ in 0..16 {
                            let n = (wanted + (lens.eye - hit).normalize()).normalize();
                            hit = hit.lerp((n - DVec3::Z) * RADIUS, 0.6);
                        }
                        let opening = lens.eye.lerp(hit, lens.eye.z / (lens.eye.z - hit.z));
                        assert!(surface_ray(lens.eye, hit.truncate()).distance(wanted) < 1e-7);
                        for point in [opening, hit] {
                            assert!(
                                inset(point.truncate()) > 0.006,
                                "rim at {door} {height} {side} {lift}: {point:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_nearer_glass_has_a_wider_field_and_both_show_the_flank() {
        let [near, far] = [0, 1].map(|s| Lens::new(s, [0.; 2], SEATED));
        assert!(near.span.x > far.span.x && near.span.y > far.span.y);
        for (lens, sign) in [(near, -1.), (far, 1.)] {
            let up = dvec3(0., (1. - lens.normal_y.powi(2)).sqrt(), lens.normal_y);
            let mut last = 0.;
            for v in [-0.78, 0., 0.78] {
                let inner = surface_ray(lens.eye, HALF * dvec2(-sign * 0.91, v));
                let outer = surface_ray(lens.eye, HALF * dvec2(sign * 0.91, v));
                let rhs = lens.axis.cross(DVec3::Y).normalize();
                let direction = |ray| {
                    let a = projected(ray, surface_ray(lens.eye, DVec2::ZERO), up);
                    (lens.axis + rhs * a.x + rhs.cross(lens.axis) * a.y).normalize()
                };
                assert!(direction(inner).z * sign < 0.043, "{sign} {v}");
                assert!(direction(outer).z * sign > 0.16);
                let top = direction(outer).y;
                if v > -0.78 {
                    assert!(top > last);
                }
                last = top;
            }
        }
    }
}
