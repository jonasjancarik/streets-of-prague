//! Source Tours is intent over this same Crowd/Graph and real support owner.
use super::*;
use crowd::tours::Tours;
#[cfg(not(target_arch = "wasm32"))]
use crowd::tours::{Input, Progress, Sight};
#[path = "tours_snapshot.rs"]
mod snapshot;
pub(super) use snapshot::Snapshot;
impl NativeCrowd {
    pub(crate) fn rebind_tours(&mut self) -> Result<(), NetworkError> {
        if let Some(tours) = &mut self.tours {
            tours.cancel_pending(&self.core)?;
        }
        self.tours_snapshot = None;
        self.tours_needed = None;
        Ok(())
    }
    pub(crate) fn tour_umbrella_serial(&self, id: CityActorId) -> Option<u64> {
        let (serial, umbrella) = self.tours.as_ref()?.guide_umbrella(id)?;
        let (p, _) = self.contact_person(id)?;
        (p.serial == serial
            && p.kept
            && matches!(
                p.state,
                crowd::State::Walk | crowd::State::Hold | crowd::State::Rejoin
            ))
        .then_some(umbrella)
    }
    pub(crate) fn tours_status(&self) -> Option<crowd::tours::Status> {
        self.tours.as_deref().map(Tours::status)
    }
    pub(crate) fn tours_wait_reason(&self) -> &'static str {
        if self.tours_snapshot.is_none() {
            "actual_guided_tours_metadata_credit"
        } else {
            "actual_guided_tours_source_support"
        }
    }
    #[allow(clippy::too_many_arguments)]
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn update_tours(
        &mut self,
        stops: impl Iterator<Item = [f64; 2]>,
        graph: &WalkGraph,
        map: &std::sync::Arc<sop_world::MapIndex>,
        cache: &sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,
        joined: [u64; 3],
        world: &impl Ground,
        stamp: (u64, u64),
        dt: f64,
        at: [f64; 2],
        time: f64,
        rain: f64,
        random: &mut dyn FnMut() -> f64,
        offscreen: &mut dyn FnMut(f64, f64) -> bool,
        bright: fn(f64) -> Result<u64, NetworkError>,
    ) -> Result<bool, NetworkError> {
        if self.steps % 120 == 0 {
            let shops = cache.residents().filter_map(|r| r.payload.as_ref())
                .flat_map(|tile| tile.close.iter())
                .filter_map(|c| c.primary.source.walls.iter().find(|w| w.id == c.primary.key.wall))
                .flat_map(|w| w.frontages()
                    .map(|f| [f.at[0] + f.normal[0], f.at[1] + f.normal[1]])
                    .chain(w.entrance()));
            let sights = self.tours.iter().flat_map(|t| t.sights()).map(|s| s.point);
            self.core.set_destinations(at, self.stairs.iter().map(|s| s.at)
                .chain(stops).chain(sights).chain(shops));
        }
        let Some(settings) = self.source_population_settings() else {
            return Ok(true);
        };
        let coverage = self
            .source_coverage()?
            .ok_or(NetworkError::Invalid("Source Tours coverage absent"))?;
        if self.tours.is_none() {
            // Validate the full tile set once. Crowd binds coverage only once,
            // and the retained Weak map below rejects any new allocation.
            // Neither Arc can be mutably borrowed while its Weak is live.
            if !coverage.matches_index(map) {
                return Err(NetworkError::Invalid("Source Tours current map"));
            }
            let projection = map
                .projection()
                .map_err(|_| NetworkError::Invalid("Source Tours projection"))?;
            let mut sights = [Sight {
                name: "",
                point: [0.; 2],
            }; 23];
            for (i, &(name, lon, lat)) in crowd::tours::source::STOPS.iter().enumerate() {
                sights[i] = Sight {
                    name,
                    point: projection
                        .to_local(lon, lat)
                        .map_err(|_| NetworkError::Invalid("Source Tours sight geography"))?,
                };
            }
            self.tours = Some(Tours::new(&self.core, graph, sights, bright)?);
            self.tours_map = Some(std::sync::Arc::downgrade(map));
        }
        if self
            .tours_map
            .as_ref()
            .is_none_or(|w| !w.ptr_eq(&std::sync::Arc::downgrade(map)))
        {
            return Err(NetworkError::Invalid("Source Tours map owner replaced"));
        }
        if self.tours_snapshot.is_none() {
            let Some(snapshot) = Snapshot::new(cache)? else {
                return Ok(false);
            };
            self.tours_snapshot = Some(snapshot);
        }
        let snapshot = self.tours_snapshot.as_mut().unwrap();
        let geometry = snapshot.sync(map, cache, joined)?;
        // A supported paused UI may change weather while real support holds.
        // The already-entered Source phase keeps its original share input.
        let share = if let Some(value) = self.tours.as_ref().and_then(|t| t.pending_share()) {
            value
        } else {
            crowd::tours::source::share(time, rain, settings.factor())?
        };
        let env = NativeEnvironment {
            ground: world,
            traffic: None,
            velocities: None,
            foreground: None,
        };
        let mut needed: Option<[[f64; 2]; 2]> = None;
        let mut run = |tours: &mut Tours, needed: &mut Option<[[f64; 2]; 2]>| tours.update(
            &mut self.core,
            graph,
            &env,
            Input {
                stamp,
                geometry,
                dt,
                at,
                share,
                far: 330.,
            },
            random,
            offscreen,
            &mut |candidate| {
                if !candidate.requires_floor() {
                    return Ok(Some(candidate.person().support.clone()));
                }
                let p = candidate.person();
                let floor = source_support(world, p, Some(&coverage))?;
                if floor.is_none() {
                    let margin = 8.;
                    let bounds = [[p.x - margin, p.y - margin], [p.x + margin, p.y + margin]];
                    *needed = Some(match *needed {
                        None => bounds,
                        Some(old) => [
                            [old[0][0].min(bounds[0][0]), old[0][1].min(bounds[0][1])],
                            [old[1][0].max(bounds[1][0]), old[1][1].max(bounds[1][1])],
                        ],
                    });
                }
                Ok(floor)
            },
        );
        let tours = self.tours.as_mut().unwrap();
        let mut result = run(tours, &mut needed);
        if matches!(result, Ok(Progress::Support)) && tours.skip_unavailable_start() {
            needed = None;
            result = run(tours, &mut needed);
        }
        if !snapshot.current(map, cache, joined)? {
            return Err(NetworkError::Invalid(
                "Source Tours geometry changed during pure preparation",
            ));
        }
        self.tours_needed = needed;
        match result {
            Ok(Progress::Ready) => {
                self.prepared = false;
                Ok(true)
            }
            Ok(Progress::Support) => Ok(false),
            Err(e) => {
                self.fault = Some(e);
                Err(e)
            }
        }
    }
}
