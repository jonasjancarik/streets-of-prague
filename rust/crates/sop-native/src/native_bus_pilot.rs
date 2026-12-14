//! Timetable admission shares the Source life boundary, traffic RNG, road
//! preflight and caption pool. The pilot only observes actual Run progress.
use super::*;
use sop_core::buses::Line;
use sop_world::timetables::buses::{
    Stops,
    pilot::{Observed, Pilot, Schedule},
};

#[derive(Clone, Copy)]
struct Owner {
    id: CityActorId,
    along: f64,
    stop: usize,
}

pub(super) struct Dispatch {
    pub(super) ambient: Vec<Arc<Line>>,
    pilot: Pilot<Owner>,
    sequence: Option<u64>,
}

impl Dispatch {
    pub(super) fn reservation(assets: &Prepared) -> usize {
        let routes = &assets.service.routes;
        routes.pilot.as_ref().map_or(0, |source| {
            Pilot::<Owner>::reservation(source.trips().len())
                + routes.lines.len() * size_of::<Arc<Line>>()
        })
    }

    pub(super) fn new(assets: &Prepared) -> Result<Option<Self>> {
        let service = &assets.service;
        let Some(source) = &service.routes.pilot else {
            return Ok(None);
        };
        let count = service.routes.lines.len();
        ensure!(
            service.lines.len() == count + source.trips().len(),
            "scheduled bus route bindings"
        );
        let mut ambient = Vec::with_capacity(count);
        ambient.extend(
            service.lines[..count]
                .iter()
                .filter(|l| l.reference != "227")
                .cloned(),
        );
        let pilot = Pilot::new(source);
        ensure!(
            pilot.retained_bytes() + ambient.capacity() * size_of::<Arc<Line>>()
                <= Self::reservation(assets),
            "bus dispatch allocation"
        );
        Ok(Some(Self {
            ambient,
            pilot,
            sequence: None,
        }))
    }

    pub(super) fn schedule_of(&self, id: CityActorId) -> Option<Schedule> {
        self.pilot.schedule_of(|o| o.id == id)
    }

    pub(super) fn observe(&mut self, traffic: &sop_core::traffic::Traffic) {
        self.pilot.visit_active(|owner, _| {
            if let Some(run) = traffic.bus_agent(owner.id).and_then(|a| a.bus()) {
                owner.along = run.along;
                owner.stop = run.stop;
            }
        });
    }

    pub(super) fn cancel_pending(&mut self) {
        self.sequence = None;
        while self.pilot.next_request().is_some() {
            self.pilot.resolve(None).expect("pending bus dispatch");
        }
    }
}

