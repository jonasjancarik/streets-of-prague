//! Source loading card. Keep the original localized text in the accepted
//! HUD and accessibility snapshot. Only its first line becomes artwork.
use super::*;

const TITLE: &[u8] = include_bytes!("start_poster/wordmark.bin");
const MAX_TITLE_VERTICES: usize = TITLE.len() / 2; // xy i16, two passes

fn metrics(width: u32, height: u32) -> (f32, f32, f32) {
    let (w, h) = (width as f32, height as f32);
    let u = (w * 0.005625).min(h * 0.01);
    let slack = (h - 100. * u).max(0.);
    (0.05 * w, 6. * u + 0.25 * slack, 13. * u)
}

pub(super) fn wordmark(out: &mut Vec<Vertex>, width: u32, height: u32, cs: bool, entrance:[f32;2]) {
    let (x, y, em) = metrics(width, height);
    let red = [0.57758, 0.01764, 0.01229];
    let paper = [0.8388, 0.7758, 0.6724];
    let black = [0.007, 0.004, 0.00368];
    let mut bytes = TITLE;
    for line in 0..4 {
        let n = u16::from_le_bytes([bytes[0], bytes[1]]) as usize;
        let (points, tail) = bytes[2..].split_at(n * 4);
        bytes = tail;
        if (line >= 2) != cs {
            continue;
        }
        let lower = line % 2 == 1;
        let alpha=entrance[usize::from(lower)];
        let x=x-0.1*width as f32*(1.-alpha);
        let y = if lower { y + 0.82 * em } else { y };
        for (offset, color) in [
            (0.6 / 13. * em, if lower { black } else { red }),
            (0., if lower { red } else { paper }),
        ] {
            for p in points.as_chunks::<4>().0 {
                let px = x + offset + f32::from(i16::from_le_bytes([p[0], p[1]])) * em / 1000.;
                let py = y + offset + f32::from(i16::from_le_bytes([p[2], p[3]])) * em / 1000.;
                out.push(Vertex {
                    position: [
                        2. * px / width as f32 - 1.,
                        1. - 2. * py / height as f32,
                        0.,
                    ],
                    normal: [0., alpha, 0.],
                    color,
                    uv: [0.; 2],
                });
            }
        }
    }
}

pub(super) fn placement(width: u32, height: u32, rows: usize, cols: usize) -> HudPlacement {
    let (x, y, em) = metrics(width, height);
    let w = width as f32;
    let h = height as f32;
    let top = y + 25. / 13. * em;
    let scale = ((0.51 * w) / (cols as f32 * 6. + 4.))
        .max(1.5)
        .min((0.93 * w) / (cols as f32 * 6. + 4.))
        .min((h - top - 8.) / (rows.saturating_sub(2) as f32 * 10. + 3.))
        .min((h / 320.).max(1.5));
    HudPlacement {
        origin: [x, top - 20. * scale],
        scale,
    }
}

