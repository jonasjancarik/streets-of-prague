//! Source board.ts. Keep cell ownership independent of translated departure text.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct DepartureBadges([Option<Badge>; 9]);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Badge {
    pub(super) start: u8,
    pub(super) count: u8,
    rgb: [u8; 3],
    other: bool,
}
const BUS: [u8; 3] = [10, 114, 184];

impl DepartureBadges {
    pub fn bus(&mut self, i: usize, reference: &str, mine: bool) {
        self.live(i, reference, BUS, mine);
    }
    pub fn tram(&mut self, i: usize, reference: &str, colour: Option<&str>, mine: bool) {
        let rgb = colour
            .and_then(|s| {
                let hex = s.strip_prefix('#').unwrap_or(s);
                if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return None;
                }
                let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
                Some([r, g, b])
            })
            .unwrap_or([196, 22, 28]);
        self.live(i, reference, rgb, mine);
    }
    fn live(&mut self, i: usize, reference: &str, rgb: [u8; 3], mine: bool) {
        if let Some(slot) = self.0.get_mut(i)
            && let Ok(count) = u8::try_from(reference.chars().count())
            && count > 0
        {
            *slot = Some(Badge {
                start: 2,
                count,
                rgb,
                other: !mine,
            });
        }
    }
    pub fn scheduled(&mut self, lengths: [u8; 9]) {
        for (slot, count) in self.0.iter_mut().zip(lengths) {
            if count != 0 {
                *slot = Some(Badge {
                    start: 0,
                    count,
                    rgb: BUS,
                    other: false,
                });
            }
        }
    }
    pub(super) fn row(&self, below: usize) -> Option<Badge> {
        self.0[8usize.checked_sub(below)?]
    }
}
impl Badge {
    fn shade(self, ink: [f32; 3]) -> [f32; 3] {
        if self.other {
            std::array::from_fn(|i| 0.5 * (ink[i] + [0.012, 0.018, 0.024][i]))
        } else {
            ink
        }
    }
    pub(super) fn backing(self) -> [f32; 3] {
        self.shade(self.rgb.map(|n| {
            let s = f32::from(n) / 255.;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }))
    }
    pub(super) fn ink(self, col: usize, ink: [f32; 3]) -> [f32; 3] {
        let inside = col.wrapping_sub(self.start as usize) < self.count as usize;
        self.shade(if inside { [1.; 3] } else { ink })
    }
}
impl super::State {
    pub(crate) fn stage_departures(&mut self, badges: DepartureBadges) {
        self.next_marks.departures = badges;
    }
}

#[test]
fn badges_follow_board_suffix_and_expire_even_when_text_is_unchanged() {
    let mut state = super::State::new();
    let mut rows = [""; 12];
    rows[3] = "  17  2 MIN";
    rows[4] = "119 08:32";
    state
        .update_gameplay("STOP", &rows, 960, 640, true)
        .unwrap();
    let plain = state.vertices.len();
    let mut badges = DepartureBadges::default();
    badges.tram(0, "17", Some("#12ab56"), false);
    badges.scheduled([0, 3, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(badges.row(8).unwrap().rgb, [18, 171, 86]);
    assert_eq!(badges.row(7).unwrap().start, 0);
    state.stage_departures(badges);
    assert!(
        state
            .update_gameplay("STOP", &rows, 960, 640, true)
            .unwrap()
    );
    assert_eq!(state.vertices.len(), plain + 12);
    badges.tram(0, "17", None, true);
    state.stage_departures(badges);
    assert!(
        state
            .update_gameplay("STOP", &rows, 960, 640, true)
            .unwrap()
    );
    assert!(
        state
            .update_gameplay("STOP", &rows, 960, 640, true)
            .unwrap()
    );
    assert_eq!(state.vertices.len(), plain);
}
