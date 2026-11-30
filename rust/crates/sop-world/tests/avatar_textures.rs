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
#[test]
fn actual_m013_linear_etc1s_npot_and_authored_chains_prepare_without_substitution() {
    use sop_world::models::avatar::{AvatarAppearance, AvatarChoice, AvatarSource, PreparedAvatar};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/rocketbox");
    let asset = std::fs::read(root.join("male-adult-07.glb")).unwrap();
    let source = AvatarSource::decode(AvatarChoice::new(9).unwrap(), &asset).unwrap();
    assert_eq!(source.choice.id(), "male-adult-07");
    assert_eq!(source.images.len(), 4);
    assert_eq!(source.vertices.len(), 2624);
    assert_eq!(source.images[0].info.space, TextureSpace::LinearNormal);
    assert_eq!(
        (source.images[0].info.width, source.images[0].info.height),
        (1024, 1024)
    );
    assert_eq!(
        (source.images[3].info.width, source.images[3].info.height),
        (1280, 1280)
    );
    let textures = source.decode_textures().unwrap();
    let bytes = textures.iter().map(Texture::bytes).sum::<usize>();
    assert!(bytes > 32 * 1024 * 1024 && bytes <= 48 * 1024 * 1024);
    assert_eq!(
        textures[3]
            .levels
            .iter()
            .map(|m| m.width)
            .collect::<Vec<_>>(),
        [1280, 640, 320, 160, 80, 40, 20, 10, 5, 2, 1]
    );
    for (image, decoded) in source.images.iter().zip(&textures) {
        assert_eq!(decoded.space, image.info.space);
        for (l, m) in decoded.levels.iter().enumerate() {
            assert_eq!(
                m.rgba.len(),
                ((image.info.width >> l).max(1) * (image.info.height >> l).max(1) * 4) as usize
            );
        }
        let mut wrong = image.encoded.clone();
        let d = u32::from_le_bytes(wrong[48..52].try_into().unwrap()) as usize;
        wrong[d + 14] = if image.info.space == TextureSpace::Srgb {
            1
        } else {
            2
        };
        assert!(TextureInfo::inspect(&wrong, image.info.space).is_err());
    }
    let body = &source.images[0];
    let mut invalid = body.encoded.clone();
    let d = u32::from_le_bytes(invalid[48..52].try_into().unwrap()) as usize;
    invalid[d + 12] = 166;
    assert!(TextureInfo::inspect(&invalid, TextureSpace::LinearNormal).is_err());
    let mut invalid = body.encoded.clone();
    invalid[72..80].copy_from_slice(&0u64.to_le_bytes());
    assert!(TextureInfo::inspect(&invalid, TextureSpace::LinearNormal).is_err());
    let mut invalid = source.images[3].encoded.clone();
    invalid[40..44].copy_from_slice(&12u32.to_le_bytes());
    assert!(TextureInfo::inspect(&invalid, TextureSpace::Srgb).is_err());
    drop(textures);
    drop(source);
    let bundle = PreparedAvatar::prepare(
        AvatarChoice::new(9).unwrap(),
        &asset,
        &std::fs::read(root.join("clips.bin")).unwrap(),
        &std::fs::read(root.join("actions.bin")).unwrap(),
        AvatarAppearance {
            look: None,
            outfit: -1,
        },
    )
    .unwrap();
    assert_eq!(bundle.source.choice.id(), "male-adult-07");
    assert_eq!(bundle.texture_bytes(), bytes);
    assert!(bundle.retained_bytes() < 64 * 1024 * 1024);
    let controller = bundle.controller(1, 1).unwrap();
    assert!(bundle.retained_bytes() + controller.retained_bytes() < 64 * 1024 * 1024);
    println!(
        "actual choice9 textureRGBA={} bundleCPU={} controllerCPU={}",
        bytes,
        bundle.retained_bytes(),
        controller.retained_bytes()
    );
}

#[test]
fn m013_inactive_morph_admission_rejects_unsupported_overrides_and_accessors() {
    use sop_world::models::{
        Model,
        avatar::{AvatarChoice, AvatarSource},
    };
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public/rocketbox/male-adult-07.glb"),
    )
    .unwrap();
    assert!(Model::decode(&bytes, true).is_err());
    let glb = gltf::binary::Glb::from_slice(&bytes).unwrap();
    let original: Value = serde_json::from_slice(&glb.json).unwrap();
    let mesh_node = original["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .position(|n| n.get("mesh").is_some())
        .unwrap();
    let zero = original["accessors"]
        .as_array()
        .unwrap()
        .iter()
        .position(|a| a.get("bufferView").is_none())
        .unwrap();
    let reject = |root: &Value| {
        let mut json = serde_json::to_vec(root).unwrap();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let bin = glb.bin.as_deref().unwrap();
        let mut packed = Vec::new();
        packed.extend_from_slice(b"glTF");
        packed.extend_from_slice(&2u32.to_le_bytes());
        packed.extend_from_slice(&((28 + json.len() + bin.len()) as u32).to_le_bytes());
        packed.extend_from_slice(&(json.len() as u32).to_le_bytes());
        packed.extend_from_slice(b"JSON");
        packed.extend_from_slice(&json);
        packed.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        packed.extend_from_slice(b"BIN\0");
        packed.extend_from_slice(bin);
        assert!(AvatarSource::decode(AvatarChoice::new(9).unwrap(), &packed).is_err());
    };
    let mut v = original.clone();
    v["meshes"][0]["weights"][0] = serde_json::json!(0.25);
    reject(&v);
    let mut v = original.clone();
    v["nodes"][mesh_node]["weights"] = original["meshes"][0]["weights"].clone();
    v["nodes"][mesh_node]["weights"][0] = serde_json::json!(1);
    reject(&v);
    let mut v = original.clone();
    v["meshes"][0]["weights"] = serde_json::json!([]);
    reject(&v);
    let mut v = original.clone();
    v["accessors"][zero]["count"] = serde_json::json!(1);
    reject(&v);
    let mut v = original.clone();
    v["accessors"][zero]["byteOffset"] = serde_json::json!(4);
    reject(&v);
    let mut v = original.clone();
    v["accessors"][zero]["count"] = serde_json::json!(u64::MAX);
    reject(&v);
    let mut v = original.clone();
    v["accessors"][zero]["sparse"] = serde_json::json!({});
    reject(&v);
    let mut v = original.clone();
    v["meshes"][0]["primitives"][0]["targets"][0] = serde_json::json!({"NORMAL":zero});
    reject(&v);
}
