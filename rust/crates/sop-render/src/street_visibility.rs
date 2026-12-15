//! Source occlusionSweep.ts. Only the finite 400 m window can reject a box.
//! Keep all unvisited cells and the entire horizon visible. This never governs
//! simulation, streaming, shadow casters, probe faces or mirror passes.
use super::pages::Page;
use sop_world::{
    bounded::World,
    streaming::{TemporaryCpu, Ticket},
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Weak, mpsc},
    time::Instant,
};

const HALF: usize = 200;
const N: usize = 2 * HALF + 1;
const P: usize = N * N;
const CELL: f64 = 2.;
const SLACK: f64 = 0.5;
const RISE: f64 = 0.5;
const OPEN: f32 = f32::NEG_INFINITY;
const TILE: usize = 125;
const LIMIT: usize = 25;
type Pages = BTreeMap<Ticket, Page>;
type Eye = [f64; 3]; // east, north, elevation
type Key = (Ticket, Weak<World>);

pub(super) struct Window {
    eye: Eye,
    origin: [f64; 2],
    patch: [f32; 25],
    valid: bool,
    grid: Vec<f32>,
    seen: Vec<f32>,
    blocks: Vec<f32>,
    sources: Vec<Key>,
    pub(super) ms: f64,
}
const BLOCK: usize = 8;
const SIDE: usize = N.div_ceil(BLOCK);
impl Window {
    fn new() -> Self {
        Self {
            eye: [0.; 3],
            origin: [0.; 2],
            patch: [OPEN; 25],
            valid: false,
            grid: vec![OPEN; P],
            seen: vec![OPEN; P],
            blocks: vec![OPEN; SIDE * SIDE],
            sources: Vec::with_capacity(LIMIT),
            ms: 0.,
        }
    }
    fn reset(&mut self, eye: Eye) {
        self.eye = eye;
        self.origin = [eye[0], eye[1]].map(|v| ((v / CELL).floor() - HALF as f64) * CELL);
        self.grid.fill(OPEN);
        self.sources.clear();
        self.valid = false;
    }
    fn ray(&mut self, ix: f64, iy: f64, ti: usize, tj: usize, top: f64) {
        let dx = ti as f64 + 0.5 - ix;
        let dy = tj as f64 + 0.5 - iy;
        let len = dx.hypot(dy) * CELL;
        let mut i = ix.floor() as i32;
        let mut j = iy.floor() as i32;
        let step = |d: f64, v: f64| {
            if d == 0. {
                return (-1, f64::INFINITY, f64::INFINITY);
            }
            let dt = d.recip().abs();
            if d > 0. {
                (1, dt, (v.floor() + 1. - v) * dt)
            } else {
                (-1, dt, (v - v.floor()) * dt)
            }
        };
        let (di, dti, mut tx) = step(dx, ix);
        let (dj, dtj, mut ty) = step(dy, iy);
        let mut run = f64::NEG_INFINITY;
        loop {
            let t = if tx < ty {
                let t = tx;
                tx += dti;
                i += di;
                t
            } else {
                let t = ty;
                ty += dtj;
                j += dj;
                t
            };
            if t > 1. || i as usize >= N || j as usize >= N {
                break;
            }
            let p = j as usize * N + i as usize;
            if run < f64::from(self.seen[p]) {
                self.seen[p] = run as f32;
            }
            let h = self.grid[p];
            if h != OPEN {
                run = run.max((f64::from(h) - top) / (t * len).max(0.5));
            }
        }
    }
    fn sweep(&mut self, dist: &[[f32; 2]]) {
        let start = Instant::now();
        let top = self.eye[2] + RISE;
        for j in 0..5 {
            let p = (HALF + j - 2) * N + HALF - 2;
            self.patch[j * 5..j * 5 + 5].copy_from_slice(&self.grid[p..p + 5]);
        }
        if f64::from(self.patch[12]) > self.eye[2] - 0.3 {
            return;
        }
        // One-cell shrink for Source's half metre slack, with open borders.
        self.seen.fill(OPEN);
        for p in N..P - N {
            self.seen[p] = self.grid[p].min(self.grid[p - N]).min(self.grid[p + N]);
        }
        for j in 0..N {
            let row = j * N;
            self.grid[row] = OPEN;
            self.grid[row + N - 1] = OPEN;
            for p in row + 1..row + N - 1 {
                self.grid[p] = self.seen[p].min(self.seen[p - 1]).min(self.seen[p + 1]);
            }
        }
        self.seen.fill(f32::INFINITY);
        let ix = (self.eye[0] - self.origin[0]) / CELL;
        let iy = (self.eye[1] - self.origin[1]) / CELL;
        for i in 0..N {
            self.ray(ix, iy, 0, i, top);
            self.ray(ix, iy, N - 1, i, top);
            self.ray(ix, iy, i, 0, top);
            self.ray(ix, iy, i, N - 1, top);
        }
        for j in HALF - 1..=HALF + 1 {
            self.seen[j * N + HALF - 1..=j * N + HALF + 1].fill(OPEN);
        }
        self.blocks.fill(f32::INFINITY);
        for (p, (&[near, far], slope)) in dist.iter().zip(&mut self.seen).enumerate() {
            let s = *slope;
            *slope = if s.is_finite() {
                (top + f64::from(s) * f64::from(if s > 0. { near } else { far })) as f32
            } else {
                OPEN
            };
            let k = p / N / BLOCK * SIDE + (p % N) / BLOCK;
            self.blocks[k] = self.blocks[k].min(*slope);
        }
        self.valid = true;
        self.ms = start.elapsed().as_secs_f64() * 1000.;
    }
    fn within(&self, eye: Eye) -> bool {
        if !self.valid
            || (eye[0] - self.eye[0]).hypot(eye[1] - self.eye[1]) > SLACK
            || (eye[2] - self.eye[2]).abs() > RISE
        {
            return false;
        }
        let offset = |i: usize| (eye[i] / CELL).floor() - (self.eye[i] / CELL).floor() + 2.;
        let (x, y) = (offset(0) as usize, offset(1) as usize);
        x < 5 && y < 5 && f64::from(self.patch[y * 5 + x]) <= eye[2] - 0.3
    }
    pub(super) fn hidden(&self, bounds: [[f32; 3]; 2]) -> bool {
        let [lo, hi] = bounds;
        let at = |v: f32, i: usize| ((f64::from(v) - self.origin[i]) / CELL).floor();
        let (x, y, r, b) = (at(lo[0], 0), at(-hi[2], 1), at(hi[0], 0), at(-lo[2], 1));
        if !(x >= 0.
            && y >= 0.
            && r >= x
            && b >= y
            && r < N as f64
            && b < N as f64
            && hi[1].is_finite()
            && lo[1] <= hi[1])
        {
            return false;
        }
        // Taking whole 8x8 blocks even at the boundary can only expose more.
        let top = hi[1] + 0.5;
        let (left, right) = (x as usize / BLOCK, r as usize / BLOCK);
        for row in y as usize / BLOCK..=b as usize / BLOCK {
            if self.blocks[row * SIDE + left..=row * SIDE + right]
                .iter()
                .any(|&v| v <= top)
            {
                return false;
            }
        }
        true
    }
}
fn distances() -> Vec<[f32; 2]> {
    (0..P)
        .map(|p| {
            let d = ((p % N) as f64 - HALF as f64).hypot((p / N) as f64 - HALF as f64) * CELL;
            let half = CELL * std::f64::consts::FRAC_1_SQRT_2;
            [(d - half).max(0.) as f32, (d + half) as f32]
        })
        .collect()
}

