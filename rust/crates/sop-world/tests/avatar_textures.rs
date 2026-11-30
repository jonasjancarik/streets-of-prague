use serde_json::Value;
use sop_world::models::avatar::texture::{Texture, TextureInfo, TextureSpace};
fn images() -> Vec<(String, Vec<u8>)> {
    let b = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public/rocketbox/female-adult-01.glb"),
    )
    .unwrap();
    let glb = gltf::binary::Glb::from_slice(&b).unwrap();
    let j: Value = serde_json::from_slice(&glb.json).unwrap();
    let bin = glb.bin.unwrap();
    j["images"]
        .as_array()
        .unwrap()
        .iter()
        .map(|im| {
            let v = &j["bufferViews"][im["bufferView"].as_u64().unwrap() as usize];
            let at = v["byteOffset"].as_u64().unwrap() as usize;
            let len = v["byteLength"].as_u64().unwrap() as usize;
            (
                im["name"].as_str().unwrap().to_string(),
                bin[at..at + len].to_vec(),
            )
        })
        .collect()
}
fn space(name: &str) -> TextureSpace {
    if name.contains("_normal.") {
        TextureSpace::LinearNormal
    } else {
        TextureSpace::Srgb
    }
}
fn hash(b: &[u8]) -> String {
    let mut h = 0xcbf29ce484222325u64;
    for &v in b {
        h = (h ^ u64::from(v)).wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}
#[test]
fn every_source_mip_matches_actual_shipped_basis_wasm_rgba32() {
    let f: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/avatar-textures.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    let mut total = 0;
    for ((name, bytes), golden) in images().into_iter().zip(f["images"].as_array().unwrap()) {
        assert_eq!(name, golden["name"]);
        let info = TextureInfo::inspect(&bytes, space(&name)).unwrap();
        let image = Texture::decode(&bytes, space(&name)).unwrap();
        assert_eq!(
            image.levels.len(),
            golden["levels"].as_array().unwrap().len()
        );
        assert_eq!(image.bytes(), info.rgba_bytes);
        for (mip, g) in image
            .levels
            .iter()
            .zip(golden["levels"].as_array().unwrap())
        {
            assert_eq!(u64::from(mip.width), g["width"].as_u64().unwrap());
            assert_eq!(u64::from(mip.height), g["height"].as_u64().unwrap());
            assert_eq!(mip.rgba.len(), g["bytes"].as_u64().unwrap() as usize);
            assert_eq!(
                hash(&mip.rgba),
                g["fnv64"].as_str().unwrap(),
                "{name} {}x{}",
                mip.width,
                mip.height
            );
            for s in g["samples"].as_array().unwrap() {
                let at = s["offset"].as_u64().unwrap() as usize;
                let want: Vec<_> = s["rgba"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_u64().unwrap() as u8)
                    .collect();
                assert_eq!(&mip.rgba[at..at + 4], want);
            }
        }
        total += image.bytes();
    }
    assert_eq!(total, 19_573_412);
}
#[test]
fn malformed_dimensions_ranges_families_and_inflation_are_rejected_in_preflight() {
    for (name, bytes) in images() {
        let role = space(&name);
        let reject = |b: &[u8]| assert!(TextureInfo::inspect(b, role).is_err(), "{name}");
        reject(&bytes[..64]);
        let mut b = bytes.clone();
        b[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
        reject(&b);
        let mut b = bytes.clone();
        b[40..44].copy_from_slice(&0u32.to_le_bytes());
        reject(&b);
        let mut b = bytes.clone();
        b[32..36].copy_from_slice(&1u32.to_le_bytes());
        reject(&b);
        let mut b = bytes.clone();
        b[80..88].copy_from_slice(&u64::MAX.to_le_bytes());
        reject(&b);
        let mut b = bytes.clone();
        b[104..112].copy_from_slice(&bytes[80..88]);
        reject(&b);
        let mut b = bytes.clone();
        b[44..48].copy_from_slice(&3u32.to_le_bytes());
        reject(&b);
        assert!(
            TextureInfo::inspect(
                &bytes,
                if role == TextureSpace::Srgb {
                    TextureSpace::LinearNormal
                } else {
                    TextureSpace::Srgb
                }
            )
            .is_err()
        );
        if role == TextureSpace::LinearNormal {
            let mut b = bytes.clone();
            b[96..104].copy_from_slice(&u64::MAX.to_le_bytes());
            reject(&b);
            let at = u64::from_le_bytes(bytes[80..88].try_into().unwrap()) as usize;
            let mut b = bytes.clone();
            b[at + 4] &= !0x20;
            reject(&b);
            let mut b = bytes.clone();
            b[at + 4] |= 1;
            reject(&b);
            let mut b = bytes.clone();
            b[at + 5] ^= 1;
            reject(&b);
        }
    }
}
