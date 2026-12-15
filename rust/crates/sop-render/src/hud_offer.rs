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
            let top = 30 + row as u32 * 20;
            let right = (16 + columns as u32 * 12).min(width);
            if columns == 0 || right <= 16 || top + 2 > height {
                return None;
            }
            let fill = (f64::from(right - 16) * fraction).round() as u32;
            Some((row, fill, right))
        });
        if next == self.offer {
            return None;
        }
        self.vertices.truncate(base);
        self.offer = next;
        self.status.vertices = base;
        let (row, fill, right) = next?;
        let y = 30. + row as f32 * 20.;
        let mut quad = |end: u32, alpha: f32| {
            let x = end as f32;
            for (px, py) in [
                (16., y),
                (16., y + 2.),
                (x, y),
                (x, y),
                (16., y + 2.),
                (x, y + 2.),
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
        quad(16 + fill, 1.);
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
        assert!((f64::from(px) - x - (end - x) * fraction).abs() < 0.001);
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
