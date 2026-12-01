use sop_world::{MapIndex, Mesh, TileMetadata, Vertex, asset_hash as canonical_hash, facade_route};
fn inputs() -> (MapIndex, TileMetadata, Vec<u8>) {
    let index=serde_json::from_value(serde_json::json!({"format":2,"area":"test","built":"today","size":[250.,250.],"origin":[0.,0.],"tile":250.,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"step":125.,"n":3},"iprRef":180.})).unwrap();
    let tile=serde_json::from_value(serde_json::json!({"i":0,"j":0,"box":[0.,0.,250.,250.],"ipr":{"triangles":2,"buildings":1}})).unwrap();
    let mut ipr = vec![0; 8];
    ipr[0..4].copy_from_slice(&2u32.to_le_bytes());
    (index, tile, ipr)
}
fn cache(index: &MapIndex, tile: &TileMetadata, ipr: &[u8]) -> Vec<u8> {
    let sha = canonical_hash::sha256(ipr)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let metadata=serde_json::to_vec(&serde_json::json!({"version":1,"area":index.area,"built":index.built,"size":index.size,"origin":index.origin,"bbox":null,"reference":180.,"tile":[0,0],"box":tile.r#box,"ipr_sha256":sha,"ipr_triangles":2,"groups":1,"source_hashes":{"source":"0".repeat(64)},"input_hashes":{"input":sha},"profile":{"test":true}})).unwrap();
    let fields: [Vec<f32>; 12] = [
        vec![0., 0., 0., 1., 0., 0., 0., 1., 0.],
        vec![0., 0., 1., 0., 0., 1., 0., 0., 1.],
        vec![0.3; 9],
        vec![0., 0., 1., 0., 1., 0., 1., 0., 0., 1., 1., 0.],
        vec![0.5; 3],
        vec![0., 0., 2., 0., 0., 0., 2., 0., 0., 0., 2., 0.],
        vec![],
        vec![],
        vec![],
        vec![],
        vec![],
        vec![],
    ];
    let mut b = vec![0; 64];
    b[..8].copy_from_slice(b"SOPFACA1");
    b[8..12].copy_from_slice(&1u32.to_le_bytes());
    b[12..16].copy_from_slice(&(metadata.len() as u32).to_le_bytes());
    b[16..20].copy_from_slice(&1u32.to_le_bytes());
    b[20..24].copy_from_slice(&2u32.to_le_bytes());
    b.extend_from_slice(&metadata);
    b.resize(b.len().div_ceil(4) * 4, 0);
    let at = b.len();
    b.resize(at + 64, 0);
    b[at..at + 4].copy_from_slice(&1u32.to_le_bytes());
    for (i, f) in fields.iter().enumerate() {
        b[at + 4 + i * 4..at + 8 + i * 4].copy_from_slice(&(f.len() as u32).to_le_bytes());
    }
    b.extend_from_slice(&0u32.to_le_bytes());
    for f in fields {
        for x in f {
            b.extend_from_slice(&x.to_le_bytes());
        }
    }
    let len = (b.len() - 64) as u32;
    b[24..28].copy_from_slice(&len.to_le_bytes());
    let h = canonical_hash::sha256(&b[64..]);
    b[32..64].copy_from_slice(&h);
    b
}
#[test]
fn atomic_replacement_keeps_coarse_overhead_and_all_fine_primary() {
    let (i, t, ipr) = inputs();
    let p = facade_route::prepare(&cache(&i, &t, &ipr), &i, &t, &ipr).unwrap();
    p.check_input("input", &ipr).unwrap();
    assert!(p.check_input("input", b"stale").is_err());
    assert!(p.check_input("unknown", &ipr).is_err());
    assert_eq!(p.replacement_parents().collect::<Vec<_>>(), [0]);
    let v = Vertex {
        position: [0.; 3],
        normal: [0., 1., 0.],
        color: [1.; 3],
        uv: [0.; 2],
    };
    let mut mesh = Mesh {
        vertices: vec![v; 6],
        ..Mesh::default()
    };
    let stone = p.apply(&mut mesh).unwrap();
    assert_eq!(mesh.vertices.len(), 6);
    assert_eq!(mesh.visibility.len(), 1);
    assert_eq!(mesh.visibility[0].vertices, 0..3);
    assert!(!mesh.visibility[0].policy.visible(true, false));
    assert!(mesh.visibility[0].policy.visible(false, false));
    assert_eq!(stone.iter().map(|c| c.indices.len()).sum::<usize>(), 3);
    assert!(stone[0].visibility.visible(true, false));
    assert!(!stone[0].visibility.visible(false, false));
    assert_eq!(stone[0].vertices.len(), stone[0].attributes.len());
    let before = bytemuck::cast_slice::<Vertex, u8>(&mesh.vertices).to_vec();
    assert!(p.apply(&mut mesh).is_err());
    assert_eq!(before, bytemuck::cast_slice::<Vertex, u8>(&mesh.vertices));
}
#[test]
fn every_primary_kind_has_one_visible_fine_path() {
    let (i, t, ipr) = inputs();
    for kind in 0..17 {
        let mut b = cache(&i, &t, &ipr);
        let meta = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
        let group = 64 + meta.div_ceil(4) * 4;
        let mut detail = group + 64 + 4;
        for field in 0..5 {
            detail += u32::from_le_bytes(
                b[group + 4 + field * 4..group + 8 + field * 4]
                    .try_into()
                    .unwrap(),
            ) as usize
                * 4;
        }
        for v in 0..3 {
            b[detail + v * 16 + 8..detail + v * 16 + 12]
                .copy_from_slice(&(kind as f32).to_le_bytes());
        }
        let h = canonical_hash::sha256(&b[64..]);
        b[32..64].copy_from_slice(&h);
        let p = facade_route::prepare(&b, &i, &t, &ipr).unwrap();
        assert_eq!(p.triangle_counts()[kind], 1);
        let v = Vertex {
            position: [0.; 3],
            normal: [0., 1., 0.],
            color: [1.; 3],
            uv: [0.; 2],
        };
        let mut mesh = Mesh {
            vertices: vec![v; 6],
            ..Mesh::default()
        };
        let chunks = p.apply(&mut mesh).unwrap();
        let stone = chunks.iter().map(|c| c.indices.len() / 3).sum::<usize>();
        let fallback = (mesh.vertices.len() - 6) / 3;
        assert_eq!(stone + fallback, 1);
        assert_eq!(stone, usize::from((2..=4).contains(&kind)));
        let mut complete = Mesh {
            vertices: vec![v; 6],
            ..Mesh::default()
        };
        let families = p.apply_families(&mut complete).unwrap();
        assert_eq!(
            families
                .iter()
                .filter(|c| c.family == facade_route::FacadeFamily::ShopSign)
                .count(),
            usize::from(kind == 13)
        );
        assert_eq!(
            families
                .iter()
                .filter(|c| c.family == facade_route::FacadeFamily::Paint)
                .count(),
            usize::from(matches!(kind, 11 | 12))
        );
        assert_eq!(
            families
                .iter()
                .filter(|c| c.family == facade_route::FacadeFamily::Finish)
                .count(),
            usize::from(matches!(kind, 7 | 10 | 14 | 16))
        );
        let typed = families
            .iter()
            .map(|c| c.geometry.indices.len() / 3)
            .sum::<usize>();
        assert_eq!(
            typed + (complete.vertices.len() - 6) / 3,
            1,
            "every source primary exactly once"
        );
        assert_eq!(
            families
                .iter()
                .filter(|c| c.family == facade_route::FacadeFamily::Metal)
                .count(),
            usize::from(matches!(kind, 6 | 8 | 15))
        );
        assert_eq!(
            families
                .iter()
                .filter(|c| c.family == facade_route::FacadeFamily::Masonry)
                .count(),
            usize::from(kind == 0)
        );
    }
}
#[test]
fn stale_or_corrupt_cache_rejects_before_mesh_change() {
    let (i, t, ipr) = inputs();
    let mut b = cache(&i, &t, &ipr);
    let n = b.len();
    b[n - 1] ^= 1;
    assert!(facade_route::prepare(&b, &i, &t, &ipr).is_err());
    let mut other = ipr.clone();
    other.push(0);
    assert!(facade_route::prepare(&cache(&i, &t, &ipr), &i, &t, &other).is_err());
}
