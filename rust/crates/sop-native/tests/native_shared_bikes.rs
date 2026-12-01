// CPU inputs only; no actor, native readiness, game, GPU or network.
#[allow(dead_code)]
#[path = "../src/native_shared_bikes_data.rs"]
mod native_shared_bikes_data;
use native_shared_bikes_data::*;
use sop_core::{
    network::{GraphBudget, GraphLimits},
    pricing::rental_cost,
};
use std::{path::PathBuf, sync::Arc};
#[test]
fn actual_praha_stations_tariffs_seed_scope_and_source_owner_retire() {
    let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
    let index = Arc::new(
        sop_world::MapIndex::decode(&std::fs::read(data.join("index.json")).unwrap()).unwrap(),
    );
    let raw = std::fs::read(data.join("bikes.json")).unwrap();
    let budget = GraphBudget::new(GraphLimits::default());
    let before = budget.usage().bytes;
    let source = Catalogue::prepare(&index, &raw, &budget, &mut || false).unwrap();
    assert_eq!((source.systems().len(), source.stations().len()), (2, 3191));
    assert!(source.owns_map(&index));
    assert!(!source.owns_map(&Arc::new((*index).clone())));
    assert_eq!(rental_cost(source.systems()[1].plan(), 0.), Ok(1.));
    assert_eq!(rental_cost(source.systems()[0].plan(), 0.), Ok(39.));
    let mut count = 0;
    let mut attempts = 0.;
    source
        .near(-4191.7086831194, 2248.0276864637, 300., |_, s| {
            count += 1;
            attempts += s.initial_left.min(8.);
        })
        .unwrap();
    assert_eq!((count, attempts), (28, 78.));
    let st = source
        .stations()
        .iter()
        .find(|s| s.id == "rekola1368")
        .unwrap();
    assert_eq!((st.x, st.y, st.initial_left), (-4188., 2218.9, 3.));
    let found = source.returned_at(1, [st.x, st.y]).unwrap().unwrap();
    assert_eq!(source.stations()[found].system, 1);
    assert!((source.stations()[found].x - st.x).hypot(source.stations()[found].y - st.y) < 25.);
    assert_eq!(budget.usage().bytes, before + source.retained_bytes());
    drop(source);
    assert_eq!(budget.usage().bytes, before);
    let mut checks = 0;
    assert!(matches!(
        Catalogue::prepare(&index, &raw, &budget, &mut || {
            checks += 1;
            checks >= 5
        }),
        Err(Error::Cancelled)
    ));
    assert_eq!(
        budget.usage().bytes,
        before,
        "partial typed rows never publish a lease"
    );
    assert!(matches!(
        Catalogue::prepare(&index, &raw, &budget, &mut || true),
        Err(Error::Cancelled)
    ));
    assert_eq!(budget.usage().bytes, before);
    let tiny = GraphBudget::new(GraphLimits {
        bytes: 1024,
        ..Default::default()
    });
    assert!(matches!(
        Catalogue::prepare(&index, &raw, &tiny, &mut || false),
        Err(Error::Graph(_))
    ));
    assert_eq!(tiny.usage().bytes, 0);
    let oversized = vec![b' '; MAX_BYTES + 1];
    assert!(matches!(
        Catalogue::prepare(&index, &oversized, &budget, &mut || false),
        Err(Error::Limit(_))
    ));
    assert_eq!(budget.usage().bytes, before);
    let row = "[0,0,0,0,\"actual-id\",\"name\"]";
    let excess = format!(
        "{{\"systems\":[],\"stations\":[{}]}}",
        std::iter::repeat_n(row, 4097).collect::<Vec<_>>().join(",")
    );
    assert!(
        matches!(
            Catalogue::prepare(&index, excess.as_bytes(), &budget, &mut || false),
            Err(Error::Limit(_))
        ),
        "complete array excess is a resource refusal, not truncation/empty success"
    );
    assert_eq!(budget.usage().bytes, before);
}
#[allow(dead_code)]
#[path = "../src/assets.rs"]
mod assets;
#[allow(dead_code)]
#[path = "../src/native_shared_bikes_io.rs"]
mod native_shared_bikes_io;
#[tokio::test]
async fn bounded_actual_feed_io_releases_staging_and_cancelled_or_absent_input_publishes_nothing() {
    use std::sync::atomic::AtomicBool;
    let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
    let index = Arc::new(
        sop_world::MapIndex::decode(&std::fs::read(data.join("index.json")).unwrap()).unwrap(),
    );
    let budget = GraphBudget::new(GraphLimits::default());
    let source = assets::Assets::Local(data.clone());
    let cancelled = Arc::new(AtomicBool::new(true));
    assert!(matches!(
        native_shared_bikes_io::load(&source, index.clone(), budget.clone(), cancelled).await,
        Err(native_shared_bikes_io::Error::Cancelled)
    ));
    assert_eq!(budget.usage().bytes, 0);
    let absent = assets::Assets::Local(data.join("missing-shared-bike-feed"));
    assert!(
        native_shared_bikes_io::load(
            &absent,
            index.clone(),
            budget.clone(),
            Arc::new(AtomicBool::new(false))
        )
        .await
        .unwrap()
        .is_none()
    );
    assert_eq!(budget.usage().bytes, 0);
    let retained = native_shared_bikes_io::load(
        &source,
        index.clone(),
        budget.clone(),
        Arc::new(AtomicBool::new(false)),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(retained.owns_map(&index) && retained.owns_budget(&budget));
    assert_eq!(retained.stations().len(), 3191);
    assert_eq!(budget.usage().bytes, retained.retained_bytes());
    drop(retained);
    assert_eq!(budget.usage().bytes, 0);
    let tiny = GraphBudget::new(GraphLimits {
        bytes: 1024,
        ..Default::default()
    });
    assert!(matches!(
        native_shared_bikes_io::load(
            &source,
            index,
            tiny.clone(),
            Arc::new(AtomicBool::new(false))
        )
        .await,
        Err(native_shared_bikes_io::Error::Budget(_))
    ));
    assert_eq!(tiny.usage().bytes, 0);
}
