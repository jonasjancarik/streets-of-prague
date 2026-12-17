#![cfg(not(target_arch = "wasm32"))]
use sop_world::models::{near_traffic::PreparedNearTraffic, police::PreparedPolice};
#[test]
fn actual_source_forms_preserve_chassis_and_replace_optics() -> anyhow::Result<()> {
    let cars = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/e0af0444/cars.glb"),
    )?;
    let base = PreparedNearTraffic::from_portable(&cars)?;
    let id = base.identity();
    let road = base.with_street_forms(&cars)?;
    assert!(!road.owns(&id));
    for (i, n) in [28708,0,33422,31086,0,31879,31736,33410]
        .into_iter()
        .enumerate()
    {
        assert_eq!(road.fitted(i).is_some(), n != 0);
        if n != 0 {
            assert_eq!(road.bodies()[i].vertices.len(), n);
        }
    }
    assert_eq!(road.fitted(6).unwrap().forward, 2.2110073566436768);
    let police = PreparedPolice::prepare(&cars)?.with_street_forms(&cars)?;
    for (i, n) in [35265, 35481, 35193, 35409].into_iter().enumerate() {
        assert_eq!(police.bodies()[i].vertices.len(), n);
        assert!(police.fitted(i).is_some());
        assert_eq!(police.fitted(i), police.fitted(i & 2));
    }
    assert_eq!(police.distant().len(), 4);
    for (i, n) in [3912, 4128, 4544, 4760].into_iter().enumerate() {
        assert_eq!(police.distant()[i].vertices.len(), n);
        assert_eq!(police.distant()[i].draws.len(), 1);
    }
    assert_ne!(police.fitted(0), police.fitted(2));
    Ok(())
}
