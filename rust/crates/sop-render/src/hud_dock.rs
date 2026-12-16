//! Source #offer occupies its own bottom strip on desktop. Logical row
//! identities remain unchanged for the mission host and accessibility.
use super::{MAX_VERTICES, Vertex, solid};

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct OfferDock {
    first: u8,
    count: u8,
    columns: u8,
    decline: [u8; 2],
}

impl OfferDock {
    pub(super) fn fit(
        lines: &[impl AsRef<str>],
        trailing: u8,
        count: u8,
        width: u32,
        height: u32,
        vertices: usize,
    ) -> Option<Self> {
        // Room for all street backgrounds, card, key plates and drain.
        if count < 2 || trailing == 0 || vertices + 12 * lines.len() + 48 > MAX_VERTICES {
            return None;
        }
        let end = super::street::Panel::fit(lines, trailing, vertices)?.status;
        let first = end.checked_sub(count as usize)?;
        let card = &lines[first..end];
        let columns = card
            .iter()
            .map(|line| line.as_ref().chars().count())
            .max()?;
        if columns == 0
            || width < 12 * columns as u32 + 64
            || height < 20 * lines.len() as u32 + 100
        {
            return None;
        }
        let (yes, tail) = card.last()?.as_ref().split_once(" - ")?;
        let (next, _) = tail.split_once(" - ")?;
        let start = yes.chars().count() + 3;
        Some(Self {
            decline: [start as u8, next.chars().count() as u8],
            first: first as u8,
            count,
            columns: columns as u8,
        })
    }
    pub(super) fn count(self) -> usize {
        usize::from(self.count)
    }
    pub(super) fn contains(self, row: usize) -> bool {
        (usize::from(self.first)..usize::from(self.first + self.count)).contains(&row)
    }
    fn left(self, width: u32) -> u32 {
        width.saturating_sub(12 * u32::from(self.columns)) / 2
    }
    fn top(self, height: u32) -> u32 {
        height.saturating_sub(40 + 20 * u32::from(self.count))
    }
    pub(super) fn origin(self, (width, height): (u32, u32), row: usize) -> [u32; 2] {
        if self.contains(row) {
            [
                self.left(width),
                self.top(height) + 20 * (row - usize::from(self.first)) as u32,
            ]
        } else {
            let above = if row >= usize::from(self.first + self.count) {
                self.count()
            } else {
                0
            };
            [16, 12 + 20 * (row - above) as u32]
        }
    }
    pub(super) fn meter(self, (width, height): (u32, u32)) -> [u32; 3] {
        let x = self.left(width);
        [
            x.saturating_sub(12),
            x + 12 * u32::from(self.columns) + 12,
            height.saturating_sub(32),
        ]
    }
    pub(super) fn paint(self, out: &mut Vec<Vertex>, extent: (u32, u32)) {
        let [left, right, y] = self.meter(extent);
        let x = left as f32;
        let top = self.top(extent.1) as f32 - 8.;
        let w = (right - left) as f32;
        let h = y as f32 + 4. - top;
        solid(out, extent, [x + 4., top + 4., w, h], [0.001; 3]);
        solid(out, extent, [x, top, w, h], [0.007, 0.004, 0.00368]);
        solid(out, extent, [x, top, 4., h], [0.57758, 0.01764, 0.01229]);
        let footer = usize::from(self.first + self.count - 1);
        let [l, t] = self.origin(extent, footer);
        let take = f32::from(self.decline[0] - 3) * 12.;
        solid(
            out,
            extent,
            [l as f32 - 4., t as f32, take + 6., 20.],
            [0.57758, 0.01764, 0.01229],
        );
        solid(
            out,
            extent,
            self.decline_rect(extent),
            [0.058, 0.042, 0.037],
        );
    }
    fn decline_rect(self, extent: (u32, u32)) -> [f32; 4] {
        let [l, t] = self.origin(extent, usize::from(self.first + self.count - 1));
        [
            l as f32 + 12. * f32::from(self.decline[0]) - 4.,
            t as f32,
            12. * f32::from(self.decline[1]) + 6.,
            20.,
        ]
    }
    pub(super) fn sender(self, row: usize) -> bool {
        row == usize::from(self.first)
    }
}

