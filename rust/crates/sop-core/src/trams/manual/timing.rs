//! The service has a frequency table and an actual car, not a GTFS trip ID.
//! Fix one reference minute at relief. Subsequent minutes are cumulative
//! DPP journey times. Queues and repeated door cycles never move that target.
use super::line9::CALLS;
use crate::trams::Halt;

const DIAGRAM: usize = CALLS.len() * 2;
const DAY: u16 = 1440;

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Timing {
    /// Current platform in the game line, including both Žižkov calls.
    pub call: u8,
    /// Planned local minute, 0 being midnight.
    pub departure_minute: u16,
    /// Last departure relative to the plan in seconds. Negative is early.
    pub last_delta_s: Option<i32>,
    #[serde(skip)]
    rolling_delta_s: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leg {
    pub minutes: u8,
    pub same_name: bool,
}

fn entry(i: usize) -> (&'static str, u8) {
    if i < CALLS.len() {
        let (name, out, _) = CALLS[i];
        (name, out)
    } else {
        let (name, _, back) = CALLS[DIAGRAM - 1 - i];
        (name, back)
    }
}

fn leg(i: usize) -> Option<Leg> {
    if (i + 1).is_multiple_of(CALLS.len()) {
        return None;
    }
    let (a, t) = entry(i);
    let (b, u) = entry(i + 1);
    Some(Leg {
        minutes: u - t,
        same_name: a == b,
    })
}

impl Timing {
    pub(in crate::trams) fn timetable_row(call: usize) -> (&'static str, u8) {
        entry(call)
    }

    pub(in crate::trams) fn duration(first: usize) -> u16 {
        u16::from(entry(first + CALLS.len() - 1).1)
    }

    pub(in crate::trams) fn delta_s(minute: u16, clock: f64) -> i32 {
        let dt = clock - f64::from(minute) * 60.;
        ((dt + 43200.).rem_euclid(86400.) - 43200.).round() as i32
    }

    pub(in crate::trams) fn for_relief(
        halts: &[Halt],
        call: usize,
        clock: f64,
        remaining: f64,
        late: f64,
    ) -> Option<Self> {
        // A diversion with a different station sequence has no matching
        // diagram. Keep the existing driving and door controls available.
        if call >= DIAGRAM
            || halts.len() != DIAGRAM
            || halts
                .iter()
                .enumerate()
                .any(|(i, h)| h.to.is_some() || h.name != entry(i).0)
        {
            return None;
        }
        let target = (clock + remaining - late) / 60.;
        let departure_minute = target.ceil().rem_euclid(f64::from(DAY)) as u16;
        Some(Self {
            call: call as u8,
            departure_minute,
            last_delta_s: None,
            rolling_delta_s: None,
        })
    }

    pub fn outbound(self) -> bool {
        usize::from(self.call) < CALLS.len()
    }

    /// The next three legs fit the four-row APEX screen. Don't advertise
    /// return platforms at the far end of this run.
    pub fn following(self) -> [Option<Leg>; 3] {
        let start = usize::from(self.call);
        let last = if self.outbound() {
            CALLS.len()
        } else {
            DIAGRAM
        };
        std::array::from_fn(|r| (start + r < last).then(|| leg(start + r)).flatten())
    }

    pub(in crate::trams) fn motion(&mut self, clock: f64, speed: f64, exchanged: bool) {
        if speed == 0. || !exchanged {
            self.rolling_delta_s = None;
        } else if self.rolling_delta_s.is_none() {
            // Timestamp the pull away, not the later crossing of the
            // nine metre platform boundary. Moving to align and stopping
            // again cancels this sample. Work across midnight and Sunday.
            self.rolling_delta_s = Some(Self::delta_s(self.departure_minute, clock));
        }
    }

    pub(in crate::trams) fn leave(&mut self) {
        self.last_delta_s = self.rolling_delta_s.take();
        // One game minute across either turning loop. The public stop
        // posters describe neither break durations nor a driver roster.
        let step = leg(usize::from(self.call)).map_or(1, |l| l.minutes);
        self.departure_minute = (self.departure_minute + u16::from(step)) % DAY;
        self.call = (self.call + 1) % (DIAGRAM as u8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn route() -> Vec<Halt> {
        (0..DIAGRAM)
            .map(|i| Halt {
                station: i as f64 * 100.,
                name: entry(i).0.into(),
                platform: None,
                dwell: 18.,
                to: None,
            })
            .collect()
    }
    fn begin(i: usize) -> Timing {
        Timing::for_relief(&route(), i, 23. * 3600. + 58. * 60. + 7., 17., 0.).unwrap()
    }

    #[test]
    fn scheduled_minutes_are_fixed_at_relief_through_midnight() {
        let mut t = begin(14);
        for (i, (name, time)) in [
            ("Anděl", 1439),
            ("Arbesovo náměstí", 0),
            ("Švandovo divadlo", 1),
            ("Újezd", 2),
            ("Národní divadlo", 5),
            ("Národní třída", 7),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(entry(usize::from(t.call)).0, name);
            assert_eq!(t.departure_minute, time);
            if i == 0 {
                t.motion(86315., 0.15, true);
                t.motion(86317., 0., true);
                t.motion(86336., 0.2, true);
                t.motion(86355., 2.1, true);
            } else if i == 1 {
                t.motion(2., 0.5, true);
            }
            t.leave();
            assert_eq!(
                t.last_delta_s,
                match i {
                    0 => Some(-4),
                    1 => Some(2),
                    _ => None,
                }
            );
        }
        let l = Timing::for_relief(&route(), 14, 5., 14., 76.).unwrap();
        assert_eq!(l.departure_minute, 0);
    }

    #[test]
    fn both_duplicate_calls_are_kept_and_both_termini_end_the_list() {
        for start in [28, 44] {
            let t = begin(start);
            let legs = t.following();
            assert!(!legs[0].unwrap().same_name);
            assert_eq!(
                legs[1],
                Some(Leg {
                    minutes: 1,
                    same_name: true
                })
            );
            assert!(!legs[2].unwrap().same_name);
        }
        let mut t = begin(36);
        assert!(t.outbound());
        assert_eq!(
            t.following(),
            [
                Some(Leg {
                    minutes: 2,
                    same_name: false
                }),
                None,
                None
            ]
        );
        t.leave();
        assert_eq!(t.following(), [None; 3]);
        t.leave();
        assert!(!t.outbound());
        t = begin(75);
        assert_eq!(t.following(), [None; 3]);
        t.leave();
        assert_eq!(t.call, 0);
        assert!(t.outbound());
    }

    #[test]
    fn return_route_has_its_own_times_and_diversions_have_no_invented_departures() {
        let mut t = begin(56);
        assert!(!t.outbound());
        assert_eq!(entry(56).0, "Národní třída");
        for (name, dt) in [
            ("Národní divadlo", 1),
            ("Újezd", 3),
            ("Švandovo divadlo", 5),
            ("Arbesovo náměstí", 6),
            ("Anděl", 9),
        ] {
            t.leave();
            assert_eq!(entry(usize::from(t.call)).0, name);
            assert_eq!(t.departure_minute, dt - 1);
        }
        let mut halts = route();
        halts[15].name = "Diversion".to_owned();
        assert!(Timing::for_relief(&halts, 0, 0., 20., 0.).is_none());
        assert!(Timing::for_relief(&halts[1..], 0, 0., 20., 0.).is_none());
    }
}
