//! Street pictures can see beyond the local light map, especially through a
//! long lens. Only extend ordinary vehicle draws. Population, light selection,
//! cutaways, physics and the existing near/far model history stay independent.
use crate::native_vehicle_lights::{self, PeerView};
use sop_render::{SphereFrustum, source_viewpoint::View};

pub(super) struct CarView {
    peers: PeerView,
    further: Option<(View, SphereFrustum)>,
}

impl CarView {
    pub fn local(peers: PeerView) -> Self {
        Self { peers, further: None }
    }

    pub fn new(peers: PeerView, camera: sop_core::Camera, width: u32, height: u32, street: bool) -> Self {
        static LONG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if !street || !*LONG.get_or_init(|| std::env::var("SOP_STREET_CARS").as_deref() == Ok("1")) {
            return Self::local(peers);
        }
        Self::project(peers, camera, width, height)
    }

    fn project(peers: PeerView, camera: sop_core::Camera, width: u32, height: u32) -> Self {
        let mut result = Self::local(peers);
        let Some(mut view) = peers.view else { return result };
        if view.box_xy.is_some() || width == 0 || height == 0 {
            return result;
        }
        // A 1.8 m wide car subtends 14 pixels at this range. Never ask
        // for more than one map tile of extra sight down the street.
        let focal = f64::from(height) * 0.5 / (camera.fov.to_radians() * 0.5).tan();
        let reach = (1.8 * focal / 14.).min(250.);
        if reach > view.radius {
            view.radius = reach;
            let matrix = camera.matrix(width as f32 / height as f32);
            // The test position is on the road under the body. Allow
            // room for the corners, roof and a small change in pose.
            result.further = Some((view, SphereFrustum::new(matrix, 5.)));
        }
        result
    }

    pub fn bounds(&self) -> Option<View> {
        self.further.as_ref().map(|(v, _)| *v).or(self.peers.view)
    }

    pub fn includes(&self, point: [f64; 2], height: f64) -> bool {
        self.peers.includes(point, height) || self.further.as_ref().is_some_and(|(v, frustum)| {
            native_vehicle_lights::drawn(*v, self.peers.cut, false, point, height)
                && frustum.intersects_map(point, height)
        })
    }

    pub fn pose(&self, p: &crate::native_traffic::Pose) -> bool {
        self.includes([p.x, p.y], p.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinskych() -> (PeerView, sop_core::Camera) {
        let eye = [-4355.026, 15.099, -2202.299];
        let camera = sop_core::Camera {
            eye, target: [-4355.111, 15.173, -2203.292], up: [0., 1., 0.], near: 0.2, fov: 19.2,
        };
        let view = View { point: [-4355., 2202.], height: 90., radius: 44.034, box_xy: None };
        (PeerView { view: Some(view), cut: None }, camera)
    }

    #[test]
    fn long_lens_sees_the_rest_of_the_ujezd_parking_row() {
        let (peers, camera) = kinskych();
        let picture = CarView::project(peers, camera, 864, 1151);
        assert!(peers.includes([-4362.55, 2242.44], 13.));
        for point in [[-4363.9, 2254.4], [-4365.7, 2270.3], [-4368.3, 2294.2]] {
            assert!(!peers.includes(point, 13.));
            assert!(picture.includes(point, 13.));
            assert!(native_vehicle_lights::in_view(picture.bounds().unwrap(), point));
        }
        // No new distant draws to the side, behind, in the sky or beyond the cap.
        for point in [[-4460., 2294.], [-4355., 2100.], [-4383., 2500.]] {
            assert!(!picture.includes(point, 13.));
        }
        assert!(!picture.includes([-4368., 2294.], 110.));
        assert!(picture.includes([-4355., 2170.], 13.), "existing reflection and shadow population");
        assert_eq!(peers.view.unwrap().radius, 44.034);
        let cut = PeerView { cut: Some([-4368., 10., -2294., 7.]), ..peers };
        assert!(!CarView::project(cut, camera, 864, 1151).includes([-4368., 2294.], 13.));
    }

    #[test]
    fn standard_landscape_overhead_and_missing_camera_keep_the_local_set() {
        let (mut peers, mut camera) = kinskych();
        peers.view.as_mut().unwrap().radius = 120.56;
        camera.fov = 55.;
        assert!(CarView::project(peers, camera, 1600, 900).further.is_none());
        assert!(CarView::project(peers, camera, 1280, 720).further.is_none());
        assert!(CarView::project(peers, camera, 1920, 1080).further.is_some());
        assert!(CarView::new(peers, camera, 1920, 1080, false).further.is_none());
        peers.view.as_mut().unwrap().box_xy = Some([61., 37.]);
        assert!(CarView::project(peers, camera, 3840, 2160).further.is_none());
        assert!(CarView::project(PeerView::default(), camera, 864, 1151).bounds().is_none());
    }
}
