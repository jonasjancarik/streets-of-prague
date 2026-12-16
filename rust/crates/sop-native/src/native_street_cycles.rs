//! Source parkTwoWheelers immediately after scatterPeople. A live pass owns
//! the remainder of this life callback, including any streaming interruption.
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
    life: Option<u64>,
    at: [f64; 2],
    centre: [f64; 2],
    radius: f64,
    pictures: bool,
    random: &mut dyn FnMut() -> f64,
    region: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
) -> Result<bool, Error> {
    if life.is_none() && crowd.street_cycles.initial_done {
        return Ok(true);
    }
    let ids = traffic.police_ids();
    let protected =
        crowd.primary_actor_protection(ids, traffic.mounted_riders() + motion.mounted_riders())?;
    let pass = crowd.street_cycles.pass.get_or_insert_with(|| {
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
            life,
            at,
            centre,
            radius,
            count,
            attempts: 0,
            pending: None,
        }
    });
    if pass.life != life {
        return Err(Error::Invalid("street cycle pass changed owner"));
    }
    if pass.count < TARGET {
        if !pictures {
            return Ok(false);
        }
        let bytes = NearbyTiles::retained_bytes_bound(128)
            .map_err(|_| Error::Limit("street cycle neighbourhood invoice"))?;
        let _scratch = match stream.navigation.walk.budget().reserve_memory(bytes) {
            Ok(loan) => loan,
            Err(Error::Limit("retained graph budget")) => return Ok(false),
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
            return Ok(false);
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
                        if life.is_some()
                            && distance(x - pass.centre[0], y - pass.centre[1]) <= pass.radius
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
            let Some(choice) = pass.pending.as_ref() else {
                continue;
            };
            if !region(choice.bounds()) {
                return Ok(false);
            }
            let car = choice.construct()?;
            if !native_car::ready(&car, world, 0.05) {
                return Ok(false);
            }
            if car.world_samples().any(|[x, y]| world.grid_at(x, y) != 0) {
                pass.pending = None;
                continue;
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
                Err(Error::Limit("retained graph budget")) => return Ok(false),
                Err(error) => return Err(error),
            };
            motion
                .insert_street_cycle(vehicle, world)
                .map_err(|_| Error::Invalid("street cycle admission after preflight"))?;
            pass.pending = None;
            pass.count += 1;
        }
    }
    crowd.street_cycles.pass = None;
    if life.is_none() {
        crowd.street_cycles.initial_done = true;
    }
    Ok(true)
}