impl State {
    // The device worker lends this HUD once per stage. Row 3 is the gap
    // between the phase name and the current weighted load percentage.
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn loading_bar(&mut self, share: f32) {
        let Some(p) = self.placement else {return};
        if self.count != 5 || !self.lines[3].is_empty() || !share.is_finite()
            || self.vertices.len() + 18 > MAX_VERTICES {return;}
        let scale = p.scale;
        let x = p.origin[0] + 2. * scale;
        let y = p.origin[1] + 34. * scale;
        let w = if self.start.is_some() {
            self.extent.0 as f32 * 0.39
        } else {
            self.status.columns as f32 * 6. * scale
        };
        let h = (scale * 2.).max(3.);
        solid(&mut self.vertices, self.extent, [x+scale,y+scale,w,h], [0.007,0.004,0.00368]);
        solid(&mut self.vertices, self.extent, [x,y,w,h], [0.046,0.04,0.032]);
        if share > 0. {
            solid(&mut self.vertices, self.extent, [x,y,w*share.min(1.),h], [0.57758,0.01764,0.01229]);
        }
        self.status.vertices = self.vertices.len();
    }
    pub(super) fn start_mode(&mut self, language: Option<bool>) {
        if self.start != language {
            self.start = language;
            self.valid = false;
        }
    }
    pub(crate) fn update_start(
        &mut self,
        lines: &[String],
        width: u32,
        height: u32,
        cs: bool,
        entrance:[f32;2],
    ) -> Result<bool, HudRejection> {
        if self.entrance!=entrance{
            self.entrance=entrance;
            self.valid=false;
        }
        self.edges([None; 2]);
        self.next_marks = Default::default();
        self.take_marks();
        self.title(None);
        self.feedback(Feedback::default());
        if self.valid
            && self.start == Some(cs)
            && self.extent == (width, height)
            && self.lines[..self.count] == *lines
        {
            return Ok(false);
        }
        // Two empty rows separate the title from the save card. Preserve
        // their indices so the picker, footer and keyboard share one layout.
        let cols = lines
            .iter()
            .skip(1)
            .map(|l| l.chars().count())
            .max()
            .unwrap_or_default();
        let panel = placement(width, height, lines.len(), cols);
        if lines.len() < 3
            || panel.scale < 1.
            || panel.origin[1] < 0.
            || !panel.scale.is_finite()
            || !plan(lines, width, height)
                .is_ok_and(|p| p.vertices + MAX_TITLE_VERTICES + 6 * lines.len() <= MAX_VERTICES)
        {
            return self.update_at(lines, width, height, None);
        }
        self.start_mode(Some(cs));
        self.update_text(lines, width, height, Some(panel), false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bilingual_title_and_rebased_hits_share_the_accepted_panel() {
        let mut s = State::new();
        let mut lines = vec!["A".repeat(48); 22];
        assert_eq!(
            s.update_start(&lines, 960, 640, false,[1.;2]),
            Err(HudRejection::VertexBudget)
        );
        lines.fill("  WEATHER             RAIN                      ".into());
        lines[1].clear();
        for (w, h) in [
            (960, 640),
            (1280, 720),
            (1920, 1080),
            (480, 800),
            (800, 450),
        ] {
            for cs in [false, true] {
                lines[0] = if cs {
                    "Ulice Prahy"
                } else {
                    "Streets of Prague"
                }
                .into();
                assert!(s.update_start(&lines, w, h, cs,[1.;2]).unwrap());
                assert!(!s.update_start(&lines, w, h, cs,[1.;2]).unwrap());
                let layout = s.layout().unwrap();
                assert!(layout.start_card);
                assert!(layout.row_rect(0).is_none());
                assert_eq!(s.lines().unwrap(), lines);
                for i in [2, 6, 12, 21] {
                    for j in [0, 20, 47] {
                        let [a, b, c, d] = layout.span_rect(i, j, j + 1).unwrap();
                        assert_eq!(layout.cell_at((a + c) * 0.5, (b + d) * 0.5), Some((i, j)));
                    }
                }
                assert!(
                    s.vertices()
                        .iter()
                        .all(|v| v.position[..2].iter().all(|n| n.abs() <= 1.))
                );
                assert!(s.vertices().len() <= MAX_VERTICES);
            }
        }
        assert!(s.update(&lines, 960, 640).unwrap());
        assert!(!s.layout().unwrap().start_card);
        assert_eq!(s.layout().unwrap().cell_at(16., 12.), Some((0, 0)));
    }
    #[test]
    fn mesh_contains_both_localized_lines_and_shadow() {
        for (cs, n) in [(false, 4854), (true, 2034)] {
            let mut out = Vec::with_capacity(MAX_TITLE_VERTICES);
            wordmark(&mut out, 1280, 720, cs,[1.;2]);
            assert_eq!(out.len(), n);
            assert!(
                out.iter()
                    .all(|v| v.position[0] < -0.2 && v.position[1] > 0.4)
            );
        }
    }
}
