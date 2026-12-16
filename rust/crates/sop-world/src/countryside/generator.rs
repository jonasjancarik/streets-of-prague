//! One bounded Source generation job. These caches die with the job; no city-wide
//! grid, actor, graph or world owner is created here.
use super::{
    archive,
    geometry::*,
    graph::{self, Chunk, Edge},
    joins::{self, Stub},
    raw::Raw,
    vector::Point,
};
use crate::geo::LocalProjection;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{collections::VecDeque, sync::Arc};
#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    pub bbox: [f64; 4],
    pub tile: f64,
    pub origin: Point,
    pub cols: u32,
    pub rows: u32,
    pub size: Point,
    pub grid: [f64; 2],
    pub lift: f64,
}
pub trait Inputs: archive::Source {
    fn height(
        &self,
        i: i32,
        j: i32,
        available: usize,
    ) -> impl std::future::Future<Output = Result<Option<Vec<u16>>>>;
    fn built(
        &self,
        i: i32,
        j: i32,
        available: usize,
    ) -> impl std::future::Future<Output = Result<Option<Value>>>;
    fn leaving(&self, available: usize)
    -> impl std::future::Future<Output = Result<Option<Value>>>;
    fn elevation(
        &self,
        z: u8,
        x: u32,
        y: u32,
        available: usize,
    ) -> impl std::future::Future<Output = Result<Option<Vec<f32>>>>;
}
struct Kept<T> {
    rows: VecDeque<((u32, u32), T)>,
}
impl<T: Clone> Kept<T> {
    fn new() -> Self {
        Self {
            rows: VecDeque::with_capacity(48),
        }
    }
    fn get(&mut self, key: (u32, u32)) -> Option<T> {
        let at = self.rows.iter().position(|(k, _)| *k == key)?;
        let row = self.rows.remove(at).unwrap();
        let value = row.1.clone();
        self.rows.push_back(row);
        Some(value)
    }
    fn put(&mut self, key: (u32, u32), value: T) {
        if self.rows.len() == 48 {
            self.rows.pop_front();
        }
        self.rows.push_back((key, value));
    }
}
pub(super) type Dem = ((u32, u32), Option<Arc<Vec<f32>>>);
pub(super) struct HeldBytes {
    bytes: usize,
    owner: Arc<std::sync::atomic::AtomicUsize>,
}
impl Drop for HeldBytes {
    fn drop(&mut self) {
        self.owner
            .fetch_sub(self.bytes, std::sync::atomic::Ordering::AcqRel);
    }
}
pub struct Generator<S> {
    pub setup: Setup,
    pub projection: LocalProjection,
    pub rect: Bounds,
    pub domain: Bounds,
    pub archive: archive::Reader<Arc<S>>,
    pub(super) source: Arc<S>,
    raws: Kept<Option<Arc<Raw>>>,
    loose: Kept<Option<Arc<Chunk>>>,
    joined: Kept<Option<Arc<Chunk>>>,
    listed: Option<Vec<Stub>>,
    has_leaving: bool,
    rims: Vec<((i32, i32), Vec<Stub>)>,
    pub(super) dems: Vec<Dem>,
    held: Arc<std::sync::atomic::AtomicUsize>,
    pub(super) limit: usize,
}
impl<S: Inputs> Generator<S> {
    pub async fn source_built(&self, i: i32, j: i32) -> Result<Value> {
        self.source
            .built(i, j, self.limit.saturating_sub(self.retained_bytes()))
            .await?
            .context("Source partial built tile absent")
    }

