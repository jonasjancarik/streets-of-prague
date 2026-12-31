//! Source fences.ts near() and blocks() for the live, standing section banks.
//! This is an immutable query index. Only the installed tile owns a section.
use sop_core::network::NetworkError;
use sop_world::{
    mapped_fences::Section,
    streaming::{Cache, TemporaryCpu, TileId},
    tile_job::PreparedTile,
};

#[derive(Clone, Copy)]
struct Entry {
    cell: [i32; 2],
    tile: TileId,
    ordinal: usize,
    section: Section,
}

// The same eight-metre cells as the sorted index. Aliases in this
// fixed-size mask can only send a query back to the exact search.
// A fallen section keeps its bit until the next complete rebuild.
struct Occupied([u64; 128]);

impl Default for Occupied {
    fn default() -> Self {
        Self([0; 128])
    }
}

impl Occupied {
    fn from_rows(rows: &[Entry]) -> Self {
        let mut cells = Self::default();
        for row in rows {
            let [x, y] = row.cell;
            cells.0[x as usize & 127] |= 1_u64 << (y as u32 & 63);
        }
        cells
    }

    fn near(&self, query: &Query) -> bool {
        let [x, y] = query.low;
        // The largest permitted radius spans at most four cells.
        let width = (query.high[1] - y + 1) as u32;
        let mask = ((1_u64 << width) - 1).rotate_left(y as u32 & 63);
        (x..=query.high[0]).any(|i| self.0[i as usize & 127] & mask != 0)
    }
}

#[derive(Default)]
pub(super) struct Field {
    current: Option<u64>,
    entries: Vec<Entry>,
    occupied: Occupied,
    credit: Option<TemporaryCpu>,
}

fn cell([a, b, c, d]: [f32; 4]) -> [i32; 2] {
    // JS reads each f32 as a Number before averaging. A midpoint on a
    // negative cell edge must round down exactly as the Source hash does.
    [
        ((f64::from(a) + f64::from(c)) / 16.).floor() as i32,
        ((f64::from(b) + f64::from(d)) / 16.).floor() as i32,
    ]
}

struct Query {
    point: [f64; 2],
    low: [i32; 2],
    high: [i32; 2],
    radius: f64,
    up: f64,
    ground: Option<f64>,
}

impl Query {
    fn new(x: f64, y: f64, radius: f64, up: f64) -> Result<Self, NetworkError> {
        if ![x, y, up, radius].into_iter().all(f64::is_finite)
            || x.abs() > 600_000.
            || y.abs() > 600_000.
            || !(0. ..=8.).contains(&radius)
        {
            return Err(NetworkError::Invalid("civilian fence query"));
        }
        let point = [x, y];
        Ok(Self {
            point,
            radius,
            up,
            ground: None,
            low: point.map(|v| ((v - radius - 1.6) / 8.).floor() as i32),
            high: point.map(|v| ((v + radius + 1.6) / 8.).floor() as i32),
        })
    }

    fn hits(&self, section: &Section) -> bool {
        section.blocks_at(self.point[0], self.point[1], self.radius, self.up, self.ground)
    }

    #[cfg(test)]
    fn indexed(&self, rows: &[Entry], include: &dyn Fn(i32, i32) -> bool) -> bool {
        self.standing(rows, include, &|_| true)
    }

    fn standing(
        &self,
        rows: &[Entry],
        include: &dyn Fn(i32, i32) -> bool,
        live: &dyn Fn(&Entry) -> bool,
    ) -> bool {
        for i in self.low[0]..=self.high[0] {
            let at = rows.partition_point(|row| row.cell < [i, self.low[1]]);
            for row in &rows[at..] {
                if row.cell > [i, self.high[1]] {
                    break;
                }
                if include(row.tile.0, row.tile.1) && self.hits(&row.section) && live(row) {
                    return true;
                }
            }
        }
        false
    }

    fn scalar(&self, section: &Section) -> bool {
        let [i, j] = cell(section.endpoints);
        i >= self.low[0]
            && i <= self.high[0]
            && j >= self.low[1]
            && j <= self.high[1]
            && self.hits(section)
    }
}

impl Field {
    fn banks(
        cache: &Cache<PreparedTile>,
    ) -> impl Iterator<Item = (TileId, Result<&[Section], NetworkError>)> {
        cache.residents().filter_map(|row| {
            let p = row.payload.as_ref()?;
            let sections = match &p.mapped_fences {
                Ok(Some(bank)) => Ok(bank.sections()),
                Ok(None) => return None,
                Err(_) => Err(NetworkError::Invalid("civilian mapped fence bank failed")),
            };
            Some((row.ticket.tile, sections))
        })
    }