// Rasterise only on the host while the exact page still owns its World.
// No worker can pin streamed geometry through an eviction or a device loss.
struct Grid {
    key: Key,
    origin: [f64; 2],
    cells: Vec<f32>,
}
impl Grid {
    fn copy_to(&self, w: &mut Window) {
        let [x, y] = self.origin;
        let dx = ((x - w.origin[0]) / CELL).round() as i32;
        let dy = ((y - w.origin[1]) / CELL).round() as i32;
        let left = (-dx).max(0) as usize;
        let right = (N as i32 - dx).clamp(0, TILE as i32) as usize;
        if left >= right {
            return;
        }
        w.sources.push(self.key.clone());
        for j in 0..TILE {
            let row = (j as i32 + dy) as usize;
            if row >= N {
                continue;
            }
            let dst = row * N + (dx + left as i32) as usize;
            w.grid[dst..dst + right - left]
                .copy_from_slice(&self.cells[j * TILE + left..j * TILE + right]);
        }
    }
}
struct Raster {
    grid: Grid,
    next: usize,
    row: usize,
}
impl Raster {
    fn new(key: Key, origin: [f64; 2]) -> Self {
        Self {
            grid: Grid {
                key,
                origin,
                cells: vec![OPEN; TILE * TILE],
            },
            next: 0,
            row: 0,
        }
    }
    fn building(&mut self, world: &World, b: &sop_world::bounded::Building) {
        let Some(h) = b.h.filter(|&h| h >= 3. && h.is_finite()) else {
            return;
        };
        let Some(outline) = b.rings.first() else {
            return;
        };
        // Large/ambiguous outlines stay open. This caps one unit of host work.
        if !(b.minh <= 0.5
            && b.rings.len() <= 16
            && outline.len() >= 3
            && b.rings.iter().map(Vec::len).sum::<usize>() <= 256)
        {
            return;
        }
        let [ox, oy] = self.grid.origin;
        let mut bottom = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for &[x, y] in outline {
            let Some(base) = world.lamp_terrain(x, y) else {
                return;
            };
            bottom = bottom.min(base);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
        let top = (bottom
            + if b.roof.as_deref() == Some("flat") {
                h
            } else {
                0.65 * h
            }) as f32;
        if !top.is_finite() {
            return;
        }
        let row = |y: f64| (((y - oy) / CELL).floor() as usize).min(TILE - 1);
        let mut xs = [0f64; 256];
        for j in row(min_y)..=row(max_y) {
            let y = oy + (j as f64 + 0.5) * CELL;
            let mut n = 0;
            for ring in &b.rings {
                let Some(&last) = ring.last() else {
                    continue;
                };
                let [mut bx, mut by] = last;
                for &[x, v] in ring {
                    if (v > y) != (by > y) {
                        xs[n] = x + (y - v) / (by - v) * (bx - x);
                        n += 1;
                    }
                    bx = x;
                    by = v;
                }
            }
            if n % 2 != 0 {
                continue;
            }
            xs[..n].sort_unstable_by(f64::total_cmp);
            for edge in xs[..n].as_chunks::<2>().0 {
                let a = (((edge[0] - ox) / CELL - 0.5).ceil() as usize).min(TILE);
                let b = ((((edge[1] - ox) / CELL - 0.5).floor() + 1.) as usize).min(TILE);
                for i in a..b {
                    let v = &mut self.grid.cells[j * TILE + i];
                    *v = v.max(top);
                }
            }
        }
    }
    fn advance(&mut self, world: &World, scratch: &mut [f32], start: Instant) -> bool {
        let tile = &world.tiles[0].metadata;
        let expired = || start.elapsed().as_micros() >= 600;
        // Never let an unqualified shell, landmark replacement, or unknown
        // passage hide a draw. Replaced tiles may still be visibility targets.
        if !world.landmarks.replacements.is_empty()
            || (world.passages.declared > 0 && world.passages.prepared.is_none())
            || world.source_roof_readiness() != sop_world::roof_surface::SourceRoofReadiness::Ready
        {
            self.grid.cells.fill(OPEN);
            return true;
        }
        while let Some(b) = tile.buildings.get(self.next) {
            self.building(world, b);
            self.next += 1;
            if expired() {
                return false;
            }
        }
        let [ox, oy] = self.grid.origin;
        // Additional native guard: the exact installed roof must cover the
        // sample. Open any through routes before the sweep's second erosion.
        while self.row < TILE {
            let j = self.row;
            for i in 0..TILE {
                let p = j * TILE + i;
                scratch[p] = OPEN;
                if j == 0 || j + 1 == TILE || i == 0 || i + 1 == TILE {
                    continue;
                }
                let g = &self.grid.cells;
                let top = g[p]
                    .min(g[p - 1])
                    .min(g[p + 1])
                    .min(g[p - TILE])
                    .min(g[p + TILE]);
                if top == OPEN {
                    continue;
                }
                let x = ox + (i as f64 + 0.5) * CELL;
                let y = oy + (j as f64 + 0.5) * CELL;
                let roof = world.rooftop_owned(x, y);
                if roof.is_finite() && world.blocked(x, y) {
                    scratch[p] = top.min(roof as f32);
                }
            }
            self.row += 1;
            if expired() {
                return false;
            }
        }
        self.grid.cells.copy_from_slice(scratch);
        if let Some(paths) = world.passages.prepared.as_ref() {
            let mut work = 0;
            for path in &paths.raw_passages {
                let r = path.w * 0.5 + CELL;
                for line in path.pts.windows(2) {
                    let [x, y] = line[0];
                    let [u, v] = line[1];
                    let (dx, dy) = (u - x, v - y);
                    let d = dx * dx + dy * dy;
                    let range = |a: f64, b: f64, o: f64| {
                        let at = |q: f64| (((q - o) / CELL).floor() as usize).min(TILE - 1);
                        at(a.min(b) - r)..=at(a.max(b) + r)
                    };
                    for j in range(y, v, oy) {
                        for i in range(x, u, ox) {
                            work += 1;
                            if work > 16384 {
                                self.grid.cells.fill(OPEN);
                                return true;
                            }
                            let x0 = ox + (i as f64 + 0.5) * CELL - x;
                            let y0 = oy + (j as f64 + 0.5) * CELL - y;
                            let t = if d > 0. {
                                ((x0 * dx + y0 * dy) / d).clamp(0., 1.)
                            } else {
                                0.
                            };
                            if (dx * t - x0).hypot(dy * t - y0) < r {
                                self.grid.cells[j * TILE + i] = OPEN;
                            }
                        }
                    }
                }
            }
        }
        true
    }
}

fn current(pages: &Pages, (ticket, w): &Key) -> bool {
    pages.get(ticket).is_some_and(|p| {
        p.renderable()
            && p.landmark_world
                .as_ref()
                .is_some_and(|k| k.ptr_eq(w) && k.strong_count() > 0)
    })
}
fn is_tile([x, y, r, b]: [f64; 4]) -> bool {
    (r - x - 250.).abs() < 1e-8 && (b - y - 250.).abs() < 1e-8
}
fn nearby(eye: Eye, [x, y]: [f64; 2]) -> bool {
    eye[0] >= x - 402. && eye[1] >= y - 402. && eye[0] <= x + 652. && eye[1] <= y + 652.
}
// 2 windows (2.6 MB), 1.3 MB ray distances, 25 retained tiles plus
// scratch and pending (1.7 MB), worker stack, weak headers and queues.
pub const RESERVE: usize = 9 * 1024 * 1024;
// The Source predictor is useful for moving eyes. On pause there is no
// further simulated travel. Finish one exact sweep even if the last moving
// prediction landed just inside the normal 10 cm re-request threshold.
fn target_eye(eye: Eye, velocity: Eye, lag: f64, paused: bool) -> Eye {
    if paused {
        eye
    } else {
        std::array::from_fn(|i| eye[i] + velocity[i] * lag)
    }
}
fn same_request(asked: Option<Eye>, predicted: Eye, paused: bool) -> bool {
    asked.is_some_and(|a| {
        if paused {
            a == predicted
        } else {
            (predicted[0] - a[0]).hypot(predicted[1] - a[1]) <= 0.1
                && (predicted[2] - a[2]).abs() <= RISE * 0.25
        }
    })
}
pub(crate) struct State {
    grids: Vec<Grid>,
    raster: Option<Raster>,
    scratch: Vec<f32>,
    result: Window,
    spare: Option<Window>,
    tx: mpsc::SyncSender<Window>,
    // Renderer is shared by pipeline preparation. Only the exclusive
    // update path polls this receiver, with no lock on the render path.
    rx: std::sync::Mutex<mpsc::Receiver<Window>>,
    asked: Option<Eye>,
    last: Option<(Eye, Instant)>,
    velocity: Eye,
    sent: Instant,
    lag: f64,
    _loan: Arc<TemporaryCpu>,
}
impl State {
    fn new(credit: TemporaryCpu) -> Option<Self> {
        let loan = Arc::new(credit);
        let keep = loan.clone();
        let (tx, requests) = mpsc::sync_channel::<Window>(1);
        let (reply, rx) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("street visibility".into())
            .stack_size(512 * 1024)
            .spawn(move || {
                let _loan = keep;
                let dist = distances();
                while let Ok(mut w) = requests.recv() {
                    w.sweep(&dist);
                    if reply.send(w).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            grids: Vec::with_capacity(LIMIT),
            raster: None,
            scratch: vec![OPEN; TILE * TILE],
            result: Window::new(),
            spare: Some(Window::new()),
            tx,
            rx: std::sync::Mutex::new(rx),
            asked: None,
            last: None,
            velocity: [0.; 3],
            sent: Instant::now(),
            lag: 0.,
            _loan: loan,
        })
    }
    fn update(&mut self, eye: Eye, pages: &Pages, paused: bool) {
        let now = Instant::now();
        if let Ok(w) = self
            .rx
            .get_mut()
            .expect("exclusive visibility receiver")
            .try_recv()
        {
            self.spare = Some(std::mem::replace(&mut self.result, w));
            self.lag += (now.duration_since(self.sent).as_secs_f64().min(0.5) - self.lag) * 0.3;
        }
        let last = self.last.replace((eye, now));
        if let Some((old, then)) = last {
            let dt = now.duration_since(then).as_secs_f64();
            let d: [f64; 3] = std::array::from_fn(|i| eye[i] - old[i]);
            if dt > 0. && dt < 0.5 && d[0].hypot(d[1]).hypot(d[2]) < dt * 100. {
                for (v, delta) in self.velocity.iter_mut().zip(d) {
                    *v += (delta / dt - *v) * (dt / 0.15).min(1.);
                }
            } else {
                self.velocity = [0.; 3];
            }
        }
        let predicted = target_eye(eye, self.velocity, self.lag, paused);
        let old = self.grids.len();
        self.grids
            .retain(|g| nearby(eye, g.origin) && current(pages, &g.key));
        if self.grids.len() != old {
            self.asked = None;
        }
        if self
            .raster
            .as_ref()
            .is_some_and(|r| !current(pages, &r.grid.key) || !nearby(eye, r.grid.origin))
        {
            self.raster = None;
        }
        if self.raster.is_none() && self.grids.len() < LIMIT {
            let mut distance = f64::INFINITY;
            let mut next = None;
            for (&ticket, page) in pages {
                if !page.renderable() || self.grids.iter().any(|g| g.key.0 == ticket) {
                    continue;
                }
                let Some(weak) = &page.landmark_world else {
                    continue;
                };
                let Some(world) = weak.upgrade() else {
                    continue;
                };
                let [tile] = world.tiles.as_slice() else {
                    continue;
                };
                let [x, y, r, b] = tile.metadata.r#box;
                if !is_tile([x, y, r, b]) || !nearby(eye, [x, y]) {
                    continue;
                }
                let d = (eye[0] - x - 125.).hypot(eye[1] - y - 125.);
                if d < distance {
                    distance = d;
                    next = Some(((ticket, weak.clone()), [x, y]));
                }
            }
            if let Some((key, origin)) = next {
                self.raster = Some(Raster::new(key, origin));
            }
        }
        if let Some(r) = &mut self.raster
            && let Some(world) = r.grid.key.1.upgrade()
            && r.advance(&world, &mut self.scratch, now)
        {
            self.grids.push(self.raster.take().unwrap().grid);
            self.asked = None;
        }
        if same_request(self.asked, predicted, paused) {
            return;
        }
        if self.grids.is_empty() {
            return;
        }
        if let Some(mut w) = self.spare.take() {
            w.reset(predicted);
            for g in &self.grids {
                g.copy_to(&mut w);
            }
            self.sent = Instant::now();
            if self.tx.try_send(w).is_ok() {
                self.asked = Some(predicted);
            } else {
                self.result.valid = false;
            }
        }
    }
    pub(super) fn usable(&self, pages: &Pages, camera: [f64; 3]) -> Option<&Window> {
        let eye = [camera[0], -camera[2], camera[1]];
        let w = &self.result;
        if !eye.iter().all(|v| v.is_finite())
            || !w.within(eye)
            || !w.sources.iter().all(|k| current(pages, k))
        {
            return None;
        }
        let [x, y, z] = eye;
        // Refuse an eye outside drawn terrain or inside a real shell, even
        // when this tile has no raster yet. Recheck at draw (also capture).
        for page in pages.values().filter(|p| p.renderable()) {
            let Some(world) = page.landmark_world.as_ref().and_then(Weak::upgrade) else {
                continue;
            };
            if let Some(h) = world.lamp_terrain(x, y) {
                if z <= h - 0.5 || world.blocked(x, y) && world.rooftop_owned(x, y) > z - 0.3 {
                    return None;
                }
                return Some(w);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires SOP_NATIVE_DATA full production tiles"]
    fn prague_buildings_contribute_only_behind_a_complete_page() -> anyhow::Result<()> {
        use sop_world::{
            AssetSource, MapIndex, ground_work::Profile, streaming::TileId, tile_job::TileBytes,
            tile_sources::TileSources,
        };
        use std::{
            future::Future,
            path::PathBuf,
            task::{Context, Poll, Waker},
        };
        struct Files(PathBuf);
        impl AssetSource for Files {
            async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
                Ok(std::fs::read(self.0.join(p))?)
            }
            async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
                match std::fs::read(self.0.join(p)) {
                    Ok(v) => Ok(Some(v)),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                    Err(e) => Err(e.into()),
                }
            }
        }
        fn ready<F: Future>(f: F) -> F::Output {
            let mut f = std::pin::pin!(f);
            match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(v) => v,
                _ => panic!("immediate actual disk fixture"),
            }
        }

        let files = Files(PathBuf::from(std::env::var("SOP_NATIVE_DATA")?));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
        let sources = Arc::new(ready(TileSources::fetch(&files))?);
        let mut scratch = vec![OPEN; TILE * TILE];
        let mut total = 0;
        for id in [TileId(52, 57), TileId(53, 57), TileId(52, 56)] {
            let mut b = ready(TileBytes::fetch(&files, &index, id))?
                .with_ground_work(Profile::NativeFullCityCache49)
                .with_source_ground();
            ready(b.fetch_shell(
                &files,
                &index,
                sop_world::building_shell::Request::Requested,
            ));
            let t = b.build_with_sources(index.clone(), Some(sources.clone()))?;
            let world = &t.world;
            let [x, y, r, b] = world.tiles[0].metadata.r#box;
            assert!(is_tile([x, y, r, b]));
            let ticket = Ticket {
                tile: id,
                generation: 1,
            };
            let mut raster = Raster::new((ticket, Arc::downgrade(world)), [x, y]);
            let mut turns = 0;
            while !raster.advance(world, &mut scratch, Instant::now()) {
                turns += 1;
                assert!(turns < TILE + world.tiles[0].metadata.buildings.len() + 1);
            }
            let n = raster.grid.cells.iter().filter(|v| v.is_finite()).count();
            eprintln!(
                "{id:?} usable roof cells {n}, slices {}, readiness {:?}",
                turns + 1,
                world.source_roof_readiness()
            );
            total += n;
            let mut pages = Pages::new();
            let page = pages.entry(ticket).or_default();
            page.landmark_world = Some(Arc::downgrade(world));
            assert!(!current(&pages, &raster.grid.key));
            pages.get_mut(&ticket).unwrap().ready = true;
            assert!(current(&pages, &raster.grid.key));
            pages.get_mut(&ticket).unwrap().render_enabled = Some(false);
            assert!(!current(&pages, &raster.grid.key));
        }
        assert!(total > 0);
        Ok(())
    }
    fn street(eye: Eye) -> Window {
        let mut w = Window::new();
        w.reset(eye);
        for j in 40..361 {
            for i in 0..N {
                let p = j * N + i;
                if (212..220).contains(&i) && !(223..=229).contains(&j) {
                    w.grid[p] = 12.;
                }
                if (237..245).contains(&j) {
                    w.grid[p] = 16.;
                }
                if (80..120).contains(&i) {
                    w.grid[p] = 1.25;
                }
            }
        }
        w.sweep(&distances());
        w
    }
    #[test]
    fn paused_eye_converges_on_the_cold_stationary_sweep() {
        let eye = [-4191.991964286077, 2247.928935359434, 14.196802421686249];
        let velocity = [0.6, -0.4, 0.2];
        let moving = target_eye(eye, velocity, 0.08, false);
        assert!(same_request(Some(moving), eye, false));
        let frozen = target_eye(eye, velocity, 0.08, true);
        assert!(!same_request(Some(moving), frozen, true));
        assert!(same_request(Some(frozen), eye, true));
        assert!(!same_request(None, eye, true));
        let a = street(moving);
        let b = street(frozen);
        let cold = street(target_eye(eye, [0.; 3], 0.05, false));
        assert_ne!(a.seen, b.seen);
        assert_eq!(b.seen, cold.seen);
        assert_eq!(b.blocks, cold.blocks);
        assert!(!same_request(
            Some(eye),
            [eye[0] + 0.11, eye[1], eye[2]],
            false
        ));
    }
    #[test]
    fn source_edge_rays_whole_window_match() {
        // Node executing src/occlusionSweep.ts on these strips, openings and
        // low walls. Include negative and exact-boundary eye coordinates.
        for (eye, finite, hash) in [
            ([1., 1., 1.8], 137479, 1833621643u32),
            ([-502.375, 732.125, 3.], 137484, 2089258391),
            ([0., 0., 1.75], 137479, 2566396360),
        ] {
            let w = street(eye);
            assert!(w.within(eye));
            let mut h = 0u32;
            for &v in &w.seen {
                let value = if v.is_finite() {
                    (v * 1024.).floor() as i32
                } else {
                    -1
                };
                h = h.wrapping_mul(31).wrapping_add(value as u32);
            }
            assert_eq!(w.seen.iter().filter(|v| v.is_finite()).count(), finite);
            assert_eq!(h, hash);
        }
    }
    #[test]
    fn whole_bound_must_fit_and_a_stale_eye_reopens_everything() {
        let w = street([1., 1., 1.8]);
        assert!(w.hidden([[86., 0., -4.], [90., 5., 4.]]));
        assert!(!w.hidden([[86., 0., -4.], [90., 100., 4.]]));
        assert!(!w.hidden([[0., 0., -4.], [90., 5., 4.]]));
        assert!(!w.hidden([[86., 0., -4.], [410., 5., 4.]]));
        assert!(!w.hidden([[86., 0., -4.], [90., f32::NAN, 4.]]));
        assert!(w.within([1.5, 1., 2.3]));
        assert!(!w.within([1.4, 1.4, 1.8]));
        assert!(!w.within([1., 1., 2.31]));
        let mut inside = Window::new();
        inside.reset([1., 1., 1.8]);
        inside.grid[HALF * N + HALF] = 3.;
        inside.sweep(&distances());
        assert!(!inside.within(inside.eye));
    }
}

impl crate::Renderer {
    /// Snapshot of the worker used by the real main pass. Only report
    /// convergence once every current nearby raster and reply is installed.
    pub fn street_sweep_status(&self, camera: sop_core::Camera) -> Option<([f64; 3], usize, bool)> {
        let state = self.street_visibility.as_ref()?;
        let w = state.usable(&self.pages, camera.eye)?;
        let eye = [camera.eye[0], -camera.eye[2], camera.eye[1]];
        let settled = state.raster.is_none()
            && state.spare.is_some()
            && state.asked == Some(eye)
            && w.eye == eye
            && state.grids.iter().all(|g| current(&self.pages, &g.key))
            && self.pages.iter().all(|(ticket, page)| {
                if !page.renderable() || state.grids.iter().any(|g| g.key.0 == *ticket) {
                    return true;
                }
                let Some(world) = page.landmark_world.as_ref().and_then(Weak::upgrade) else {
                    return true;
                };
                let [tile] = world.tiles.as_slice() else {
                    return true;
                };
                let [x, y, r, b] = tile.metadata.r#box;
                !is_tile([x, y, r, b]) || !nearby(eye, [x, y])
            });
        Some((w.eye, w.sources.len(), settled))
    }
    pub fn prepare_street_visibility<T>(
        &mut self,
        camera: sop_core::Camera,
        cache: &sop_world::streaming::Cache<T>,
        paused: bool,
    ) {
        if !camera.eye.iter().all(|v| v.is_finite()) {
            return;
        }
        if self
            .street_visibility
            .as_ref()
            .is_some_and(|s| !cache.owns_temporary_cpu(&s._loan))
        {
            self.street_visibility = None;
        }
        if self.street_visibility.is_none() {
            self.street_visibility = cache
                .reserve_temporary_cpu(RESERVE)
                .filter(|v| v.bytes() >= RESERVE)
                .and_then(State::new)
                .map(Box::new);
        }
        if let Some(state) = self.street_visibility.as_mut() {
            state.update(
                [camera.eye[0], -camera.eye[2], camera.eye[1]],
                &self.pages,
                paused,
            );
        }
    }
}