    pub async fn open(source: Arc<S>, setup: Setup, has_leaving: bool) -> Result<Self> {
        Self::open_limited(source, setup, has_leaving, super::memory::WORKING_BYTES).await
    }
    pub async fn open_limited(
        source: Arc<S>,
        setup: Setup,
        has_leaving: bool,
        limit: usize,
    ) -> Result<Self> {
        ensure!(
            (4 * 1024 * 1024..=super::memory::MAX_WORKING_BYTES).contains(&limit),
            "country actual borrowed generation allowance"
        );
        ensure!(
            setup.tile.is_finite()
                && setup.tile > 0.
                && setup
                    .origin
                    .into_iter()
                    .chain(setup.size)
                    .all(f64::is_finite)
                && setup.size.into_iter().all(|n| n >= 0.)
                && setup.grid[0] >= 2.
                && setup.grid[0] <= 1024.
                && setup.grid[1] > 0.,
            "country Source setup"
        );
        let projection = LocalProjection::new(setup.bbox)?;
        let archive = archive::Reader::open_limited(source.clone(), limit).await?;
        let domain = source_domain(&setup, &archive.header, &projection)?;
        let rect = [
            -setup.origin[0],
            -setup.origin[1],
            r2(setup.size[0] - setup.origin[0]),
            r2(setup.size[1] - setup.origin[1]),
        ];
        Ok(Self {
            setup,
            projection,
            rect,
            domain,
            archive,
            source,
            raws: Kept::new(),
            loose: Kept::new(),
            joined: Kept::new(),
            listed: None,
            has_leaving,
            rims: Vec::new(),
            dems: Vec::new(),
            held: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            limit,
        })
    }
    pub fn covers(&self, i: i32, j: i32) -> bool {
        let s = &self.setup;
        if i >= 0 && j >= 0 && i64::from(i) < i64::from(s.cols) && i64::from(j) < i64::from(s.rows)
        {
            return false;
        }
        f64::from(i) * s.tile - s.origin[0] >= self.domain[0]
            && f64::from(j) * s.tile - s.origin[1] >= self.domain[1]
            && (f64::from(i) + 1.) * s.tile - s.origin[0] <= self.domain[2]
            && (f64::from(j) + 1.) * s.tile - s.origin[1] <= self.domain[3]
    }
    pub fn partial(&self, i: i32, j: i32) -> bool {
        let s = &self.setup;
        i >= 0
            && j >= 0
            && i64::from(i) < i64::from(s.cols)
            && i64::from(j) < i64::from(s.rows)
            && ((i64::from(i) == i64::from(s.cols) - 1
                && s.size[0] < f64::from(s.cols) * s.tile - 0.5)
                || (i64::from(j) == i64::from(s.rows) - 1
                    && s.size[1] < f64::from(s.rows) * s.tile - 0.5))
    }
    pub fn vector_at(&self, p: Point) -> Result<Point> {
        let q = self.projection.to_lon_lat(p[0], p[1])?;
        let n = 2f64.powi(i32::from(self.archive.header.zoom[1]));
        Ok([
            (q[0] + 180.) / 360. * n,
            (1. - q[1].to_radians().tan().asinh() / std::f64::consts::PI) / 2. * n,
        ])
    }
    /// Optional memoization: release only Arcs wholly owned by these tables.
    /// A chunk borrowed by the current make/join caller stays invoiced here.
    fn release_private_memos(&mut self) {
        let mut private = [0usize; 96];
        let mut len = 0;
        for c in self
            .loose
            .rows
            .iter()
            .chain(&self.joined.rows)
            .filter_map(|(_, c)| c.as_ref())
        {
            let pointer = Arc::as_ptr(c) as usize;
            let owned = self
                .loose
                .rows
                .iter()
                .chain(&self.joined.rows)
                .filter_map(|(_, v)| v.as_ref())
                .filter(|v| Arc::ptr_eq(v, c))
                .count();
            if Arc::strong_count(c) == owned && !private[..len].contains(&pointer) {
                private[len] = pointer;
                len += 1;
            }
        }
        self.loose.rows.retain(|(_, c)| {
            c.as_ref()
                .is_none_or(|c| !private[..len].contains(&(Arc::as_ptr(c) as usize)))
        });
        self.joined.rows.retain(|(_, c)| {
            c.as_ref()
                .is_none_or(|c| !private[..len].contains(&(Arc::as_ptr(c) as usize)))
        });
        self.raws
            .rows
            .retain(|(_, r)| r.as_ref().is_some_and(|r| Arc::strong_count(r) > 1));
        self.dems
            .retain(|(_, d)| d.as_ref().is_some_and(|d| Arc::strong_count(d) > 1));
    }
    pub async fn raw(&mut self, x: u32, y: u32) -> Result<Option<Arc<Raw>>> {
        if let Some(hit) = self.raws.get((x, y)) {
            return Ok(hit);
        }
        self.release_private_memos();
        let non_archive = self
            .retained_bytes()
            .saturating_sub(self.archive.retained_bytes());
        let available = self.limit.saturating_sub(non_archive);
        let bytes = self
            .archive
            .vector_limited(self.archive.header.zoom[1], x, y, available)
            .await?;
        let value = bytes
            .map(|bytes| {
                Raw::decode_limited(
                    &bytes,
                    x,
                    y,
                    self.archive.header.zoom[1],
                    &self.projection,
                    self.limit
                        .saturating_sub(self.retained_bytes() + bytes.capacity()),
                )
                .map(Arc::new)
            })
            .transpose()?;
        self.raws.put((x, y), value.clone());
        Ok(value)
    }
    pub async fn unjoined(&mut self, x: u32, y: u32) -> Result<Option<Arc<Chunk>>> {
        if let Some(hit) = self.loose.get((x, y)) {
            return Ok(hit);
        }
        let value = if let Some(raw) = self.raw(x, y).await? {
            let west = if x > 0 {
                self.raw(x - 1, y).await?
            } else {
                None
            };
            let north = if y > 0 {
                self.raw(x, y - 1).await?
            } else {
                None
            };
            let available = self.limit.saturating_sub(self.retained_bytes());
            Some(Arc::new(graph::make_limited(
                raw,
                west.as_deref(),
                north.as_deref(),
                self.rect,
                available,
            )?))
        } else {
            None
        };
        self.loose.put((x, y), value.clone());
        Ok(value)
    }
    pub async fn stubs_near(&mut self, bounds: Bounds, pad: f64) -> Result<Vec<Stub>> {
        if self.has_leaving {
            if self.listed.is_none() {
                let value = self
                    .source
                    .leaving(self.limit.saturating_sub(self.retained_bytes()))
                    .await?
                    .context("Source leaving index promised but absent")?;
                self.check_extra(super::memory::value(&value).saturating_mul(8))?;
                self.listed = Some(joins::stubs_of(&value, self.rect)?);
            }
            let clone_bytes = self
                .listed
                .as_ref()
                .unwrap()
                .iter()
                .filter(|s| meet(s.bounds, bounds, pad))
                .map(|s| std::mem::size_of::<Stub>() + super::memory::stub_heap(s))
                .sum::<usize>();
            self.check_extra(clone_bytes.saturating_mul(2))?;
            return Ok(self
                .listed
                .as_ref()
                .unwrap()
                .iter()
                .filter(|s| meet(s.bounds, bounds, pad))
                .cloned()
                .collect());
        }
        if !meet(bounds, self.rect, 7000.) {
            return Ok(Vec::new());
        }
        let s = &self.setup;
        let span = |a: usize, n: u32| {
            (
                ((bounds[a] - 7000. + s.origin[a]) / s.tile).floor().max(0.) as i64,
                ((bounds[a + 2] + 7000. + s.origin[a]) / s.tile)
                    .floor()
                    .min(f64::from(n) - 1.) as i64,
            )
        };
        let (x0, x1) = span(0, s.cols);
        let (y0, y1) = span(1, s.rows);
        let mut out = Vec::new();
        for i in x0..=x1 {
            for j in y0..=y1 {
                if i != 0
                    && j != 0
                    && i != i64::from(self.setup.cols) - 1
                    && j != i64::from(self.setup.rows) - 1
                {
                    continue;
                }
                let key = (i as i32, j as i32);
                let _earlier = self.hold(
                    out.capacity() * std::mem::size_of::<Stub>()
                        + out.iter().map(super::memory::stub_heap).sum::<usize>(),
                )?;
                let at = if let Some(at) = self.rims.iter().position(|(k, _)| *k == key) {
                    at
                } else {
                    ensure!(self.rims.len() < 16384, "country actual rim bound");
                    let value = self
                        .source
                        .built(
                            key.0,
                            key.1,
                            self.limit.saturating_sub(self.retained_bytes()),
                        )
                        .await?;
                    if let Some(value) = &value {
                        self.check_extra(super::memory::value(value).saturating_mul(8))?;
                    }
                    let stubs = value
                        .map(|v| joins::stubs_of(&v, self.rect))
                        .transpose()?
                        .unwrap_or_default();
                    self.rims.push((key, stubs));
                    self.rims.len() - 1
                };
                for s in &self.rims[at].1 {
                    if meet(s.bounds, bounds, pad)
                        && !out
                            .iter()
                            .any(|o: &Stub| o.drive == s.drive && o.id == s.id)
                    {
                        out.push(s.clone());
                    }
                }
            }
        }
        out.sort_by(|a, b| (!a.drive).cmp(&(!b.drive)).then(a.id.cmp(&b.id)));
        Ok(out)
    }
    pub async fn graph(&mut self, x: u32, y: u32) -> Result<Option<Arc<Chunk>>> {
        if let Some(hit) = self.joined.get((x, y)) {
            return Ok(hit);
        }
        let value = if let Some(chunk) = self.unjoined(x, y).await? {
            let stubs = self.stubs_near(chunk.raw.bounds, 40.).await?;
            let _stubs = self.hold(
                stubs.capacity() * std::mem::size_of::<Stub>()
                    + stubs.iter().map(super::memory::stub_heap).sum::<usize>(),
            )?;

            if stubs.is_empty() {
                Some(chunk)
            } else {
                let b = chunk.raw.bounds;
                let near = stubs.iter().any(|s| {
                    s.ends.iter().any(|(_, p)| {
                        meet([p[0], p[1], p[0], p[1]], b, 40.)
                            && !(p[0] > b[0] + 40.
                                && p[0] < b[2] - 40.
                                && p[1] > b[1] + 40.
                                && p[1] < b[3] - 40.)
                    })
                });
                let mut others: Vec<Edge> = Vec::new();
                if near {
                    for dx in -1i64..=1 {
                        for dy in -1i64..=1 {
                            if dx == 0 && dy == 0 {
                                continue;
                            }
                            let (nx, ny) = (i64::from(x) + dx, i64::from(y) + dy);
                            if nx < 0 || ny < 0 {
                                continue;
                            }
                            let _earlier = self.hold(
                                others.capacity() * std::mem::size_of::<Edge>()
                                    + others.iter().map(super::memory::edge_heap).sum::<usize>(),
                            )?;
                            if let Some(other) = self.unjoined(nx as u32, ny as u32).await? {
                                let append = other
                                    .edges
                                    .iter()
                                    .filter(|e| meet(e.bounds, b, 40.))
                                    .map(|e| {
                                        std::mem::size_of::<Edge>() + super::memory::edge_heap(e)
                                    })
                                    .sum::<usize>();
                                let held = others
                                    .iter()
                                    .map(|e| {
                                        std::mem::size_of::<Edge>() + super::memory::edge_heap(e)
                                    })
                                    .sum::<usize>()
                                    + stubs
                                        .iter()
                                        .map(|s| {
                                            std::mem::size_of::<Stub>()
                                                + super::memory::stub_heap(s)
                                        })
                                        .sum::<usize>();
                                self.check_extra(held.saturating_add(append.saturating_mul(2)))?;
                                others.extend(
                                    other
                                        .edges
                                        .iter()
                                        .filter(|e| meet(e.bounds, b, 40.))
                                        .cloned(),
                                );
                            }
                        }
                    }
                }
                let borrowed = stubs
                    .iter()
                    .map(|s| std::mem::size_of::<Stub>() + super::memory::stub_heap(s))
                    .sum::<usize>()
                    + others
                        .iter()
                        .map(|e| std::mem::size_of::<Edge>() + super::memory::edge_heap(e))
                        .sum::<usize>();
                self.check_extra(
                    borrowed
                        .checked_add(joins::preparation_bytes(&chunk.edges, &stubs, &others)?)
                        .context("country join gross phase")?,
                )?;
                Some(Arc::new(Chunk {
                    raw: chunk.raw.clone(),
                    edges: joins::join_limited(
                        chunk.edges.clone(),
                        &stubs,
                        b,
                        &others,
                        self.limit.saturating_sub(
                            self.retained_bytes()
                                + stubs
                                    .iter()
                                    .map(|s| {
                                        std::mem::size_of::<Stub>() + super::memory::stub_heap(s)
                                    })
                                    .sum::<usize>()
                                + others
                                    .iter()
                                    .map(|e| {
                                        std::mem::size_of::<Edge>() + super::memory::edge_heap(e)
                                    })
                                    .sum::<usize>(),
                        ),
                    )?,
                }))
            }
        } else {
            None
        };
        self.joined.put((x, y), value.clone());
        Ok(value)
    }
    pub async fn chunks_over(&mut self, b: Bounds) -> Result<Vec<Arc<Chunk>>> {
        let corners =
            [[b[0], b[1]], [b[2], b[1]], [b[0], b[3]], [b[2], b[3]]].map(|p| self.vector_at(p));
        let corners = corners.into_iter().collect::<Result<Vec<_>>>()?;
        let x0 = corners
            .iter()
            .map(|p| p[0])
            .fold(f64::INFINITY, f64::min)
            .floor();
        let x1 = corners
            .iter()
            .map(|p| p[0])
            .fold(f64::NEG_INFINITY, f64::max)
            .floor();
        let y0 = corners
            .iter()
            .map(|p| p[1])
            .fold(f64::INFINITY, f64::min)
            .floor();
        let y1 = corners
            .iter()
            .map(|p| p[1])
            .fold(f64::NEG_INFINITY, f64::max)
            .floor();
        ensure!(
            x0 >= 0. && y0 >= 0. && (x1 - x0 + 1.) * (y1 - y0 + 1.) <= 64.,
            "country vector request span"
        );
        let mut out = Vec::new();
        for x in x0 as u32..=x1 as u32 {
            for y in y0 as u32..=y1 as u32 {
                if let Some(c) = self.graph(x, y).await? {
                    out.push(c);
                }
            }
        }
        Ok(out)
    }
}

