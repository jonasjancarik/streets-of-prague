//! Source #offer .job-time. Two quads fit below the last glyph scanline
//! without reserving a new row or changing the published card's hit cells.
use super::{MAX_VERTICES, State, Vertex};

impl State {
    /// Returns only the changed suffix. Removing the meter shortens the
    /// draw range and needs no GPU write. A text rebuild drops this suffix.
    pub(crate) fn offer(&mut self, value: Option<(usize, f64)>) -> Option<usize> {
        if self.offer.is_none() && value.is_none() {
            return None;
        }
        let base = self.vertices.len() - if self.offer.is_some() { 12 } else { 0 };
        let (width, height) = self.extent;
        let meter=self.dock.map(|d|d.meter(self.extent));
        let left=meter.map_or(16,|m|m[0]);
        let next = value.and_then(|(row, fraction)| {
            if !self.valid
                || self.placement.is_some()
                || row >= self.count
                || !fraction.is_finite()
                || !(0. ..=1.).contains(&fraction)
                || base + 12 > MAX_VERTICES
            {
                return None;
            }
            let columns = self.lines[row].trim_end().chars().count();
            let [_,right,top]=meter.unwrap_or_else(||{
                let pixels=self.advances[row][..columns].iter().map(|&w|u32::from(w)).sum::<u32>();
                [16,(16+pixels).min(width),30+row as u32*20]
            });
            if columns == 0 || right <= left || top + 2 > height {
                return None;
            }
            let fill = (f64::from(right - left) * fraction).round() as u32;
            Some((row, fill, right))
        });
        if next == self.offer {
            return None;
        }
        self.clear_touch_corners();
        self.vertices.truncate(base);
        self.offer = next;
        self.status.vertices = base;
        let (row, fill, right) = next?;
        let y = meter.map_or(30. + row as f32 * 20.,|m|m[2] as f32);
        let bottom=y+if meter.is_some(){4.}else{2.};
        let mut quad = |end: u32, alpha: f32| {
            let x = end as f32;
            for (px, py) in [
                (left as f32, y),
                (left as f32, bottom),
                (x, y),
                (x, y),
                (left as f32, bottom),
                (x, bottom),
            ] {
                self.vertices.push(Vertex {
                    uv: [0.; 2],
                    position: [
                        2. * px / width as f32 - 1.,
                        1. - 2. * py / height as f32,
                        0.,
                    ],
                    normal: [0., alpha, 0.],
                    color: [236. / 255., 228. / 255., 214. / 255.],
                });
            }
        };
        quad(right, 0.14);
        quad(left + fill, 1.);
        self.status.vertices = self.vertices.len();
        Some(base)
    }
}

#[test]
fn offer_updates_preserve_the_text_and_pointer_revision() {
    let mut state = State::new();
    let rows = ["Práce", "J vzít práci - K jinou - 10 s", "E EXIT"].map(String::from);
    state.update(&rows, 960, 640).unwrap();
    let layout = state.layout().unwrap();
    let bytes = state.retained_bytes();
    let base = state.vertices.len();
    let [x, _, end, bottom] = layout.row_rect(1).unwrap();
    for fraction in [1., 0.5, 0.25, 0.] {
        assert_eq!(state.offer(Some((1, fraction))), Some(base));
        assert_eq!(state.offer(Some((1, fraction))), None);
        let meter = &state.vertices[base..];
        assert_eq!(meter.len(), 12);
        let px = (meter[8].position[0] + 1.) * 480.;
        assert!((f64::from(px) - x - ((end - x) * fraction).round()).abs() < 0.001);
        assert!(meter.iter().all(|v| {
            let py = f64::from(1. - v.position[1]) * 320.;
            py >= bottom - 2.001 && py <= bottom + 0.001
        }));
        assert!(!state.update(&rows, 960, 640).unwrap());
        assert_eq!(state.layout().unwrap().revision, layout.revision);
        assert_eq!(state.retained_bytes(), bytes);
    }
    state.offer(None);
    assert_eq!(state.vertices.len(), base);
    state.offer(Some((1, 0.7)));
    state.update(&rows, 200, 50).unwrap();
    assert!(state.offer.is_none());
    assert_eq!(state.offer(Some((1, 0.7))), None);
    assert_eq!(state.offer(Some((0, f64::NAN))), None);
    assert_eq!(state.offer(Some((3, 0.9))), None);
    assert_eq!(state.status.vertices, base);
}

/// Source job-meta .late and job-note. All row numbers refer to the
/// original mission card, before blank rows are folded for the street.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobTone {
    Running { late: bool, away: bool },
    Note { success: bool },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Marks {
    pub(super) departures: super::DepartureBadges,
    pub(super) offer_rows: u8,
    pub(super) street_rows: u8,
    pub(super) ride_guide: Option<(super::RideGuide, bool, bool)>,
    pub(super) pad_guide: Option<super::street::guide::Guide>,
    late: u32,
    warning: u32,
    good: u32,
    pub(super) action: Option<[u8; 2]>,
}

