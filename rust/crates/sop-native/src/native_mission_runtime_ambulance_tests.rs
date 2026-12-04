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
        let mut runtime = NativeMissionRuntime::new(
            1,
            Progress {
                done: 2.,
                failed: 1.,
                earned: 17.,
            },
            Lang::En,
        )
        .unwrap();
        let scope = runtime.scope().clone();
        runtime
            .stage_ambulance_counter_after_stop(Some(4.))
            .unwrap();
        assert_eq!(runtime.ambulance_done(), Some(4.));
        assert!(
            runtime
                .replace_ambulance_after_stop(Some(4.), None)
                .is_err(),
            "counter-only staging cannot weaken actual catalogue admission"
        );
        let hospitals = Hospitals::prepare(&index, budget).unwrap();
        runtime
            .replace_ambulance_after_stop(Some(4.), Some(hospitals.clone()))
            .unwrap();
        assert!(runtime.scope().same(&scope));
        assert_eq!(runtime.sequence(), 0);
        assert_eq!(
            (
                runtime.progress().done,
                runtime.progress().failed,
                runtime.progress().earned
            ),
            (2., 1., 17.)
        );
        assert_eq!(runtime.ambulance_done(), Some(4.));
        drop(runtime);
        assert_eq!(budget.usage().bytes - before, HOSPITAL_BYTES);
        assert_eq!(hospitals.items().len(), count);
        assert!(hospitals.owns(&index) && !hospitals.owns(&same_data_foreign));
        assert!(hospitals.retained_bytes() + 512 <= HOSPITAL_BYTES);
        let projection = index.projection().unwrap();
        for (h, ([lon, lat], name)) in hospitals.items().iter().zip(sop_app::recovery::HOSPITALS) {
            assert_eq!(h.name, name);
            assert_eq!([h.x, h.y], projection.to_local(lon, lat).unwrap());
        }
        // Streaming::index() exposes this SAME live Arc; a fresh imported
        // seed pays its new owner before releasing the previous catalogue.
        let canonical = index.clone();
        let replacement = Hospitals::prepare(&canonical, budget).unwrap();
        assert!(replacement.owns(&canonical) && !replacement.owns(&same_data_foreign));
        assert_eq!(budget.usage().bytes - before, 2 * HOSPITAL_BYTES);
        drop(replacement);
        assert_eq!(budget.usage().bytes - before, HOSPITAL_BYTES);
        drop(index);
        assert!(hospitals.owns(&canonical));
        drop(canonical);
        assert!(
            hospitals.map.upgrade().is_none(),
            "equal bytes from a different owner cannot extend this map lifetime"
        );
        let escaped = hospitals.clone();
        drop(hospitals);
        assert_eq!(budget.usage().bytes - before, HOSPITAL_BYTES);
        drop(escaped);
        assert_eq!(budget.usage().bytes, before);
    }
}
