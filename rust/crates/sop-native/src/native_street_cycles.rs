//! Only startup pins a sampled street cycle across a load. An offscreen
//! site without ground cannot create a bike or delay a live callback.
use crate::{
    native_crowd::{NativeCrowd, StreetPass},
    native_motion::NativeMotion,
    native_traffic::NativeTraffic,
    streaming::{GroundView, Streaming},
};
use sop_core::{
    driving::Car,
    interaction::distance,
    network::NetworkError as Error,
    play::{Ground, native_car},
    support::Support,
    traffic::street_cycles::{ATTEMPTS, Choice, RADIUS, TARGET},
};
use sop_world::streaming::NearbyTiles;

#[allow(clippy::too_many_arguments)]
pub(crate) fn advance(
    crowd: &mut NativeCrowd,
    traffic: &NativeTraffic,
    motion: &mut NativeMotion,
    stream: &Streaming,
    world: &GroundView<'_>,
    host: [Option<&Car>; 2],
    parking: Option<&crate::native_parking_registry::Registry>,
    at: [f64; 2],
    centre: [f64; 2],
    radius: f64,
    pictures: bool,
    random: &mut dyn FnMut() -> f64,
    mut startup: Option<&mut dyn FnMut([[f64; 2]; 2]) -> bool>,
) -> Result<(), Error> {
    let live = startup.is_none();
    if !live && crowd.street_cycles.initial_done {
        return Ok(());
    }
    if live && crowd.street_cycles.initial.is_some() {
        return Err(Error::Invalid("uncompleted initial street cycles"));
    }
    let ids = traffic.police_ids();
    let protected =
        crowd.primary_actor_protection(ids, traffic.mounted_riders() + motion.mounted_riders())?;
    let mut local = None;
    let batch = if live { &mut local } else { &mut crowd.street_cycles.initial };
    let pass = batch.get_or_insert_with(|| {
        let count = host
            .into_iter()
            .flatten()
            .chain(motion.loose().iter().map(|b| &b.vehicle().car))
            .chain(
                parking
                    .into_iter()
                    .flat_map(|r| r.logical())
                    .map(|p| p.car()),
            )
            .filter(|c| c.two_wheel().is_some() && distance(c.x - at[0], c.y - at[1]) < RADIUS)
            .count();
        StreetPass {
            at,
            count,
            attempts: 0,
            pending: None,
        }
    });
    if pass.count < TARGET {
        if !pictures {
            return Ok(());
        }
        let bytes = NearbyTiles::retained_bytes_bound(128)
            .map_err(|_| Error::Limit("street cycle neighbourhood invoice"))?;
        let _scratch = match stream.navigation.walk.budget().reserve_memory(bytes) {
            Ok(loan) => loan,
            Err(Error::Limit("retained graph budget")) => return Ok(()),
            Err(error) => return Err(error),
        };
        let mut tiles =
            NearbyTiles::new(128).map_err(|_| Error::Limit("street cycle neighbourhood"))?;
        if tiles.retained_bytes() > bytes {
            return Err(Error::Limit("street cycle neighbourhood actual allocation"));
        }
        stream
            .coverage
            .around(pass.at, RADIUS * 0.8, &mut tiles)
            .map_err(|_| Error::Invalid("street cycle coverage"))?;
        let Ok(near) = stream.navigation.near(&tiles) else {
            return Ok(());
        };
        // walkNear flatMaps each tile batch. Shared edge occurrences carry
        // their original probability, unlike graph-wide unique edges.
        let edges = near.walk().count();
        while edges != 0
            && pass.count < TARGET
            && (pass.pending.is_some() || pass.attempts < ATTEMPTS)
        {
            if pass.pending.is_none() {
                pass.attempts += 1;
                pass.pending = Choice::draw(
                    edges,
                    |i| near.walk().nth(i),
                    random,
                    |[x, y]| {
                        if live && distance(x - centre[0], y - centre[1]) <= radius
                        {
                            return true;
                        }
                        host.into_iter()
                            .flatten()
                            .chain(motion.loose().iter().map(|b| &b.vehicle().car))
                            .chain(
                                parking
                                    .into_iter()
                                    .flat_map(|r| r.logical())
                                    .map(|p| p.car()),
                            )
                            .any(|c| (c.x - x).abs() < 4. && (c.y - y).abs() < 4.)
                    },
                )?;
            }
            let Some(choice) = pass.pending.as_ref() else { continue };
            let car = choice.construct()?;
            let covered = match &mut startup {
                Some(pin) => pin(choice.bounds()),
                None => world.placement_region_ready(choice.bounds()),
            };
            match site(&car, world, covered) {
                Err(native_car::Error::Unready) if !live => return Ok(()),
                Err(native_car::Error::Unready) => {
                    tracing::debug!(target:"sop_native::residency", at=?pass.at, bounds=?choice.bounds(), "offscreen cycle site unavailable");
                    pass.pending = None;
                    continue;
                }
                Err(_) => return Err(Error::Invalid("street cycle footprint")),
                Ok(false) => {
                    pass.pending = None;
                    continue;
                }
                Ok(true) => {}
            }
            if ids.available() <= protected {
                return Err(Error::Limit("street cycle protected actor slots"));
            }
            motion
                .stock_room()
                .map_err(|_| Error::Limit("street cycle loose capacity"))?;
            let mut support = Support::default();
            support.track(world, car.x, car.y);
            let vehicle = match choice.admit(stream.navigation.walk.budget(), ids, car, support) {
                Ok(vehicle) => vehicle,
                Err(Error::Limit("retained graph budget")) => return Ok(()),
                Err(error) => return Err(error),
            };
            motion
                .insert_street_cycle(vehicle, world)
                .map_err(|_| Error::Invalid("street cycle admission after preflight"))?;
            pass.pending = None;
            pass.count += 1;
        }
    }
    if !live {
        crowd.street_cycles.initial = None;
        crowd.street_cycles.initial_done = true;
    }
    Ok(())
}

// The footprint may straddle a seam even if the centre is ready.
// Invalid body data remains a hard error in both phases.
fn site(car: &Car, world: &impl Ground, covered: bool) -> Result<bool, native_car::Error> {
    if !covered { return Err(native_car::Error::Unready); }
    native_car::readiness(car, world, 0.05)?;
    Ok(car.world_samples().all(|[x, y]| world.grid_at(x, y) == 0))
}

#[test]
fn street_cycle_sites_need_the_whole_footprint_before_publication() {
    struct Street { seam: bool, occupied: bool }
    impl Ground for Street {
        fn height(&self, _:f64, _:f64) -> f64 { 2. }
        fn solid(&self, _:f64, _:f64) -> bool { self.occupied }
        fn grid_at(&self, _:f64, _:f64) -> u8 { u8::from(self.occupied) }
        fn ready(&self, x:f64, _:f64) -> bool { !self.seam || x < 8. }
    }
    for kind in [sop_core::two_wheel::Kind::Bike, sop_core::two_wheel::Kind::Moto] {
        let mut car = Car::from_two_wheel(kind, 0., 0., 0.).unwrap();
        let mut street = Street { seam:false, occupied:false };
        assert_eq!(site(&car, &street, false), Err(native_car::Error::Unready));
        assert_eq!(site(&car, &street, true), Ok(true));
        street.seam = true;
        assert_eq!(site(&car, &street, true), Err(native_car::Error::Unready));
        street.seam = false;
        street.occupied = true;
        assert_eq!(site(&car, &street, true), Ok(false));
        car.x = f64::NAN;
        assert!(matches!(site(&car, &street, true), Err(native_car::Error::Motion(_) | native_car::Error::Invalid)));
    }
}
