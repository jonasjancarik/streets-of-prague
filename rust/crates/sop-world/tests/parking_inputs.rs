use anyhow::Result;
use sop_world::{
    AssetSource, MapIndex, TileMetadata, asset_hash,
    parking_inputs::Missing,
    streaming::{Budget, Cache, Demand, TileId},
    tile_job::TileBytes,
};
use std::{collections::BTreeMap, sync::Arc};

fn immediate<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(v) => v,
        _ => panic!("synchronous memory fixture yielded"),
    }
}
fn actual() -> (Arc<MapIndex>, Vec<u8>) {
    (
        Arc::new(
            MapIndex::decode(include_bytes!(
                "../../../tests/fixtures/ujezd/parking-index.json"
            ))
            .unwrap(),
        ),
        sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/ujezd/2_2.parking-source.json.gz"
        ))
        .unwrap(),
    )
}
#[test]
fn complete_actual_ujezd_2_2_fields_keep_order_and_exact_revision_owner() {
    let (index, json) = actual();
    let tile = TileMetadata::decode(&json, &index, 2, 2).unwrap();
    let receipt = tile.prepare_parking_inputs(index.clone(), &json).unwrap();
    assert_eq!(receipt.tile(), TileId(2, 2));
    assert_eq!(receipt.bounds(), [-108.45, -56.12, 141.55, 193.88]);
    assert_eq!(receipt.json_sha256(), asset_hash::sha256(&json));
    assert!(receipt.owns_index(&index));
    assert!(!receipt.owns_index(&Arc::new((*index).clone())));
    let second = tile.prepare_parking_inputs(index, &json).unwrap();
    assert!(!receipt.same_owner(&second));
    let p = receipt.inputs();
    assert_eq!(p.lots.as_ref().unwrap().len(), 15);
    assert_eq!(p.sections.as_ref().unwrap().len(), 15);
    assert_eq!(p.drives.as_ref().unwrap().len(), 0);
    assert_eq!(p.rails.len(), 6);
    assert_eq!(p.passages.as_ref().unwrap().len(), 0);
    assert_eq!(p.lots.as_ref().unwrap()[0].rings[0][0], [-21.93, 193.88]);
    assert_eq!(p.lots.as_ref().unwrap()[0].o, None);
    let section = &p.sections.as_ref().unwrap()[0];
    assert_eq!((&*section.code, &*section.category), ("P1-0156", "RES"));
    assert_eq!(
        (
            section.spaces,
            section.occ_day,
            section.occ_night,
            section.share
        ),
        (18., Some(96.), Some(96.), Some(1.))
    );
    assert_eq!(p.rails[0].pts, [[76.71, -27.63], [141.55, -24.93]]);
    assert_eq!(
        receipt.missing(),
        [
            Missing::Land,
            Missing::Posts,
            Missing::NoParking,
            Missing::NeighborInputs,
            Missing::ShadeReceipt
        ]
    );
    assert!(receipt.retained_bytes() > 5000 && receipt.retained_bytes() < json.len() * 16);
    let life = receipt.lifetime();
    assert!(!life.retired());
    drop(receipt);
    assert!(life.retired());
    assert!(!second.lifetime().retired());
}

