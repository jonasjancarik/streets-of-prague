use serde_json::{Value, json};
use sop_world::{
    geo::LocalProjection,
    landmark_roofs::{IDENTITY, LandmarkRoofs, Matrix, custom_placement},
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! { static HEAP: Cell<Option<usize>> = const { Cell::new(None) }; }
struct Counted;
fn count() {
    let _ = HEAP.try_with(|v| {
        if let Some(n) = v.get() {
            v.set(Some(n + 1));
        }
    });
}
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        count();
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Counted = Counted;
fn fixture() -> Value {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/landmark-roofs.json.gz"
        ))
        .unwrap(),
    )
    .unwrap()
}
fn numbers<const N: usize>(v: &Value) -> [f64; N] {
    std::array::from_fn(|i| v[i].as_f64().unwrap())
}
fn bytes(row: &Value) -> Vec<u8> {
    if let Some(path) = row["path"].as_str() {
        std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../public")
                .join(path),
        )
        .unwrap()
    } else {
        row["bytes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as u8)
            .collect()
    }
}
#[test]
fn actual_selected_landmark_glbs_bounds_and_source_roof_queries() {
    let f = fixture();
    let projection = LocalProjection::new(numbers(&f["bbox"])).unwrap();
    let mut count = 0;
    let mut maximum: f64 = 0.;
    let mut maximum_bytes = 0;
    for row in f["cases"].as_array().unwrap() {
        let b = bytes(row);
        assert_eq!(b.len(), row["asset_bytes"].as_u64().unwrap() as usize);
        let scene: Matrix = numbers(&row["scene"]);
        if let Some(name) = row["custom"].as_str() {
            let (file, matrix) =
                custom_placement(name, &projection, f["ipr_ref"].as_f64().unwrap())
                    .unwrap()
                    .unwrap();
            assert_eq!(file, row["path"].as_str().unwrap());
            for (a, b) in matrix.into_iter().zip(scene) {
                assert!((a - b).abs() < 2e-8, "custom placement {name}: {a} != {b}");
            }
        }
        let roofs =
            LandmarkRoofs::decode(&b, scene).unwrap_or_else(|e| panic!("{}: {e:#}", row["label"]));
        maximum_bytes = maximum_bytes.max(roofs.retained_bytes());
        let parts = row["parts"].as_array().unwrap();
        assert_eq!(
            roofs.expanded_vertices(),
            parts
                .iter()
                .map(|p| p["vertices"].as_u64().unwrap() as usize)
                .sum::<usize>()
        );
        let actual: Vec<_> = roofs.part_bounds().collect();
        assert_eq!(actual.len(), parts.len());
        for (a, b) in actual.iter().zip(parts) {
            for side in 0..2 {
                for axis in 0..3 {
                    assert!(
                        (a[side][axis] - b["bounds"][side][axis].as_f64().unwrap()).abs() < 2e-10,
                        "{} bounds mismatch",
                        row["label"]
                    );
                }
            }
        }
        let probes: Vec<_> = row["probes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    p[0].as_f64().unwrap(),
                    p[1].as_f64().unwrap(),
                    p[2].as_f64().unwrap_or(f64::NEG_INFINITY),
                )
            })
            .collect();
        HEAP.with(|v| v.set(Some(0)));
        for &(x, y, want) in &probes {
            let got = roofs.at(x, y);
            count += 1;
            if want.is_finite() {
                maximum = maximum.max((got - want).abs());
                assert!(
                    (got - want).abs() < 1e-9,
                    "{} roof ({x},{y}): {got} != {want}",
                    row["label"]
                );
            } else {
                assert_eq!(got, want, "{} roof ({x},{y})", row["label"]);
            }
        }
        assert_eq!(
            HEAP.with(|v| v.replace(None)),
            Some(0),
            "prepared roof queries allocated/freed"
        );
        assert_eq!(roofs.at(f64::NAN, 0.), f64::NEG_INFINITY);
    }
    assert_eq!(f["cases"].as_array().unwrap().len(), 26);
    assert_eq!(count, 41478);
    assert!(
        custom_placement("unknown", &projection, 180.)
            .unwrap()
            .is_none()
    );
    println!(
        "{count} exact source roof queries; maximum height error {maximum}; maximum retained asset {maximum_bytes} bytes"
    );
}
fn pack(json: &Value, bin: &[u8]) -> Vec<u8> {
    let mut j = serde_json::to_vec(json).unwrap();
    while !j.len().is_multiple_of(4) {
        j.push(b' ');
    }
    let mut b = bin.to_vec();
    while !b.len().is_multiple_of(4) {
        b.push(0);
    }
    let mut out = Vec::new();
    for word in [
        0x46546c67,
        2,
        (28 + j.len() + b.len()) as u32,
        j.len() as u32,
        0x4e4f534a,
    ] {
        out.extend(word.to_le_bytes());
    }
    out.extend(j);
    out.extend((b.len() as u32).to_le_bytes());
    out.extend(0x004e4942u32.to_le_bytes());
    out.extend(b);
    out
}
#[test]
fn unsupported_or_malformed_geometry_is_not_certified_empty_roof_coverage() {
    let f = fixture();
    let b = bytes(
        f["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["label"] == "synthetic:false:false")
            .unwrap(),
    );
    let glb = gltf::binary::Glb::from_slice(&b).unwrap();
    let base: Value = serde_json::from_slice(&glb.json).unwrap();
    let bin = glb.bin.unwrap();
    for edit in 0..16 {
        let mut j = base.clone();
        match edit {
            0 => j["nodes"][1]["matrix"] = json!(IDENTITY),
            1 => j["nodes"][1]["skin"] = json!(0),
            2 => j["meshes"][0]["primitives"][0]["mode"] = json!(1),
            3 => j["meshes"][0]["primitives"][0]["targets"] = json!([]),
            4 => j["accessors"][0]["count"] = json!(u64::MAX),
            5 => j["accessors"][0]["sparse"] = json!({}),
            6 => j["accessors"][0]["min"] = json!([3., 3., 3.]),
            7 => j["bufferViews"][0]["byteStride"] = json!(1),
            8 => j["bufferViews"][0]["byteLength"] = json!(u64::MAX),
            9 => j["buffers"][0]["uri"] = json!("other.bin"),
            10 => j["nodes"][1]["children"] = json!([0]),
            11 => j["scenes"][0]["nodes"] = json!([0, 1]),
            12 => j["extensionsRequired"] = json!(["KHR_draco_mesh_compression"]),
            13 => j["nodes"][1]["extensions"] = json!({"EXT_mesh_gpu_instancing":{}}),
            14 => j["scene"] = json!(1),
            15 => j["accessors"][0]["componentType"] = json!(5120),
            _ => unreachable!(),
        }
        assert!(
            LandmarkRoofs::decode(&pack(&j, &bin), IDENTITY).is_err(),
            "malformed profile {edit} admitted"
        );
    }
    let mut bad = bin.to_vec();
    let offset = base["bufferViews"][1]["byteOffset"].as_u64().unwrap() as usize;
    bad[offset..offset + 2].copy_from_slice(&65535u16.to_le_bytes());
    assert!(LandmarkRoofs::decode(&pack(&base, &bad), IDENTITY).is_err());
    let mut matrix = IDENTITY;
    matrix[0] = f64::INFINITY;
    assert!(LandmarkRoofs::decode(&b, matrix).is_err());
    assert!(LandmarkRoofs::decode(&vec![0; sop_world::MAX_ASSET_BYTES + 1], IDENTITY).is_err());
}
