#[allow(dead_code)]
#[path = "../src/native_motion.rs"]
mod native_motion;
#[allow(dead_code)]
#[path = "../src/native_player_vehicle.rs"]
mod native_player_vehicle;
#[allow(dead_code)]
#[path = "../src/native_shared_bikes.rs"]
mod native_shared_bikes;
#[allow(dead_code)]
#[path = "../src/native_shared_bikes_data.rs"]
mod native_shared_bikes_data;
#[allow(dead_code)]
#[path = "../src/native_banner.rs"]
mod native_banner;
#[allow(dead_code)]
#[path = "../src/native_shared_bikes_ui.rs"]
mod native_shared_bikes_ui;
#[allow(dead_code)]
#[path = "../src/native_traffic.rs"]
mod native_traffic;
#[allow(dead_code)]
#[path = "../src/navigation.rs"]
mod navigation;
use native_shared_bikes::world as stock_world;

use native_motion::NativeMotion;
use native_shared_bikes::{Error, NativeSharedBikes};
use sop_core::{
    bike_share::{StockRequest, StockWorld, Stocking},
    city_identity::CityIds,
    money::Wallet,
    play::Ground,
    support::Support,
    traffic::CityVehicle,
};
use std::{path::PathBuf, sync::Arc};
struct Flat;
impl Ground for Flat {
    fn height(&self, _: f64, _: f64) -> f64 {
        12.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
struct Placement;
impl StockWorld for Placement {
    fn free(&mut self, _: f64, _: f64) -> Result<bool, sop_core::bike_share::Error> {
        Ok(true)
    }
    fn on_road(&mut self, _: f64, _: f64) -> Result<bool, sop_core::bike_share::Error> {
        Ok(false)
    }
    fn stand_at(&mut self, _: f64, _: f64) -> Result<[f64; 2], sop_core::bike_share::Error> {
        unreachable!()
    }
    fn nearest_heading(&mut self, _: f64, _: f64) -> Result<f64, sop_core::bike_share::Error> {
        Ok(0.)
    }
    fn loose_at(&mut self, _: f64, _: f64) -> Result<bool, sop_core::bike_share::Error> {
        Ok(false)
    }
}
#[test]
fn actual_catalogue_rent_refusal_partial_funds_park_remount_return_keep_one_lease() {
    let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
    let index = Arc::new(
        sop_world::MapIndex::decode(&std::fs::read(data.join("index.json")).unwrap()).unwrap(),
    );
    let nav = navigation::Navigation::default();
    let budget = nav.walk.budget();
    let ids = CityIds::new(budget, 1024).unwrap();
    let baseline = budget.usage().bytes;
    let catalogue = native_shared_bikes_data::Catalogue::prepare(
        &index,
        &std::fs::read(data.join("bikes.json")).unwrap(),
        budget,
        &mut || false,
    )
    .unwrap();
    let mut owner = NativeSharedBikes::new(catalogue.clone(), &index, budget, ids.clone()).unwrap();
    let foreign = NativeSharedBikes::new(catalogue.clone(), &index, budget, ids.clone()).unwrap();
    let station = catalogue
        .stations()
        .iter()
        .find(|s| s.id == "rekola1368")
        .unwrap();
    // Explicit CPU placement/provider protocol fixture, NOT a natural station or
    // installed-renderer readiness claim. Catalogue/tariff/lease are the real ones.
    let mut stock = Stocking::prepare(
        StockRequest {
            system: station.system,
            station: &station.id,
            paint: &catalogue.systems()[station.system].colour,
            point: [station.x, station.y],
            left: 1.,
        },
        &mut Placement,
    )
    .unwrap();
    let proof = stock.next(&mut Placement, &mut || 0.5).unwrap().unwrap();
    let mut support = Support::default();
    support.track(&Flat, proof.car().x, proof.car().y);
    let body = CityVehicle::from_stocked_bike(budget, &ids, proof, support).unwrap();
    let key = body.id();
    let mut motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    motion.insert_stocked_bike(body, &Flat).unwrap();
    let traffic =
        native_traffic::NativeTraffic::new(&nav.drive, ids.clone(), Default::default()).unwrap();
    let mut game = sop_core::play::Game::default();
    game.walker.x = station.x + 1.;
    game.walker.y = station.y;
    game.refresh_support(&Flat);
    let original = [game.car.x, game.car.y, game.car.h];
    let mut player = native_player_vehicle::NativePlayerVehicle::default();
    player.prepare_original(&mut game, &Flat).unwrap();
    assert!(matches!(
        player.try_interact_loose_with_cabins(
            &mut game,
            &mut motion,
            &traffic,
            &Flat,
            &[],
            sop_core::crowd::Look::SOURCE_SELF,
            &mut |_| true
        ),
        Err(native_player_vehicle::Error::RentalRequired)
    ));
    let mut wallet = Wallet::new(Some(0.));
    assert!(matches!(
        owner.prepare_mount(motion.vehicle(key).unwrap(), 1., &wallet),
        Err(Error::Unaffordable)
    ));
    assert_eq!(wallet.balance, 0.);
    assert!(owner.rentals().active().next().is_none());
    let mut hook = owner.mount_hook(1., &mut wallet);
    assert!(matches!(
        player.try_interact_loose_with_rental(
            &mut game,
            &mut motion,
            &traffic,
            &Flat,
            &[],
            sop_core::crowd::Look::SOURCE_SELF,
            &mut |_| true,
            &mut hook
        ),
        Err(native_player_vehicle::Error::RentalRefused)
    ));
    assert_eq!(hook.error(), Some(Error::Unaffordable));
    assert_eq!(motion.reserved_returns(), 0);
    assert!(!game.driving);
    assert!(motion.vehicle(key).is_some());
    wallet = Wallet::new(Some(2.));
    let bad = foreign
        .prepare_mount(motion.vehicle(key).unwrap(), 1., &wallet)
        .unwrap();
    assert_eq!(
        owner.mount(
            bad,
            key,
            &mut motion.vehicle_mut(key).unwrap().car.share,
            1.,
            &mut wallet
        ),
        Err(Error::Sequence)
    );
    assert_eq!(wallet.balance, 2.);
    assert_eq!(owner.fault(), None);
    let mut hook = owner.mount_hook(1., &mut wallet);
    player
        .try_interact_loose_with_rental(
            &mut game,
            &mut motion,
            &traffic,
            &Flat,
            &[],
            sop_core::crowd::Look::SOURCE_SELF,
            &mut |_| true,
            &mut hook,
        )
        .unwrap();
    assert!(game.driving);
    assert_eq!(player.controlled_key(), native_motion::Key::City(key));
    assert_eq!(motion.reserved_returns(), 1);
    assert!(motion.vehicle(key).is_none());
    assert_eq!(wallet.balance, 1.);
    assert_eq!(owner.rentals().rental(key).unwrap().paid, 1.);
    // Explicit fixture position for ownership/refusal integrity, NOT a drive or
    // ordinary-controls qualification. Source loose publication precedes charge.
    game.car.x = -4000.;
    game.car.y = 2200.;
    player
        .quick_exit(
            &mut game,
            &mut motion,
            &Flat,
            native_player_vehicle::ExitCause::Exit,
        )
        .unwrap();
    assert_eq!([game.car.x, game.car.y, game.car.h], original);
    assert_eq!(motion.reserved_returns(), 0);
    assert!(
        catalogue
            .returned_at(station.system, [-4000., 2200.])
            .unwrap()
            .is_none()
    );
    assert_eq!(
        owner
            .leave(
                key,
                &mut motion.vehicle_mut(key).unwrap().car,
                1.,
                &mut wallet
            )
            .unwrap(),
        None
    );
    let mut hook = owner.mount_hook(62., &mut wallet);
    player
        .try_interact_loose_with_rental(
            &mut game,
            &mut motion,
            &traffic,
            &Flat,
            &[],
            sop_core::crowd::Look::SOURCE_SELF,
            &mut |_| true,
            &mut hook,
        )
        .unwrap();
    assert!(game.driving);
    assert_eq!(player.controlled_key(), native_motion::Key::City(key));
    assert_eq!(wallet.balance, 0.);
    assert_eq!(owner.rentals().rental(key).unwrap().paid, 2.);
    // Same real body returns near its system's first Source-grid match.
    game.car.x = station.x;
    game.car.y = station.y;
    player
        .quick_exit(
            &mut game,
            &mut motion,
            &Flat,
            native_player_vehicle::ExitCause::Exit,
        )
        .unwrap();
    let done = owner
        .leave(
            key,
            &mut motion.vehicle_mut(key).unwrap().car,
            62.,
            &mut wallet,
        )
        .unwrap()
        .unwrap();
    assert_eq!(owner.rentals().done()[done].seconds, 61.);
    assert_eq!(owner.rentals().done()[done].paid, 2.);
    assert!(owner.rentals().done()[done].to.is_some());
    use sop_app::persistence::preferences::Lang;
    let mut ui = native_banner::TicketNotice::default();
    ui.bike_events(&owner, Lang::En).unwrap();
    assert!(ui.message().unwrap().contains("returned after 1 min, 2 Kč in all"));
    ui.bike_events(&owner, Lang::Cs).unwrap();
    ui.advance(2.);
    assert!(ui.message().unwrap().contains("vráceno po 1 min, celkem 2 Kč"));
    assert_eq!(ui.picture().unwrap().alpha, 0.6);
    ui.advance(0.61);
    assert!(ui.message().is_none());
    use sop_render::car_environment::frame::titles::Banner;
    ui.unaffordable(39., Lang::Cs).unwrap();
    assert_eq!(ui.message(),Some("Nemáš dost peněz na kolo (39 Kč)"));
    // Presentation only. A partial charge must display the actual debit.
    let fee = native_shared_bikes::Event::Fee { key, done, requested: 500., taken: 2. };
    ui.bike_receipts(&owner, &[fee], Lang::En).unwrap();
    assert_eq!(ui.style, Banner::Alert);
    assert!(ui.message().unwrap().ends_with("outside a station: fee 2 Kč"));
    ui.advance(0.);
    ui.advance(3.);
    assert_eq!(ui.picture().unwrap().alpha, 0.5);
    ui.show("Radio off");
    assert_eq!(ui.style, Banner::Normal);
    ui.advance(2.6);
    assert!(ui.message().is_none());
    assert!(owner.rentals().active().next().is_none());
    assert_eq!(motion.vehicle(key).unwrap().id(), key);
    assert!(motion.vehicle(key).unwrap().is_source_shared_bike());
    assert!(owner.retained_bytes() < native_shared_bikes::STATE_BYTES);
    drop(motion);
    drop(traffic);
    drop(owner);
    drop(foreign);
    drop(catalogue);
    assert_eq!(ids.available(), 1024);
    assert_eq!(budget.usage().bytes, baseline);
}

#[test]
fn genuine_city_life_missing_pictures_holds_stock_without_rng_ids_or_replayed_billing() {
    use native_shared_bikes::StockReady;
    use native_traffic::{
        BodyKey, Candidates, Density, ExternalBody, Frame, HostSnapshot, NativeTraffic, Profile,
        VehicleAdmission,
    };
    struct MissingPictures(usize);
    impl StockReady for MissingPictures {
        fn bike(&mut self, _: &str) -> Result<(), Error> {
            self.0 += 1;
            Err(Error::Unready)
        }
    }
    let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
    let index = Arc::new(
        sop_world::MapIndex::decode(&std::fs::read(data.join("index.json")).unwrap()).unwrap(),
    );
    let nav = navigation::Navigation::default();
    let budget = nav.drive.budget();
    let ids = CityIds::new(budget, 1024).unwrap();
    let catalogue = native_shared_bikes_data::Catalogue::prepare(
        &index,
        &std::fs::read(data.join("bikes.json")).unwrap(),
        budget,
        &mut || false,
    )
    .unwrap();
    let mut owner = NativeSharedBikes::new(catalogue, &index, budget, ids.clone()).unwrap();
    let mut game = sop_core::play::Game::default();
    game.walker.x = -4191.7086831194;
    game.walker.y = 2248.0276864637;
    game.refresh_support(&Flat);
    let mut traffic = NativeTraffic::new(&nav.drive, ids.clone(), Default::default()).unwrap();
    let mut motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut wallet = Wallet::default();
    let mut pictures = MissingPictures(0);
    let mut no_rng = || panic!("missing installed pictures cannot consume stock/population RNG");
    let mut screen = |_, _| false;
    let mut frame = Frame {
        game: &game,
        dt: 1. / 60.,
        clock: 1.,
        density: Density {
            graphics: 0.,
            country: 1.,
            quiet: false,
        },
        edges: Candidates::Ready(&[]),
        offscreen: &mut screen,
        profile: Profile::NativeKnownActors,
    };
    traffic
        .initialize(&nav.drive, &Flat, &mut frame, &mut no_rng, &mut |_| false)
        .unwrap();
    let snapshot = HostSnapshot::from_values([
        Some(
            ExternalBody::from_car(
                BodyKey::Foreground,
                &game.car,
                &game.car_support,
                false,
                false,
                false,
            )
            .unwrap(),
        ),
        None,
    ])
    .unwrap();
    let admission = VehicleAdmission {
        wardrobe: Default::default(),
        spare_ejections: 7,
    };
    let mut step = traffic
        .step_owned_with_vehicles_deferred(
            &nav.drive,
            &Flat,
            &mut frame,
            std::iter::empty(),
            &[],
            &mut no_rng,
            admission,
            &mut |_| false,
            &snapshot,
        )
        .unwrap();
    assert!(step.receipt().updated);
    let population = step.take_population().unwrap();
    let coverage = sop_world::streaming::Coverage::new(&index);
    let before = budget.usage().bytes;
    traffic
        .finish_population(
            population,
            &nav.drive,
            &Flat,
            &mut frame,
            &mut no_rng,
            admission,
            &mut |_| false,
            |life, rng| {
                owner
                    .on_city_life(
                        life,
                        &index,
                        &nav,
                        &coverage,
                        &Flat,
                        &game,
                        &mut motion,
                        &mut wallet,
                        rng,
                        Ok(7),
                        &mut pictures,
                    )
                    .unwrap();
                assert_eq!(
                    owner.on_city_life(
                        life,
                        &index,
                        &nav,
                        &coverage,
                        &Flat,
                        &game,
                        &mut motion,
                        &mut wallet,
                        rng,
                        Ok(7),
                        &mut pictures
                    ),
                    Err(Error::Sequence)
                );
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(pictures.0, 1);
    assert_eq!(ids.available(), 1024);
    assert_eq!(wallet.balance, 10000.);
    assert_eq!(owner.fault(), None);
    assert_eq!(budget.usage().bytes, before);
    assert!(owner.events().is_empty());
    assert!(!owner.pending());
    assert!(owner.status(&motion, &game)["hold"].is_string());
}

struct Files(PathBuf);
impl sop_world::AssetSource for Files {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
}
fn immediate<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match f.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(v) => v,
        _ => panic!("local file read pending"),
    }
}
struct Worlds<'a> {
    cache: &'a sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,
    coverage: &'a sop_world::streaming::Coverage,
}
impl Worlds<'_> {
    fn world(&self, x: f64, y: f64) -> Option<&sop_world::bounded::World> {
        self.cache
            .resident(self.coverage.at([x, y])?)
            .and_then(|r| r.payload.as_ref())
            .map(|p| p.world.as_ref())
    }
}
impl Ground for Worlds<'_> {
    fn ready(&self, x: f64, y: f64) -> bool {
        self.world(x, y).is_some()
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        self.world(x, y).map_or(f64::NAN, |w| w.ground(x, y))
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.world(x, y).is_none_or(|w| w.blocked(x, y))
    }
    fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        self.world(x, y).and_then(|w| w.road_at(x, y))
    }
}
#[test]
fn actual_seed_scope_uses_real_native_cells_roads_and_receipt_owned_walks() -> anyhow::Result<()> {
    use sop_world::streaming::{Budget, Cache, Coverage, Demand, NearbyTiles};
    let source =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(sop_world::MapIndex::decode(&std::fs::read(
        source.0.join("index.json"),
    )?)?);
    let coverage = Coverage::new(&index);
    let me = [-4191.7086831194, 2248.0276864637];
    let mut nav = navigation::Navigation::default();
    let mut nearby = NearbyTiles::new(64)?;
    coverage.around(me, 370., &mut nearby)?;
    assert!(nearby.entries().len() <= 49);
    let mut cache = Cache::new(Budget {
        tiles: 49,
        jobs: 2,
        cpu_bytes: 768 * 1024 * 1024,
        gpu_bytes: 1,
    })?;
    cache.reconcile(nearby.entries().iter().map(|(_, tile)| Demand { cpu_required: false, gpu_requested: true,
        tile: *tile,
        priority: 0,
        required: false,
    }))?;
    let contexts = Arc::new(immediate(sop_world::tile_sources::TileSources::fetch(
        &source,
    ))?);
    loop {
        let jobs = cache.requests();
        if jobs.is_empty() {
            break;
        }
        for ticket in jobs {
            let p = immediate(sop_world::tile_job::TileBytes::fetch(
                &source,
                &index,
                ticket.tile,
            ))?
            .build_with_sources(index.clone(), Some(contexts.clone()))?;
            assert!(
                p.world.carriageway_error().is_none(),
                "{:?}",
                p.world.carriageway_error()
            );
            let bytes = p.cpu_budget_bytes;
            assert!(cache.finish(ticket, Ok((p, bytes))));
            nav.queue(ticket);
            nav.install_next(&cache);
        }
    }
    let catalogue = native_shared_bikes_data::Catalogue::prepare(
        &index,
        &std::fs::read(source.0.join("bikes.json"))?,
        nav.walk.budget(),
        &mut || false,
    )
    .unwrap();
    let mut rows = Vec::new();
    catalogue
        .near(me[0], me[1], 300., |row, _| rows.push(row))
        .unwrap();
    assert_eq!(rows.len(), 28);
    let worlds = Worlds {
        cache: &cache,
        coverage: &coverage,
    };
    let mut work = 0;
    let mut draws = 0;
    let mut bikes = Vec::new();
    let mut observations = Vec::new();
    for row in rows {
        let st = &catalogue.stations()[row];
        assert!(worlds.ready(st.x, st.y));
        let before = bikes.len();
        let mut env = stock_world::Environment {
            navigation: &nav,
            coverage: &coverage,
            ground: &worlds,
            nearby: &mut nearby,
            work: &mut work,
            overlaps: |x: f64, y: f64| {
                Ok(bikes.iter().any(|c: &sop_core::driving::Car| {
                    (c.x - x).abs() < 0.6 && (c.y - y).abs() < 0.6
                }))
            },
        };
        let mut stock = Stocking::prepare(
            StockRequest {
                system: st.system,
                station: &st.id,
                paint: &catalogue.systems()[st.system].colour,
                point: [st.x, st.y],
                left: st.initial_left,
            },
            &mut env,
        )
        .map_err(|e| anyhow::anyhow!("actual station {} preparation {e:?}", st.id))?;
        loop {
            let mut env = stock_world::Environment {
                navigation: &nav,
                coverage: &coverage,
                ground: &worlds,
                nearby: &mut nearby,
                work: &mut work,
                overlaps: |x: f64, y: f64| {
                    Ok(bikes.iter().any(|c: &sop_core::driving::Car| {
                        (c.x - x).abs() < 0.6 && (c.y - y).abs() < 0.6
                    }))
                },
            };
            let next = stock
                .next(&mut env, &mut || {
                    draws += 1;
                    0.5
                })
                .map_err(|e| anyhow::anyhow!("actual station {} footprint {e:?}", st.id))?;
            let Some(proof) = next else { break };
            bikes.push(proof.car().clone());
        }
        assert!(stock.complete());
        observations.push((st.id.as_str(), bikes.len() - before));
    }
    assert!(
        !bikes.is_empty(),
        "zero Source stock in complete real initial ready scope: {observations:?}"
    );
    assert!(work < stock_world::MAX_WORK);
    assert!(cache.counts().cpu_bytes <= 768 * 1024 * 1024);
    eprintln!(
        "actual NativeKnown initial scope: {} CPU bikes, {draws} constructor draws, {work} queries/samples, {} bounded resident Worlds; {observations:?}. No native GPU/admission claim",
        bikes.len(),
        cache.residents().count()
    );
    Ok(())
}