impl super::HudLayout {
    /// main.ts dispatches the card background to J, including margins
    /// and the drain. Only .job-no (including its padding) dispatches K.
    pub fn job_cell_at(&self, x: f64, y: f64) -> Option<(usize, usize)> {
        if let Some(d) = self.offer_dock {
            let extent = (self.width, self.height);
            let [left, right, meter] = d.meter(extent).map(f64::from);
            if x >= left && x < right && y >= f64::from(d.top(self.height)) - 8. && y < meter + 4. {
                let [l, t, w, h] = d.decline_rect(extent).map(f64::from);
                if x >= l && x < l + w && y >= t && y < t + h {
                    return Some((
                        usize::from(d.first + d.count - 1),
                        usize::from(d.decline[0]),
                    ));
                }
                return Some((usize::from(d.first), 0));
            }
        }
        self.cell_at(x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::State;
    #[test]
    fn reflow_and_meter_follow_actual_offer_while_preserving_row_identity() {
        for footer in [
            "J take the job - K another one - 20 s",
            "DPAD> vzít práci - K jinou - 2 s",
        ] {
            let rows = [
                "Taxi",
                "Újezd",
                "300 Kč",
                footer,
                "PO 03:15   100 Kč",
                "E AKCE",
                "N MAPA",
            ];
            let mut s = State::new();
            let bytes = s.retained_bytes();
            for (width, height, offer, action, docked) in [
                (960, 640, 4, None, true),
                (400, 640, 4, None, false),
                (960, 640, 0, None, false),
                (960, 210, 4, None, false),
                (960, 640, 4, Some(6), false),
                (1280, 720, 4, None, true),
            ] {
                s.stage_street(3, offer);
                s.stage_action(3, action);
                assert!(
                    s.update_gameplay("PRAHA", &rows, width, height, true)
                        .unwrap()
                );
                let l = s.layout().unwrap();
                assert_eq!(l.offer_dock.is_some(), docked);
                for i in 0..8 {
                    let [x, y, _, _] = l.row_rect(i).unwrap();
                    assert_eq!(l.cell_at(x + 1., y + 1.), Some((i, 0)));
                    assert_eq!(y > 300., docked && (1..=4).contains(&i));
                }
                assert_eq!(l.cell_at(17., 33.), Some((if docked { 5 } else { 1 }, 0)));
                let col = footer.split_once(" - ").unwrap().0.chars().count() + 3;
                let [x, y, r, b] = l.span_rect(4, col, col + 1).unwrap();
                assert_eq!(l.cell_at((x + r) / 2., (y + b) / 2.), Some((4, col)));
                if docked {
                    assert_eq!(l.job_cell_at(x - 4., y), Some((4, col)));
                    assert_eq!(l.job_cell_at(x - 5., y), Some((1, 0)));
                    assert_eq!(l.job_cell_at(480., height as f64 - 29.), Some((1, 0)));
                    assert_eq!(l.job_cell_at(480., height as f64 - 27.), None);
                }
                let base = s.vertices().len();
                for fraction in [1., 0.5, 0.] {
                    assert_eq!(s.offer(Some((4, fraction))), Some(base));
                    assert_eq!(s.layout().unwrap().revision, l.revision);
                    if docked {
                        let point = s.vertices()[base + 8].position;
                        let [left, right, top] = l.offer_dock.unwrap().meter((width, height));
                        let end = left as f64 + (right - left) as f64 * fraction;
                        assert!(((1. + point[0] as f64) * width as f64 / 2. - end).abs() < 0.01);
                        assert!(((1. - point[1]) * height as f32 / 2. - top as f32).abs() < 0.01);
                    }
                }
                assert_eq!(s.retained_bytes(), bytes);
            }
            assert!(OfferDock::fit(&rows, 3, 4, 960, 640, MAX_VERTICES - 12).is_none());
        }
    }
}
