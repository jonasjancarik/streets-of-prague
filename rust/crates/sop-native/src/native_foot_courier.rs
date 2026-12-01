//! Cold Source pedestrian-Courier planning on the SAME actual navigation and
//! NativeKnown support owners. No I/O, movement, actor admission or second RNG.
use crate::{native_mission_handoff, navigation::Navigation};
use sop_core::{
    foot_courier::{self, Walk},
    network::{GraphMemory, NetworkError},
    play::{Game, Ground},
    street_names::{Limits, StreetNames},
    taxi_mission::Error,
};
use sop_world::streaming::{Coverage, NearbyTiles};

const MAX_WORLD_WORK: usize = 100_000;
fn net(e: NetworkError) -> Error {
    match e {
        NetworkError::Invalid(s) => Error::Invalid(s),
        NetworkError::Limit(s) => Error::Limit(s),
    }
}
struct Host<'a, 'r, G> {
    nav: &'a Navigation,
    coverage: &'a Coverage,
    ground: &'a G,
    names: StreetNames<'a>,
    random: Option<&'r mut dyn FnMut() -> f64>,
    world_work: usize,
    draws: usize,
    nearby: NearbyTiles,
}
impl<G: Ground> foot_courier::Host for Host<'_, '_, G> {
    fn preflight(&mut self, me: [f64; 2], radius: f64) -> Result<(), Error> {
        // GroundView readiness is authoritative per actual rectangular World
        // tile. These 3x3 probes cover each intersected row/column only after
        // checking the entire rectangle fits that actor-neighbourhood envelope.
        // No wider terrain interest or guessed ready sample is introduced.
        let bound = radius + 0.3;
        let centre = self
            .coverage
            .at(me)
            .ok_or(Error::Unready("foot origin outside actual coverage"))?;
        for dx in [-bound, 0., bound] {
            for dy in [-bound, 0., bound] {
                let p = [me[0] + dx, me[1] + dy];
                let tile = self
                    .coverage
                    .at(p)
                    .ok_or(Error::Unready("foot planning coverage unavailable"))?;
                if tile.0.abs_diff(centre.0) > 1 || tile.1.abs_diff(centre.1) > 1 {
                    return Err(Error::Limit(
                        "foot planning exceeds current actor neighbourhood",
                    ));
                }
                if !self.ground.ready(p[0], p[1]) {
                    return Err(Error::Unready("foot planning World is not ready"));
                }
            }
        }
        // Includes the genuine 35m StreetNames query beyond contact clearance.
        // Missing metadata is not an empty graph/name neighbourhood.
        self.coverage
            .around(me, bound + 35., &mut self.nearby)
            .map_err(|_| Error::Limit("foot planning metadata neighbourhood"))?;
        self.nav
            .near(&self.nearby)
            .map_err(|_| Error::Unready("foot planning graph/name receipt unavailable"))?;
        Ok(())
    }
    fn accessible(&mut self, a: [f64; 2], b: [f64; 2], level: i32) -> Result<bool, Error> {
        if level != 0 {
            return Err(Error::Invalid("pedestrian Courier ground-only access"));
        }
        native_mission_handoff::accessible(self.ground, a, b, &mut self.world_work)
    }
    fn street(&mut self, p: [f64; 2]) -> Result<Option<&str>, Error> {
        self.names.at(p[0], p[1], 35.).map_err(net)
    }
    fn random(&mut self) -> Result<f64, Error> {
        let random = self.random.as_mut().ok_or(Error::Invalid(
            "RNG requested during deterministic foot preparation",
        ))?;
        self.draws += 1;
        Ok(random())
    }
}
/// Single-consumption pre-Core readiness/candidate snapshot. Actual graph and
/// support owners remain borrowed; names and bounded scratch are built once.
pub struct Prepared<'a, G> {
    ready: Option<Ready<'a, G>>,
}
struct Ready<'a, G> {
    core: Option<foot_courier::Prepared<'a>>,
    host: Host<'a, 'static, G>,
    _query_memory: GraphMemory,
}
impl<G: Ground> Prepared<'_, G> {
    pub fn plan(self, random: &mut dyn FnMut() -> f64) -> Result<Option<Walk>, Error> {
        let Some(Ready {
            core,
            host,
            _query_memory,
        }) = self.ready
        else {
            return Ok(None);
        };
        let Some(core) = core else {
            return Ok(None);
        };
        let Host {
            nav,
            coverage,
            ground,
            names,
            world_work,
            draws,
            nearby,
            ..
        } = host;
        let mut host = Host {
            nav,
            coverage,
            ground,
            names,
            world_work,
            draws,
            nearby,
            random: Some(random),
        };
        let result = core.plan(&mut host);
        // A missing callback after admitted owners/actual random consumption is
        // a partial-effect fault, never permission to reroll Core's turn/RNG.
        match result {
            Err(Error::Unready(s)) if host.draws != 0 => Err(Error::Invalid(s)),
            other => other,
        }
    }
}
/// Call from the existing pre-key family seam BEFORE Core changes its turn.
/// No RNG, actor adoption, clock or gameplay state is mutated. Genuine null is
/// retained separately from missing inputs and consumed only by plan().
pub fn prepare<'a, G: Ground>(
    nav: &'a Navigation,
    coverage: &'a Coverage,
    ground: &'a G,
    game: &Game,
) -> Result<Prepared<'a, G>, Error> {
    if !native_mission_handoff::eligible(game, false)? {
        return Ok(Prepared { ready: None });
    }
    if game.walker_support.level != Some(0)
        || game.walker_support.height.is_none_or(|h| !h.is_finite())
    {
        return Err(Error::Unready("actual ground-level walker support"));
    }
    let me = [game.walker.x, game.walker.y];
    if coverage.at(me).is_none() || !ground.ready(me[0], me[1]) {
        return Err(Error::Unready("actual foot origin World"));
    }
    let query_memory = nav.walk.budget().reserve_memory(16 * 1024).map_err(net)?;
    let mut nearby = NearbyTiles::new(64).map_err(|_| Error::Limit("foot near storage"))?;
    coverage
        .around(me, 30., &mut nearby)
        .map_err(|_| Error::Limit("foot near query"))?;
    let near = nav
        .near(&nearby)
        .map_err(|_| Error::Unready("actual foot near graph receipt"))?;
    // Same constructor order as Source StreetNames(drive.edges,walk.edges).
    // Both are borrowed actual raw objects, with no logical-ID coalescing.
    let names = StreetNames::prepare(
        nav.walk.budget(),
        nav.drive
            .edges()
            .iter()
            .map(|e| e.raw())
            .chain(nav.walk.edges().iter().map(|e| e.raw())),
        Limits {
            build_work: 20_000_000,
            query_work: 2_000_000,
            ..Limits::default()
        },
    )
    .map_err(net)?;
    let mut host = Host {
        nav,
        coverage,
        ground,
        names,
        random: None,
        world_work: MAX_WORLD_WORK,
        draws: 0,
        nearby: NearbyTiles::new(64).map_err(|_| Error::Limit("foot coverage storage"))?,
    };
    let core = foot_courier::prepare(&nav.walk, near.walk_shared(), me, &mut host)?;
    Ok(Prepared {
        ready: Some(Ready {
            core,
            host,
            _query_memory: query_memory,
        }),
    })
}
/// Existing complete convenience call; readiness and Source order are unchanged.
#[allow(
    dead_code,
    reason = "Complete-call convenience; the native host consumes pre-key Prepared instead"
)]
pub fn plan(
    nav: &Navigation,
    coverage: &Coverage,
    ground: &impl Ground,
    game: &Game,
    random: &mut dyn FnMut() -> f64,
) -> Result<Option<Walk>, Error> {
    prepare(nav, coverage, ground, game)?.plan(random)
}
