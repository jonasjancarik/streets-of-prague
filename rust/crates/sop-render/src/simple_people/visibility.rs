//! A FigureKit actor can contribute to the main picture, directional map
//! or posed lamp map. Only the tram driver's mirrors and CCTV also draw
//! this bank. Their views share the same sampled poses as the main eye.
use super::*;
use crate::SphereFrustum as Frustum;
use glam::{Vec3, Vec4};
#[cfg(test)]
use glam::Mat4;

/// All VAT vertex blends are convex combinations of these actual positions.
/// Include the directional stand-in and the largest allowed figure scale.
pub(super) fn radius(
    positions: &[[f32; 4]],
    proxy: Option<&sop_world::models::figure_parts::ShadowShape>,
) -> f32 {
    let largest = positions.iter().map(|p| Vec3::from_slice(p))
        .chain(proxy.into_iter().flat_map(|p| p.positions.map(Vec3::from_array)))
        .map(Vec3::length_squared)
        .fold(0., f32::max);
    // Rigid-frame validation allows 0.001 dot product error. Leave extra
    // room for the float32 clip matrix and map-coordinate rounding as well.
    largest.sqrt() * 1.36 + 0.1
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Coverage { Visible, ShadowOnly, Hidden }

pub struct Visibility {
    picture: Frustum,
    tram: Option<[Option<Frustum>; 8]>,
    sun: Option<Frustum>,
    posed_lamps: bool,
}
impl Visibility {
    pub fn classify(&self, [east, north, height]: [f64; 3]) -> Coverage {
        let root = Vec4::new(east as f32, height as f32, -north as f32, 1.);
        if !root.is_finite() || self.picture.intersects(root)
            || self.tram.as_ref().is_some_and(|views| {
                views.iter().flatten().any(|f| f.intersects(root))
            }) {
            Coverage::Visible
        } else if self.posed_lamps || self.sun.as_ref().is_some_and(|s| s.intersects(root)) {
            Coverage::ShadowOnly
        } else {
            Coverage::Hidden
        }
    }
}

impl Renderer {
    pub fn simple_people_visibility(
        &self, camera: sop_core::Camera, aspect: f32, sun: Option<&crate::sun_shadows::Input>,
    ) -> Option<Visibility> {
        let bank = self.simple_people.as_ref()?;
        bank.scene.as_ref()?;
        let radius = bank.radius;
        Some(Visibility {
            picture: Frustum::new(camera.matrix(aspect), radius),
            tram: self.tram_service.as_ref().and_then(|r| {
                let cab = r.cab_view(camera.eye)?;
                let look = (glam::DVec3::from(camera.target) - glam::DVec3::from(camera.eye)).normalize();
                let plan = r.cab_plan(cab,look,camera.fov)?;
                Some(plan.people_views(camera.eye,radius))
            }),
            sun: sun.map(|s| Frustum::new(s.caster.view_projection, radius)),
            // Ultra's local lights are selected after picture publication.
            // Keep every potential caster when that atlas is active.
            posed_lamps: self.shadow_resources().close(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offscreen_casters_and_edge_intersections_survive_camera_turns() {
        let view = |north: f64| {
            let camera = sop_core::Camera {
                eye: [20., 2., -10.], target: [20., 2., -10. - north], up: [0.,1.,0.],
                near: 0.1, fov: 60.,
            };
            Frustum::new(camera.matrix(16./9.), 3.)
        };
        let mut v = Visibility { picture: view(1.), tram: None, sun: None, posed_lamps: false };
        let behind = [20., -10., 2.];
        assert_eq!(v.classify([20., 30., 0.]), Coverage::Visible);
        assert_eq!(v.classify([20., 9., 0.]), Coverage::Visible);
        assert_eq!(v.classify(behind), Coverage::Hidden);
        v.sun = Some(view(-1.));
        assert_eq!(v.classify(behind), Coverage::ShadowOnly);
        assert_eq!(v.classify([80., 10., 0.]), Coverage::Hidden);
        v.posed_lamps = true;
        assert_eq!(v.classify([80., 10., 0.]), Coverage::ShadowOnly);
        // A platform passenger behind the eye remains in the colour
        // buffer while seen in a side mirror or a rear door camera.
        let mut lenses = [None;8];
        lenses[7] = Some(view(-1.));
        v.tram = Some(lenses);
        assert_eq!(v.classify(behind), Coverage::Visible);
        assert_eq!(v.classify([80., 10., 0.]), Coverage::ShadowOnly);
        v.tram = None;
        assert_eq!(v.classify(behind), Coverage::ShadowOnly);
        v.picture = view(-1.);
        assert_eq!(v.classify(behind), Coverage::Visible);
    }

    #[test]
    fn overhead_oblique_and_low_sun_keep_every_intersecting_vertex() {
        let cameras = [
            Mat4::perspective_rh(0.9, 1.8, 0.1, 6000.)
                * Mat4::look_at_rh(Vec3::Y * 52., Vec3::ZERO, -Vec3::Z),
            Mat4::perspective_rh(1.3, 0.75, 0.1, 6000.)
                * Mat4::look_at_rh(Vec3::new(0., 4., 10.), Vec3::ZERO, Vec3::Y),
            Mat4::orthographic_rh(-22., 22., -7., 27., 0.5, 1400.)
                * Mat4::look_at_rh(Vec3::new(400., 25., 195.), Vec3::ZERO, Vec3::Y),
        ];
        let corners = [[0., 2., 0., 1.], [1., 0., -1., 1.], [-1., 0., 1., 1.]];
        for matrix in cameras {
            let frustum = Frustum::new(matrix.to_cols_array_2d(), radius(&corners, None));
            let mut culled = 0;
            for x in -55..55 {
                for z in -55..55 {
                    let root = Vec3::new(x as f32, 0., z as f32);
                    if frustum.intersects(root.extend(1.)) { continue; }
                    culled += 1;
                    for vertex in corners {
                        let clip = matrix * (root + Vec3::from_slice(&vertex) * 1.35).extend(1.);
                        assert!(clip.x.abs() > clip.w || clip.y.abs() > clip.w);
                    }
                }
            }
            assert!(culled > 0);
        }
    }
}