impl Marks {
    // Count from the bottom. A street heading can independently fall back
    // when it will not fit, without moving these marks onto another row.
    fn card(tone: JobTone, rows: &[String], compact: bool, trailing: usize) -> Self {
        let mut marks = Self::default();
        let mut below = trailing;
        for (i, row) in rows.iter().enumerate().rev() {
            if below >= super::MAX_ROWS {
                break;
            }
            if !row.is_empty() {
                let bit = 1u32 << below;
                match tone {
                    JobTone::Running { late: true, .. } if i == 4 => marks.late |= bit,
                    JobTone::Running { away: true, .. } if i == 5 => marks.warning |= bit,
                    JobTone::Note { success: true } => marks.good |= bit,
                    JobTone::Note { success: false } => marks.warning |= bit,
                    _ => {}
                }
            }
            if !compact || !row.is_empty() {
                below += 1;
            }
        }
        marks
    }

    pub(super) fn colour(&self, below: usize, column: usize) -> [f32; 3] {
        let bit = 1u32 << below;
        if self.good & bit != 0 {
            [127. / 255., 217. / 255., 138. / 255.]
        } else if self.warning & bit != 0 || (self.late & bit != 0 && column < 4) {
            // The late span is always 0:ss. Distance and pay keep their ink.
            [232. / 255., 64. / 255., 58. / 255.]
        } else {
            [0.94, 0.91, 0.78]
        }
    }
}

impl State {
    pub(crate) fn stage_ride_guide(&mut self, mode: super::RideGuide, cs: bool, look: bool) {
        self.next_marks.ride_guide = Some((mode, cs, look));
    }

    pub(crate) fn stage_pad_guide(&mut self, driving:bool, look:bool, armed:bool, cs:bool) {
        self.next_marks.pad_guide=Some(super::street::guide::Guide{driving,look,armed,cs});
    }

    pub(crate) fn stage_street(&mut self, rows: usize, offer_rows: usize) {
        self.next_marks.offer_rows = if offer_rows <= super::MAX_ROWS {offer_rows as u8} else {0};
        self.next_marks.street_rows = if rows <= super::MAX_ROWS { rows as u8 } else { 0 };
    }
    pub(crate) fn stage_job(
        &mut self,
        tone: JobTone,
        rows: &[String],
        compact: bool,
        trailing: usize,
    ) {
        // JobCard::alongside can stage its tone after the passenger seat.
        let ride_guide = self.next_marks.ride_guide;
        self.next_marks = Marks::card(tone, rows, compact, trailing);
        self.next_marks.ride_guide = ride_guide;
    }
    pub(crate) fn stage_action(&mut self, street_rows: usize, cells: Option<usize>) {
        self.next_marks.action = cells.and_then(|n| {
            ((2..=super::MAX_ROWS).contains(&street_rows) && (3..=super::MAX_COLUMNS).contains(&n))
                .then(|| [(street_rows - 2) as u8, n as u8])
        });
    }

    pub(crate) fn stage_row_action(&mut self, below: usize, line: &str) {
        let n = line.chars().count();
        self.next_marks.action = (below < super::MAX_ROWS && (3..=super::MAX_COLUMNS).contains(&n))
            .then_some([below as u8, n as u8]);
    }

    pub(super) fn take_marks(&mut self) {
        let next = std::mem::take(&mut self.next_marks);
        if self.marks != next {
            self.trace_invalidation("marks");
            self.marks = next;
            self.valid = false;
        }
    }
}

#[test]
fn timed_job_accents_follow_the_authoritative_rows_after_compaction() {
    let rows = [
        "Taxi",
        "0:12",
        "",
        "",
        "0:12 - 90 m - 300 Kč",
        "Vrať se",
        "",
        "J",
    ]
    .map(String::from);
    let tone = JobTone::Running {
        late: true,
        away: true,
    };
    let normal = Marks::default().colour(0, 0);
    for (compact, trailing, meta, away) in [(true, 4, 6, 5), (false, 0, 3, 2)] {
        let marks = Marks::card(tone, &rows, compact, trailing);
        assert_ne!(marks.colour(meta, 3), normal);
        assert_eq!(marks.colour(meta, 4), normal);
        assert_eq!(marks.colour(meta, 0), marks.colour(away, 6));
        assert_eq!(marks.colour(meta + 1, 0), normal);
        assert_eq!(marks.colour(0, 0), normal);
    }
    let mut state = State::new();
    let note = ["Hotovo".to_owned()];
    state.stage_job(JobTone::Note { success: true }, &note, true, 0);
    state
        .update_gameplay("Praha", &note, 960, 640, true)
        .unwrap();
    let green = state.vertices.last().unwrap().color;
    assert_eq!(green, [127. / 255., 217. / 255., 138. / 255.]);
    state.stage_job(JobTone::Note { success: true }, &note, true, 0);
    assert!(
        !state
            .update_gameplay("Praha", &note, 960, 640, true)
            .unwrap()
    );
    assert!(
        state
            .update_gameplay("Praha", &note, 960, 640, true)
            .unwrap()
    );
    assert_eq!(state.vertices.last().unwrap().color, normal);
}
