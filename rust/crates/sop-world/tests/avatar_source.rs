use serde_json::Value;
use sop_world::models::{
    Model,
    avatar::{AvatarAlpha, AvatarChoice, AvatarSource},
};
fn asset() -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public/rocketbox/female-adult-01.glb"),
    )
    .unwrap()
}
fn values(v: &Value) -> Vec<f64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_f64().unwrap())
        .collect()
}
#[test]
fn actual_three_geometry_skin_bind_and_material_inputs_match() {
    let source = AvatarSource::decode(AvatarChoice::new(0).unwrap(), &asset()).unwrap();
    let f: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/avatar-source.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(source.choice.id(), "female-adult-01");
    assert_eq!(source.vertices.len(), 3051);
    assert_eq!(source.indices.len(), 13344);
    assert_eq!(source.rig.joints.len(), 80);
    assert_eq!(std::mem::size_of::<sop_world::models::ActorVertex>(), 68);
    assert_eq!(
        std::mem::size_of::<sop_world::models::avatar::AvatarSurfaceVertex>(),
        12
    );
    assert_eq!(source.draws.len(), f["parts"].as_array().unwrap().len());
    let globals = source.rig.rest_globals();
    for (draw, p) in source.draws.iter().zip(f["parts"].as_array().unwrap()) {
        let attrs = &p["attributes"];
        let positions: Vec<_> = source.vertices[draw.vertices.clone()]
            .iter()
            .flat_map(|v| v.position)
            .collect();
        let normals: Vec<_> = source.vertices[draw.vertices.clone()]
            .iter()
            .flat_map(|v| v.normal)
            .collect();
        let colors: Vec<_> = source.vertices[draw.vertices.clone()]
            .iter()
            .zip(&source.surface[draw.vertices.clone()])
            .flat_map(|(v, s)| [v.color[0], v.color[1], v.color[2], s.alpha])
            .collect();
        let joints: Vec<_> = source.vertices[draw.vertices.clone()]
            .iter()
            .flat_map(|v| v.joints.map(|v| v as f32))
            .collect();
        let weights: Vec<_> = source.vertices[draw.vertices.clone()]
            .iter()
            .flat_map(|v| v.weights)
            .collect();
        let uv: Vec<_> = source.surface[draw.vertices.clone()]
            .iter()
            .flat_map(|v| v.uv)
            .collect();
        for (name, got) in [
            ("position", positions),
            ("normal", normals),
            ("color", colors),
            ("skinIndex", joints),
            ("skinWeight", weights),
            ("uv", uv),
        ] {
            let want = values(&attrs[name]["values"]);
            assert_eq!(got.len(), want.len(), "{name}");
            for (i, (a, b)) in got.iter().zip(want).enumerate() {
                assert!((*a as f64 - b).abs() < 6e-8, "{name} {i}: {a} != {b}");
            }
        }
        let want: Vec<_> = p["indices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as u32 + draw.vertices.start as u32)
            .collect();
        assert_eq!(
            &source.indices[draw.indices.start as usize..draw.indices.end as usize],
            want
        );
        let m = &source.materials[draw.material];
        let want = &p["material"];
        assert_eq!(m.name, want["name"]);
        assert!(m.double_sided);
        assert_eq!(m.roughness, want["roughness"].as_f64().unwrap() as f32);
        assert_eq!(m.metallic, 0.);
        assert_eq!(m.normal_scale, [1., -1.]);
        assert_eq!(source.images[m.color_image].name, want["map"]["name"]);
        assert_eq!(want["map"]["flip_y"], false);
        if let Some(i) = m.normal_image {
            assert_eq!(source.images[i].name, want["normal_map"]["name"]);
        } else {
            assert!(want["normal_map"].is_null());
        }
        assert_eq!(
            m.alpha,
            if want["alpha_test"].as_f64().unwrap() > 0. {
                AvatarAlpha::Mask(0.5)
            } else {
                AvatarAlpha::Opaque
            }
        );
        for (joint, name) in source
            .rig
            .joints
            .iter()
            .zip(p["joints"].as_array().unwrap())
        {
            assert_eq!(source.rig.nodes[*joint].name, name.as_str().unwrap());
        }
        for (matrix, want) in source
            .rig
            .inverse
            .iter()
            .zip(p["bone_inverse"].as_array().unwrap())
        {
            for (a, b) in matrix.to_cols_array().into_iter().zip(values(want)) {
                assert!((a - b).abs() < 1e-10);
            }
        }
        for (a, b) in globals[source.rig.mesh]
            .to_cols_array()
            .into_iter()
            .zip(values(&p["world"]))
        {
            assert!((a - b).abs() < 1e-12, "{a} != {b}");
        }
    }
    assert_eq!(source.images.len(), 5);
    assert_eq!(
        source
            .images
            .iter()
            .map(|i| i.info.rgba_bytes)
            .sum::<usize>(),
        19_573_412
    );
    assert!(source.retained_bytes() < 2 * 1024 * 1024);
    let owner = source.identity();
    assert!(source.owns(&owner));
    let other = AvatarSource::decode(AvatarChoice::new(0).unwrap(), &asset()).unwrap();
    assert!(!other.owns(&owner));
    assert!(AvatarSource::decode(AvatarChoice::new(1).unwrap(), &asset()).is_err());
    assert!(
        Model::decode(&asset(), true).is_err(),
        "generic Model silently admitted unimplemented required avatar extensions"
    );
}
#[test]
fn deterministic_qualified_choice_does_not_consume_city_randomness() {
    for index in 0..14 {
        let c = AvatarChoice::new(index).unwrap();
        assert_eq!(c.index(), index as usize);
        assert_eq!(AvatarChoice::from_seed(index as u32), c);
        assert_eq!(c.female(), index < 7);
    }
    assert!(AvatarChoice::new(14).is_err());
}