struct Memory(BTreeMap<String, Vec<u8>>);
impl AssetSource for Memory {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        Ok(self
            .0
            .get(p)
            .ok_or_else(|| anyhow::anyhow!("absent fixture {p}"))?
            .clone())
    }
}
fn tiny(value: serde_json::Value) -> (Arc<MapIndex>, Memory) {
    let index = Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"test","size":[20,20],"origin":[0,0],"tile":20,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":3,"step":10,"unit":0.01}}"#).unwrap());
    let mut files = BTreeMap::new();
    files.insert("tiles/0_0.json".into(), serde_json::to_vec(&value).unwrap());
    files.insert(
        "tiles/0_0.height.bin".into(),
        [18000u16; 9]
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .collect(),
    );
    (index, Memory(files))
}
fn minimal() -> serde_json::Value {
    serde_json::json!({
        "i":0,"j":0,"box":[0,0,20,20],"roads":{},"areas":{},
        "buildings":[],"walls":[],"rails":[]
    })
}
#[test]
fn optional_source_fallback_and_fractional_scalars_are_not_rewritten() {
    let (index, source) = tiny(minimal());
    let json = &source.0["tiles/0_0.json"];
    let tile = TileMetadata::decode(json, &index, 0, 0).unwrap();
    assert!(
        tile.prepare_parking_inputs(index.clone(), json)
            .unwrap()
            .inputs()
            .lots
            .is_none()
    );
    let mut value = minimal();
    value["lots"] = serde_json::json!([]);
    value["sections"] = serde_json::json!([{"code":"P5-1","category":"MIX","spaces":2.5,"share":0.375,"occDay":102.25,"polys":[]}]);
    value["drives"] = serde_json::json!([{"x":2.5,"y":3.25,"h":0.125,"g":1}]);
    let json = serde_json::to_vec(&value).unwrap();
    let receipt = tile.prepare_parking_inputs(index, &json).unwrap();
    assert!(receipt.inputs().lots.as_ref().unwrap().is_empty());
    let s = &receipt.inputs().sections.as_ref().unwrap()[0];
    assert_eq!(
        (s.spaces, s.share, s.occ_day),
        (2.5, Some(0.375), Some(102.25))
    );
    assert_eq!(receipt.inputs().drives.as_ref().unwrap()[0].g, Some(1.));
}
#[test]
fn actual_areas_fallback_and_original_demand_records_keep_source_selection() {
    let (index, _) = tiny(minimal());
    let ring = serde_json::json!([[2., 2.], [18., 2.], [18., 18.], [2., 18.], [2., 2.]]);
    let mut value = minimal();
    value["areas"] = serde_json::json!({"parking":[[ring.clone()]]});
    value["buildings"] = serde_json::json!([
        {"id":"way/1","kind":"apartments","h":15.,"rings":[ring.clone()]},
        {"id":"way/2","kind":"office","h":20.,"minh":3.,"rings":[ring.clone()]}
    ]);
    let json = serde_json::to_vec(&value).unwrap();
    let tile = TileMetadata::decode(&json, &index, 0, 0).unwrap();
    let receipt = tile.prepare_parking_inputs(index.clone(), &json).unwrap();
    let lots = receipt.inputs().effective_lots().collect::<Vec<_>>();
    assert_eq!(lots.len(), 1);
    assert_eq!((lots[0].orientation, lots[0].inner), (None, None));
    assert!(std::ptr::eq(
        lots[0].rings,
        &receipt.inputs().areas.parking.as_ref().unwrap()[0]
    ));
    let buildings = receipt.inputs().demand_buildings().collect::<Vec<_>>();
    assert_eq!(buildings.len(), 1);
    assert_eq!(
        (
            buildings[0].id.as_deref(),
            buildings[0].kind.as_str(),
            buildings[0].h
        ),
        (Some("way/1"), "apartments", 15.)
    );
    let fallback_bytes = receipt.retained_bytes();
    // JS [] is truthy: explicitly empty lots disables the genuine fallback.
    value["lots"] = serde_json::json!([]);
    let json = serde_json::to_vec(&value).unwrap();
    let empty = tile.prepare_parking_inputs(index.clone(), &json).unwrap();
    assert_eq!(empty.inputs().effective_lots().count(), 0);
    assert_eq!(empty.inputs().areas.parking.as_ref().unwrap().len(), 1);
    assert!(empty.retained_bytes() >= fallback_bytes);
    // Explicit mapped lots keep their authored order/orientation/inner marker.
    value["lots"] = serde_json::json!([{"o":"diagonal","rings":[ring],"i":1}]);
    let json = serde_json::to_vec(&value).unwrap();
    let mapped = tile.prepare_parking_inputs(index, &json).unwrap();
    let selected = mapped.inputs().effective_lots().next().unwrap();
    assert_eq!(
        (selected.orientation, selected.inner),
        (Some("diagonal"), Some(1.))
    );
}
#[test]
fn actual_source_ujezd_offers_preserve_lot_kerb_order_and_prepaid_output() {
    let (index, json) = actual();
    let tile = TileMetadata::decode(&json, &index, 2, 2).unwrap();
    let receipt = tile.prepare_parking_inputs(index, &json).unwrap();
    let input = sop_world::navigation::Input::prepare(&tile).unwrap();
    let mut graph = sop_core::network::DriveGraph::default();
    let batch = graph.add_batch(input.drive).unwrap();
    let offers = sop_world::parking_inputs::offers::prepare(
        receipt.inputs(),
        batch.edges(),
        4 * 1024 * 1024,
    )
    .unwrap();
    // DriveGraph.add + parking.ts slots() on this tile, with offsets taken
    // from the surveyed carriageway middle. 230 lots precede 61 kerb offers.
    // This precedes both car construction and the pavement fallback.
    assert_eq!((offers.lot_count, offers.slots.len()), (230, 291));
    let b = receipt.bounds();
    assert_eq!(
        offers
            .slots
            .iter()
            .filter(|s| s.point[0] >= b[0]
                && s.point[0] < b[2]
                && s.point[1] >= b[1]
                && s.point[1] < b[3])
            .count(),
        273
    );
    assert!(offers.slots[..offers.lot_count].iter().all(|s| s.lot));
    assert!(offers.slots[offers.lot_count..].iter().all(|s| !s.lot));
    let first = offers.slots[0];
    assert_eq!(first.point[0], -64.23);
    assert!((first.point[1] - 190.78264150943397).abs() < 1e-10);
    assert_eq!(first.heading, std::f64::consts::FRAC_PI_2);
    let last = offers.slots.last().unwrap();
    assert!((last.point[0] - 72.98139817323967).abs() < 1e-10);
    assert!((last.point[1] + 62.911111953887215).abs() < 1e-10);
    assert!((last.heading - 1.6233793884058383).abs() < 1e-10);
    assert!(last.with_traffic && !last.bay);
    assert!(
        sop_world::parking_inputs::offers::prepare(receipt.inputs(), batch.edges(), 0).is_err()
    );
    assert!(offers.retained_bytes() < 64 * 1024);
}
#[test]
fn schema_identity_and_limits_refuse_whole_receipt() {
    let (index, json) = actual();
    let tile = TileMetadata::decode(&json, &index, 2, 2).unwrap();
    for (field, value) in [
        ("i", serde_json::json!(3)),
        ("rails", serde_json::Value::Null),
        (
            "lots",
            serde_json::json!([{"o":"parallel","rings":[],"i":1}]),
        ),
        (
            "sections",
            serde_json::json!([{"code":"x".repeat(4097),"category":"RES","spaces":1,"polys":[]}]),
        ),
    ] {
        let mut v: serde_json::Value = serde_json::from_slice(&json).unwrap();
        v[field] = value;
        assert!(
            tile.prepare_parking_inputs(index.clone(), &serde_json::to_vec(&v).unwrap())
                .is_err(),
            "{field}"
        );
    }
    let mut deep = minimal();
    let mut nested = serde_json::json!(0);
    for _ in 0..65 {
        nested = serde_json::json!([nested]);
    }
    deep["unused"] = nested;
    let (small, _) = tiny(minimal());
    let tile: TileMetadata = serde_json::from_value(minimal()).unwrap();
    assert!(
        tile.prepare_parking_inputs(small.clone(), &serde_json::to_vec(&deep).unwrap())
            .is_err()
    );
    let mut many = minimal();
    many["rails"] = serde_json::json!(vec![serde_json::json!({"pts":[]}); 65537]);
    assert!(
        tile.prepare_parking_inputs(small, &serde_json::to_vec(&many).unwrap())
            .is_err()
    );
}
#[test]
fn actual_cold_job_accounts_receipt_and_cache_retirement_drops_it() {
    let (index, source) = tiny(minimal());
    let bytes = immediate(TileBytes::fetch(&source, &index, TileId(0, 0))).unwrap();
    let prepared = bytes.build(index.clone()).unwrap();
    let receipt = prepared.parking.as_ref().unwrap();
    assert!(receipt.owns_index(&index));
    assert!(
        prepared.cpu_budget_bytes
            > receipt.retained_bytes() + source.0["tiles/0_0.json"].len() * 16
    );
    let lifetime = receipt.lifetime();
    let mut cache = Cache::new(Budget::default()).unwrap();
    cache
        .reconcile([Demand { cpu_required: false, gpu_requested: true,
            tile: TileId(0, 0),
            priority: 0,
            required: true,
        }])
        .unwrap();
    let ticket = cache.requests()[0];
    let count = prepared.cpu_budget_bytes;
    assert!(cache.finish(ticket, Ok((prepared, count))));
    assert_eq!(cache.counts().cpu_bytes, count);
    assert!(!lifetime.retired());
    cache.reconcile([]).unwrap();
    assert!(lifetime.retired());
    assert_eq!(cache.counts().cpu_bytes, 0);
    // Rails are mandatory for the tile itself. A malformed parking-only
    // field must still give an error receipt while the tile stays usable.
    let mut malformed = minimal();
    malformed["sections"] = serde_json::json!([{"code":"x".repeat(4097),"category":"RES","spaces":1,"polys":[]}]);
    let (index, source) = tiny(malformed);
    let prepared = immediate(TileBytes::fetch(&source, &index, TileId(0, 0)))
        .unwrap()
        .build(index)
        .unwrap();
    assert!(prepared.parking.is_err());
    assert!(!prepared.world.tiles.is_empty());
}
#[test]
fn accepted_recipe_witness_does_not_keep_retired_world_or_retarget_replacement() {
    use sop_world::parking_inputs::context::Home;
    fn page(index: &Arc<MapIndex>, source: &Memory) -> sop_world::tile_job::PreparedTile {
        immediate(TileBytes::fetch(source, index, TileId(0, 0)))
            .unwrap()
            .with_source_ground()
            .with_standing_request(sop_world::standing_trees::Request::Requested)
            .build(index.clone())
            .unwrap()
    }
    let (index, source) = tiny(minimal());
    let prepared = page(&index, &source);
    assert!(prepared.world.standing.is_some(), "{:?}", prepared.world.standing_error);
    let mut cache = Cache::new(Budget::default()).unwrap();
    let demand = Demand { cpu_required: false, gpu_requested: true, tile: TileId(0, 0), priority: 0, required: true };
    cache.reconcile([demand]).unwrap();
    let ticket = cache.requests()[0];
    let bytes = prepared.cpu_budget_bytes;
    assert!(cache.finish(ticket, Ok((prepared, bytes))));
    let prepared = cache.resident(ticket.tile).unwrap().payload.as_ref().unwrap();
    let loan = cache.reserve_temporary_cpu(Home::pin_bytes(prepared).unwrap()).unwrap();
    let home = Home::pin(&index, ticket, prepared, loan.bytes()).unwrap();
    let world = Arc::downgrade(&prepared.world);
    let stamp = home.stamp().unwrap();
    assert!(stamp.matches(&index, ticket, prepared));
    assert!(!stamp.matches(&Arc::new((*index).clone()), ticket, prepared));
    cache.reconcile([]).unwrap();
    assert!(world.upgrade().is_some()); // only the genuine worker pin remains
    drop(home);
    drop(loan);
    assert!(world.upgrade().is_none()); // completed witness is weak, not a World pin
    cache.reconcile([demand]).unwrap();
    let replacement = cache.requests()[0];
    assert_ne!(replacement, ticket);
    let prepared = page(&index, &source);
    let bytes = prepared.cpu_budget_bytes;
    assert!(cache.finish(replacement, Ok((prepared, bytes))));
    let prepared = cache.resident(replacement.tile).unwrap().payload.as_ref().unwrap();
    assert!(!stamp.owns_payload(&index, replacement, prepared));
    assert!(!stamp.matches(&index, ticket, prepared));
}