    pub(super) fn refresh(&mut self, cache: &Cache<PreparedTile>, revision: u64) {
        if self.current == Some(revision) {
            return;
        }
        self.current = None;
        self.entries.clear();
        let Some(n) =
            Self::banks(cache).try_fold(0usize, |n, (_, bank)| n.checked_add(bank.ok()?.len()))
        else {
            return;
        };
        if n > self.entries.capacity() {
            // Drop old storage before its charge. Under pressure fall back
            // to the very same sections and cell predicate without allocation.
            self.entries = Vec::new();
            self.credit = None;
            let Some(bytes) = n.checked_mul(size_of::<Entry>()) else {
                return;
            };
            let Some(credit) = cache.reserve_temporary_cpu(bytes) else {
                return;
            };
            if self.entries.try_reserve_exact(n).is_err() || self.entries.capacity() != n {
                self.entries = Vec::new();
                return;
            }
            self.credit = Some(credit);
        }
        for (tile, bank) in Self::banks(cache) {
            let Ok(bank) = bank else {
                return;
            };
            self.entries
                .extend(bank.iter().enumerate().map(|(ordinal, &section)| Entry {
                    ordinal,
                    cell: cell(section.endpoints),
                    tile,
                    section,
                }));
        }
        self.entries.sort_unstable_by_key(|row| row.cell);
        self.occupied = Occupied::from_rows(&self.entries);
        self.current = Some(revision);
    }
}

impl super::Streaming {
    pub(crate) fn has_section_fences(&self) -> bool {
        self.mapped_fences_request == sop_world::mapped_fences::Request::Requested
    }

