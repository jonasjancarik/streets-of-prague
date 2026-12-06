//! Exact Source tiles.ts around/inView maths; no I/O, actor or physics demand.
use super::{Coverage, TileId};
use anyhow::{Result, ensure};
pub const MAX_VIEW_SCAN: usize = 81;
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct StreetView {
    pub eye: [f64; 2],
    pub heading: f64,
    pub spread: f64,
    pub distance: u16,
    pub tile: f64,
    pub origin: [f64; 2],
}
impl StreetView {
    pub fn new(
        eye: [f64; 2],
        direction: [f64; 2],
        fov: f64,
        aspect: f64,
        distance: u16,
        tile: f64,
        origin: [f64; 2],
    ) -> Result<Self> {
        ensure!(
            [250, 300, 400, 500, 700, 1000].contains(&distance),
            "Source street distance chip unsupported"
        );
        ensure!(
            eye.into_iter()
                .chain(direction)
                .chain(origin)
                .chain([fov, aspect, tile])
                .all(f64::is_finite)
                && fov > 0.
                && fov < 180.
                && aspect > 0.
                && tile == 250.,
            "Source street view finite actual camera/250m tile domain"
        );
        let step = std::f64::consts::PI / 36.;
        // JavaScript Math.round is floor(x+0.5), including negative headings.
        let quantize = |x: f64| ((x / step) + 0.5).floor() * step;
        Ok(Self {
            eye,
            heading: quantize(direction[1].atan2(direction[0])),
            spread: quantize(((fov.to_radians() * 0.5).tan() * aspect).atan() + 0.35),
            distance,
            tile,
            origin,
        })
    }
    pub fn distance_to(&self, id: TileId) -> f64 {
        let [x, y] = self.delta(id);
        ((x.hypot(y)) - self.tile * 0.71).max(0.)
    }
    fn delta(&self, id: TileId) -> [f64; 2] {
        [
            (f64::from(id.0) + 0.5) * self.tile - self.origin[0] - self.eye[0],
            (f64::from(id.1) + 0.5) * self.tile - self.origin[1] - self.eye[1],
        ]
    }
    pub fn in_cone(&self, id: TileId) -> bool {
        let [x, y] = self.delta(id);
        let d = x.hypot(y);
        if d < self.tile {
            return true;
        }
        let a = y.atan2(x) - self.heading;
        let off = a.sin().atan2(a.cos()).abs();
        off <= self.spread
            + (self.tile * std::f64::consts::FRAC_1_SQRT_2 / d)
                .min(1.)
                .asin()
    }
    /// Formerly drawn Source tiles stay drawn while still inside the load circle.
    pub fn drawn(&self, id: TileId, previously_drawn: bool) -> bool {
        self.distance_to(id) <= f64::from(self.distance) && (previously_drawn || self.in_cone(id))
    }
}
#[derive(Clone, Copy)]
pub struct ViewTiles {
    rows: [Option<(f64, TileId)>; MAX_VIEW_SCAN],
    len: usize,
}
impl Default for ViewTiles {
    fn default() -> Self {
        Self {
            rows: [None; MAX_VIEW_SCAN],
            len: 0,
        }
    }
}
impl ViewTiles {
    pub fn iter(&self) -> impl Iterator<Item = (f64, TileId)> + '_ {
        self.rows[..self.len]
            .iter()
            .map(|p| p.expect("filled Source view prefix"))
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}
impl Coverage {
    /// Complete bounded circle in Source distance/i-major/j-minor order. No
    /// residency/empty-map substitution and no silently truncated cone.
    pub fn street_view_tiles(&self, view: StreetView, out: &mut ViewTiles) -> Result<()> {
        ensure!(
            view.tile == self.tile && view.origin == self.origin,
            "Source view foreign map grid"
        );
        let radius = f64::from(view.distance);
        let axis = |a: usize| {
            [
                ((view.eye[a] - radius + self.origin[a]) / self.tile).floor(),
                ((view.eye[a] + radius + self.origin[a]) / self.tile).floor(),
            ]
        };
        let x = axis(0);
        let y = axis(1);
        ensure!(
            x.into_iter()
                .chain(y)
                .all(|n| n >= f64::from(i32::MIN) && n <= f64::from(i32::MAX))
                && (x[1] - x[0] + 1.) * (y[1] - y[0] + 1.) <= MAX_VIEW_SCAN as f64,
            "Source street view scan budget"
        );
        out.len = 0;
        for i in x[0] as i32..=x[1] as i32 {
            for j in y[0] as i32..=y[1] as i32 {
                let id = TileId(i, j);
                if !self.contains_tile(id) {
                    continue;
                }
                let d = view.distance_to(id);
                if d <= radius {
                    ensure!(out.len < MAX_VIEW_SCAN, "complete Source view tile storage");
                    out.rows[out.len] = Some((d, id));
                    out.len += 1;
                }
            }
        }
        out.rows[..out.len].sort_unstable_by(|a, b| {
            let a = a.unwrap();
            let b = b.unwrap();
            a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
        });
        Ok(())
    }
}
