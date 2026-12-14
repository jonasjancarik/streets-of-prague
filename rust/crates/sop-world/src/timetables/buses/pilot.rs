//! Source busPilot.ts. Logical trip time and admissions only. The caller
//! keeps Traffic ownership and supplies the last observed progress on unload.
use super::{
    DAY, DecodeError, MAX_POINTS, MAX_STOPS, Polyline, Value, WEEK, invalid, number, text,
};
use std::collections::{BTreeMap, BTreeSet};

const MAX_TRIPS: usize = 512;
pub struct Call {
    pub along: f64,
    pub name: String,
    pub platform: String,
    pub arrival: f64,
    pub departure: f64,
}
pub struct Trip {
    pub id: String,
    pub destination: String,
    pub calls: Vec<Call>,
    shape: usize,
    days: [bool; 3],
}
#[derive(Default)]
pub struct Catalogue {
    shapes: Vec<Polyline>,
    trips: Vec<Trip>,
}
impl Catalogue {
    pub fn trips(&self) -> &[Trip] {
        &self.trips
    }
    pub fn path(&self, index: usize) -> Option<&Polyline> {
        self.shapes.get(self.trips.get(index)?.shape)
    }
    pub fn retained_bytes(&self) -> usize {
        self.shapes.capacity() * size_of::<Polyline>()
            + self
                .shapes
                .iter()
                .map(|p| p.retained_bytes() - size_of::<Polyline>())
                .sum::<usize>()
            + self.trips.capacity() * size_of::<Trip>()
            + self
                .trips
                .iter()
                .map(|p| {
                    p.id.capacity()
                        + p.destination.capacity()
                        + p.calls.capacity() * size_of::<Call>()
                        + p.calls
                            .iter()
                            .map(|c| c.name.capacity() + c.platform.capacity())
                            .sum::<usize>()
                })
                .sum::<usize>()
    }
    pub(super) fn decode(value: &Value) -> Result<Self, DecodeError> {
        if value.is_null() {
            return Ok(Self::default());
        }
        let raw = value["shapes"]
            .as_object()
            .ok_or_else(|| invalid("bus pilot shapes"))?;
        let rows = value["trips"]
            .as_array()
            .ok_or_else(|| invalid("bus pilot trips"))?;
        if raw.len() > MAX_TRIPS || rows.len() > MAX_TRIPS {
            return Err(DecodeError::Resource("bus pilot trips"));
        }
        let mut shapes = Vec::with_capacity(raw.len());
        let mut lookup = BTreeMap::new();
        let mut points = 0;
        for (id, pts) in raw {
            let pts = pts.as_array().ok_or_else(|| invalid("bus pilot points"))?;
            points += pts.len();
            if points > MAX_POINTS {
                return Err(DecodeError::Resource("bus pilot points"));
            }
            let coords = pts
                .iter()
                .map(|p| {
                    let pair = tuple(p, 2)?;
                    Ok([number(&pair[0])?, number(&pair[1])?])
                })
                .collect::<Result<Vec<_>, DecodeError>>()?;
            lookup.insert(id.as_str(), shapes.len());
            shapes.push(Polyline::new(coords).map_err(|_| invalid("bus pilot path"))?);
        }
        let mut trips = Vec::with_capacity(rows.len());
        let mut visits = 0;
        let mut seen = BTreeSet::new();
        for row in rows {
            let p = tuple(row, 5)?;
            let Some(&shape) = lookup.get(text(&p[1])?.as_str()) else {
                continue;
            };
            let id = text(&p[0])?;
            if id.is_empty() || !seen.insert(id.clone()) {
                return Err(invalid("bus pilot trip id"));
            }
            let mut days = [false; 3];
            for kind in p[3]
                .as_array()
                .ok_or_else(|| invalid("bus pilot calendar"))?
            {
                days[match kind.as_str() {
                    Some("weekday") => 0,
                    Some("saturday") => 1,
                    Some("sunday") => 2,
                    _ => return Err(invalid("bus pilot service day")),
                }] = true;
            }
            let raw = p[4]
                .as_array()
                .filter(|v| v.len() >= 2)
                .ok_or_else(|| invalid("bus pilot visits"))?;
            visits += raw.len();
            if visits > MAX_STOPS {
                return Err(DecodeError::Resource("bus pilot visits"));
            }
            let mut calls = Vec::<Call>::with_capacity(raw.len());
            for call in raw {
                let c = tuple(call, 5)?;
                let along = number(&c[0])?;
                let arrival = number(&c[3])?;
                let departure = number(&c[4])?;
                if along < 0.
                    || arrival < 0.
                    || departure < arrival
                    || departure > WEEK
                    || calls
                        .last()
                        .is_some_and(|p| p.along >= along || p.departure > arrival)
                {
                    return Err(invalid("bus pilot visit order"));
                }
                calls.push(Call {
                    along,
                    name: text(&c[1])?,
                    platform: text(&c[2])?,
                    arrival,
                    departure,
                });
            }
            trips.push(Trip {
                id,
                destination: text(&p[2])?,
                shape,
                days,
                calls,
            });
        }
        Ok(Self { shapes, trips })
    }
}
fn tuple(v: &Value, count: usize) -> Result<&[Value], DecodeError> {
    v.as_array()
        .filter(|v| v.len() == count)
        .map(Vec::as_slice)
        .ok_or_else(|| invalid("bus pilot tuple"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub day: usize,
    pub trip: usize,
}
#[derive(Clone, Copy, Debug)]
pub struct Schedule {
    pub key: Key,
    pub start: f64,
    pub follow_clock: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Request {
    pub schedule: Schedule,
    pub along: f64,
    pub max: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Observed {
    pub along: f64,
    pub stop: usize,
    pub active: bool,
}
#[derive(Clone, Copy)]
struct State<Id> {
    run: Option<(Id, Schedule)>,
    along: f64,
    delay: f64,
    finished: bool,
}
/// One slot per service-day and trip. Unloaded runs keep their actual
/// progress. No logical state can create or move an actor on its own.
pub struct Pilot<Id> {
    source: std::sync::Arc<Catalogue>,
    states: Vec<Option<State<Id>>>,
    last: f64,
    pending: std::collections::VecDeque<(Request, Option<f64>)>,
}
impl<Id: Copy> Pilot<Id> {
    pub fn new(source: &std::sync::Arc<Catalogue>) -> Self {
        Self {
            source: source.clone(),
            states: vec![None; 7 * source.trips.len()],
            last: f64::NEG_INFINITY,
            pending: std::collections::VecDeque::with_capacity(source.trips.len() * 2),
        }
    }
    pub fn reservation(trips: usize) -> usize {
        size_of::<Self>()
            + 7 * trips * size_of::<Option<State<Id>>>()
            + 2 * trips * size_of::<(Request, Option<f64>)>()
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.states.capacity() * size_of::<Option<State<Id>>>()
            + self.pending.capacity() * size_of::<(Request, Option<f64>)>()
    }
    fn state_index(key: Key) -> usize {
        key.trip * 7 + key.day
    }
    pub fn schedule(&self, key: Key) -> Option<Schedule> {
        if key.day >= 7 || key.trip >= self.states.len() / 7 {
            return None;
        }
        self.states[Self::state_index(key)]?.run.map(|(_, s)| s)
    }
    /// The half-second Source life boundary observes the previous owner
    /// before making any replacement offer. Never infer unloading by distance.
    pub fn update(
        &mut self,
        now: f64,
        observe: impl FnMut(Id) -> Observed,
        near: impl FnMut(f64, f64) -> bool,
        platform: Option<&str>,
        mut spawn: impl FnMut(Request) -> Option<(Id, f64)>,
    ) -> Result<(), DecodeError> {
        self.begin(now, observe, near, platform)?;
        while let Some(request) = self.next_request() {
            self.resolve(spawn(request))?;
        }
        Ok(())
    }

    /// Keep a road or caption readiness wait on its exact offer. No earlier
    /// spawn, upstream retry, retirement observation or RNG draw is replayed.
    pub fn next_request(&self) -> Option<Request> {
        self.pending.front().map(|(request, _)| *request)
    }

    pub fn resolve(&mut self, admitted: Option<(Id, f64)>) -> Result<(), DecodeError> {
        let Some((request, retry)) = self.pending.front_mut() else {
            return Err(invalid("bus pilot offer absent"));
        };
        if let Some((id, along)) = admitted {
            if !along.is_finite() {
                return Err(invalid("bus pilot spawn progress"));
            }
            let schedule = request.schedule;
            let slot = &mut self.states[Self::state_index(schedule.key)];
            *slot = Some(State {
                run: Some((id, schedule)),
                delay: slot.map_or(0., |s| s.delay),
                along,
                finished: false,
            });
        } else if let Some(at) = retry.take() {
            request.max = request.max.min(request.along);
            request.along = at;
            return Ok(());
        }
        self.pending.pop_front();
        Ok(())
    }

    pub fn schedule_of(&self, mut matches: impl FnMut(Id) -> bool) -> Option<Schedule> {
        self.states
            .iter()
            .flatten()
            .filter_map(|s| s.run)
            .find_map(|(id, schedule)| matches(id).then_some(schedule))
    }

    pub fn visit_active(&mut self, mut visit: impl FnMut(&mut Id, Schedule)) {
        for state in self.states.iter_mut().flatten() {
            if let Some((id, schedule)) = &mut state.run {
                visit(id, *schedule);
            }
        }
    }

    pub fn begin(
        &mut self,
        now: f64,
        mut observe: impl FnMut(Id) -> Observed,
        mut near: impl FnMut(f64, f64) -> bool,
        platform: Option<&str>,
    ) -> Result<(), DecodeError> {
        if !self.pending.is_empty() {
            return Err(invalid("bus pilot offer unresolved"));
        }
        let source = &self.source;
        if !(0. ..WEEK).contains(&now) {
            return Err(invalid("bus pilot clock or source"));
        }
        let seek = (now - self.last).abs() > 3.;
        let rollover = (WEEK - 3. ..WEEK).contains(&self.last) && now < 3.;
        self.last = now;
        for (i, slot) in self.states.iter_mut().enumerate() {
            let Some(state) = slot.as_mut() else { continue };
            let Some((id, schedule)) = &mut state.run else {
                if seek {
                    *slot = None
                }
                continue;
            };
            let view = observe(*id);
            if !view.along.is_finite() {
                return Err(invalid("bus pilot observed progress"));
            }
            if seek {
                if !view.active {
                    *slot = None;
                    continue;
                }
                if rollover {
                    schedule.start -= WEEK
                } else {
                    schedule.follow_clock = false
                }
                state.delay = 0.;
                state.along = view.along;
            }
            if view.active {
                continue;
            }
            if !schedule.follow_clock {
                *slot = None;
                continue;
            }
            let calls = &source.trips[i / 7].calls;
            state.along = view.along;
            state.finished = view.stop >= calls.len();
            let index = view.stop.min(calls.len() - 1);
            let from = &calls[index.saturating_sub(1)];
            let to = &calls[index];
            let fraction = if to.along > from.along {
                ((view.along - from.along) / (to.along - from.along)).clamp(0., 1.)
            } else {
                0.
            };
            let planned = from.departure + fraction * (to.arrival - from.departure);
            state.delay = state.delay.max(now - schedule.start - planned);
            state.run = None;
        }
        let day = (now / DAY).floor() as i32;
        for service in [day - 1, day] {
            let weekday = service.rem_euclid(7) as usize;
            let kind = match weekday {
                5 => 1,
                6 => 2,
                _ => 0,
            };
            let start = f64::from(service) * DAY;
            for (index, trip) in source.trips.iter().enumerate() {
                if !trip.days[kind] {
                    continue;
                }
                let key = Key {
                    day: weekday,
                    trip: index,
                };
                let slot = &mut self.states[Self::state_index(key)];
                if slot.is_some_and(|s| s.finished || s.run.is_some()) {
                    continue;
                }
                let delay = slot.map_or(0., |s| s.delay);
                let relative = now - start - delay;
                let calls = &trip.calls;
                if relative < calls[0].departure || relative > calls.last().unwrap().departure {
                    continue;
                }
                let past = slot.map_or(f64::NEG_INFINITY, |s| s.along);
                let pickup = platform.filter(|p| !p.is_empty()).and_then(|p| {
                    calls
                        .iter()
                        .enumerate()
                        .skip(1)
                        .find(|(_, c)| {
                            c.platform == p
                                && c.along > past + 18.
                                && relative >= c.arrival - 45.
                                && relative <= c.arrival + 45.
                        })
                        .map(|(i, _)| i)
                });
                let Some(next) =
                    pickup.or_else(|| (1..calls.len()).find(|&i| calls[i].departure >= relative))
                else {
                    continue;
                };
                let from = &calls[next - 1];
                let to = &calls[next];
                if to.along - from.along < 35. {
                    continue;
                }
                let fraction = ((relative - from.departure)
                    / (to.arrival - from.departure).max(1.))
                .clamp(0., 1.);
                let max = to.along - 18.;
                let nominal = (max - 12.).min(from.along + (to.along - from.along) * fraction);
                let along = slot.map_or(0., |s| s.along).max(nominal);
                if along >= max {
                    continue;
                }
                let point = source.shapes[trip.shape].at(along);
                if !near(point.x, point.y) {
                    continue;
                }
                let schedule = Schedule {
                    key,
                    start,
                    follow_clock: true,
                };
                let upstream = slot.map_or(0., |s| s.along).max(from.along).max(max - 150.);
                let retry = (pickup.is_some() && upstream < along).then_some(upstream);
                self.pending.push_back((
                    Request {
                        schedule,
                        along,
                        max,
                    },
                    retry,
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pilot() -> Pilot<u32> {
        let input = serde_json::json!({"shapes":{"road":[[0,0],[500,0],[1000,0]]},"trips":[
            ["test","road","East",["weekday","sunday"],[[0,"First","A",100,100],[500,"Second","B",200,200],[1000,"End","C",300,300]]]
        ]});
        Pilot::new(&std::sync::Arc::new(Catalogue::decode(&input).unwrap()))
    }
    const KEY: Key = Key { day: 0, trip: 0 };
    #[test]
    fn readiness_wait_preserves_exact_offer_and_single_upstream_retry() {
        let mut p = pilot();
        assert_eq!(p.retained_bytes(), Pilot::<u32>::reservation(1));
        p.begin(199., |_| panic!(), |_, _| true, Some("B")).unwrap();
        let offer = p.next_request().unwrap();
        assert!(p.begin(199., |_| panic!(), |_, _| true, Some("B")).is_err());
        assert_eq!(p.next_request().unwrap().along, offer.along);
        p.resolve(None).unwrap();
        let retry = p.next_request().unwrap();
        assert!(retry.along < offer.along);
        assert_eq!(retry.max, offer.along);
        assert!(p.resolve(Some((41, f64::NAN))).is_err());
        assert_eq!(p.next_request().unwrap().along, retry.along);
        p.resolve(Some((41, retry.along))).unwrap();
        assert!(p.next_request().is_none());
        assert!(p.resolve(None).is_err());
        p.visit_active(|owner, s| {
            assert_eq!(s.key, KEY);
            assert_eq!(*owner, 41);
            *owner = 42;
        });
        p.begin(
            200.,
            |id| {
                assert_eq!(id, 42);
                Observed {
                    along: retry.along,
                    stop: 1,
                    active: true,
                }
            },
            |_, _| true,
            None,
        )
        .unwrap();
        assert!(p.next_request().is_none());
    }
    #[test]
    fn original_pilot_delay_rejoin_and_seek() {
        let mut p = pilot();
        let mut output = Vec::new();
        for now in [150, 151, 152, 153, 154] {
            p.update(
                f64::from(now),
                |id| {
                    assert_eq!(id, 1);
                    Observed {
                        along: 250.,
                        stop: 1,
                        active: now == 152,
                    }
                },
                |_, _| now != 150 && now != 153,
                None,
                |q| {
                    assert_eq!(q.schedule.key, KEY);
                    assert!(q.along < q.max);
                    output.push(q.along);
                    Some((output.len() as u32, q.along))
                },
            )
            .unwrap();
        }
        assert_eq!(output, [255., 255.]);
        p.update(
            180.,
            |id| {
                assert_eq!(id, 2);
                Observed {
                    along: 260.,
                    stop: 1,
                    active: true,
                }
            },
            |_, _| true,
            None,
            |_| panic!(),
        )
        .unwrap();
        assert!(!p.schedule(KEY).unwrap().follow_clock);
        p.update(
            181.,
            |_| Observed {
                along: 260.,
                stop: 1,
                active: false,
            },
            |_, _| false,
            None,
            |_| panic!(),
        )
        .unwrap();
        assert!(p.schedule(KEY).is_none());
    }
    #[test]
    fn waiting_platform_upstream_retry_and_retirement() {
        let mut p = pilot();
        let mut sent = Vec::new();
        p.update(
            205.,
            |_| panic!(),
            |x, y| x == 470. && y == 0.,
            Some("B"),
            |q| {
                sent.push((q.along, q.max));
                (sent.len() == 2).then_some((5, q.along))
            },
        )
        .unwrap();
        assert_eq!(sent, [(470., 482.), (332., 470.)]);
        for now in [206., 207.] {
            p.update(
                now,
                |_| Observed {
                    along: 999.,
                    stop: 3,
                    active: false,
                },
                |_, _| true,
                None,
                |_| panic!(),
            )
            .unwrap();
        }
        assert!(p.schedule(KEY).is_none());
    }
    #[test]
    fn sunday_service_survives_week_boundary() {
        let mut p = pilot();
        let key = Key { day: 6, trip: 0 };
        p.states[Pilot::<u32>::state_index(key)] = Some(State {
            run: Some((
                8,
                Schedule {
                    key,
                    start: 6. * DAY,
                    follow_clock: true,
                },
            )),
            along: 0.,
            delay: 0.,
            finished: false,
        });
        p.last = WEEK - 1.;
        p.update(
            0.5,
            |_| Observed {
                along: 0.,
                stop: 1,
                active: true,
            },
            |_, _| false,
            None,
            |_| panic!(),
        )
        .unwrap();
        let schedule = p.schedule(key).unwrap();
        assert!(schedule.follow_clock);
        assert_eq!(schedule.start, -DAY);
    }
}
