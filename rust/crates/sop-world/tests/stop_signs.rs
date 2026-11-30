use sop_world::{
    asset_hash::sha256,
    models::stop_signs::{Expected, PreparedStopSigns},
    timetables::buses::{Routes, Stops},
};
#[test]
#[ignore = "requires explicit original-Canvas cache and authentic source bus catalog"]
fn actual_194_canvas_cache_keeps_real_czech_labels_geometry_and_source_owners() {
    let bytes =
        std::fs::read(std::env::var_os("SOP_STOP_SIGNS_CACHE").expect("explicit source cache"))
            .unwrap();
    let raw = std::fs::read(
        std::env::var_os("SOP_STOP_SIGNS_BUSES").expect("explicit source bus catalog"),
    )
    .unwrap();
    let mut routes = Routes::decode(&raw).unwrap();
    let stops = Stops::prepare(&routes);
    let input = || Expected {
        catalog_sha256: sha256(&raw),
        routes: &routes,
        stops: &stops,
    };
    let bank = PreparedStopSigns::decode(&bytes, input()).unwrap();
    assert_eq!(bank.map(), "centrum_now");
    assert_eq!((bank.vertices().len(), bank.indices().len()), (344, 516));
    let sign = &bank.signs()[0];
    assert_eq!(sign.name, "Malostranské náměstí");
    assert_eq!(
        stops.stops[sign.key as usize].platform.as_deref(),
        Some("U361Z4P")
    );
    let descriptor = routes
        .sign_descriptor(&stops.stops[sign.key as usize])
        .unwrap();
    assert_eq!(
        (
            descriptor.routes[0].reference.as_str(),
            descriptor.routes[0].destination.as_str()
        ),
        ("194", "Florenc")
    );
    assert_eq!(bank.gpu_texture_bytes(), 3_582_600);
    assert_eq!(
        bank.textures().iter().map(|t| t.rgba.len()).sum::<usize>(),
        2_686_976
    );
    let identity = bank.identity();
    let retained = bank.retained_bytes();
    let clone = bank.clone();
    assert!(clone.owns(&identity));
    assert!(std::ptr::eq(bank.vertices(), clone.vertices()));
    let other = PreparedStopSigns::decode(&bytes, input()).unwrap();
    assert!(!other.owns(&identity));
    assert!(
        PreparedStopSigns::decode(
            &bytes,
            Expected {
                catalog_sha256: [1; 32],
                routes: &routes,
                stops: &stops
            }
        )
        .is_err()
    );
    let mut corrupt = bytes.clone();
    let last = corrupt.len() - 33;
    corrupt[last] ^= 1;
    let end = corrupt.len() - 32;
    let hash = sha256(&corrupt[..end]);
    corrupt[end..].copy_from_slice(&hash);
    assert!(PreparedStopSigns::decode(&corrupt, input()).is_err());
    routes.lines[stops.stops[sign.key as usize].lines[0].line]
        .destination
        .push('!');
    assert!(
        PreparedStopSigns::decode(
            &bytes,
            Expected {
                catalog_sha256: sha256(&raw),
                routes: &routes,
                stops: &stops
            }
        )
        .is_err()
    );
    drop(bank);
    assert_eq!(clone.retained_bytes(), retained);
    assert!(clone.owns(&identity));
    println!(
        "Actual194 source cache: retainedCPU={retained} GPUtextures={} completegeometry=18576",
        clone.gpu_texture_bytes()
    );
}