    pub(super) fn standing_fence(
        &self,
        x: f64,
        y: f64,
        r: f64,
        up: f64,
        include: &dyn Fn(i32, i32) -> bool,
    ) -> Result<bool, NetworkError> {
        let hit = self.standing_fence_at(x,y,r,up,include,None)?;
        if self.scatter_pending && tracing::enabled!(target:"sop_native::placement", tracing::Level::TRACE)
            && let Some(id) = self.coverage.at([x,y])
        {
            tracing::trace!(target:"sop_native::placement", i=id.0, j=id.1, x,y,radius=r,up,hit,"fence");
        }
        Ok(hit)
    }
    pub(super) fn standing_fence_at(&self,x:f64,y:f64,r:f64,up:f64,include:&dyn Fn(i32,i32)->bool,ground:Option<f64>) -> Result<bool, NetworkError> {
        let mut q = Query::new(x, y, r, up)?;
        q.ground = ground;
        let live = |id, ordinal| {
            self.cache
                .resident(id)
                .and_then(|r| r.payload.as_ref())
                .and_then(|p| p.world.fence_sections.get())
                .and_then(|state| state.fall(ordinal))
                .is_none()
        };
        let field = &self.crowd_fences;
        if field.current == Some(self.joined) {
            if !field.occupied.near(&q) {
                return Ok(false);
            }
            return Ok(q.standing(&field.entries, include, &|row| live(row.tile, row.ordinal)));
        }
        for (id, bank) in Field::banks(&self.cache) {
            if include(id.0, id.1)
                && bank?
                    .iter()
                    .enumerate()
                    .any(|(i, s)| q.scalar(s) && live(id, i))
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::mapped_fences::Kind;
    fn row(tile: TileId, a: [f32; 4], h: f32, kind: Kind) -> Entry {
        Entry {
            ordinal: 0,
            cell: cell(a),
            tile,
            section: Section {
                endpoints: a,
                height: h,
                kind: kind as u32,
                ground: 0.,
                first: 0,
            },
        }
    }

    #[test]
    fn standing_fences_keep_exact_height_distance_and_hedge_rules() {
        let home = TileId(1, 1);
        let hit = |s: Entry, x, y, up| {
            Query::new(x, y, 0.125, up)
                .unwrap()
                .indexed(&[s], &|_, _| true)
        };
        let gate = row(home, [-1., 0., 1., 0.], 1., Kind::Chain);
        let mut query = Query::new(0.,0.,0.125,0.).unwrap();
        for (dz,hit) in [(2.5,true),(-2.51,false),(2.51,false)] {
            query.ground=Some(f64::from(gate.section.ground)+dz);
            assert_eq!(query.scalar(&gate.section),hit);
            assert_eq!(query.indexed(&[gate],&|_,_|true),hit);
        }
        assert!(hit(gate, 0., 0.124, 0.39));
        assert!(!hit(gate, 0., 0.125, 0.));
        assert!(!hit(gate, 0., 0., 0.4));
        assert!(!hit(gate, 1.125, 0., 0.));
        let hedge = row(home, [-1., 0., 1., 0.], 1., Kind::Hedge);
        assert!(hit(hedge, 0., 0.524, 12.));
        assert!(!hit(hedge, 0., 0.525, 0.));
        let post = row(home, [1., 1., 1., 1.], 1., Kind::GuardRail);
        assert!(hit(post, 1., 1., 0.));
        assert!(Query::new(f64::NAN, 0., 0., 0.).is_err());
    }

    #[test]
    fn bank_and_departure_see_sections_owned_beyond_the_probe_tiles() {
        let home = TileId(-1, 0);
        // A railing from the western tile continues past the seam. Even
        // the westernmost terrain probe lies in the eastern tile.
        let rail = row(home, [-0.4, 1., 1.8, 1.], 0.9, Kind::Chain);
        for (x, radius) in [(1., 0.3), (1.7, 1.1)] {
            let q = Query::new(x, 1.1, radius, 0.).unwrap();
            assert!(x - radius - 0.4 > 0.);
            assert!(q.indexed(&[rail], &|_, _| true));
            assert!(q.scalar(&rail.section));
            assert!(!q.standing(&[rail], &|_, _| true, &|_| false));
        }
    }

    #[test]
    fn grass_probes_use_live_ordinals_on_both_sides_of_a_tile_seam() {
        let home = TileId(-1, 0);
        let other = TileId(0, 0);
        let hedge = row(home, [-1., 0., 0., 0.], 0.5, Kind::Hedge);
        let chain = row(other, [0., 0., 1., 0.], 0.76, Kind::Chain);
        let rows = [hedge, chain];
        for (x, y, down, expected) in [
            (0., 0.499, false, true),
            (0., 0.5, false, false),
            (0., 0.499, true, false),
            (0.01, 0.099, true, true),
            (0.01, 0.101, true, false),
        ] {
            let q = Query::new(x, y, 0.1, 0.).unwrap();
            let live = |e: &Entry| !(down && e.tile == home && e.ordinal == 0);
            assert_eq!(q.standing(&rows, &|_, _| true, &live), expected);
            assert_eq!(rows.iter().any(|e| q.scalar(&e.section) && live(e)), expected);
        }
    }

    #[test]
    fn fence_mask_wraps_both_axes_without_authorizing_a_hit() {
        for (x, y) in [(-128, -64), (-1, -1), (0, 0), (127, 63), (128, 64)] {
            let (u, v) = ((x * 8) as f32, (y * 8) as f32);
            let section = row(TileId(0, 0), [u, v, u + 1., v], 1.2, Kind::Fence);
            let rows = [section];
            let cells = Occupied::from_rows(&rows);
            for offset in [-1., 0., 1.] {
                let q = Query::new(f64::from(u) + offset, f64::from(v) + offset, 0.15, 0.).unwrap();
                assert!(cells.near(&q));
                assert!(!Occupied::from_rows(&[]).near(&q));
            }
            let alias = Query::new(f64::from(u) + 1024., f64::from(v) - 512., 8., 0.).unwrap();
            assert!(cells.near(&alias));
            assert!(!alias.indexed(&rows, &|_, _| true));
        }
    }

    #[test]
    fn indexed_and_scalar_match_on_cell_edges_and_constructor_cohorts() {
        let mut rows: Vec<_> = (-20..=20)
            .flat_map(|i| {
                (-4..=4).map(move |j| {
                    let (x, y) = (i as f32 * 1.25, j as f32 * 4.);
                    row(
                        TileId(i, j),
                        [x - 0.8, y, x + 0.8, y + 1.],
                        1.2,
                        if i % 3 == 0 { Kind::Hedge } else { Kind::Fence },
                    )
                })
            })
            .collect();
        rows.sort_unstable_by_key(|r| r.cell);
        let cells = Occupied::from_rows(&rows);
        for i in -240..=240 {
            let x = f64::from(i) * 0.1;
            for y in [-16., -8., 0., 0.5, 8., 16.] {
                for r in [0.1, 0.15, 0.3] {
                    let include = |a, b| i % 2 == 0 || a + b != 0;
                    let q = Query::new(x, y, r, 0.).unwrap();
                    let expected = rows
                        .iter()
                        .any(|e| include(e.tile.0, e.tile.1) && q.scalar(&e.section));
                    assert_eq!(cells.near(&q) && q.indexed(&rows, &include), expected);
                }
            }
        }
        let edge = row(TileId(-1, 0), [-1., 0., 1., 0.], 1., Kind::Fence);
        let q = Query::new(0.75, 0., 0.1, 0.).unwrap();
        assert!(q.indexed(&[edge], &|i, _| i == -1));
        assert!(!q.indexed(&[edge], &|i, _| i == 0));
    }
}
