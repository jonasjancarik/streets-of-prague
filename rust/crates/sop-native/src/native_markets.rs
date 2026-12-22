//! farmersMarkets.ts. Keep the stamp separate so closing a market never clears
//! another streamed object's cell or a replacement tile's grid.
use crate::streaming::Streaming;
use anyhow::Result;
use sop_world::festive::{Obstacle, Shape};
const WINTER: usize = 37 * 13 * 10 + 4 * 33 * 33;
use sop_core::play::Ground;
use sop_render::umbrellas::terraces::Stall;
use sop_world::{MapIndex, streaming::Ticket};
const MAX: usize = 59;
const STOCK:usize=sop_render::umbrellas::terraces::SHOP_DISPLAYS;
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
    pub festive: Vec<sop_world::festive::Site>,
    tents: Vec<Tent>,
    next: f64,
    mask: u8,
    winter_tickets: Option<[Option<Ticket>; 4]>,
    pub rows: Vec<Stall>,
    pub bodies: Vec<Obstacle>,
    pub locations: sop_render::umbrellas::festive::Locations,
    cells: Vec<(Ticket, usize)>,
}
pub const CPU: usize = size_of::<Markets>()+STOCK*size_of::<Stall>()
    + 4 * size_of::<sop_world::festive::Site>()
    + 37 * size_of::<[f64; 3]>()
    + WINTER * size_of::<(Ticket, usize)>()
    + 41 * (size_of::<Obstacle>() + 1024)
    + MAX
        * (size_of::<Tent>()
            + size_of::<Stall>()
            + size_of::<Obstacle>()
            + SAMPLES * (size_of::<usize>() + size_of::<(Ticket, usize)>())
            + 2048);
