//! One Source StreetIronwork picture. No actor, collider or World pin.
use crate::{App, assets::Assets, streaming::Streaming};
use anyhow::{Context, Result, ensure};
use sop_render::street_ironwork as render;
use sop_world::street_ironwork as source;
use sop_world::{
    bounded::World,
    streaming::{Cache, TemporaryCpu, TemporaryGpu, Ticket, TileId},
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
pub struct PaidImages {
    pub images: Arc<render::assets::Prepared>,
    _cpu: TemporaryCpu,
}
pub type Images = Arc<PaidImages>;
#[derive(Clone, Copy)]
struct Candidate {
    point: [f64; 2],
    distance: f64,
    kind: u8,
    slot: u8,
    order: u32,
}
struct Angles {
    ticket: Ticket,
    world: Weak<World>,
    segments: Vec<[f64; 4]>,
    _cpu: TemporaryCpu,
}
/// One accepted presentation context, captured together before the update.
struct Frame {
    eye: [f64; 3],
    radius: f64,
    epoch: u32,
    held: bool,
    wet: f64,
}
pub struct State {
    angles: [Option<Angles>; 9],
    models: render::Models,
    next: render::Models,
    counts: [u32; 4],
    shown: [u32; source::LIMIT],
    shown_len: usize,
    eye: [f64; 2],
    radius: f64,
    map: Weak<sop_world::MapIndex>,
    epoch: u32,
    tickets: [Option<Ticket>; 9],
    pending: Option<&'static str>,
    pub error: Option<String>,
    candidates: usize,
    updates: u64,
    _cpu: TemporaryCpu,
}
impl State {
    pub fn new<T>(cache: &Cache<T>) -> Result<Self> {
        let cpu = cache
            .reserve_temporary_cpu(size_of::<Self>() + 65536)
            .context("ironwork exact coordinator/renderer CPU credit")?;
        Ok(Self {
            _cpu: cpu,
            angles: std::array::from_fn(|_| None),
            models: [[[[0.; 4]; 4]; source::LIMIT]; 4],
            next: [[[[0.; 4]; 4]; source::LIMIT]; 4],
            counts: [0; 4],
            shown: [0; source::LIMIT],
            shown_len: 0,
            eye: [f64::INFINITY; 2],
            radius: 0.,
            map: Weak::new(),
            epoch: 0,
            tickets: [None; 9],
            pending: None,
            error: None,
            candidates: 0,
            updates: 0,
        })
    }
    pub fn status(&self, r: Option<&sop_render::Renderer>) -> serde_json::Value {
        serde_json::json!({"ready":r.is_some_and(|r|r.street_ironwork_ready()),"render":r.and_then(|r|r.street_ironwork_status()),"placements":self.models.iter().zip(self.counts).enumerate().flat_map(|(kind,(models,n))|models[..n as usize].iter().map(move|m|serde_json::json!({"kind":kind,"point":[m[3][0],-m[3][2]],"height":m[3][1]}))).collect::<Vec<_>>(),"epoch":self.epoch,"eye":self.eye.map(|n|n.is_finite().then_some(n)),"radius":self.radius,"candidates":self.candidates,"updates":self.updates,"wait":self.pending,"error":self.error,"cpu_bytes":self._cpu.bytes()+self.angles.iter().flatten().map(|a|a._cpu.bytes()).sum::<usize>(),"source_tickets":self.tickets,"receiver_only":true,"mirrored":false})
    }
    fn advance(
        &mut self,
        stream: &Streaming,
        r: &sop_render::Renderer,
        frame: Frame,
    ) -> Result<()> {
        let Frame {
            eye,
            radius,
            epoch,
            held,
            wet,
        } = frame;
        ensure!(
            eye.into_iter().chain([radius, wet]).all(f64::is_finite) && radius >= 0.,
            "ironwork actual view/weather"
        );
        self.pending = None;
        let map = Arc::downgrade(stream.index());
        if !self.map.ptr_eq(&map) || self.epoch != epoch {
            self.models = [[[[0.; 4]; 4]; source::LIMIT]; 4];
            self.counts = [0; 4];
            self.shown_len = 0;
            self.tickets = [None; 9];
            self.angles = std::array::from_fn(|_| None);
            self.eye = [f64::INFINITY; 2];
            self.map = map;
            self.epoch = epoch;
            r.clear_street_ironwork();
        }
        if held {
            return r.stage_street_ironwork(&self.models, self.counts, wet);
        }
        if radius == 0. {
            self.radius = 0.;
            self.eye = [f64::INFINITY; 2];
            return r.stage_street_ironwork(&self.models, [0; 4], wet);
        }
        let p = [eye[0], -eye[2]];
        let Some(here) = stream.coverage.at(p) else {
            self.pending = Some("ironwork actual camera map coverage");
            return r.stage_street_ironwork(&self.models, self.counts, wet);
        };
        let keep = radius * source::KEEP;
        let mut tickets = [None; 9];
        let mut slots = [None; 9];
        let mut slot = 0;
        for i in here.0 - 1..=here.0 + 1 {
            for j in here.1 - 1..=here.1 + 1 {
                let id = TileId(i, j);
                if let Some(row) = stream.cache.resident(id)
                    && self.tickets[slot] == Some(row.ticket)
                    && row.gpu_requested()
                    && !r.source_tile_drawn(row.ticket)
                {
                    self.pending = Some("ironwork accepted page GPU republication pending");
                    return r.stage_street_ironwork(&self.models, self.counts, wet);
                }
                if let Some(row) = stream.cache.resident(id)
                    && r.source_tile_drawn(row.ticket)
                    && let Some(tile) = row.payload.as_ref()
                {
                    ensure!(
                        Arc::ptr_eq(&tile.world.index, stream.index()),
                        "ironwork actual map identity"
                    );
                    let bounds = tile
                        .world
                        .tiles
                        .iter()
                        .find(|t| t.metadata.i == i && t.metadata.j == j)
                        .map(|t| t.metadata.r#box);
                    if let Some(b) = bounds
                        && p[0] >= b[0] - keep
                        && p[0] <= b[2] + keep
                        && p[1] >= b[1] - keep
                        && p[1] <= b[3] + keep
                    {
                        tickets[slot] = Some(row.ticket);
                        slots[slot] = Some(&tile.world);
                    }
                }
                slot += 1;
            }
        }
        if tickets == self.tickets
            && self.radius == radius
            && (p[0] - self.eye[0]).hypot(p[1] - self.eye[1]) < 1.5
        {
            return r.stage_street_ironwork(&self.models, self.counts, wet);
        }
        let eligible = |m: &[f64; 3]| {
            let d = (m[0] - p[0]).powi(2) + (m[1] - p[1]).powi(2);
            matches!(m[2], 0. | 1. | 4.)
                && (d < radius * radius
                    || (d < keep * keep
                        && self.shown[..self.shown_len].contains(&source::spot(m[0], m[1]))))
        };
        let count = slots
            .iter()
            .enumerate()
            .filter_map(|(k, w)| w.map(|w| (k, w)))
            .flat_map(|(k, w)| {
                w.tiles.iter().filter(move |t| {
                    tickets[k].is_some_and(|p| p.tile == TileId(t.metadata.i, t.metadata.j))
                })
            })
            .map(|t| t.metadata.utility.iter().filter(|m| eligible(m)).count())
            .sum::<usize>();
        ensure!(
            count <= 9 * 16384,
            "complete Source ironwork input exceeds original utility source bound"
        );
        let bytes = count
            .checked_mul(size_of::<Candidate>())
            .and_then(|b| b.checked_add(size_of::<Vec<Candidate>>() + size_of::<TemporaryCpu>()))
            .context("ironwork candidate bytes")?;
        let Some(_credit) = stream.cache.reserve_temporary_cpu(bytes) else {
            self.pending = Some("ironwork candidate CPU credit");
            return r.stage_street_ironwork(&self.models, self.counts, wet);
        };
        let mut candidates = Vec::new();
        candidates.try_reserve_exact(count)?;
        ensure!(
            candidates.capacity() == count,
            "ironwork candidate exact capacity"
        );
        let mut order = 0u32;
        for (k, world) in slots.iter().enumerate() {
            if let Some(world) = world {
                for tile in world.tiles.iter().filter(|t| {
                    tickets[k].is_some_and(|p| p.tile == TileId(t.metadata.i, t.metadata.j))
                }) {
                    for m in &tile.metadata.utility {
                        if eligible(m) {
                            candidates.push(Candidate {
                                point: [m[0], m[1]],
                                distance: (m[0] - p[0]).powi(2) + (m[1] - p[1]).powi(2),
                                kind: m[2] as u8,
                                slot: k as u8,
                                order,
                            });
                        }
                        order = order
                            .checked_add(1)
                            .context("ironwork Source input order")?;
                    }
                }
            }
        }
        candidates.sort_unstable_by(|a, b| {
            a.distance
                .total_cmp(&b.distance)
                .then(a.order.cmp(&b.order))
        });
        self.candidates = count;
        let mut counts = [0u32; 4];
        let mut shown = [0; source::LIMIT];
        let mut shown_len = 0;
        self.next = [[[[0.; 4]; 4]; source::LIMIT]; 4];
        for m in candidates.iter().take(source::LIMIT) {
            let hash = source::spot(m.point[0], m.point[1]);
            shown[shown_len] = hash;
            shown_len += 1;
            let kind = match m.kind {
                1 => 2,
                4 => 3,
                _ => (hash & 1) as usize,
            };
            let angle = if m.kind == 0 {
                f64::from(hash) / 4294967296. * 2. * std::f64::consts::PI
            } else {
                let k = usize::from(m.slot);
                let world = slots[k].context("selected ironwork actual World")?;
                let ticket = tickets[k].context("selected ironwork actual ticket")?;
                if !self.angles[k]
                    .as_ref()
                    .is_some_and(|a| a.ticket == ticket && a.world.ptr_eq(&Arc::downgrade(world)))
                {
                    let Some(a) = angles(stream, world, ticket)? else {
                        self.pending = Some("ironwork Source angle CPU credit");
                        return r.stage_street_ironwork(&self.models, self.counts, wet);
                    };
                    self.angles[k] = Some(a);
                }
                source::street_angle(
                    &self.angles[k].as_ref().unwrap().segments,
                    m.point[0],
                    m.point[1],
                )
            };
            let [x, y] = m.point;
            let Some(h) = floor(stream, x, y) else {
                self.pending = Some("ironwork genuine post-kerb floor pending");
                return r.stage_street_ironwork(&self.models, self.counts, wet);
            };
            if (eye[1] - h).abs() > 8. {
                continue;
            }
            let mut height = [h; 5];
            for (k, [x, y]) in [[x + 0.25, y], [x - 0.25, y], [x, y + 0.25], [x, y - 0.25]]
                .into_iter()
                .enumerate()
            {
                let Some(h) = floor(stream, x, y) else {
                    self.pending = Some("ironwork genuine post-kerb slope floor pending");
                    return r.stage_street_ironwork(&self.models, self.counts, wet);
                };
                height[k + 1] = h;
            }
            if let Some(model) = source::placement(m.point, eye[1], height, angle)? {
                self.next[kind][counts[kind] as usize] = model;
                counts[kind] += 1;
            }
        }
        std::mem::swap(&mut self.models, &mut self.next);
        self.counts = counts;
        self.shown = shown;
        self.shown_len = shown_len;
        self.eye = p;
        self.radius = radius;
        self.tickets = tickets;
        self.updates = self.updates.saturating_add(1);
        r.stage_street_ironwork(&self.models, counts, wet)
    }
}
fn floor(s: &Streaming, x: f64, y: f64) -> Option<f64> {
    let id = s.coverage.at([x, y])?;
    let tile = s.cache.resident(id)?.payload.as_ref()?;
    if !Arc::ptr_eq(&tile.world.index, s.index()) {
        return None;
    }
    tile.world.street_casting_height(x, y)
}
fn angles(s: &Streaming, w: &Arc<World>, ticket: Ticket) -> Result<Option<Angles>> {
    let tile = w
        .tiles
        .iter()
        .find(|t| t.metadata.i == ticket.tile.0 && t.metadata.j == ticket.tile.1)
        .context("ironwork selected tile metadata")?;
    let points = tile
        .metadata
        .drive
        .iter()
        .filter(|e| !e.bridge && !e.tunnel)
        .try_fold(0usize, |n, e| {
            n.checked_add(e.pts.len() + e.levels.as_ref().map_or(0, |l| l.len() * 4) + 8)
                .context("ironwork Source street count")
        })?;
    ensure!(points <= 262144, "ironwork original utility street bound");
    let bytes = points
        .checked_mul(256)
        .and_then(|b| b.checked_add(65536 + size_of::<Angles>()))
        .context("ironwork Source street scratch")?;
    let Some(mut credit) = s.cache.reserve_temporary_cpu(bytes) else {
        return Ok(None);
    };
    let mut segments = Vec::new();
    segments.try_reserve_exact(points)?;
    for e in tile
        .metadata
        .drive
        .iter()
        .filter(|e| !e.bridge && !e.tunnel)
    {
        for span in sop_world::roads::by_level(e) {
            for line in sop_world::roads::clip_line(&span.pts, tile.metadata.r#box) {
                for p in line.windows(2) {
                    ensure!(segments.len() < points, "ironwork actual street capacity");
                    segments.push([p[0][0], p[0][1], p[1][0], p[1][1]]);
                }
            }
        }
    }
    ensure!(
        segments.capacity() == points,
        "ironwork exact street allocation"
    );
    credit.shrink_to(segments.capacity() * size_of::<[f64; 4]>() + size_of::<Angles>())?;
    Ok(Some(Angles {
        ticket,
        world: Arc::downgrade(w),
        segments,
        _cpu: credit,
    }))
}
pub async fn prepare(
    renderer: &mut sop_render::Renderer,
    source: &mut Option<Images>,
    assets: &Assets,
    cold: Option<TemporaryCpu>,
) -> Result<()> {
    if source.is_none() {
        let mut credit = cold.context("ironwork cold source CPU credit")?;
        let a = assets
            .read_bounded(render::assets::FILES[0].0, render::assets::FILES[0].1)
            .await?;
        let b = assets
            .read_bounded(render::assets::FILES[1].0, render::assets::FILES[1].1)
            .await?;
        let images = render::assets::Prepared::decode([&a, &b])?;
        drop(a);
        drop(b);
        let bytes = image_bytes(&images);
        ensure!(
            bytes <= credit.bytes(),
            "ironwork full canonical retained CPU quote"
        );
        credit.shrink_to(bytes)?;
        *source = Some(Arc::new(PaidImages {
            images: Arc::new(images),
            _cpu: credit,
        }));
    }
    renderer
        .prepare_street_ironwork(&source.as_ref().unwrap().images)
        .await
}
impl App {
    pub(super) fn refresh_street_ironwork(&mut self) -> Result<()> {
        let held = self.population_picture_held()?;
        let Some(eye) = self.camera.map(|c|self.model_eye(c)) else { return Ok(()) };
        let radius = if self.render_models() {
            self.model_quality().castings
        } else {
            0.
        };
        let (Some(gpu), Some(stream)) =
            (self.gpu.as_ref(), self.streaming.as_mut())
        else {
            return Ok(());
        };
        if !gpu.renderer.street_ironwork_ready() {
            return Ok(());
        }
        ensure!(
            gpu.ironwork_credit
                .as_ref()
                .is_some_and(|p| p.owns(&stream.cache))
                && self
                    .ironwork_source
                    .as_ref()
                    .is_some_and(|s| stream.cache.owns_temporary_cpu(&s._cpu)),
            "ironwork actual current Cache kit/image funding"
        );
        let Some(mut state) = stream.ironwork.take() else {
            return Ok(());
        };
        let result = state.advance(
            stream,
            &gpu.renderer,
            Frame {
                eye,
                radius,
                epoch: self.scene_epoch,
                held,
                wet: self.progress.weather.conditions().wet,
            },
        );
        if let Err(e) = &result {
            state.error = Some(format!("{e:#}"));
        }
        stream.ironwork = Some(state);
        result
    }
    pub(super) fn street_ironwork_status(&self) -> serde_json::Value {
        let mut status = self
            .streaming
            .as_ref()
            .and_then(|s| s.ironwork.as_ref())
            .map_or(serde_json::Value::Null, |s| {
                s.status(self.gpu.as_ref().map(|g| &g.renderer))
            });
        if let Some(o) = status.as_object_mut() {
            o.insert(
                "kit_credit".into(),
                serde_json::json!(
                    self.gpu
                        .as_ref()
                        .and_then(|g| g.ironwork_credit.as_ref())
                        .map(GpuCredit::bytes)
                ),
            );
            o.insert(
                "image_cpu_bytes".into(),
                serde_json::json!(self.ironwork_source.as_ref().map(|s| s._cpu.bytes())),
            );
        }
        status
    }
}

fn image_bytes(images: &render::assets::Prepared) -> usize {
    images.retained_bytes() + size_of::<PaidImages>() + 4 * size_of::<usize>()
}
pub const NATIVE_HEADERS: usize = 5 * size_of::<Option<Images>>()
    + 2 * size_of::<Option<GpuCredit>>()
    + size_of::<Option<Box<State>>>();
/// Declared AFTER Renderer in Gpu, so actual resources die before their loan.
pub struct GpuCredit {
    _cpu: TemporaryCpu,
    _gpu: TemporaryGpu,
    queue: TemporaryGpu,
}
impl GpuCredit {
    pub fn reserve<T>(cache: &Cache<T>) -> Result<Self> {
        let cpu = cache
            .reserve_temporary_cpu(render::CPU_RENDER_BYTES + size_of::<Self>())
            .context("ironwork renderer/current/candidate CPU credit")?;
        let gpu = cache
            .reserve_temporary_gpu(render::GPU_RETAINED as usize)
            .context("ironwork full candidate resident GPU credit")?;
        let queue = cache
            .reserve_temporary_gpu(
                render::assets::BASE_BYTES + source::GEOMETRY_BYTES + render::MIP_TEMPORARY_BYTES,
            )
            .context("ironwork complete image/geometry Queue and temporary mip GPU credit")?;
        Ok(Self {
            _cpu: cpu,
            _gpu: gpu,
            queue,
        })
    }
    pub fn prepared(&mut self, renderer: &sop_render::Renderer) -> Result<()> {
        let status = renderer
            .street_ironwork_status()
            .context("actual ironwork completed kit")?;
        ensure!(
            status.gpu_bytes as usize <= self._gpu.bytes(),
            "ironwork actual full/half GPU ownership"
        );
        self._gpu
            .prepare_transfer(&mut self.queue, status.gpu_bytes as usize)?
            .publish();
        self.queue
            .prepare_transfer(
                &mut self._gpu,
                render::POSE_BYTES + render::FRAME_BYTES as usize,
            )?
            .publish();
        self._cpu
            .shrink_to(render::CPU_RETAINED_BYTES + size_of::<Self>())?;
        Ok(())
    }
    fn reused<T>(cache: &Cache<T>, renderer: &sop_render::Renderer) -> Result<Self> {
        let status = renderer
            .street_ironwork_status()
            .context("ironwork reused kit")?;
        let cpu = cache
            .reserve_temporary_cpu(render::CPU_RETAINED_BYTES + size_of::<Self>())
            .context("ironwork incoming renderer CPU prepayment")?;
        let gpu = cache
            .reserve_temporary_gpu(status.gpu_bytes as usize)
            .context("ironwork incoming resident GPU prepayment")?;
        let queue = cache
            .reserve_temporary_gpu(render::POSE_BYTES + render::FRAME_BYTES as usize)
            .context("ironwork incoming recurring Queue prepayment")?;
        Ok(Self {
            _cpu: cpu,
            _gpu: gpu,
            queue,
        })
    }
    fn owns<T>(&self, cache: &Cache<T>) -> bool {
        cache.owns_temporary_cpu(&self._cpu)
            && cache.owns_temporary_gpu(&self._gpu)
            && cache.owns_temporary_gpu(&self.queue)
    }
    pub fn bytes(&self) -> (usize, usize) {
        (self._cpu.bytes(), self._gpu.bytes() + self.queue.bytes())
    }
}
pub(super) struct CacheHandoff {
    source: Option<Images>,
    credit: Option<GpuCredit>,
}
impl CacheHandoff {
    pub(super) fn prepare<T>(
        cache: &Cache<T>,
        source: Option<&Images>,
        gpu: Option<&crate::Gpu>,
    ) -> Result<Self> {
        let source = source
            .map(|s| -> Result<Images> {
                let bytes = image_bytes(&s.images);
                ensure!(
                    bytes <= s._cpu.bytes(),
                    "ironwork canonical source existing ownership"
                );
                let credit = cache
                    .reserve_temporary_cpu(bytes)
                    .context("ironwork incoming Cache canonical image prepayment")?;
                Ok(Arc::new(PaidImages {
                    images: s.images.clone(),
                    _cpu: credit,
                }))
            })
            .transpose()?;
        let credit = gpu
            .filter(|g| g.ironwork_credit.is_some())
            .map(|g| {
                ensure!(
                    g.renderer.street_ironwork_ready(),
                    "ironwork incoming Cache current kit owner"
                );
                GpuCredit::reused(cache, &g.renderer)
            })
            .transpose()?;
        Ok(Self { source, credit })
    }
    pub(super) fn publish(self, app: &mut App) {
        app.ironwork_source = self.source;
        if let Some(gpu) = app.gpu.as_mut() {
            gpu.ironwork_source = app.ironwork_source.clone();
            gpu.ironwork_credit = self.credit;
            gpu.renderer.clear_street_ironwork();
        }
    }
}
