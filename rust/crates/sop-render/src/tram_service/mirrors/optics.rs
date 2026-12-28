//! Kovoplast Z 600 insert, part 2318. See docs/tram-15t-references.md.
//! The rear pass captures the cone of directions needed by this eye.
//! The mirror fragment then traces the ray of each point on the sphere.
use crate::tram_service::cab::{glance, mirror_plane};
use glam::{DMat3, DVec2, DVec3, dvec2};

const RADIUS: f64 = 1.9;
const HALF: DVec2 = dvec2(glance::WIDTH * 0.5, glance::HEIGHT * 0.5);

#[derive(Clone, Copy)]
pub(super) struct Lens {
    pub centre: DVec3,
    pub axis: DVec3,
    /// Eye relative to the centre, in the tangent frame of the glass.
    pub eye: DVec3,
    pub normal_y: f64,
    /// Horizontal and vertical tangents of the enclosing half angles.
    pub span: DVec2,
}

fn surface_ray(eye: DVec3, xy: DVec2) -> DVec3 {
    let z = (RADIUS * RADIUS - xy.length_squared()).sqrt();
    let radius = xy.extend(z);
    let point = radius - DVec3::Z * RADIUS;
    let normal = radius / RADIUS;
    let incident = (point - eye).normalize();
    incident - 2. * incident.dot(normal) * normal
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
        let mut eye = inverse * (observer - centre);
        // An inspection camera can pass through the vehicle. Only a
        // seated eye in front of this face is a valid optical observer.
        if eye.z < 0.24 {
            eye = inverse * (crate::tram_service::cab::view::SEATED - centre);
        }
        let axis = surface_ray(eye, DVec2::ZERO);
        let vertical = inverse * DVec3::Y;
        let mut span = DVec2::ZERO;
        // The driver sees the rectangle obliquely. The extremal rays
        // for the two axes can be in different corners. Keep a small
        // guard around the rectangle for bilinear taps and refraction.
        for x in [-HALF.x, HALF.x] {
            for y in [-HALF.y, HALF.y] {
                let ray = surface_ray(eye, dvec2(x, y));
                span = span.max(projected(ray, axis, vertical).abs());
            }
        }
        Self {
            centre,
            axis: basis * axis,
            eye,
            normal_y: normal.y,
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
