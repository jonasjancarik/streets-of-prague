/// Progress of a rostered driver. Station and halt remain in line coordinates.
#[derive(Debug, Default, serde::Serialize)]
pub struct Duty {
    pub timing: Option<super::Timing>,
    pub served: u32,
    pub missed: u32,
    pub exchanged: bool,
    pub overspeed_s: f64,
    /// A completed roster ends here. Door proof is still independent.
    pub terminus_hold: bool,
    pub warning: f64,
    /// A physical close contact can extend the departure warning.
    pub close_held: bool,
    pub closing: f64,
    pub obstructed: u8,
    /// One bit per requested portal. Outside demand mode zero selects all.
    pub released: u8,
    pub demand: bool,
    pub automatic: bool,
    /// 0 is closed, 0.8 is fully open. Each leaf pair has its own timing.
    pub strokes: [f64; 6],
    pub quiet: [f32; 6],
    pub attempts: [u8; 6],
    pub caution: u8,
    pub held: u8,
    reversing: u8,
}

const TRAVEL: f64 = 0.8;
const WARNING: f64 = 3.;
const QUIET: f32 = 3.;
const ALL: u8 = 63;

impl Duty {
    pub fn selected(&self) -> u8 {
        if self.released == 0 && !self.demand {
            ALL
        } else {
            self.released
        }
    }

    pub fn open_mask(&self) -> u8 {
        self.strokes
            .iter()
            .enumerate()
            .fold(0, |mask, (i, t)| mask | (u8::from(*t > 0.) << i))
    }

    /// Demand release can be unused, including on a second stop request
    /// after a completed exchange. Never infer that from the open mask
    /// alone: a requested pair can be closing under automatic control.
    pub fn unused_release(&self) -> bool {
        self.demand
            && self.released == 0
            && self.open_mask() == 0
            && self.closing == 0.
            && self.warning == 0.
    }

    /// The yellow switch abandons closure on the remaining pairs, without
    /// opening a previously closed entrance. The exchange owner calls
    /// begin_exchange once the existing stop reservation is secured.
    pub fn resume_demand(&mut self) -> bool {
        if self.warning == 0.
            && self.closing == 0.
            && self.caution == 0
            && self.held == 0
            && !self.strokes.iter().any(|&v| v > 0. && v < TRAVEL)
        {
            return false;
        }
        let remaining = self.open_mask();
        if remaining == 0 {
            return false;
        }
        self.released = remaining;
        self.demand = true;
        true
    }

    /// Return the exchange to the driver just once, including a stop
    /// where nobody used the released doors.
    pub fn finish_exchange(&mut self) {
        if !self.exchanged {
            self.served += 1;
        }
        self.exchanged = true;
        self.close_doors();
    }

    /// The open button also abandons an outstanding departure warning.
    pub fn begin_exchange(&mut self) {
        self.warning = 0.;
        self.closing = 0.;
        self.quiet.fill(0.);
        self.caution = 0;
        self.attempts.fill(0);
        self.held = 0;
        self.obstructed = 0;
        self.reversing = 0;
        self.strokes = std::array::from_fn(|i| {
            if self.selected() & (1 << i) != 0 {
                TRAVEL
            } else {
                0.
            }
        });
    }

    /// A rider in the stop queue may reach a different entrance after the
    /// initial release. Keep all other strokes, warnings and retries intact.
    pub fn platform_requests(&mut self, mask: u8) {
        if !self.demand || self.exchanged || self.warning > 0. || self.closing > 0. {
            return;
        }
        let new = mask & ALL & !self.released;
        self.released |= new;
        for i in 0..6 {
            if new & (1 << i) != 0 {
                self.strokes[i] = TRAVEL;
                self.quiet[i] = 0.;
            }
        }
    }

    pub fn request_close(&mut self) {
        if self.warning == 0. {
            self.warning = WARNING;
            self.held = 0;
            self.attempts.fill(0);
            self.caution = self.open_mask();
        }
    }

    /// Keep a positive warning until the driver lets go. Even a quick
    /// tap gives the minimum warning. Do not start a second timer on release.
    pub fn advance_warning(&mut self, dt: f64) -> bool {
        if self.warning <= 0. {
            return false;
        }
        let floor = if self.close_held { f64::EPSILON } else { 0. };
        self.warning = (self.warning - dt).max(floor);
        self.warning == 0.
    }

    pub fn close_doors(&mut self) {
        self.released = 0;
        self.demand = false;
        self.warning = 0.;
        self.caution = 0;
        self.closing = self.strokes.into_iter().fold(0., f64::max);
    }

    /// A beam broken through many ticks counts once, not as repeated
    /// attempts. Reverse to full clearance even for a momentary obstruction.
    fn stroke(&mut self, i: usize, dt: f64, blocked: bool) {
        let bit = 1 << i;
        let t = self.strokes[i];
        if t == 0. {
            return;
        }
        if blocked && self.reversing & bit == 0 && self.held & bit == 0 {
            self.reversing |= bit;
            self.attempts[i] += 1;
            if self.attempts[i] >= 3 {
                self.held |= bit;
            }
        }
        if !blocked && t == TRAVEL {
            self.reversing &= !bit;
        }
        if (self.reversing | self.held) & bit != 0 {
            self.strokes[i] = (t + dt).min(TRAVEL);
            self.obstructed |= bit;
        } else {
            self.strokes[i] = (t - dt).max(0.);
        }
    }

