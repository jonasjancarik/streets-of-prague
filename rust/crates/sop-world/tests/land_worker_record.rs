#![cfg(all(not(target_arch = "wasm32"), target_endian = "little"))]
use sop_world::{
    Visibility,
    asset_hash::sha256,
    land_use::{Part, Prepared, Vertex, record},
    streaming::TileId,
};
use std::cell::Cell;

const HOME: TileId = TileId(59, 61);
const SOURCE: [u8; 32] = [7; 32];

fn packet() -> Vec<u8> {
    let parts = [3, u16::MAX].map(|layer| Part {
        vertices: [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]]
            .map(|position| Vertex {
                position,
                lay: -0.0,
            })
            .into(),
        indices: vec![0, 1, 2],
        bounds: [[0., 0., 0.], [1., 1., 0.]],
        visibility: Visibility {
            earth_bore: true,
            ..Default::default()
        },
        layer,
    });
    record::encode(&Prepared {
        world: Default::default(),
        tile: HOME,
        source_digest: SOURCE,
        parts: parts.into(),
        stats: Default::default(),
    })
    .unwrap()
}

#[test]
fn exact_room_and_cancellation_between_parts() {
    let raw = packet();
    let hash = sha256(&raw);
    let room = 2 * (size_of::<Part>() + 3 * (size_of::<Vertex>() + size_of::<u32>()));
    let parts = record::decode(&raw, HOME, SOURCE, hash, room, || false).unwrap();
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[1].layer, u16::MAX);
    assert!(parts[0].visibility.earth_bore);
    assert_eq!(parts[0].vertices[1].lay.to_bits(), (-0.0f32).to_bits());
    assert!(record::decode(&raw, HOME, SOURCE, hash, room - 1, || false).is_none());
    for at in 0..4 {
        let calls = Cell::new(0);
        let stopped = || {
            let n = calls.get();
            calls.set(n + 1);
            n == at
        };
        assert!(record::decode(&raw, HOME, SOURCE, hash, room, stopped).is_none());
    }
}

#[test]
fn reject_stale_identity_and_invalid_geometry_even_with_fresh_checksum() {
    let raw = packet();
    let hash = sha256(&raw);
    let room = 4096;
    assert!(record::decode(&raw, TileId(59, 62), SOURCE, hash, room, || false).is_none());
    assert!(record::decode(&raw, HOME, [8; 32], hash, room, || false).is_none());
    assert!(record::decode(&raw, HOME, SOURCE, [0; 32], room, || false).is_none());
    let refused = |v: &[u8]| record::decode(v, HOME, SOURCE, sha256(v), room, || false).is_none();
    for end in 0..raw.len() {
        assert!(refused(&raw[..end]));
    }
    let mut extra = raw.clone();
    extra.push(0);
    assert!(refused(&extra));
    let mut index = raw.clone();
    index[raw.len() - 4..].copy_from_slice(&3u32.to_le_bytes());
    assert!(refused(&index));
    let mut vertex = raw;
    let first = record::HEADER + 35;
    for x in [f32::NAN, 2.0] {
        vertex[first..first + 4].copy_from_slice(&x.to_le_bytes());
        assert!(refused(&vertex));
    }
}
