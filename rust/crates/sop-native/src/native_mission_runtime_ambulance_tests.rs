use super::*;
#[test]
#[ignore = "requires current local Source map indexes; CPU only"]
fn actual_ambulance_hospitals_keep_source_order_map_identity_and_prepaid_lifetime() {
    let graph = sop_core::network::WalkGraph::default();
    let budget = graph.budget();
    for (map, count) in [("praha_now", 8), ("ujezd_now", 0)] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public/data")
            .join(map)
            .join("index.json");
        let bytes = std::fs::read(path).unwrap();
        let index = Arc::new(sop_world::MapIndex::decode(&bytes).unwrap());
        let same_data_foreign = Arc::new(sop_world::MapIndex::decode(&bytes).unwrap());
        let before = budget.usage().bytes;
        let hospitals = Hospitals::prepare(&index, budget).unwrap();
        assert_eq!(budget.usage().bytes - before, HOSPITAL_BYTES);
        assert_eq!(hospitals.items().len(), count);
        assert!(hospitals.owns(&index) && !hospitals.owns(&same_data_foreign));
        assert!(hospitals.retained_bytes() + 512 <= HOSPITAL_BYTES);
        let projection = index.projection().unwrap();
        for (h, ([lon, lat], name)) in hospitals.items().iter().zip(sop_app::recovery::HOSPITALS) {
            assert_eq!(h.name, name);
            assert_eq!([h.x, h.y], projection.to_local(lon, lat).unwrap());
        }
        let escaped = hospitals.clone();
        drop(hospitals);
        assert_eq!(budget.usage().bytes - before, HOSPITAL_BYTES);
        drop(escaped);
        assert_eq!(budget.usage().bytes, before);
    }
}
