//! farmersMarkets.ts. Keep the stamp separate so closing a market never clears
//! another streamed object's cell or a replacement tile's grid.
use crate::streaming::Streaming;
use anyhow::Result;
use sop_core::play::Ground;
use sop_render::umbrellas::terraces::Stall;
use sop_world::{MapIndex, streaming::Ticket};
const MAX: usize = 59;
const SAMPLES: usize = 25 * 7 + 2;
struct Tent {
    x: f64,
    y: f64,
    angle: f64,
    kind: usize,
    first: f64,
    ticket: Option<Ticket>,
    height: Option<f64>,
    cells: Vec<usize>,
}
#[derive(Default)]
pub struct Markets {
    pub festive:Vec<sop_world::festive::Site>,
    tents: Vec<Tent>,
    next: f64,
    mask: u8,
    pub rows: Vec<Stall>,
    pub bodies: Vec<(Ticket, [f64; 4])>,
    cells: Vec<(Ticket, usize)>,
}
pub const CPU: usize = size_of::<Markets>() + 4*size_of::<sop_world::festive::Site>() + 37*size_of::<[f64;3]>()
    + MAX
        * (size_of::<Tent>()
            + size_of::<Stall>()
            + size_of::<(Ticket, [f64; 4])>()
            + SAMPLES * (size_of::<usize>() + size_of::<(Ticket, usize)>())
            + 2048);