#[test]
fn actual_52_61_same_source_quality_transfer_keeps_taken_lease_and_empty_slot() -> Result<()> {
    use sop_world::{parking_inputs::context::Home,ground_quality::Spacing,ground_work::Profile,tile_job::physics_budget::WorkerBudget};
    use sop_core::{city_identity::CityIds,network::{GraphBudget,GraphLimits},support::Support,traffic::ParkedCar,driving::Car,vehicle::{self,FourWheelClass}};
    struct Files(std::path::PathBuf);
    impl AssetSource for Files {
        async fn read(&self,p:&str)->Result<Vec<u8>>{Ok(std::fs::read(self.0.join(p))?)}
        async fn read_optional(&self,p:&str)->Result<Option<Vec<u8>>>{match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
    }
    let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    let files=Files(public.join("data/praha_now"));let index=Arc::new(MapIndex::decode(&immediate(files.read("index.json"))?)?);
    let sources=Arc::new(immediate(sop_world::tile_sources::TileSources::fetch(&files))?);let tile=TileId(52,61);
    let page=|spacing|->Result<sop_world::tile_job::PreparedTile>{immediate(TileBytes::fetch(&files,&index,tile))?.with_ground_work(Profile::NativeFullCityCache49).with_source_ground().with_standing_request(sop_world::standing_trees::Request::Requested).with_ground_spacing(spacing)?.build_r1(index.clone(),Some(sources.clone()),None,||false)};
    let mut cache=Cache::new(Budget{cpu_bytes:768*1024*1024,..Default::default()})?;
    let demand=Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false};cache.reconcile([demand])?;let old=cache.requests()[0];
    let worker=cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).unwrap();let prepared=page(Spacing{fine:2.,flat:8.})?;let bytes=prepared.cpu_budget_bytes;assert!(cache.finish(old,Ok((prepared,bytes))));drop(worker);
    let prepared=cache.resident(tile).unwrap().payload.as_ref().unwrap();let loan=cache.reserve_temporary_cpu(Home::pin_bytes(prepared)?).unwrap();let home=Home::pin(&index,old,prepared,loan.bytes())?;let mut stamp=home.stamp()?;
    let graph=GraphBudget::new(GraphLimits::default());let ids=CityIds::new_with_parked_pool(&graph,1024,2416,249)?;let pool=ids.parked_pool().unwrap();let others=(0..48).map(|_|pool.allocate().unwrap()).collect::<Vec<_>>();let mut capacity=pool.reserve_capacity(1)?;
    let car=Car::from_profile(vehicle::profile(FourWheelClass::Estate,Some("Schade|Regia Kombi|2.0 D")).unwrap(),-4190.361480165295,2248.6325971525225,-0.6311358957965167).unwrap();
    let mut support=Support::default();support.level=Some(0);support.height=Some(prepared.world.raw_level_height(car.x,car.y,0));
    let mut parked=ParkedCar::from_prepared(&pool,&mut capacity,car,support,"#123456")?;parked.publish_source_loose()?;let id=parked.id();assert_eq!((id.slot(),id.generation()),(3488,1));
    let activation=parked.prepare_activation(&graph)?;let mut taken=parked.activate(activation).ok().unwrap();taken.car.remove_source_loose();assert!(!taken.car.source_loose().is_member());let count=pool.active();let state=(taken.car.x,taken.car.y,taken.car.h,taken.car.damage);
    drop(home);drop(loan);
    let replacement=cache.begin_replacement(old,0).unwrap();assert!(stamp.follow_published(&index,&cache,&replacement).is_err(),"pending publication cannot retarget semantic owners");
    let foreign=Cache::<sop_world::tile_job::PreparedTile>::new(Budget::default())?;assert!(stamp.follow_published(&index,&foreign,&replacement).is_err());
    let worker=cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).unwrap();let next=page(Spacing{fine:4.,flat:16.})?;let bytes=next.cpu_budget_bytes;
    let discarded=cache.prepare_replacement(&replacement,bytes,0)?.publish(next);drop(discarded);drop(worker);
    let prepared=cache.resident(tile).unwrap().payload.as_ref().unwrap();assert!(!stamp.owns_payload(&index,replacement.next(),prepared),"old host ordering would call onDrop here");
    assert!(stamp.follow_published(&index,&cache,&replacement)?);assert!(stamp.owns_payload(&index,replacement.next(),prepared));assert!(stamp.follow_published(&index,&cache,&replacement)?,"every semantic consumer may see the same transfer idempotently");
    assert_eq!(pool.active(),count,"same-Source transfer must not allocate another parked cohort");assert!(pool.is_live(id));assert!(!taken.car.source_loose().is_member());assert_eq!((taken.car.x,taken.car.y,taken.car.h,taken.car.damage),state);
    let cancelled=cache.begin_replacement(replacement.next(),0).unwrap();assert!(cache.cancel_replacement(&cancelled));assert!(stamp.follow_published(&index,&cache,&cancelled).is_err());assert!(stamp.owns_payload(&index,replacement.next(),cache.resident(tile).unwrap().payload.as_ref().unwrap()));
    cache.reconcile([])?;assert!(cache.resident(tile).is_none());assert!(pool.is_live(id),"genuine onDrop does not own the unlinked taken lease");
    drop((taken,others,capacity));assert_eq!(pool.active(),0);assert_eq!(cache.counts().cpu_bytes,0);
    eprintln!("actual52_61 Source2/8→4/16 opaque same-Cache transfer:3488:g1 remains unlinked/same pose/damage; no new cohort, pending/foreign/cancel refuse, real tile drop stays distinct");Ok(())
}

