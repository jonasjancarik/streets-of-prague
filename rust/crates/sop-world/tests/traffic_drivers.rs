use sop_world::models::traffic_drivers::{MAX_INPUT_BYTES, PreparedTrafficDrivers};
fn asset() -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/car-drivers.glb"),
    )
    .unwrap()
}
#[test]
fn actual_source_baked_donors_colors_and_seat_heights_are_retained() {
    let p = PreparedTrafficDrivers::decode(&asset()).unwrap();
    assert_eq!(p.donors().len(), 3);
    assert_eq!(p.bytes(), 754_308);
    assert!(p.retained_bytes() < 2 * 1024 * 1024);
    assert_eq!(
        p.donors()
            .iter()
            .map(|d| (d.vertices.len(), d.indices.len()))
            .collect::<Vec<_>>(),
        [(4272, 22239), (5864, 25362), (4621, 22920)]
    );
    for (d, h) in p.donors().iter().zip(p.seats().heights()) {
        assert!(d.vertices.iter().all(|v| v.color[3] == 65535));
        assert_eq!(
            d.vertices
                .iter()
                .map(|v| v.position[1] as f64)
                .fold(f64::NEG_INFINITY, f64::max),
            h
        );
    }
    let root = glam::DMat4::from_rotation_y(0.71)
        * glam::DMat4::from_translation(glam::dvec3(12., 4., -9.));
    for variant in 0..3 {
        let pose = p
            .seats()
            .put_at(
                [-0.12, 0.565, -0.42, 1.38],
                variant,
                variant == 2,
                root,
                None,
            )
            .unwrap();
        assert!(pose.to_cols_array().iter().all(|x| x.is_finite()));
        assert!(pose.determinant() > 0.);
    }
    let other = PreparedTrafficDrivers::decode(&asset()).unwrap();
    assert!(!other.owns(&p.identity()));
    assert!(p.owns(&p.identity()));
}
#[test]
fn source_driver_input_and_container_bounds_fail_closed() {
    assert!(PreparedTrafficDrivers::decode(&[]).is_err());
    assert!(PreparedTrafficDrivers::decode(&vec![0; MAX_INPUT_BYTES + 1]).is_err());
    let bytes = asset();
    let glb = gltf::binary::Glb::from_slice(&bytes).unwrap();
    let root: serde_json::Value = serde_json::from_slice(&glb.json).unwrap();
    let reject = |root: &serde_json::Value| {
        let mut json = serde_json::to_vec(root).unwrap();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let bin = glb.bin.as_deref().unwrap();
        let mut b = Vec::new();
        b.extend_from_slice(b"glTF");
        b.extend_from_slice(&2u32.to_le_bytes());
        b.extend_from_slice(&((28 + json.len() + bin.len()) as u32).to_le_bytes());
        b.extend_from_slice(&(json.len() as u32).to_le_bytes());
        b.extend_from_slice(b"JSON");
        b.extend_from_slice(&json);
        b.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        b.extend_from_slice(b"BIN\0");
        b.extend_from_slice(bin);
        assert!(PreparedTrafficDrivers::decode(&b).is_err());
    };
    let mut j = root.clone();
    j["accessors"][0]["count"] = 20001.into();
    reject(&j);
    let mut j = root.clone();
    j["accessors"][2]["normalized"] = false.into();
    reject(&j);
    let mut j = root.clone();
    j["accessors"][0]["byteOffset"] = u64::MAX.into();
    reject(&j);
    let mut j = root.clone();
    j["nodes"][0]["translation"] = serde_json::json!([1, 0, 0]);
    reject(&j);
    let binary = 28 + glb.json.len();
    let color = &root["accessors"][2];
    let view = &root["bufferViews"][color["bufferView"].as_u64().unwrap() as usize];
    let alpha = binary
        + view["byteOffset"].as_u64().unwrap_or(0) as usize
        + color["byteOffset"].as_u64().unwrap_or(0) as usize
        + 6;
    let mut invalid = bytes.clone();
    invalid[alpha..alpha + 2].copy_from_slice(&0u16.to_le_bytes());
    assert!(PreparedTrafficDrivers::decode(&invalid).is_err());
}
