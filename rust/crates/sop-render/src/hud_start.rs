//! Source loading card. Keep the original localized text in the accepted
//! HUD and accessibility snapshot. Only its first line becomes artwork.
use super::*;

const TITLE: &[u8] = include_bytes!("start_poster/wordmark.bin");
// Eight bytes per contour point (six fringe vertices) and two per fill
// index. Only one language is drawn, with a second pass for the shadow.
const MAX_TITLE_VERTICES: usize = TITLE.len() * 3 / 2;

// The second wedge in portraits.ts sits above the red band but below
// menu ink. Clip a screen rectangle against two CSS half planes. At most
// two new corners enter the convex polygon, even with a very tall menu.
const COVER_VERTICES: usize = 12;
fn menu_cover(out: &mut Vec<Vertex>, width: u32, height: u32, right: f32, bottom: f32) {
    let (w, h) = (width as f32, height as f32);
    let end = (bottom + right * 0.07).round();
    let side = if w <= 0.8 * h {
        // The shortcuts reach not quite half way across. There the lower
        // edge of the dark wedge is at 0.69 of the height.
        if end <= 0.69 * h {
            return;
        }
        // In portrait the sky already has its wedge above the stripe.
        [-0.07, -1., 0.77 * h]
    } else if h <= 500. && w >= h {
        [1., 0.08 * w / h, 0.64 * w]
    } else {
        [1., 0.1 * w / h, if w <= 1.5 * h { 0.56 * w } else { 0.46 * w }]
    };
    let mut points = [[0., 0.], [0., h], [w, h], [w, 0.], [0.; 2], [0.; 2]];
    let mut n = 4;
    // Clip just outside both antialiased edges. Their signed distances
    // are linear across each triangle, including at the shared corner.
    let planes = [side, [0.07, 1., end]].map(|[a, b, c]| {
        let scale = a.hypot(b).recip();
        [a * scale, b * scale, c * scale]
    });
    for [a, b, c] in planes {
        let c = c + 0.65;
        let input = points;
        let mut prev = input[n - 1];
        let distance = |p: [f32; 2]| a * p[0] + b * p[1] - c;
        let mut d = distance(prev);
        let count = n;
        n = 0;
        for &next in &input[..count] {
            let e = distance(next);
            if (d < 0. && e > 0.) || (d > 0. && e < 0.) {
                points[n] = std::array::from_fn(|i| prev[i] + (next[i] - prev[i]) * (d / (d - e)));
                n += 1;
            }
            if e <= 0. {
                points[n] = next;
                n += 1;
            }
            prev = next;
            d = e;
        }
        if n < 3 {
            return;
        }
    }
    let before = out.len();
    for i in 2..n {
        for [x, y] in [points[0], points[i - 1], points[i]] {
            let [side, base] = planes.map(|[a, b, c]| c - a * x - b * y);
            out.push(Vertex {
                position: [2. * x / w - 1., 1. - 2. * y / h, 0.],
                normal: [7. + side, 0.93, base],
                color: [0.007, 0.004, 0.00368],
                uv: [0.; 2],
            });
        }
    }
    let added = out.len() - before;
    out.rotate_right(added);
}

pub(super) fn metrics(width: u32, height: u32) -> (f32, f32, f32) {
    let (w, h) = (width as f32, height as f32);
    if w <= 0.8 * h {
        return (0.05 * w, 0.05 * h, 0.17 * w);
    }
    let u = (w * if w>=0.8*h && w<=1.5*h {0.007}else{0.005625}).min(h * 0.01);
    let slack = (h - 100. * u).max(0.);
    (0.05 * w, 6. * u + 0.25 * slack, 13. * u)
}