fn open(first: f64, day: f64, hour: f64, date: f64) -> bool {
    day == 5. && (8.0..14.0).contains(&hour) && (first..=353.).contains(&date)
}
impl Markets {
    pub fn new(map: &MapIndex) -> Result<Self> {
        let mut m = Self {
            festive:sop_world::festive::sites(map)?,
            tents: Vec::new(),
            mask: 0,
            next: 0.,
            rows: Vec::new(),
            bodies: Vec::new(),
            cells: Vec::new(),
        };
        if map.is_source_anywhere() || map.bbox_wgs84.is_none() {
            return Ok(m);
        }
        let projection = map.projection()?;
        m.tents.try_reserve_exact(MAX)?;
        m.rows.try_reserve_exact(MAX)?;
        m.bodies.try_reserve_exact(MAX)?;
        m.cells.try_reserve_exact(MAX * SAMPLES)?;
        let mut id = 0;
        for (first, a, b, count, reverse) in [
            (
                31.,
                [14.4142363, 50.0693626],
                [14.4140354, 50.0705132],
                25,
                false,
            ),
            (
                31.,
                [14.4139834, 50.0707739],
                [14.4139159, 50.0711875],
                10,
                false,
            ),
            (
                66.,
                [14.3929466, 50.1019282],
                [14.3933103, 50.1017306],
                7,
                false,
            ),
            (
                66.,
                [14.3935062, 50.1016228],
                [14.3937440, 50.1014971],
                5,
                false,
            ),
            (
                66.,
                [14.3928908, 50.1018472],
                [14.3932545, 50.1016497],
                7,
                true,
            ),
            (
                66.,
                [14.3934364, 50.1015509],
                [14.3936742, 50.1014252],
                5,
                true,
            ),
        ] {
            if m.tents.len() == 35 {
                id = 0;
            }
            let [ax, ay] = projection.to_local(a[0], a[1])?;
            let [bx, by] = projection.to_local(b[0], b[1])?;
            let angle = (by - ay).atan2(bx - ax) + if reverse { std::f64::consts::PI } else { 0. };
            for i in 0..count {
                let u = f64::from(i) / f64::from(count - 1);
                let mut cells = Vec::new();
                cells.try_reserve_exact(SAMPLES)?;
                m.tents.push(Tent {
                    x: ax + (bx - ax) * u,
                    y: ay + (by - ay) * u,
                    angle,
                    kind: [0, 1, 2, 0, 3, 1, 0, 2, 3][id % 9],
                    first,
                    ticket: None,
                    height: None,
                    cells,
                });
                id += 1;
            }
        }
        Ok(m)
    }
    pub fn occupied(&self, ticket: Ticket, index: Option<usize>) -> bool {
        !self.cells.is_empty()
            && index.is_some_and(|i| self.cells.binary_search(&(ticket, i)).is_ok())
    }
    pub fn update(
        &mut self,
        stream: &Streaming,
        dt: f64,
        day: f64,
        hour: f64,
        date: f64,
        street: bool,
    ) {
        let mask = u8::from(open(31., day, hour, date)) | u8::from(open(66., day, hour, date)) << 1;
        self.next -= dt;
        let refresh = mask != self.mask || (mask != 0 && self.next <= 0.);
        if refresh {
            self.mask = mask;
            self.next = 0.5;
        }
        self.rows.clear();
        self.bodies.clear();
        self.cells.clear();
        if !refresh && mask == 0 {
            return;
        }
        for tent in &mut self.tents {
            let current = stream
                .coverage
                .at([tent.x, tent.y])
                .and_then(|id| stream.cache.resident(id))
                .filter(|r| r.payload.is_some() && open(tent.first, day, hour, date))
                .map(|r| r.ticket);
            if tent.ticket != current {
                tent.ticket = None;
                tent.height = None;
                tent.cells.clear();
                if refresh && let Some(ticket) = current {
                    tent.ticket = Some(ticket);
                    tent.height = tent.pitch(stream, ticket, &self.cells);
                }
            }
            if let (Some(ticket), Some(z)) = (tent.ticket, tent.height) {
                self.cells.extend(tent.cells.iter().map(|&i| (ticket, i)));
                let pose = [tent.x, tent.y, z, tent.angle];
                self.bodies.push((ticket, pose));
                self.rows.push(Stall {
                    pose: pose.map(|v| v as f32),
                    kind: tent.kind + 4 * usize::from(street),
                });
            }
        }
        self.cells.sort_unstable();
    }
}
impl Tent {
    fn pitch(
        &mut self,
        stream: &Streaming,
        ticket: Ticket,
        taken: &[(Ticket, usize)],
    ) -> Option<f64> {
        let world = &stream.cache.resident(ticket.tile)?.payload.as_ref()?.world;
        let height = world.lamp_terrain(self.x, self.y)?;
        let (s, c) = self.angle.sin_cos();
        let point = |a: f64, b: f64| (self.x + a * c + b * s, self.y + a * s - b * c);
        for a in [-1.47, 0., 1.47] {
            for b in [-1., 0., 1.] {
                let (x, y) = point(a, b);
                if stream.coverage.at([x, y]) != Some(ticket.tile)
                    || stream.base_cell(x, y) != 0
                    || stream.water_at(x, y) == Some(true)
                    || stream.road_at(x, y) == Some(true)
                    || (world.lamp_terrain(x, y)? - height).abs() > 0.3
                {
                    return None;
                }
            }
        }
        let mut sample = |a, b| {
            let (x, y) = point(a, b);
            if let Some(i) = world.base_index(x, y) {
                if stream.base_cell(x, y) != 0 || taken.contains(&(ticket, i)) {
                    return None;
                }
                self.cells.push(i);
            }
            Some(())
        };
        for i in 0..=24 {
            for j in 0..=6 {
                sample(
                    -1.39 + 2.78 * f64::from(i) / 24.,
                    0.26 + 0.73 * f64::from(j) / 6.,
                )?;
            }
        }
        for a in [-1.41, 1.41] {
            sample(a, -0.91)?;
        }
        self.cells.sort_unstable();
        self.cells.dedup();
        Some(height)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saturday_market_boundaries() {
        assert!(!open(31., 5., 8., 30.));
        assert!(open(31., 5., 8., 31.));
        assert!(!open(66., 5., 8., 65.));
        assert!(open(66., 5., 13., 353.));
        assert!(!open(31., 5., 14., 353.));
        assert!(!open(31., 4., 8., 31.));
    }
}
