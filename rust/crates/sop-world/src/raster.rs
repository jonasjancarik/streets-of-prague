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