    /// The driver's close command takes over the remaining open portals,
    /// never reopening a portal that already proved closed in automatic mode.
    pub fn advance_doors(&mut self, dt: f64, occupied: u8) {
        if self.warning > 0. {
            self.advance_warning(dt);
            return;
        }
        self.obstructed = 0;
        for i in 0..6 {
            self.stroke(i, dt, occupied & (1 << i) != 0);
        }
        self.closing = self.strokes.into_iter().fold(0., f64::max);
    }

    /// 'reserved' includes people not yet at the threshold. Only an actual
    /// broken beam interrupts a closing stroke. An unused door stays shut.
    pub fn advance_automatic(&mut self, dt: f64, reserved: u8, occupied: u8) {
        if !self.automatic || !self.demand || self.warning > 0. {
            return;
        }
        self.obstructed = 0;
        self.caution = 0;
        for i in 0..6 {
            let bit = 1 << i;
            if self.strokes[i] == 0. {
                continue;
            }
            if self.strokes[i] < TRAVEL || (self.reversing | self.held) & bit != 0 {
                let blocked = occupied & bit != 0;
                if !blocked && self.strokes[i] == TRAVEL && self.held & bit == 0 {
                    self.reversing &= !bit;
                    self.quiet[i] = 0.;
                } else {
                    self.stroke(i, dt, blocked);
                    if self.strokes[i] > 0. && self.obstructed & bit == 0 {
                        self.caution |= bit;
                    }
                    continue;
                }
            }
            if (reserved | occupied) & bit != 0 {
                self.quiet[i] = 0.;
                continue;
            }
            self.quiet[i] += dt as f32;
            if self.quiet[i] >= QUIET {
                self.caution |= bit;
            }
            if self.quiet[i] >= QUIET + WARNING as f32 {
                self.stroke(i, dt, false);
            }
        }
    }
}

#[test]
fn platform_queue_requests_only_new_entrances_on_a_live_release() {
    let mut run = Duty {
        demand: true,
        automatic: true,
        released: 1,
        ..Default::default()
    };
    run.begin_exchange();
    run.advance_automatic(0.5, 0, 0);
    run.platform_requests(0b1101_0001);
    assert_eq!((run.released, run.open_mask()), (17, 17));
    assert_eq!(run.quiet[0], 0.5);
    for _ in 0..240 {
        run.advance_automatic(1. / 60., 16, 0);
    }
    assert_eq!(run.caution, 1);
    run.request_close();
    run.platform_requests(2);
    assert_eq!(run.open_mask(), 17);
    run.finish_exchange();
    run.demand = true;
    run.released = 17;
    run.begin_exchange();
    run.platform_requests(32);
    assert_eq!(run.open_mask(), 17);
}

#[test]
fn a_release_during_closure_restores_only_the_unproved_portals() {
    let mut run = Duty {
        released: 1 | 4 | 32,
        ..Default::default()
    };
    run.begin_exchange();
    assert!(!run.resume_demand());
    run.request_close();
    assert!(run.resume_demand());
    run.begin_exchange();
    assert_eq!(run.warning, 0.);
    assert_eq!(run.open_mask(), 37);
    assert!(!run.unused_release());
    run.finish_exchange();
    run.advance_doors(0.65, 0);
    run.advance_doors(0.25, 4);
    assert!(run.exchanged);
    assert!(run.resume_demand());
    assert_eq!(run.released, 4);
    run.begin_exchange();
    assert_eq!(run.open_mask(), 4);
    assert_eq!(run.strokes[2], TRAVEL);
    assert_eq!((run.closing, run.obstructed), (0., 0));
    run.finish_exchange();
    run.advance_doors(TRAVEL, 0);
    assert_eq!(run.served, 1);
    assert!(!run.resume_demand());
}

#[test]
fn only_a_genuinely_unused_release_can_be_cancelled_by_power() {
    let mut run = Duty {
        demand: true,
        ..Default::default()
    };
    run.begin_exchange();
    assert!(run.unused_release());
    run.finish_exchange();
    assert_eq!((run.served, run.closing), (1, 0.));
    assert!(!run.unused_release());
    run.demand = true;
    run.released = 16;
    run.begin_exchange();
    assert!(!run.unused_release());
    run.strokes.fill(0.);
    assert!(!run.unused_release());
    run.finish_exchange();
    assert_eq!(run.served, 1);
}