impl State {
    pub(crate) fn shown(&self) -> crate::native_departures::LiveRows<'_> {
        crate::native_departures::LiveRows {
            count: self.board.due.len(),
            mine: std::array::from_fn(|i| {
                let row = self.board.due.get(i).filter(|r| r.mine)?;
                let (index, departure) = row.scheduled?;
                let trip = self
                    .assets
                    .service
                    .routes
                    .pilot
                    .as_ref()?
                    .trips()
                    .get(index)?;
                Some((trip.id.as_str(), departure))
            }),
        }
    }

    pub(crate) fn follow_clock(&mut self, traffic: &mut NativeTraffic, now: f64) -> Result<()> {
        let Some(dispatch) = self.pilot.as_mut() else {
            return Ok(());
        };
        let mut result = Ok(());
        dispatch.pilot.visit_active(|owner, schedule| {
            if result.is_ok()
                && let Some(run) = traffic.timetable_run(owner.id)
            {
                result = run.follow(relative(schedule, now));
            }
        });
        Ok(result?)
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "Single Source life callback with current actors, paid graph, camera and support"
    )]
    pub(crate) fn dispatch(
        &mut self,
        life: &crate::native_traffic::CityLife,
        at: [f64; 2],
        stops: Option<&Stops>,
        traffic: &mut sop_core::traffic::Traffic,
        nav: &Navigation,
        coverage: &Coverage,
        world: &impl Ground,
        renderer: &Renderer,
        random: &mut dyn FnMut() -> f64,
        avoid: &mut dyn FnMut(f64, f64) -> bool,
        protected: usize,
    ) -> Result<BusRefill> {
        if self.pilot.is_none() {
            return Ok(BusRefill::Complete(None));
        }
        // Earlier constructor work (initial fill or a waiting passenger)
        // must publish in order even if the life phase has already begun.
        if self
            .pending_origin()
            .is_some_and(|o| matches!(o, Origin::Initial | Origin::Waiting))
        {
            if !self.constructor_ready(traffic, nav, coverage, world, renderer)? {
                return Ok(BusRefill::Pending);
            }
            return self.publish_life(traffic, nav, world, random, protected);
        }
        let dispatch = self.pilot.as_mut().unwrap();
        let service = &self.assets.service;
        if dispatch.sequence != Some(life.sequence()) {
            let platform = self
                .board
                .selected
                .and_then(|sign| stops?.stops.get(sign))
                .and_then(|s| s.lines.first())
                .and_then(|c| {
                    service
                        .lines
                        .get(c.line)?
                        .stops
                        .get(c.halt)?
                        .platform
                        .as_deref()
                });
            dispatch.pilot.begin(
                life.clock(),
                |owner| {
                    let active = traffic.bus_agent(owner.id).and_then(|a| a.bus());
                    Observed {
                        active: active.is_some(),
                        along: active.map_or(owner.along, |r| r.along),
                        stop: active.map_or(owner.stop, |r| r.stop),
                    }
                },
                |x, y| (x - at[0]).hypot(y - at[1]) < sop_core::crowd::population::LIFE_RADIUS,
                platform,
            )?;
            dispatch.sequence = Some(life.sequence());
        }
        let Some(mut request) = dispatch.pilot.next_request() else {
            return Ok(BusRefill::Complete(None));
        };
        if self.pending.is_none() {
            loop {
                let route = service.routes.lines.len() + request.schedule.key.trip;
                let source = service
                    .lines
                    .get(route)
                    .context("scheduled route binding")?
                    .clone();
                let p = source.path.at(request.along);
                let centre = [p.x, p.y];
                if !nav.streets_ready(coverage, centre, 190., &mut self.nearby)? {
                    for &(_, tile) in self.nearby.entries() {
                        if !self.metadata_tiles.contains(&tile) {
                            ensure!(
                                self.metadata_tiles.len() < 128,
                                "scheduled bus road interest"
                            );
                            self.metadata_tiles.push(tile);
                        }
                    }
                    self.hold = Some("scheduled_road_metadata");
                    return Ok(BusRefill::Pending);
                }
                let edges = nav.traffic_edges_within(coverage, centre, 190., &mut self.nearby)?;
                let starts = Starts::prepare(&nav.drive, std::slice::from_ref(&source), &edges)?;
                let mut clear = |x, y| {
                    avoid(x, y)
                        && !traffic.agents().iter().any(|a| {
                            let car = &a.vehicle().car;
                            (car.x - x).hypot(car.y - y) < 20.
                        })
                };
                if let Some(start) =
                    starts.at(&nav.drive, source, request.along, request.max, &mut clear)?
                {
                    if !self.can_select(renderer) {
                        self.hold = Some("scheduled_caption_capacity");
                        return Ok(BusRefill::Pending);
                    }
                    self.selected(start, Origin::Scheduled)?;
                    break;
                }
                dispatch.pilot.resolve(None)?;
                let Some(next) = dispatch.pilot.next_request() else {
                    return Ok(BusRefill::Complete(None));
                };
                request = next;
            }
        }
        let pending = self.pending.as_ref().context("scheduled start")?;
        if pending.origin != Origin::Scheduled {
            return Ok(BusRefill::Pending);
        }
        ensure!(
            pending.route == self.assets.service.routes.lines.len() + request.schedule.key.trip,
            "scheduled owner changed"
        );
        if !self.constructor_ready(traffic, nav, coverage, world, renderer)? {
            return Ok(BusRefill::Pending);
        }
        let outcome = self.publish_life(traffic, nav, world, random, protected)?;
        if let BusRefill::Complete(Some(id)) = outcome {
            let run = traffic
                .agents_mut_bus(id)
                .context("scheduled traffic admission")?;
            run.follow(relative(request.schedule, life.clock()))?;
            self.pilot.as_mut().unwrap().pilot.resolve(Some((
                Owner {
                    id,
                    along: run.along,
                    stop: run.stop,
                },
                run.along,
            )))?;
        }
        Ok(outcome)
    }
}

fn relative(schedule: Schedule, now: f64) -> Option<f64> {
    schedule.follow_clock.then_some(now - schedule.start)
}
