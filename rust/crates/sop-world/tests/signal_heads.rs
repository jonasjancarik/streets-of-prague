//! Actual committed Source-generated assets; CPU only, no optional caches.
#![allow(dead_code)]
use sop_world::asset_hash;
#[path = "../src/models/signal_heads.rs"]
mod signal_heads;
use signal_heads::*;
#[test]
fn actual_source_parts_atlases_and_materials_are_ready_without_external_assets() {
    let a = PreparedSignalHeads::prepare().unwrap();
    let b = PreparedSignalHeads::prepare().unwrap();
    assert!(a.owns(&a.identity()));
    assert!(!b.owns(&a.identity()));
    assert_eq!(a.vertices().len(), 1371);
    assert_eq!(a.indices().len(), 5064);
    assert!(a.retained_bytes() < 300 * 1024);
    let counts = [
        (40, 72),
        (144, 216),
        (77, 300),
        (48, 72),
        (24, 36),
        (582, 2520),
        (26, 72),
        (404, 1704),
        (26, 72),
    ];
    for (part, (v, i)) in PARTS.into_iter().zip(counts) {
        let m = a.mesh(part);
        assert_eq!((m.vertex_count, m.index_count), (v, i));
        assert_eq!(m.indices().len(), i);
    }
    assert_eq!(a.mesh(Part::Pole).groups.len(), 3);
    assert_eq!(a.mesh(Part::OverviewPedLens).groups.len(), 6);
    assert_eq!(a.atlas(Atlas::Car).1.len(), 65536);
    assert_eq!(a.atlas(Atlas::Pedestrian).1.len(), 131072);
    assert_eq!(
        a.provenance().materials[0].wear.as_ref().unwrap().grime,
        0.85
    );
    assert_eq!(
        a.provenance().materials[5].hook,
        Some(Hook::PedestrianColumns)
    );
}
#[test]
fn corrupt_truncated_or_oversized_caches_cannot_allocate_a_prepared_owner() {
    for bad in [vec![], vec![0; 64], vec![0; MAX_ENCODED_BYTES + 1]] {
        assert!(PreparedSignalHeads::decode(&bad).is_err());
    }
    let bytes = include_bytes!("../../../assets/signal-heads-v1.bin.gz");
    assert!(PreparedSignalHeads::decode(&bytes[..bytes.len() - 3]).is_err());
    let mut changed = bytes.to_vec();
    let n = changed.len() / 2;
    changed[n] ^= 1;
    assert!(PreparedSignalHeads::decode(&changed).is_err());
    let mut trailing = bytes.to_vec();
    trailing.push(0);
    assert!(PreparedSignalHeads::decode(&trailing).is_err());
}
