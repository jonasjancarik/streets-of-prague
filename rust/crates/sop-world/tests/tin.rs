use serde::Deserialize;
use sop_world::{tin::File, unpack};
type Sample = (f64, f64, Option<u8>, Option<f64>, i32);
#[derive(Deserialize)]
struct Case {
    key: String,
    file: File,
    triangles: usize,
    kept: usize,
    lost: usize,
    r#ref: f64,
    samples: Vec<Sample>,
    initial: Vec<usize>,
    final_triangles: Vec<u32>,
    final_labels: Vec<u8>,
    final_segments: Vec<u32>,
}
#[derive(Deserialize)]
struct Golden {
    cases: Vec<Case>,
}
#[test]
fn source_tin_payload_and_constrained_mesh() {
    let golden: Golden = serde_json::from_slice(
        &unpack(include_bytes!(
            "../../../tests/fixtures/tin/reference.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    let mut differences = Vec::new();
    for c in golden.cases {
        let encoded = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../../tests/fixtures/tin/{}.tin.bin.gz", c.key)),
        )
        .unwrap();
        let raw = unpack(&encoded).unwrap();
        let f = File::decode(&raw, c.file.r#box).unwrap();
        assert_eq!(f.xy.len(), c.file.xy.len());
        assert!(
            f.xy.iter()
                .flatten()
                .zip(c.file.xy.iter().flatten())
                .all(|(a, b)| (a - b).abs() < 1e-10)
        );
        assert_eq!(f.segs, c.file.segs);
        assert_eq!(f.h.len(), c.file.h.len());
        for (a, b) in f.h.iter().zip(&c.file.h) {
            assert_eq!(a.len(), b.len());
            assert!(
                a.iter()
                    .zip(b)
                    .all(|((sa, ha), (sb, hb))| sa == sb && (ha - hb).abs() < 1e-10)
            );
        }
        let initial = sop_world::tin::delaunay::triangulate(
            &f.xy
                .iter()
                .map(|p| sop_world::tin::delaunay::Point { x: p[0], y: p[1] })
                .collect::<Vec<_>>(),
        );
        assert_eq!(
            initial.triangles, c.initial,
            "{} initial triangle order",
            c.key
        );
        let tin = f.build().unwrap();
        assert_eq!(
            tin.triangles.iter().flatten().copied().collect::<Vec<_>>(),
            c.final_triangles,
            "{} constrained triangle order",
            c.key
        );
        assert_eq!(tin.labels, c.final_labels, "{} side labels", c.key);
        assert_eq!(
            tin.file.segs.iter().flatten().copied().collect::<Vec<_>>(),
            c.final_segments,
            "{} boundary splits",
            c.key
        );
        assert_eq!(tin.triangles.len(), c.triangles, "{} triangles", c.key);
        let mut maximum = 0f64;
        let mut labels = 0;
        let mut missing = 0;
        for (x, y, side, height, label) in c.samples {
            let actual = tin.sample(x, y, side, c.r#ref);
            match (actual, height) {
                (Some(a), Some(b)) => {
                    maximum = maximum.max((a - b).abs());
                }
                (None, None) => {}
                _ => missing += 1,
            }
            if side.is_none() && tin.label_at(x, y).map_or(-1, |l| l as i32) != label {
                labels += 1;
            }
        }
        if tin.kept != c.kept || tin.lost != c.lost || maximum > 1e-5 || labels > 0 || missing > 0 {
            differences.push(format!("{}: constraints {}/{} vs {}/{}, max height {maximum:.9}m, label differences {labels}, missing {missing}",c.key,tin.kept,tin.lost,c.kept,c.lost));
        }
        assert!(tin.mesh(180.).vertices.iter().all(|v| v.normal[1] >= 0.));
    }
    assert!(
        differences.is_empty(),
        "TIN parity differences:\n{}",
        differences.join("\n")
    );
}
#[test]
fn tin_header_counts_references_and_surface_planes_are_checked() {
    let golden: Golden = serde_json::from_slice(
        &unpack(include_bytes!(
            "../../../tests/fixtures/tin/reference.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    let c = &golden.cases[0];
    let raw = unpack(include_bytes!("../../../tests/fixtures/tin/0_0.tin.bin.gz")).unwrap();
    for end in 0..44 {
        assert!(File::decode(&raw[..end], c.file.r#box).is_err());
    }
    for at in [0, 4, 6] {
        let mut b = raw.clone();
        b[at] = 255;
        assert!(File::decode(&b, c.file.r#box).is_err());
    }
    let mut b = raw.clone();
    b[24..28].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(File::decode(&b, c.file.r#box).is_err());
    let mut b = raw.clone();
    b[28..32].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(File::decode(&b, c.file.r#box).is_err());
    let mut b = raw.clone();
    b[44 + 6 * 16 + 16] = 1;
    assert!(File::decode(&b, c.file.r#box).is_err());
    let tin = File::decode(&raw, c.file.r#box).unwrap().build().unwrap();
    let [x, y, _, _] = c.file.r#box;
    let p = [[x + 10., y + 10.], [x + 40., y + 10.], [x + 10., y + 40.]];
    let mut surface = sop_world::Mesh::default();
    tin.surface_triangle(&mut surface, p, [0.2, 0.2, 0.2], 0.05, 180.)
        .unwrap();
    let mut area = 0.;
    for tri in surface.vertices.as_chunks::<3>().0 {
        let a = tri[0].position;
        let b = tri[1].position;
        let c = tri[2].position;
        area += ((b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])).abs() / 2.;
        assert!(tri.iter().all(|v| v.normal[1] > 0.));
    }
    assert!((area - 450.).abs() < 0.1);
    assert!(!surface.vertices.is_empty());
    let mut reverse = p;
    reverse.swap(1, 2);
    let mut reversed = sop_world::Mesh::default();
    tin.surface_triangle(&mut reversed, reverse, [0.2, 0.2, 0.2], 0.05, 180.)
        .unwrap();
    assert_eq!(surface.vertices.len(), reversed.vertices.len());
    assert!(reversed.vertices.iter().all(|v| v.normal[1] > 0.));
}

#[test]
fn tin_manifest_rejects_future_duplicate_and_unknown_tiles() {
    let base = serde_json::json!({"format":2,"area":"fixture","built":"test","size":[10,10],"origin":[0,0],"tile":10,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":10},"tin":{"format":1,"tiles":["0_0"]}});
    let decode = |v: &serde_json::Value| sop_world::MapIndex::decode(v.to_string().as_bytes());
    assert!(decode(&base).is_ok());
    let mut bad = base.clone();
    bad["tin"]["format"] = 2.into();
    assert!(decode(&bad).is_err());
    let mut bad = base.clone();
    bad["tin"]["tiles"] = serde_json::json!(["0_0", "0_0"]);
    assert!(decode(&bad).is_err());
    let mut bad = base;
    bad["tin"]["tiles"] = serde_json::json!(["1_0"]);
    assert!(decode(&bad).is_err());
}