#[test]
fn first_only_does_not_open_or_check_other_thresholds() {
    let mut run = Duty {
        released: 1,
        ..Default::default()
    };
    run.begin_exchange();
    run.close_doors();
    run.advance_doors(0.2, 62);
    assert_eq!(run.obstructed, 0);
    assert_eq!(run.strokes[1..], [0.; 5]);
    assert!(run.strokes[0] > 0.);
}
#[test]
fn rear_threshold_holds_traction_until_clear() {
    let mut run = Duty::default();
    run.begin_exchange();
    run.close_doors();
    run.advance_doors(0.4, 0);
    run.advance_doors(0.4, 32);
    assert_eq!(run.strokes, [0., 0., 0., 0., 0., 0.8]);
    assert_eq!(run.obstructed, 32);
    run.advance_doors(0.6, 33);
    assert_eq!(run.obstructed, 32);
    assert!(run.closing > 0.);
    run.advance_doors(0.8, 0);
    assert_eq!(run.closing, 0.);
    assert_eq!(run.obstructed, 0);
}

#[test]
fn closing_cannot_outrun_a_held_switch_or_restart_the_warning_on_release() {
    let mut run = Duty::default();
    run.begin_exchange();
    run.request_close();
    run.close_held = true;
    for _ in 0..240 {
        assert!(!run.advance_warning(1. / 60.));
    }
    assert!(run.warning > 0.);
    assert_eq!(run.open_mask(), ALL);
    run.close_held = false;
    assert!(run.advance_warning(1. / 60.));
    assert!(!run.advance_warning(1. / 60.));
    run.close_doors();
    run.advance_doors(TRAVEL, 0);
    assert_eq!(run.open_mask(), 0);

    run.begin_exchange();
    run.request_close();
    run.close_held = true;
    run.advance_warning(0.5);
    run.close_held = false;
    assert!(!run.advance_warning(2.4));
    assert!(run.advance_warning(0.11));
    run.request_close();
    run.begin_exchange();
    assert!(!run.advance_warning(5.));
    assert_eq!(run.open_mask(), ALL);
}

#[test]
fn a_new_warning_after_a_blocked_door_also_waits_for_the_driver() {
    let mut run = Duty {
        released: 1,
        ..Default::default()
    };
    run.begin_exchange();
    run.close_doors();
    run.held = 1;
    run.request_close();
    run.close_held = true;
    for _ in 0..5 {
        run.advance_doors(1., 0);
    }
    assert_eq!(run.strokes[0], TRAVEL);
    assert_eq!(run.open_mask(), 1);
    run.close_held = false;
    run.advance_doors(0.01, 0);
    run.advance_doors(TRAVEL, 0);
    assert_eq!(run.open_mask(), 0);
}

#[test]
fn release_with_no_demand_never_opens_unrequested_doors() {
    let mut run = Duty {
        demand: true,
        automatic: true,
        ..Default::default()
    };
    run.begin_exchange();
    run.advance_automatic(0.1, 0, ALL);
    assert_eq!(run.open_mask(), 0);
    run.close_doors();
    assert_eq!(run.closing, 0.);
}

#[test]
fn obstruction_holds_after_three_distinct_attempts_until_warned_again() {
    let mut run = Duty {
        released: 8,
        ..Default::default()
    };
    run.begin_exchange();
    run.close_doors();
    for attempt in 1..=3 {
        run.advance_doors(0.3, 0);
        for _ in 0..50 {
            run.advance_doors(0.02, 8);
        }
        assert_eq!(run.attempts[3], attempt);
        assert_eq!(run.strokes[3], TRAVEL);
    }
    run.advance_doors(2., 0);
    assert_eq!(run.held, 8);
    assert_eq!(run.closing, TRAVEL);
    run.request_close();
    run.advance_doors(2., 0);
    assert_eq!(run.strokes[3], TRAVEL);
    run.advance_doors(1., 0);
    run.advance_doors(TRAVEL, 0);
    assert_eq!((run.held, run.open_mask(), run.obstructed), (0, 0, 0));
    assert_eq!(run.closing, 0.);
}

#[test]
fn demand_warning_and_stroke_are_local_and_manual_close_does_not_reopen() {
    let mut run = Duty {
        demand: true,
        automatic: true,
        released: 0b100101,
        ..Default::default()
    };
    run.begin_exchange();
    // Two people approach door 1. Door 3 finishes first. Door 6 sees
    // somebody during the warning, well before the leaves start moving.
    for _ in 0..44 {
        run.advance_automatic(0.1, 1, 0);
    }
    assert_eq!(run.caution, 0b100100);
    run.advance_automatic(0.1, 1, 32);
    assert_eq!(run.caution, 4);
    for _ in 0..26 {
        run.advance_automatic(0.1, 1, 0);
    }
    assert_eq!(run.open_mask(), 0b100001);
    for _ in 0..36 {
        run.advance_automatic(0.1, 1, 0);
    }
    assert!(run.strokes[5] > 0. && run.strokes[5] < TRAVEL);
    run.advance_automatic(0.1, 1, 32);
    assert_eq!(run.obstructed, 32);
    assert_eq!(run.attempts[5], 1);
    for _ in 0..4 {
        run.advance_automatic(0.1, 1, 0);
    }
    assert_eq!(run.strokes[5], TRAVEL);
    run.request_close();
    assert_eq!(run.caution, 33);
    run.close_doors();
    assert_eq!(run.open_mask(), 33);
    run.advance_doors(TRAVEL, 0);
    assert_eq!(run.closing, 0.);
}
