//! Source .panel and #hud. Keep pointer, reader and radio geometry in
//! the original grid. Only the backing follows the visible text contour.
use super::{typeface::Row, MAX_VERTICES, ORIGIN, Vertex, solid};
const PAPER: [f32; 3] = [0.007, 0.004, 0.00368];
const EDGE: [f32; 3] = [0.57758, 0.01764, 0.01229];
const INK: [f32; 3] = [0.84, 0.776, 0.672];

pub(super) struct Panel {
    pub status: usize,
    clock_end: usize,
    pub(super) speed: Option<(usize, usize)>,
}

impl Panel {
    pub fn fit(lines: &[impl AsRef<str>], trailing: u8, expected: usize) -> Option<Self> {
        // Two rectangles per row plus one optional speed key. Under
        // pressure leave room for the original text-only path instead.
        if trailing == 0 || expected + 12 * lines.len() > MAX_VERTICES {
            return None;
        }
        let status = lines.len().checked_sub(usize::from(trailing))?;
        let text = lines[status].as_ref();
        // Only read the host's clock, wallet, optional HP and speed row.
        // Never interpret a station, street name or job label as markup.
        let clock_end = text.split_once("   ")?.0.chars().count();
        let speed = text.strip_suffix(" KM/H").and_then(|prefix| {
            let (before, n) = prefix.rsplit_once("   ")?;
            let start = before.chars().count() + 3;
            (!n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
                .then_some((start, start + n.len()))
        });
        Some(Self {
            status,
            clock_end,
            speed,
        })
    }

    pub fn ink(&self, col: usize) -> [f32; 3] {
        if col < self.clock_end {
            [0.67, 0.62, 0.54]
        } else if let Some((start, end)) = self.speed
            && col >= start
        {
            if col < end { PAPER } else { [0.58, 0.54, 0.48] }
        } else {
            INK
        }
    }

    pub fn paint(
        &self,
        out: &mut Vec<Vertex>,
        extent: (u32, u32),
        lines: &[impl AsRef<str>],
        action: Option<(usize, usize)>,
        dock: Option<super::OfferDock>,
    ) {
        for (i, line) in lines.iter().enumerate() {
            let mut cells = line.as_ref().trim_end().chars().count();
            if let Some((row, n)) = action
                && i == row
            {
                cells = cells.saturating_sub(n + 3);
            }
            if cells == 0 {
                continue;
            }
            let text = line.as_ref();
            let fixed = dock.is_some() || text.contains('[');
            let row = Row::measure(text, i == 0 && !fixed, i == self.status, fixed);
            let skip = text.trim_end().chars().count() - cells;
            let position = |col:usize| row.widths[skip..col].iter().map(|&w| f32::from(w)).sum::<f32>();
            // Adjacent alpha rectangles must not overlap. The original
            // glyphs occupy y=12..30, including Czech accents.
            if dock.is_some_and(|d|d.contains(i)){continue;}
            let y = dock.map_or(ORIGIN + 20. * i as f32,|d|d.origin(extent,i)[1] as f32-2.);
            let h = if i + 1 == lines.len() { 26. } else { 20. };
            solid(out, extent, [ORIGIN, y, 4., h], EDGE);
            solid(
                out,
                extent,
                [ORIGIN + 4., y, position(skip + cells) + 10., h],
                PAPER,
            );
            for v in out.iter_mut().rev().take(6) {
                v.normal[1] = 0.8;
            }
            if i == self.status
                && let Some((start, end)) = self.speed
            {
                solid(
                    out,
                    extent,
                    [
                        14. + position(start),
                        y + 3.,
                        position(end) - position(start) + 4.,
                        18.,
                    ],
                    INK,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::{MAX_ROWS, State, compact_cards};
    #[test]
    fn street_suffix_survives_heading_fallback_action_and_job() {
        for (clock, label, speed) in [
            ("MON 22:00", "PRAHA", "10,000 Kč   104 KM/H"),
            ("ÚT 08:02", "ÚJEZD", "10 000 Kč   ZDRAVÍ 70%   0 KM/H"),
        ] {
            let street = [
                format!("{clock}   {speed}"),
                "E METRO   F1 HELP".into(),
                "N MAP".into(),
                "R RADIO".into(),
            ];
            let card = ["JOB", "", "12 s"];
            let mut rows = [""; MAX_ROWS];
            let n = compact_cards(&mut rows, &card, &street).unwrap();
            let rows = &rows[..n];
            let mut s = State::new();
            for height in [640, 136] {
                s.update_gameplay(label, rows, 960, height, true).unwrap();
                let last = s.layout().unwrap().rows as usize - 1;
                let radio = s.layout().unwrap().row_rect(last);
                let bytes = s.retained_bytes();
                let draw = |s: &mut State| {
                    s.stage_street(street.len(),0);
                    s.stage_action(street.len(), Some(7));
                    s.update_gameplay(label, rows, 960, height, true).unwrap()
                };
                assert!(draw(&mut s));
                assert!(!draw(&mut s));
                assert_eq!(s.retained_bytes(), bytes);
                assert_eq!(s.layout().unwrap().row_rect(last), radio);
                assert!(s.lines().unwrap().ends_with(&street));
                let painted = s.vertices();
                assert_eq!(
                    painted.iter().filter(|v| v.color == EDGE).count(),
                    (last + 1) * 6
                );
                assert_eq!(
                    painted.iter().filter(|v| v.normal[1] == 0.8).count(),
                    (last + 1) * 6
                );
                let panel = Panel::fit(rows, 4, 0).unwrap();
                assert_eq!(panel.status, 2);
                let (start, end) = panel.speed.unwrap();
                assert_eq!(panel.ink(start), PAPER);
                assert_ne!(panel.ink(end), PAPER);
                assert!(
                    painted
                        .iter()
                        .any(|v| v.color == PAPER && v.normal[1] == 1.)
                );
                assert!(s.update_gameplay(label, rows, 960, height, true).unwrap());
                assert!(!s.vertices().iter().any(|v| v.color == EDGE));
            }
        }
    }
    #[test]
    fn no_backing_for_empty_or_relocated_rows_and_bounded_fallback() {
        let rows = ["PO 07:04   300 Kč", "", "E METRO", "N MAP"];
        assert!(Panel::fit(&rows, 4, MAX_VERTICES - 47).is_none());
        assert!(Panel::fit(&rows, 5, 0).is_none());
        let mut s = State::new();
        s.stage_street(4,0);
        s.stage_row_action(1, rows[2]);
        s.update_gameplay("", &rows, 480, 320, false).unwrap();
        let right: Vec<_> = s
            .vertices()
            .chunks_exact(6)
            .filter(|q| q[0].normal[1] == 0.8)
            .map(|q| ((q[2].position[0] + 1.) * 240.).round() as usize)
            .collect();
        let layout = s.layout().unwrap();
        let edge = |i: usize| 24 + layout.advances[i].iter().map(|&w| usize::from(w)).sum::<usize>();
        assert_eq!(right, [edge(0), edge(3)]);
        assert!(s.vertices().iter().any(|v| v.position[1] < -0.3));
    }
}