pub fn source_domain(
    setup: &Setup,
    header: &archive::Header,
    projection: &LocalProjection,
) -> Result<Bounds> {
    let lon = (setup.bbox[0] + setup.bbox[2]) / 2.;
    let lat = (setup.bbox[1] + setup.bbox[3]) / 2.;
    let b = header.bbox;
    let w = b[0].max(lon - 3.);
    let e = b[2].min(lon + 3.);
    let s = b[1].max(lat - 2.);
    let n = b[3].min(lat + 2.);
    ensure!(
        w < e && s < n,
        "actual archive does not cover Source projection"
    );
    let sw = projection.to_local(w, s)?;
    let se = projection.to_local(e, s)?;
    let nw = projection.to_local(w, n)?;
    let ne = projection.to_local(e, n)?;
    let c = [
        setup.size[0] / 2. - setup.origin[0],
        setup.size[1] / 2. - setup.origin[1],
    ];
    let domain = [
        sw[0].max(nw[0]).max(c[0] - 150000.),
        sw[1].max(se[1]).max(c[1] - 150000.),
        se[0].min(ne[0]).min(c[0] + 150000.),
        nw[1].min(ne[1]).min(c[1] + 150000.),
    ];

    Ok(domain)
}

impl<S: Inputs> Generator<S> {
    pub fn retained_bytes(&self) -> usize {
        use super::memory;
        use std::mem::size_of;
        let mut raw_seen = [0usize; 144];
        let mut raw_len = 0;
        let mut chunk_seen = [0usize; 96];
        let mut chunk_len = 0;
        let mut bytes = size_of::<Self>()
            + 32
            + self.held.load(std::sync::atomic::Ordering::Acquire)
            + self.archive.retained_bytes()
            - size_of::<archive::Reader<Arc<S>>>();
        bytes += self.raws.rows.capacity() * size_of::<((u32, u32), Option<Arc<Raw>>)>()
            + (self.loose.rows.capacity() + self.joined.rows.capacity())
                * size_of::<((u32, u32), Option<Arc<Chunk>>)>()
            + self.rims.capacity() * size_of::<((i32, i32), Vec<Stub>)>()
            + self.dems.capacity() * size_of::<Dem>();
        for r in self.raws.rows.iter().filter_map(|(_, r)| r.as_ref()) {
            if !raw_seen[..raw_len].contains(&(Arc::as_ptr(r) as usize)) {
                raw_seen[raw_len] = Arc::as_ptr(r) as usize;
                raw_len += 1;
                bytes += memory::raw(r) + 2 * size_of::<usize>();
            }
        }
        for c in self
            .loose
            .rows
            .iter()
            .chain(&self.joined.rows)
            .filter_map(|(_, c)| c.as_ref())
        {
            if !chunk_seen[..chunk_len].contains(&(Arc::as_ptr(c) as usize)) {
                chunk_seen[chunk_len] = Arc::as_ptr(c) as usize;
                chunk_len += 1;
                bytes += size_of::<Chunk>()
                    + 2 * size_of::<usize>()
                    + c.edges.capacity() * size_of::<Edge>()
                    + c.edges.iter().map(memory::edge_heap).sum::<usize>();
            }
            if !raw_seen[..raw_len].contains(&(Arc::as_ptr(&c.raw) as usize)) {
                raw_seen[raw_len] = Arc::as_ptr(&c.raw) as usize;
                raw_len += 1;
                bytes += memory::raw(&c.raw) + 2 * size_of::<usize>();
            }
        }
        for stubs in self.listed.iter().chain(self.rims.iter().map(|(_, s)| s)) {
            bytes += stubs.capacity() * size_of::<Stub>()
                + stubs.iter().map(memory::stub_heap).sum::<usize>();
        }
        for (_, dem) in &self.dems {
            if let Some(dem) = dem {
                bytes += size_of::<Vec<f32>>() + 2 * size_of::<usize>() + dem.capacity() * 4;
            }
        }
        bytes
    }
    pub(super) fn hold(&self, bytes: usize) -> Result<HeldBytes> {
        self.check_extra(bytes)?;
        self.held
            .fetch_add(bytes, std::sync::atomic::Ordering::AcqRel);
        Ok(HeldBytes {
            bytes,
            owner: self.held.clone(),
        })
    }
    pub fn check_extra(&self, bytes: usize) -> Result<()> {
        ensure!(
            self.retained_bytes()
                .checked_add(bytes)
                .is_some_and(|n| n <= self.limit),
            "country actual generation phase exceeds paid32MiB"
        );
        Ok(())
    }
}
