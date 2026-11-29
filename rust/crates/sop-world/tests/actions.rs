use serde::Deserialize;
use sop_world::models::{ActionSample, Model};
#[derive(Deserialize)]
struct Sample {
    clip: String,
    time: f64,
    from: Option<String>,
    from_time: f64,
    weight: f64,
    rows: [u32; 4],
    mix: [f32; 4],
    vertices: Vec<[f32; 6]>,
}
#[derive(Deserialize)]
struct Golden {
    width: u32,
    rows: u32,
    indices: Vec<u32>,
    samples: Vec<Sample>,
}
fn model() -> Model {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/figures.glb");
    Model::decode(&std::fs::read(p).unwrap(), true).unwrap()
}
#[test]
fn all_source_baked_positions_normals_and_named_action_crossfades_match() {
    let g: Golden = serde_json::from_slice(
        &sop_world::unpack(include_bytes!("../../../tests/fixtures/actions.json.gz")).unwrap(),
    )
    .unwrap();
    let binary = sop_world::unpack(include_bytes!(
        "../../../tests/fixtures/action-atlas.bin.gz"
    ))
    .unwrap();
    assert_eq!(&binary[..4], b"ACT1");
    assert_eq!(
        u32::from_le_bytes(binary[4..8].try_into().unwrap()),
        g.width
    );
    assert_eq!(
        u32::from_le_bytes(binary[8..12].try_into().unwrap()),
        g.rows
    );
    let mut m = model();
    m.prepare_actions().unwrap();
    m.validate_action_atlas(2048).unwrap();
    let atlas = m.baked_actions().unwrap();
    assert_eq!((atlas.width, atlas.rows), (g.width, g.rows));
    assert_eq!(atlas.clip_count(), 30);
    assert_eq!(m.indices, g.indices);
    let expected = binary[16..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect::<Vec<_>>();
    let actual = atlas
        .positions
        .iter()
        .chain(&atlas.normals)
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(expected.len(), actual.len());
    for (i, (got, want)) in actual.iter().zip(&expected).enumerate() {
        assert!(
            (got - want).abs() < 2e-5,
            "atlas component {i}: {got} != {want}"
        );
    }
    for s in g.samples {
        let sample = m
            .action_sample(ActionSample {
                clip: &s.clip,
                time: s.time,
                from: s.from.as_deref(),
                from_time: s.from_time,
                weight: s.weight,
            })
            .unwrap();
        assert_eq!(sample.rows, s.rows, "{} at {} rows", s.clip, s.time);
        for (a, b) in sample.mix.iter().zip(s.mix) {
            assert!((a - b).abs() < 1e-6, "{} weights", s.clip);
        }
        assert_eq!(s.vertices.len(), atlas.width as usize);
        for (i, expected) in s.vertices.iter().enumerate() {
            let (p, n) = atlas.sample_vertex(sample, i).unwrap();
            let actual = [p[0], p[1], p[2], n[0], n[1], n[2]];
            for k in 0..6 {
                assert!(
                    (actual[k] - expected[k]).abs() < 3e-5,
                    "{} time {} from {:?} weight {} vertex {i} component {k}: {} != {}",
                    s.clip,
                    s.time,
                    s.from,
                    s.weight,
                    actual[k],
                    expected[k]
                );
            }
        }
    }
}
#[test]
fn required_banks_validate_preparation_identity_dimensions_and_inputs() {
    let mut m = model();
    assert!(
        m.action_sample(ActionSample {
            clip: "idle",
            time: 0.,
            from: None,
            from_time: 0.,
            weight: 0.
        })
        .is_err()
    );
    m.prepare_actions().unwrap();
    let bytes = m.retained_atlas_bytes();
    assert!(bytes > 12_000_000);
    m.prepare_actions().unwrap();
    assert_eq!(m.retained_atlas_bytes(), bytes);
    assert!(m.validate_action_atlas(256).is_err());
    for (clip, time, weight) in [
        ("absent", 0., 0.),
        ("idle", f64::NAN, 0.),
        ("idle", f64::MAX, 0.),
        ("idle", 0., 1.1),
    ] {
        assert!(
            m.action_sample(ActionSample {
                clip,
                time,
                from: None,
                from_time: 0.,
                weight
            })
            .is_err()
        );
    }
    m.indices.swap(0, 1);
    assert!(m.validate_action_atlas(2048).is_err());
    assert!(m.prepare_actions().is_err());
}
