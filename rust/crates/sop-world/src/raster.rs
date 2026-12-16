//! Source Geo/Grid map-to-device transform, independent of draw visibility.
#[derive(Clone, Copy, Debug)]
pub struct Geo {
    pub size: [f64; 2],
    pub origin: [f64; 2],
}
impl Geo {
    pub fn valid(self) -> bool {
        self.size
            .into_iter()
            .all(|v| v.is_finite() && v > 0. && v <= 2048.)
            && self
                .origin
                .into_iter()
                .all(|v| v.is_finite() && v.abs() <= 1e6)
    }
    pub fn dimensions(self) -> [usize; 2] {
        self.size.map(|v| (v * 2.).ceil() as usize)
    }
    /// Preserve H - (y + oy); reassociating this as (H - oy) - y changes
    /// Float32 Canvas path boundaries at some noninteger tile origins.
    pub fn px(self, x: f64, y: f64) -> [f64; 2] {
        [
            (x + self.origin[0]) * 2.,
            (self.size[1] - (y + self.origin[1])) * 2.,
        ]
    }
    pub fn index(self, width: usize, height: usize, x: f64, y: f64) -> Option<usize> {
        let [u, v] = self.px(x, y);
        let i = u.floor();
        let j = v.floor();
        if i >= 0. && j >= 0. && i < width as f64 && j < height as f64 {
            (j as usize).checked_mul(width)?.checked_add(i as usize)
        } else {
            None
        }
    }
}

/// Native base cells use reversed row storage. Reverse the *integer* Canvas
/// row, never the input coordinate. Floor and reversal do not commute.
impl Geo {
    pub(crate) fn from_bounds([left, bottom, right, top]: [f64; 4]) -> Self {
        Self {
            size: [right - left, top - bottom],
            origin: [-left, -bottom],
        }
    }
    pub(crate) fn south_pixel(self, height: usize, x: f64, y: f64) -> [f64; 2] {
        let [u, v] = self.px(x, y);
        [u.floor(), height as f64 - 1. - v.floor()]
    }
    pub(crate) fn south_index(self, width: usize, height: usize, x: f64, y: f64) -> Option<usize> {
        let [col, row] = self.south_pixel(height, x, y);
        if col >= 0. && row >= 0. && col < width as f64 && row < height as f64 {
            (row as usize).checked_mul(width)?.checked_add(col as usize)
        } else {
            None
        }
    }
    /// A partial last row extends below the southern bound.
    pub(crate) fn south_edge(self, height: usize) -> f64 {
        (self.size[1] - height as f64 * 0.5) - self.origin[1]
    }
}

#[test]
fn south_storage_reverses_the_source_pixel_even_on_lattice_lines() {
    for h in [4., 4.1, 4.499] {
        let geo = Geo::from_bounds([-2., 0., 2., h]);
        let [w, rows] = geo.dimensions();
        for y in [0., 0.001, 0.5, 1., 1.001, 1.49999, 3.5, 4., h, h + 0.125] {
            for x in [-2.001, -2., 0., 1.99, 2.] {
                let source = geo.index(w, rows, x, y);
                assert_eq!(
                    geo.south_index(w, rows, x, y),
                    source.map(|i| (rows - 1 - i / w) * w + i % w)
                );
            }
        }
        for r in 0..rows {
            let y = geo.south_edge(rows) + (r as f64 + 0.5) * 0.5;
            assert_eq!(geo.south_index(w, rows, -2., y), Some(r * w));
        }
    }
}
