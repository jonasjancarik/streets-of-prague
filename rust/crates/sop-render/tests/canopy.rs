use serde::Deserialize;
use sop_render::canopy::CanopyUniform;
use sop_world::models::Parachute;
#[derive(Deserialize)]
struct Geometry {
    wing: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 3]>,
    cords: Vec<[f32; 3]>,
    cord_color: [f32; 3],
    wing_material: String,
    wing_side: u32,
    cast_shadow: bool,
    cord_material: String,
    line_segments: bool,
}
#[derive(Deserialize)]
struct Frame {
    model: [f32; 16],
    wing: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    cords: Vec<[f32; 3]>,
}
#[derive(Deserialize)]
struct Golden {
    geometry: Geometry,
    frames: Vec<Frame>,
}
fn close(got: [f32; 3], want: [f32; 3]) {
    for (a, b) in got.into_iter().zip(want) {
        assert!((a - b).abs() < 2e-5, "{a} != {b}");
    }
}
fn point(model: [[f32; 4]; 4], p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| {
        model[0][i] * p[0] + model[1][i] * p[1] + model[2][i] * p[2] + model[3][i]
    })
}
fn normal(model: [[f32; 4]; 3], n: [f32; 3]) -> [f32; 3] {
    let v: [f32; 3] =
        std::array::from_fn(|i| model[0][i] * n[0] + model[1][i] * n[1] + model[2][i] * n[2]);
    let length = v.iter().map(|v| v * v).sum::<f32>().sqrt();
    v.map(|v| v / length)
}
#[test]
fn actual_source_geometry_and_inflated_hierarchy_positions_normals_match() {
    let source: Golden =
        serde_json::from_str(include_str!("../../../tests/fixtures/canopy.json")).unwrap();
    let geometry = Parachute::new();
    assert_eq!(geometry.wing.len(), 84);
    assert_eq!(geometry.cords.len(), 8);
    assert_eq!(source.geometry.wing_material, "MeshLambertMaterial");
    assert_eq!(source.geometry.wing_side, 2);
    assert!(source.geometry.cast_shadow && source.geometry.line_segments);
    assert_eq!(source.geometry.cord_material, "LineBasicMaterial");
    for (i, v) in geometry.wing.iter().enumerate() {
        close(v.position, source.geometry.wing[i]);
        close(v.normal, source.geometry.normals[i]);
        close(v.color, source.geometry.colors[i]);
    }
    for (i, v) in geometry.cords.iter().enumerate() {
        close(v.position, source.geometry.cords[i]);
        close(v.color, source.geometry.cord_color);
    }
    for frame in source
        .frames
        .iter()
        .chain(source.frames.iter().rev())
        .chain(source.frames.iter())
    {
        let model =
            std::array::from_fn(|column| std::array::from_fn(|row| frame.model[column * 4 + row]));
        let uniform = CanopyUniform::new(model).unwrap();
        for (i, v) in geometry.wing.iter().enumerate() {
            close(point(uniform.model, v.position), frame.wing[i]);
            close(normal(uniform.normal, v.normal), frame.normals[i]);
        }
        for (i, v) in geometry.cords.iter().enumerate() {
            close(point(uniform.model, v.position), frame.cords[i]);
        }
    }
    assert_eq!(
        (geometry.wing.len() + geometry.cords.len()) * std::mem::size_of::<sop_world::Vertex>()
            + std::mem::size_of::<CanopyUniform>(),
        4160
    );
}
#[test]
fn uniform_layout_matches_valid_wgsl_and_invalid_transforms_fail() {
    use wgpu::naga::{self, TypeInner};
    let module =
        naga::front::wgsl::parse_str(include_str!("../../../shaders/canopy.wgsl")).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    let (_, t) = module
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some("Canopy"))
        .unwrap();
    let TypeInner::Struct { members, span } = &t.inner else {
        panic!("canopy uniform")
    };
    assert_eq!(*span, 112);
    assert_eq!(std::mem::size_of::<CanopyUniform>(), 112);
    assert_eq!(
        members.iter().map(|m| m.offset).collect::<Vec<_>>(),
        [0, 64]
    );
    assert_eq!(std::mem::offset_of!(CanopyUniform, normal), 64);
    assert!(CanopyUniform::new([[0.; 4]; 4]).is_err());
    assert!(CanopyUniform::new([[f32::NAN; 4]; 4]).is_err());
    let mut projective = [
        [1., 0., 0., 0.],
        [0., 1., 0., 0.],
        [0., 0., 1., 0.],
        [0., 0., 0., 1.],
    ];
    projective[0][3] = 1.;
    assert!(CanopyUniform::new(projective).is_err());
}
