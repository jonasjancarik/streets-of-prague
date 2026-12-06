use sop_render::navigation_map::Frame;
#[test]
fn actual_output_pointer_and_capture_projection_are_inverse() {
    for (width, height, dpr) in [(960, 640, 1.), (1280, 800, 1.25), (1280, 800, 2.)] {
        let f = Frame {
            owner: 4,
            width,
            height,
            dpr,
            centre: [-4191.708683, 2248.027686],
            half_height: 560.,
            road_centre: [-4191.7, 2248.],
            me: [-4191.7, 2248.],
            heading: 1.,
            selected: None,
        };
        let goal = [-4119.27, 2219.78];
        let px = f.pixel(goal).unwrap();
        let at = f.point(px).unwrap().unwrap();
        assert!((at[0] - goal[0]).hypot(at[1] - goal[1]) < 1e-8);
        assert_eq!(f.point([0., 0.]).unwrap(), None);
        assert!(f.point([f64::NAN, 0.]).is_err());
    }
}
#[test]
fn bounded_map_route_and_minimap_shaders_validate_without_device() {
    for code in [
        include_str!("../../../shaders/navigation_map.wgsl"),
        include_str!("../../../shaders/navigation_route.wgsl"),
        include_str!("../../../shaders/minimap.wgsl"),
        include_str!("../../../shaders/minimap_route.wgsl"),
        include_str!("../src/navigation_indicators.wgsl"),
    ] {
        let module = wgpu::naga::front::wgsl::parse_str(code).unwrap();
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
    }
    use sop_render::navigation_route::{Geometry, Vertex};
    let v = [Vertex {
        position: [0.; 3],
        uv: [0.; 2],
        station: 0.,
    }];
    assert!(
        Geometry {
            owner: 1,
            revision: 1,
            vertices: &v,
            indices: &[0, 0, 1]
        }
        .validate()
        .is_err()
    );
    assert!(
        Geometry {
            owner: 1,
            revision: 1,
            vertices: &v,
            indices: &[0, 0, 0]
        }
        .validate()
        .is_ok()
    );
    assert_eq!(std::mem::size_of::<Vertex>(), 24);
    assert_eq!(std::mem::size_of::<sop_render::minimap::RouteSegment>(), 24);
}