fn open(first: f64, day: f64, hour: f64, date: f64) -> bool {
    day == 5. && (8.0..14.0).contains(&hour) && (first..=353.).contains(&date)
}
impl Markets {
    pub fn new(map: &MapIndex) -> Result<Self> {
        let mut m = Self {
            festive: sop_world::festive::sites(map)?,
            tents: Vec::new(),
            mask: 0,
            winter_tickets: None,
            next: 0.,
            rows: Vec::new(),
            bodies: Vec::new(),
            locations: Default::default(),
            cells: Vec::new(),
        };
        if map.is_source_anywhere() || map.bbox_wgs84.is_none() {
            return Ok(m);
        }
        let projection = map.projection()?;
        m.tents.try_reserve_exact(MAX)?;
        m.rows.try_reserve_exact(MAX+STOCK)?;
        m.bodies.try_reserve_exact(MAX + 41)?;
        m.cells.try_reserve_exact(MAX * SAMPLES + WINTER)?;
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
    pub fn active(&self) -> bool {
        !self.cells.is_empty()
    }
    // The four surveyed sites and offsets never move. Their ground,
    // collision stamps and heights belong to the exact resident worlds.
    // Leave Saturday tent placement on its own refresh and retry cadence.
    fn reuse_winter(&mut self, active: bool, refresh: bool,
        mut loaded: impl FnMut([f64; 2]) -> Option<Ticket>) -> bool {
        if self.mask != 0 || refresh {
            self.winter_tickets = None;
            return false;
        }
        let mut tickets = [None; 4];
        if active {
            for site in &self.festive {
                tickets[site.index] = loaded(site.centre);
            }
        }
        self.winter_tickets.replace(tickets) == Some(tickets)
    }
    fn winter(&mut self, stream: &Streaming, active: bool) {
        self.locations = Default::default();
        if !active {
            return;
        }
        for site in &self.festive {
            let [x, y] = site.centre;
            let Some(r) = stream
                .coverage
                .at([x, y])
                .and_then(|id| stream.cache.resident(id))
            else {
                continue;
            };
            let Some(tile) = r.payload.as_ref() else {
                continue;
            };
            let world = &tile.world;
            let ticket = r.ticket;
            let mut stamp = |x, y| {
                if let Some(i) = world.base_index(x, y) {
                    self.cells.push((ticket, i));
                }
            };
            let z = world.ground(x, y);
            let fence = 0.19 * site.height - 0.3;
            let mut dy = -fence;
            while dy <= fence {
                let mut dx = -fence;
                while dx <= fence {
                    if dx.hypot(dy) <= fence {
                        stamp(x + dx, y + dy);
                    }
                    dx += 0.25;
                }
                dy += 0.25;
            }
            self.locations[site.index][0] = Some([x as f32, y as f32, z as f32]);
            self.bodies.push(Obstacle {
                ticket,
                pose: [x, y, z, 0.],
                shape: Shape::Fence(fence + 0.1),
            });
            for (j, &[east, north, facing]) in site.stalls.iter().enumerate() {
                let a = facing * std::f64::consts::PI / 180.;
                let (nx, ny) = a.sin_cos();
                let (cx, cy) = (x + east, y + north);
                let up = world.ground(cx, cy);
                let mut u = -1.6;
                while u <= 1.6 {
                    let mut v = -1.2;
                    while v <= 1.2 {
                        stamp(cx + ny * u + nx * v, cy - nx * u + ny * v);
                        v += 0.25;
                    }
                    u += 0.25;
                }
                self.bodies.push(Obstacle {
                    ticket,
                    pose: [cx, cy, up, std::f64::consts::PI - a],
                    shape: Shape::Hut,
                });
                self.locations[site.index][j + 1] = Some([x as f32, y as f32, up as f32]);
            }
        }
        self.cells.sort_unstable();
        self.cells.dedup();
    }
    // Most crowd probes are on another tile. Reject those before converting
    // coordinates or searching through thousands of market samples.
    #[inline]
    pub fn occupied(&self, ticket: Ticket, locate: impl FnOnce() -> Option<usize>) -> bool {
        let (Some(&first), Some(&last)) = (self.cells.first(), self.cells.last()) else {
            return false;
        };
        if ticket < first.0 || ticket > last.0
            || self.winter_tickets.as_ref().is_some_and(|sites| !sites.contains(&Some(ticket))) {
            return false;
        }
        let Some(i) = locate() else { return false };
        if first.0 == last.0 {
            return i >= first.1 && i <= last.1
                && self.cells.binary_search_by_key(&i, |row| row.1).is_ok();
        }
        (ticket, i) >= first && (ticket, i) <= last
            && self.cells.binary_search(&(ticket, i)).is_ok()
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
        // Shop display rows are appended independently every frame.
        self.rows.clear();
        let festive = sop_core::season::Season::at(date).is_some_and(|s| s.festive > 0.5);
        if self.reuse_winter(festive, refresh, |at| {
            let r = stream.cache.resident(stream.coverage.at(at)?)?;
            r.payload.as_ref().map(|_| r.ticket)
        }) {
            return;
        }
        self.bodies.clear();
        self.cells.clear();
        self.winter(stream, festive);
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
                self.bodies.push(Obstacle {
                    ticket,
                    pose,
                    shape: Shape::Tent,
                });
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
    fn winter_stamps_follow_the_published_ticket_and_calendar() {
        let mut market = Markets::default();
        market.festive.push(sop_world::festive::Site {
            index: 3, centre: [4., 7.], height: 12., stalls: vec![],
        });
        let old = Ticket { tile: sop_world::streaming::TileId(60, 63), generation: 1 };
        let next = Ticket { generation: 2, ..old };
        assert!(!market.reuse_winter(true, false, |_| None));
        assert!(market.reuse_winter(true, false, |_| None));
        assert!(!market.reuse_winter(true, false, |_| Some(old)));
        assert!(market.reuse_winter(true, false, |_| Some(old)));
        assert!(!market.reuse_winter(true, false, |_| Some(next)));
        assert!(!market.reuse_winter(false, false, |_| unreachable!()));
        assert!(market.reuse_winter(false, false, |_| unreachable!()));
        market.mask = 1;
        assert!(!market.reuse_winter(true, false, |_| unreachable!()));
        market.mask = 0;
        assert!(!market.reuse_winter(true, true, |_| unreachable!()));
        assert!(!market.reuse_winter(true, false, |_| Some(old)));
        assert!(!market.reuse_winter(true, false, |_| None));
    }
    #[test]
    fn occupancy_skips_other_worlds_and_keeps_exact_cells() {
        let mut m = Markets::default();
        let tile = |x| Ticket { tile: sop_world::streaming::TileId(x, 63), generation: 1 };
        assert!(!m.occupied(tile(59), || panic!("empty market")));
        m.cells.extend([(tile(59), 4), (tile(59), 12)]);
        assert!(!m.occupied(Ticket { generation: 2, ..tile(59) }, || panic!("old ticket")));
        for i in 0..15 {
            assert_eq!(m.occupied(tile(59), || Some(i)), i == 4 || i == 12);
        }
        m.cells.push((tile(61), 1));
        m.winter_tickets = Some([None, Some(tile(61)), Some(tile(59)), None]);
        assert!(!m.occupied(tile(60), || panic!("no site")));
        assert!(m.occupied(tile(61), || Some(1)));
        assert!(!m.occupied(tile(59), || None));
        m.winter_tickets = None;
        m.cells.insert(2, (tile(60), 7));
        for x in 58..63 {
            for i in 0..15 {
                assert_eq!(m.occupied(tile(x), || Some(i)), m.cells.contains(&(tile(x), i)));
            }
        }
    }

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
