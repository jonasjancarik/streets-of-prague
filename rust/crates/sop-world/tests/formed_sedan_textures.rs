use sop_world::{
    asset_hash::sha256,
    models::formed_sedan::textures::{self, InstrumentTexture},
};
use std::io::Read;
fn raw_cache() -> Vec<u8> {
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(
        include_bytes!("../../../assets/sedan-instruments-v1.bin.gz").as_slice(),
    )
    .read_to_end(&mut raw)
    .unwrap();
    raw
}
#[test]
fn actual_source_canvas_has_authored_labels_color_sampler_and_owned_pixels() {
    let t = InstrumentTexture::from_embedded().unwrap();
    let other = InstrumentTexture::from_embedded().unwrap();
    assert!(t.owns(&t.identity()));
    assert!(!t.owns(&other.identity()));
    assert_eq!(t.rgba_top_left().len(), textures::BASE_BYTES);
    assert!(
        t.rgba_top_left()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[3] == 255)
    );
    assert!(t.retained_bytes() < textures::MAX_RETAINED_BYTES);
    assert_eq!(InstrumentTexture::embedded_bytes(), 21751);
    let source = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../src/sedanFinish.ts"),
    )
    .unwrap();
    let raw_hex: String = sha256(&source).iter().map(|b| format!("{b:02x}")).collect();
    assert!(t.matches_source(&raw_hex));
    assert!(!t.matches_source(&"0".repeat(64)));
    assert_eq!(
        t.provenance()["labels"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["text"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "0", "30", "60", "90", "120", "150", "180", "210", "240", "km/h"
        ]
    );
    assert_eq!(t.provenance()["browser"]["product"], "Chrome/158.0.8127.89");
    let c = t.contract();
    assert!(c.srgb && c.clamp_s_and_t && c.linear_min_mag_and_mips && c.flip_y && !c.premultiplied);
    assert_eq!(c.anisotropy, 4);
    let bytes: usize = (0..c.mip_levels)
        .map(|i| {
            let (w, h) = InstrumentTexture::mip_extent(i).unwrap();
            w as usize * h as usize * 4
        })
        .sum();
    assert_eq!(bytes, textures::GPU_MIP_BYTES);
    assert_eq!(InstrumentTexture::mip_extent(9), Some((1, 1)));
    assert_eq!(InstrumentTexture::mip_extent(10), None);
    assert_eq!(InstrumentTexture::mip_extent(u32::MAX), None);
    println!(
        "genuine instrument retainedCPU={} staticGzip={} base={} futureGPUmips={} renderReady=false",
        t.retained_bytes(),
        InstrumentTexture::embedded_bytes(),
        textures::BASE_BYTES,
        textures::GPU_MIP_BYTES
    );
}
#[test]
fn native_upload_flips_exactly_once_and_invalid_destination_is_atomic() {
    let t = InstrumentTexture::from_embedded().unwrap();
    let mut upload = vec![0; textures::BASE_BYTES];
    t.write_flipped_base(&mut upload).unwrap();
    let row = textures::WIDTH as usize * 4;
    for y in 0..textures::HEIGHT as usize {
        assert_eq!(
            &upload[y * row..(y + 1) * row],
            &t.rgba_top_left()
                [(textures::HEIGHT as usize - 1 - y) * row..(textures::HEIGHT as usize - y) * row]
        );
    }
    let mut wrong = [7; 16];
    assert!(t.write_flipped_base(&mut wrong).is_err());
    assert_eq!(wrong, [7; 16]);
}
#[test]
fn noncanonical_pixels_provenance_layout_or_lengths_fail_closed() {
    let original = raw_cache();
    assert!(InstrumentTexture::decode(&original).is_ok());
    for i in [0, 8, 12, 16, 20, 24, 28, 32, 64, original.len() - 1] {
        let mut bad = original.clone();
        bad[i] ^= 1;
        assert!(InstrumentTexture::decode(&bad).is_err(), "byte{i}");
    }
    let mut trailing = original.clone();
    trailing.push(0);
    assert!(InstrumentTexture::decode(&trailing).is_err());
    assert!(InstrumentTexture::decode(&original[..63]).is_err());
    assert!(InstrumentTexture::decode(&vec![0; textures::MAX_CACHE_BYTES + 1]).is_err());
}
