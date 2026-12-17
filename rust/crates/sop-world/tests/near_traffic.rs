//! Actual offline source geometry, CPU only. Large generated cache stays local.
use sop_world::models::{
    near_traffic::{MAX_CACHE_BYTES, PreparedNearTraffic},
    traffic::CLASSES,
};
fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}
fn actual() -> (Vec<u8>, Vec<u8>) {
    let cache = std::env::var_os("SOP_NEAR_TRAFFIC_CACHE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root().join(".codex-attachments/cache-e0af0444/near-traffic-v1.bin"));
    (
        std::fs::read(cache).expect("run node scripts/rust-generate-near-traffic.mjs first"),
        std::fs::read(root().join("public/e0af0444/cars.glb")).unwrap(),
    )
}
#[test]
fn malformed_headers_have_no_source_or_geometry_allocation_path() {
    for bytes in [vec![], vec![0; 64], vec![0; MAX_CACHE_BYTES + 1]] {
        assert!(PreparedNearTraffic::decode(&bytes, &[]).is_err());
    }
}
#[test]
#[ignore = "requires optional local cache from actual source CPU generator"]
fn all_twelve_actual_models_preserve_complete_groups_wheels_cabins_and_attributes() {
    let (cache, cars) = actual();
    let p = PreparedNearTraffic::decode(&cache, &cars).unwrap();
    assert_eq!(p.bodies().len(), CLASSES.len());
    assert_eq!(p.bytes(), 11895696);
    let counts = [
        (14212, 57894),
        (14211, 57858),
        (14793, 59934),
        (13078, 52410),
        (19044, 76608),
        (14766, 59802),
        (14468, 58710),
        (14193, 56982),
        (13925, 56730),
        (14487, 58320),
        (13090, 52434),
        (14201, 58158),
    ];
    for ((b, class), (v, i)) in p.bodies().iter().zip(CLASSES).zip(counts) {
        assert_eq!(b.class, class);
        assert_eq!((b.vertices.len(), b.indices.len()), (v, i));
        assert_eq!(b.draws[0].indices.start, 0);
        assert_eq!(b.draws[0].indices.end, b.draws[1].indices.start);
        assert_eq!(b.draws[1].indices.end as usize, b.indices.len());
        assert!(
            b.vertices.iter().any(|v| v.hinge[2] < 0.),
            "actual moving wheels absent"
        );
        assert!(
            b.vertices.iter().any(|v| v.hinge[2] == 13.),
            "actual cabin absent"
        );
        assert_eq!(b.wheel_mounts[1], b.wheel_mounts[5]);
        assert!(b.cabin_layout.len() >= 15);
    }
    assert_ne!(
        p.get(CLASSES[0]).unwrap().wheel_mounts,
        p.get(CLASSES[2]).unwrap().wheel_mounts
    );
    assert!(p.retained_bytes() < 16 * 1024 * 1024);
    println!(
        "near pages encoded={} payload={} retainedCPU={} source-stage={}",
        cache.len(),
        p.bytes(),
        p.retained_bytes(),
        p.provenance.source_stage
    );
}
fn hex(v: [u8; 32]) -> String {
    v.iter().map(|b| format!("{b:02x}")).collect()
}
fn repack(mut json: serde_json::Value, payload: &[u8]) -> Vec<u8> {
    json["payload_sha256"] = hex(sop_world::asset_hash::sha256(payload)).into();
    let json = serde_json::to_vec(&json).unwrap();
    let mut b = vec![0; 64];
    b[..8].copy_from_slice(b"SOPNEAR1");
    for (at, v) in [
        (8, 1),
        (12, json.len() as u32),
        (16, payload.len() as u32),
        (20, CLASSES.len() as u32),
    ] {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&json);
    b.extend_from_slice(payload);
    let hash = sop_world::asset_hash::sha256(&b[64..]);
    b[32..64].copy_from_slice(&hash);
    b
}
#[test]
#[ignore = "requires optional local cache from actual source CPU generator"]
fn source_identity_ranges_groups_indices_and_nonfinite_values_fail_closed() {
    let (cache, cars) = actual();
    let len = u32::from_le_bytes(cache[12..16].try_into().unwrap()) as usize;
    let json: serde_json::Value = serde_json::from_slice(&cache[64..64 + len]).unwrap();
    let payload = &cache[64 + len..];
    let reject = |j: &serde_json::Value, p: &[u8]| {
        assert!(PreparedNearTraffic::decode(&repack(j.clone(), p), &cars).is_err())
    };
    let mut j = json.clone();
    j["bodies"][0]["class"] = "suv".into();
    reject(&j, payload);
    let mut j = json.clone();
    j["bodies"][0]["vertex_count"] = u64::MAX.into();
    reject(&j, payload);
    let mut j = json.clone();
    j["bodies"][0]["groups"][1]["start"] = 0.into();
    reject(&j, payload);
    let mut j = json.clone();
    j["bodies"][0]["wheel_mounts"][1] = 0.into();
    reject(&j, payload);
    let mut j = json.clone();
    j["bodies"][0]["cabin_layout"] = serde_json::json!([]);
    reject(&j, payload);
    let mut j = json.clone();
    j["cars_sha256"] = "é".repeat(32).into();
    reject(&j, payload);
    let mut wrong = cars.clone();
    wrong[0] ^= 1;
    assert!(PreparedNearTraffic::decode(&cache, &wrong).is_err());
    let mut p = payload.to_vec();
    p[..4].copy_from_slice(&f32::NAN.to_le_bytes());
    reject(&json, &p);
    let mut p = payload.to_vec();
    let at = json["bodies"][0]["index_offset"].as_u64().unwrap() as usize;
    p[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    reject(&json, &p);
    let mut p = cache.clone();
    *p.last_mut().unwrap() ^= 1;
    assert!(PreparedNearTraffic::decode(&p, &cars).is_err());
}