#[test]
fn actual_swan_live_parking_birth_interest_survives_unchanged_lowest_view() -> Result<()> {
    use sop_world::{ground_quality::Spacing, ground_work::Profile, parking_inputs::context::{Home, Page}, streaming::{Coverage, NearbyTiles}, tile_job::physics_budget::WorkerBudget};
    struct Files(std::path::PathBuf);
    impl AssetSource for Files {
        async fn read(&self,p:&str)->Result<Vec<u8>>{Ok(std::fs::read(self.0.join(p))?)}
        async fn read_optional(&self,p:&str)->Result<Option<Vec<u8>>>{match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
    }
    let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    let files=Files(public.join("data/praha_now"));let index=Arc::new(MapIndex::decode(&immediate(files.read("index.json"))?)?);
    let coverage=Coverage::new(&index);
    // R223 actual last: current accepted250m view, no candidate, target on Foot.
    let camera=[-3987.1419150723395,2273.6575542232713];
    let accepted=[-3987.1344773643154,2273.539470248563];
    let target=[-3987.118640701182,2273.3583219815555];
    let protected=[TileId(51,59),TileId(52,60),TileId(52,61),TileId(52,62),TileId(53,60),TileId(53,61),TileId(53,62),TileId(54,60),TileId(54,61),TileId(54,62)];
    let birth_only=[TileId(52,63),TileId(53,63),TileId(54,59),TileId(54,63),TileId(55,60),TileId(55,61),TileId(55,62)];
    let old_keep=|tile|->Result<bool>{Ok(protected.contains(&tile)||coverage.source_keeps_tile(tile,camera,250.)?||coverage.source_keeps_tile(tile,accepted,250.)?)};
    for tile in birth_only {assert!(coverage.source_keeps_tile(tile,target,380.)?);assert!(!old_keep(tile)?);}
    let mut around=NearbyTiles::new(49)?;coverage.around(target,380.+index.tile*0.5,&mut around)?;
    assert!(around.entries().len()<=49,"same complete existing Source home envelope");
    let tile=birth_only[0];let sources=Arc::new(immediate(sop_world::tile_sources::TileSources::fetch(&files))?);
    let mut cache=Cache::new(Budget{cpu_bytes:768*1024*1024,..Default::default()})?;
    cache.reconcile([Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false}])?;
    let ticket=cache.requests()[0];let worker=cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).unwrap();
    let prepared=immediate(TileBytes::fetch(&files,&index,tile))?.with_ground_work(Profile::NativeFullCityCache49).with_source_ground().with_standing_request(sop_world::standing_trees::Request::Requested).with_ground_spacing(Spacing{fine:4.,flat:8.})?.build_r1(index.clone(),Some(sources),None,||false)?;
    // EXACT Cohort::new accepted_world + Page authentication, not an invented World.
    assert!(prepared.world.source_ground&&prepared.world.standing_request==sop_world::standing_trees::Request::Requested&&prepared.world.standing.is_some());
    Page::from_prepared(&index,ticket,&prepared)?;
    let bytes=prepared.cpu_budget_bytes;assert!(cache.finish(ticket,Ok((prepared,bytes))));drop(worker);
    let prepared=cache.resident(tile).unwrap().payload.as_ref().unwrap();let weak=Arc::downgrade(&prepared.world);
    let invoice=Home::pin_bytes(prepared)?;assert!(Home::pin(&index,ticket,prepared,invoice-1).is_err());
    let credit=cache.reserve_temporary_cpu(invoice).unwrap();let home=Home::pin(&index,ticket,prepared,credit.bytes())?;let mut stamp=home.stamp()?;
    assert!(stamp.owns_payload(&index,ticket,prepared));assert!(!old_keep(tile)?,"old live policy would immediately call onDrop after admitting this home");
    for _ in 0..8 {assert!(old_keep(tile)?||coverage.source_keeps_tile(tile,target,380.)?);assert!(stamp.owns_payload(&index,ticket,cache.resident(tile).unwrap().payload.as_ref().unwrap()));}
    let current=cache.counts().cpu_bytes;let cancelled=cache.begin_replacement(ticket,0).unwrap();assert!(cache.cancel_replacement(&cancelled));assert!(stamp.follow_published(&index,&cache,&cancelled).is_err());assert_eq!(cache.counts().cpu_bytes,current);
    assert!(!coverage.source_keeps_tile(tile,[3.05,-187.6],380.)?,"genuine relocated interest still permits Source onDrop");
    cache.reconcile([])?;assert!(cache.resident(tile).is_none());assert!(weak.upgrade().is_some(),"actual private worker pin survives Cache removal");
    drop((home,credit,stamp));assert!(weak.upgrade().is_none());assert_eq!(cache.counts().cpu_bytes,0);
    eprintln!("R223 exact seven birth-only rows; actual52_63 passes full Source parking admission, same380m interest keeps unchanged home, true onDrop/cancel/pin refusal and last-drop refund preserved");Ok(())
}
