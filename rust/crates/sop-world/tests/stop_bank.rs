use sop_world::{
    asset_hash::sha256,
    models::{
        stop_bank::{Bank, GPU_LIMIT, GPU_UPLOAD_CREDIT, LABEL_SLOTS, PRINT_SLOTS},
        stop_signs::Expected,
    },
    timetables::buses::{Routes, Stops},
};
use std::io::{Read, Seek, SeekFrom};
#[test]
#[ignore = "requires explicit complete Source Canvas bank and actual Praha bus feed"]
fn complete_actual_bank_binds_descriptors_ranges_cancellation_and_fixed_residency() {
    let dir =
        std::path::PathBuf::from(std::env::var_os("SOP_STOP_BANK").expect("explicit full bank"));
    let raw =
        std::fs::read(std::env::var_os("SOP_STOP_SIGNS_BUSES").expect("actual bus feed")).unwrap();
    let routes = Routes::decode(&raw).unwrap();
    let stops = Stops::prepare(&routes);
    let manifest = std::fs::read(dir.join("stop-bank-v2.json")).unwrap();
    let expected = || Expected {
        catalog_sha256: sha256(&raw),
        routes: &routes,
        stops: &stops,
    };
    let bank = Bank::decode(&manifest, expected()).unwrap();
    assert_eq!(bank.signs.len(), 3102);
    assert_eq!((LABEL_SLOTS, PRINT_SLOTS), (32, 16));
    let descriptor = routes.sign_descriptor(&stops.stops[1627]).unwrap();
    assert_eq!(descriptor.name, "Švandovo divadlo");
    assert!(descriptor.routes.iter().any(|r| r.reference == "176"));
    assert_eq!(routes.lines.len(), 602);
    assert!(
        stops
            .stops
            .iter()
            .map(|s| routes.sign_descriptor(s).unwrap().routes.len())
            .max()
            .unwrap()
            > 16
    );
    let mut file = std::fs::File::open(dir.join("stop-images-v2.bin")).unwrap();
    assert_eq!(file.metadata().unwrap().len(), bank.images_bytes);
    let mut read = |id: usize| {
        let i = &bank.images[id];
        let mut bytes = vec![0; i.bytes];
        file.seek(SeekFrom::Start(i.offset)).unwrap();
        file.read_exact(&mut bytes).unwrap();
        bytes
    };
    let distant = bank
        .decode_image(bank.distant, &read(bank.distant), &|| false)
        .unwrap();
    let icon = bank
        .decode_image(bank.icon, &read(bank.icon), &|| false)
        .unwrap();
    let template = bank.template(distant, icon).unwrap();
    assert!(template.owns(&bank.identity()));
    assert!(template.residency());
    assert_eq!(template.visible_capacity(), 32);
    assert_eq!(template.array_capacities(), Some([17, 32, 1]));
    assert!(template.gpu_texture_bytes() + GPU_UPLOAD_CREDIT + 32768 < GPU_LIMIT);
    let id = bank.signs[1627].print;
    let bytes = read(id);
    assert!(bank.decode_image(id, &bytes, &|| true).is_err());
    assert!(
        bank.decode_image(id, &bytes[..bytes.len() - 1], &|| false)
            .is_err()
    );
    let mut corrupt = bytes.clone();
    corrupt[0] ^= 1;
    assert!(bank.decode_image(id, &corrupt, &|| false).is_err());
    let image = bank.decode_image(id, &bytes, &|| false).unwrap();
    assert!(bank.owns_decoded(&image));
    assert!(
        !Bank::decode(&manifest, expected())
            .unwrap()
            .owns_decoded(&image)
    );
    let mut metadata: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
    metadata["signs"][1627]["print"] = serde_json::json!(bank.signs[0].label);
    assert!(Bank::decode(&serde_json::to_vec(&metadata).unwrap(), expected()).is_err());
    metadata = serde_json::from_slice(&manifest).unwrap();
    metadata["images"][1]["offset"] = serde_json::json!(0);
    assert!(Bank::decode(&serde_json::to_vec(&metadata).unwrap(), expected()).is_err());
    println!(
        "Actual full-map Source bank: signs={} images={} compressed={} fixedGPUtextures={} metadataRetained={}",
        bank.signs.len(),
        bank.images.len(),
        bank.images_bytes,
        template.gpu_texture_bytes(),
        bank.retained_bytes()
    );
}