pub(super) fn wordmark(out: &mut Vec<Vertex>, width: u32, height: u32, cs: bool, entrance:[f32;3]) {
    let (x, y, em) = metrics(width, height);
    let red = [0.57758, 0.01764, 0.01229];
    let paper = [0.8388, 0.7758, 0.6724];
    let black = [0.007, 0.004, 0.00368];
    let mut bytes = TITLE;
    for line in 0..4 {
        let n = u16::from_le_bytes([bytes[0], bytes[1]]) as usize;
        let count = u16::from_le_bytes([bytes[2], bytes[3]]) as usize;
        let (points, tail) = bytes[4..].split_at(n * 8);
        let (indices, tail) = tail.split_at(count * 2);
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
            // The same miter on the fill and fringe avoids internal seams.
            // Offsets are measured in display pixels, independent of title size.
            let vertex = |id: usize, inner: bool| {
                let p = &points[id * 8..];
                let inset = if inner { 0.55 } else { -0.55 };
                let xy = |k: usize| {
                    let unit = i16::from_le_bytes([p[k * 2], p[k * 2 + 1]]) as f32;
                    unit * em / 1000. + f32::from(p[k + 4] as i8) * (inset / 60.)
                };
                Vertex {
                    position: [
                        2. * (x + offset + xy(0)) / width as f32 - 1.,
                        1. - 2. * (y + offset + xy(1)) / height as f32,
                        0.,
                    ],
                    normal: [0., if inner { alpha } else { 0. }, 0.],
                    color,
                    uv: [0.; 2],
                }
            };
            for &index in indices.as_chunks::<2>().0 {
                out.push(vertex(u16::from_le_bytes(index) as usize, true));
            }
            for (i, p) in points.as_chunks::<8>().0.iter().enumerate() {
                let j = u16::from_le_bytes([p[6], p[7]]) as usize;
                let (a, b) = (vertex(i, true), vertex(j, true));
                let (c, d) = (vertex(i, false), vertex(j, false));
                out.extend([a, b, c, c, b, d]);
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
        dialogue: None,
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
            self.trace_invalidation("start_mode");
            self.start = language;
            self.valid = false;
        }
    }
    pub(crate) fn start_duty(&mut self, departure: Option<sop_core::trams::line9::Departure>) {
        if self.start_duty != departure {
            self.start_duty = departure;
            self.valid = false;
        }
    }

    pub(crate) fn update_start(
        &mut self,
        lines: &[String],
        width: u32,
        height: u32,
        cs: bool,
        entrance:[f32;3],
    ) -> Result<bool, HudRejection> {
        if self.entrance!=entrance{
            self.trace_invalidation("entrance");
            self.entrance=entrance;
            self.valid=false;
        }
        self.edges([None; 2]);
        self.next_marks = Default::default();
        self.take_marks();
        self.title(None);
        self.feedback(Feedback::default());
        if self.valid
            && !self.sliding()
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
                .is_ok_and(|p| p.vertices + COVER_VERTICES + MAX_TITLE_VERTICES + 240 + 6 * lines.len() <= MAX_VERTICES)
        {
            return self.update_at(lines, width, height, None);
        }
        self.start_mode(Some(cs));
        let changed = self.update_text(lines, width, height, Some(panel), false)?;
        if changed {
            if !matches!(self.board,Some(board::Board::Beta(_))) && let Some([_,_,right,bottom])=self.status.panel {
                menu_cover(&mut self.vertices, width, height, right, bottom);
            }
            if let Some(board::Board::Start(menu))=self.board
                && let Some(dep)=self.start_duty
                && let Some(edge)=menu.timetable_edge()
            {
                poster_trip::paint(&mut self.vertices,(width,height),edge,dep,cs,self.entrance[2]);
            }
            self.status.vertices = self.vertices.len();
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cover_tracks_the_lower_right_of_the_menu() {
        let mut vertices = Vec::with_capacity(COVER_VERTICES);
        menu_cover(&mut vertices, 480, 800, 360., 500.);
        assert!(vertices.is_empty());
        for (w, h) in [(480, 800), (1280, 720), (960, 640), (800, 450)] {
            vertices.clear();
            let end = (0.92 * h as f32 + 0.07 * 0.5 * w as f32).round();
            menu_cover(&mut vertices, w, h, 0.5 * w as f32, 0.92 * h as f32);
            assert!((6..=COVER_VERTICES).contains(&vertices.len()));
            let mut furthest = 0f32;
            for v in &vertices {
                let x = (1. + v.position[0]) * w as f32 * 0.5;
                let y = (1. - v.position[1]) * h as f32 * 0.5;
                // The shader reads style 5 and takes the smaller distance.
                assert!(v.normal[0] > 5.5 && v.normal[2] >= -0.651);
                furthest = furthest.max(y + x * 0.07 + v.normal[2] * 1.000_f32.hypot(0.07));
            }
            assert!((furthest - end).abs() < 0.01);
        }
    }
    #[test]
    fn bilingual_title_and_rebased_hits_share_the_accepted_panel() {
        let mut s = State::new();
        let mut lines = vec!["◎".repeat(48); 22];
        assert_eq!(
            s.update_start(&lines, 960, 640, false,[1.;3]),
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
                assert!(s.update_start(&lines, w, h, cs,[1.;3]).unwrap());
                assert!(!s.update_start(&lines, w, h, cs,[1.;3]).unwrap());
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
        for (cs, fill, points) in [(false, 4854, 829), (true, 2034, 353)] {
            let mut out = Vec::with_capacity(MAX_TITLE_VERTICES);
            wordmark(&mut out, 1280, 720, cs,[1.;3]);
            assert_eq!(out.len(), fill + 12 * points);
            assert!(out.len() <= MAX_TITLE_VERTICES);
            assert_eq!(out.iter().filter(|v| v.normal[1] == 0.).count(), 6 * points);
            assert!(out.iter().all(|v| v.position.iter().all(|p| p.is_finite())));
            assert!(
                out.iter()
                    .all(|v| v.position[0] < -0.2 && v.position[1] > 0.4)
            );
        }
    }
}
