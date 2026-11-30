use serde_json::Value;
use sop_world::models::avatar::{AvatarChoice, AvatarClips, AvatarKeys, AvatarSource};
fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/rocketbox")
}
fn data(name: &str) -> Vec<u8> {
    std::fs::read(root().join(name)).unwrap()
}
fn packed(got: &[f32], want: &Value, label: &str) {
    assert_eq!(
        got.len(),
        want["count"].as_u64().unwrap() as usize,
        "{label}"
    );
    let mut hash = 0xcbf29ce484222325u64;
    for b in got.iter().flat_map(|v| v.to_le_bytes()) {
        hash = (hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
    }
    assert_eq!(
        format!("{hash:016x}"),
        want["fnv64"].as_str().unwrap(),
        "{label}"
    );
    for (key, values) in [
        ("head", &got[..got.len().min(8)]),
        ("tail", &got[got.len().saturating_sub(8)..]),
    ] {
        let expected: Vec<_> = want[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_f64().unwrap() as f32)
            .collect();
        assert_eq!(values, expected, "{label} {key}");
    }
}
#[test]
fn fitted_tracks_match_actual_source_reader_inplace_and_sex_specific_actions() {
    let fixture: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/avatar-clips.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    let motion = data("clips.bin");
    let actions = data("actions.bin");
    for (index, case) in [0, 11]
        .into_iter()
        .zip(fixture["cases"].as_array().unwrap())
    {
        let choice = AvatarChoice::new(index).unwrap();
        let source =
            AvatarSource::decode(choice, &data(&(choice.id().to_string() + ".glb"))).unwrap();
        let clips = AvatarClips::prepare(&source, &motion, &actions).unwrap();
        assert!(clips.owns(&source));
        assert_eq!(clips.clips.len(), case["clips"].as_array().unwrap().len());
        assert_eq!(clips.contact_phase, case["contact_phase"].as_f64().unwrap());
        for (i, key) in ["walk", "jog", "run"].into_iter().enumerate() {
            assert!((clips.stride[i] - case["stride"][key].as_f64().unwrap()).abs() < 1e-12);
        }
        for (a, b) in clips
            .seated_hips
            .iter()
            .zip(case["seated_hips"].as_array().unwrap())
        {
            assert!((*a - b.as_f64().unwrap()).abs() < 1e-12);
        }
        for (c, want) in clips.clips.iter().zip(case["clips"].as_array().unwrap()) {
            assert_eq!(c.key, want["key"]);
            assert_eq!(c.name, want["name"]);
            assert!((c.duration - want["duration"].as_f64().unwrap()).abs() < 1e-12);
            assert_eq!(
                c.tracks.len(),
                want["tracks"].as_array().unwrap().len(),
                "{} tracks",
                c.key
            );
            for (t, want) in c.tracks.iter().zip(want["tracks"].as_array().unwrap()) {
                let (property, got) = match &t.keys {
                    AvatarKeys::Position(v) => {
                        ("position", v.iter().flatten().copied().collect::<Vec<_>>())
                    }
                    AvatarKeys::Rotation(v) => {
                        ("quaternion", v.iter().flatten().copied().collect())
                    }
                };
                assert_eq!(
                    format!("{}.{}", source.rig.nodes[t.node].name, property),
                    want["name"]
                );
                let label = format!("{} {}", c.key, want["name"]);
                packed(&got, &want["values"], &label);
                packed(c.times(t), &want["times"], &label);
            }
        }
        assert!(clips.retained_bytes() < 8 * 1024 * 1024);
        if index == 11 {
            assert!(source.draws.iter().all(|d| !d.vertex_colors));
            assert!(source.vertices.iter().all(|v| v.color == [1.; 3]));
        }
    }
}
fn repack_header(bytes: &[u8], change: impl FnOnce(&mut Value)) -> Vec<u8> {
    let n = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
    let mut header: Value = serde_json::from_slice(&bytes[4..4 + n]).unwrap();
    change(&mut header);
    let mut json = serde_json::to_vec(&header).unwrap();
    if !json.len().is_multiple_of(2) {
        json.push(b' ');
    }
    let mut out = (json.len() as u32).to_le_bytes().to_vec();
    out.extend(json);
    out.extend_from_slice(&bytes[4 + n..]);
    out
}
#[test]
fn malformed_clip_metadata_ranges_and_joint_bindings_fail_before_ready() {
    let source =
        AvatarSource::decode(AvatarChoice::new(0).unwrap(), &data("female-adult-01.glb")).unwrap();
    let motion = data("clips.bin");
    let actions = data("actions.bin");
    let reject = |m: &[u8]| assert!(AvatarClips::prepare(&source, m, &actions).is_err());
    reject(&motion[..3]);
    reject(&motion[..motion.len() - 2]);
    let mut trailing = motion.clone();
    trailing.extend_from_slice(&[0, 0]);
    reject(&trailing);
    reject(&repack_header(&motion, |h| {
        h["clips"][0]["frames"] = Value::from(u64::MAX)
    }));
    reject(&repack_header(&motion, |h| {
        h["clips"][0]["fps"] = Value::from(0)
    }));
    reject(&repack_header(&motion, |h| {
        h["clips"][0]["joints"][0] = Value::from("Missing_Bone")
    }));
    reject(&repack_header(&motion, |h| {
        h["clips"][0]["joints"][0] = h["clips"][0]["joints"][1].clone()
    }));
    reject(&repack_header(&motion, |h| {
        h["clips"][1]["name"] = h["clips"][0]["name"].clone()
    }));
    reject(&repack_header(&motion, |h| {
        h["clips"][0]["frames"] = Value::from(2049)
    }));
    let header_len = u32::from_le_bytes(motion[..4].try_into().unwrap()) as usize;
    let header: Value = serde_json::from_slice(&motion[4..4 + header_len]).unwrap();
    let first_quat = 4 + header_len + header["clips"][0]["frames"].as_u64().unwrap() as usize * 6;
    let mut corrupt = motion.clone();
    corrupt[first_quat..first_quat + 8].fill(0);
    reject(&corrupt);
    let other =
        AvatarSource::decode(AvatarChoice::new(0).unwrap(), &data("female-adult-01.glb")).unwrap();
    let clips = AvatarClips::prepare(&source, &motion, &actions).unwrap();
    assert!(!clips.owns(&other));
}
