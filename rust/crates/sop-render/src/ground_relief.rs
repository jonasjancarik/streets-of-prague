//! Retained Source ground relief + sky view for the visible ground.
//!
//! webgpu.ts groundColor multiplies every ground layer's colour by its tile's
//! relief texture (hill shading x broad, baked by sop_world::ground_relief) in
//! place of the shader's own broad term, and groundGraph's `ao` is
//! skyAmbient(sky view): the hemisphere (ambient) light only, never sun/lamps.
//!
//! Ownership: the renderer owns ONE atlas (one R16Float 2D array texture, two
//! layers per tile slot: relief, sky; one uniform with a bounded exact-coordinate
//! directory and per-slot boxes; one linear clamp sampler; one RGBA8 array
//! of `sop_world::ground_relief::cues`, a layer per tile slot), prepared before any
//! ground material at the host's page capacity. Every Source ground group 2
//! (the ground hook, mapped water, tram bed) appends bindings 20..22. A tile's
//! layers are written once during its bounded page upload, published to the
//! directory when its page becomes visible, and retired with the page. GPU
//! recovery uploads again from the immutable CPU receipts the cache retains.
use anyhow::{Context, Result, ensure};
use sop_world::{
    ground_relief::{Prepared, ReliefKind, Stats, cues},
    streaming::{Ticket, TileId},
};
use std::{collections::BTreeMap, sync::Arc};

/// Uniform array length; the host capacity may be lower, never higher.
pub const MAX_TILES: u32 = 64;
const ENTRIES: u32 = 256;
const ENTRY_BYTES: u64 = 16;
const _: () = assert!(MAX_TILES < ENTRIES);
const HEAD_BYTES: u64 = 32;
const TILE_BYTES: u64 = 48;
pub const UNIFORM_BYTES: u64 = HEAD_BYTES + ENTRIES as u64 * ENTRY_BYTES + MAX_TILES as u64 * TILE_BYTES;
pub const BINDING_UNIFORM: u32 = 20;
pub const BINDING_MAPS: u32 = 21;
pub const BINDING_SAMPLER: u32 = 22;
pub const BINDING_CUES: u32 = 23;
/// Renderer-side bookkeeping at MAX_TILES: slots, expectations, directory map
/// (BTreeMap node allowance per entry). Hosts charge it once.
pub const CPU_ALLOWANCE_BYTES: usize = 64 * 1024;
const _: () = assert!(
    (MAX_TILES as usize) * (std::mem::size_of::<Option<Slot>>() + 2 * 128) + std::mem::size_of::<Atlas>() <= CPU_ALLOWANCE_BYTES
);

/// The relief hook every Source ground shader carries (native_asphalt::shader).
/// Needs road_fbm (the no-relief branch is Source's own broad term).
pub const WGSL: &str = include_str!("../../../shaders/ground_relief.wgsl");

/// Texels per atlas side for a map tile size (a TIN relief is round(T)+1).
pub fn extent(tile: f64) -> Result<u32> {
    ensure!((2. ..=511.).contains(&tile), "ground relief actual map tile size");
    Ok(tile.ceil() as u32 + 1)
}
/// The atlas texture + uniform a host capacity retains.
pub fn gpu_bytes(capacity: u32, tile: f64) -> Result<u64> {
    ensure!((1..=MAX_TILES).contains(&capacity), "ground relief capacity");
    let e = u64::from(extent(tile)?);
    Ok(e * e * 2 * 2 * u64::from(capacity) + cue_bytes(cue_extent(tile), capacity) + UNIFORM_BYTES)
}
/// Half-metre cue texels per atlas side; only native tiles bake them.
fn cue_extent(tile: f64) -> u32 {
    if cfg!(target_arch = "wasm32") { 1 } else { cues::side([0., 0., tile, tile]) as u32 }
}
fn cue_bytes(side: u32, capacity: u32) -> u64 {
    u64::from(side) * u64::from(side) * 4 * u64::from(capacity)
}
pub(crate) fn layout_entries() -> [wgpu::BindGroupLayoutEntry; 3] {
    [
        wgpu::BindGroupLayoutEntry {
            binding: BINDING_UNIFORM,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: std::num::NonZeroU64::new(UNIFORM_BYTES),
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: BINDING_MAPS,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: BINDING_SAMPLER,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
    ]
}
/// Only the roads and pavements read the cues. The tram and river groups, and
/// the browser build with its sixteen images, go without.
pub(crate) fn cue_layout_entry() -> Option<wgpu::BindGroupLayoutEntry> {
    (!cfg!(target_arch = "wasm32")).then_some(wgpu::BindGroupLayoutEntry {
        binding: BINDING_CUES,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        },
        count: None,
    })
}
/// The cue lookup, or its plain answer for a group without the texture.
pub(crate) fn cue_wgsl() -> &'static str {
    if cfg!(target_arch = "wasm32") { PLAIN_CUES } else { CUES }
}
pub(crate) const CUES: &str = include_str!("../../../shaders/ground_cues.wgsl");
pub(crate) const PLAIN_CUES: &str = "fn ground_cue(p:vec2<f32>)->vec4<f32>{return vec4(0.,1.,.5,1.);}\n";
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Counters {
    pub uploads: u64,
    pub upload_bytes: u64,
    pub published: u64,
    pub republished: u64,
    pub retired: u64,
    pub directory_writes: u64,
    /// Pages that became visible without a relief receipt (unrequested or a
    /// failed bake): those draw Source's no-relief branch. Never silent.
    pub unrelieved: u64,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct TileStatus {
    pub tile: [i32; 2],
    pub slot: u32,
    pub kind: Option<ReliefKind>,
    pub stats: Option<Stats>,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct Status {
    pub enabled: bool,
    pub capacity: u32,
    pub extent: u32,
    pub grid: [f64; 3],
    pub gpu_bytes: u64,
    pub expected: usize,
    pub uploaded: usize,
    pub committed: usize,
    /// Visible tiles (directory entries) with their receipt statistics.
    pub published: Vec<TileStatus>,
    pub counters: Counters,
    pub consumers: &'static str,
}
struct Slot {
    ticket: Ticket,
    digest: [u8; 32],
    committed: bool,
    kind: ReliefKind,
    stats: Stats,
}
pub(crate) struct Atlas {
    enabled: bool,
    capacity: u32,
    extent: u32,
    grid: [f64; 3],
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    cue_extent: u32,
    cues: wgpu::Texture,
    cue_view: wgpu::TextureView,
    uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    slots: Vec<Option<Slot>>,
    /// Requested receipts by page ticket: the commit gate.
    expected: BTreeMap<Ticket, [u8; 32]>,
    /// Directory key -> (tile, slot) currently visible.
    published: Directory,
    counters: Counters,
}
type Directory = BTreeMap<u32, (TileId, u32)>;

fn key(tile: TileId) -> u32 {
    (tile.0 as u32 & 15) | ((tile.1 as u32 & 15) << 4)
}
fn entry(tile: TileId, slot: u32) -> [i32; 4] {
    [tile.0, tile.1, slot as i32, 1]
}

// The directory has four times as many buckets as the atlas has layers
// of either kind. An uploaded slot can always publish, even across a
// remote map jump, and a newer generation replaces the original key.
fn bucket(rows: &Directory, tile: TileId) -> u32 {
    let mut at = key(tile);
    for _ in 0..=MAX_TILES {
        if rows.get(&at).is_none_or(|(t, _)| *t == tile) {
            return at;
        }
        at = (at + 1) % ENTRIES;
    }
    unreachable!("more ground directory entries than texture slots")
}

// Close a gap only for records whose search would otherwise end there.
// No tombstones or rebuilds on an ordinary retirement.
fn remove_bucket(rows: &mut Directory, mut hole: u32, mut write: impl FnMut(u32, [i32; 4])) {
    let mut scan = (hole + 1) % ENTRIES;
    while let Some(&(tile, slot)) = rows.get(&scan) {
        let home = key(tile);
        if (hole + ENTRIES - home) % ENTRIES < (scan + ENTRIES - home) % ENTRIES {
            rows.insert(hole, (tile, slot));
            write(hole, entry(tile, slot));
            hole = scan;
        }
        scan = (scan + 1) % ENTRIES;
    }
    rows.remove(&hole);
    write(hole, [0; 4]);
}

impl Atlas {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, capacity: u32, grid: Option<[f64; 3]>) -> Result<Self> {
        let enabled = grid.is_some();
        let grid = grid.unwrap_or([0., 0., 1.]);
        let extent = if enabled { extent(grid[2])? } else { 1 };
        ensure!(
            extent <= device.limits().max_texture_dimension_2d
                && 2 * capacity <= device.limits().max_texture_array_layers,
            "ground relief atlas device limits"
        );
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(if enabled { "Source ground relief/sky atlas (R16F x2 per tile)" } else { "Source ground relief disabled stand-in" }),
            size: wgpu::Extent3d { width: extent, height: extent, depth_or_array_layers: 2 * capacity },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Source ground relief/sky layers"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let cue_side = if enabled { cue_extent(grid[2]) } else { 1 };
        ensure!(cue_side <= device.limits().max_texture_dimension_2d, "ground cue atlas device limits");
        let cues = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ground kerb/wall/lane/gathering cues (RGBA8 per tile)"),
            size: wgpu::Extent3d { width: cue_side, height: cue_side, depth_or_array_layers: capacity },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let cue_view = cues.create_view(&wgpu::TextureViewDescriptor {
            label: Some("ground cue layers"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source ground relief directory/boxes"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // A fresh buffer is zero: an empty directory. Only the head is written.
        let head: [f32; 8] = [grid[0] as f32, grid[1] as f32, grid[2] as f32, f32::from(u8::from(enabled)), extent as f32, 1. / extent as f32, if cue_side > 1 { 1. / f32::from(cue_side as u16) } else { 0. }, 0.];
        queue.write_buffer(&uniform, 0, bytemuck::cast_slice(&head));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source relief/sky LinearFilter ClampToEdge, no mips"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let mut slots = Vec::new();
        slots.try_reserve_exact(capacity as usize)?;
        slots.resize_with(capacity as usize, || None);
        Ok(Self { enabled, capacity, extent, grid, texture, view, cue_extent: cue_side, cues, cue_view, uniform, sampler, slots, expected: BTreeMap::new(), published: BTreeMap::new(), counters: Counters::default() })
    }
    pub(crate) fn cue_entry(&self) -> Option<wgpu::BindGroupEntry<'_>> {
        cue_layout_entry().map(|e| wgpu::BindGroupEntry { binding: e.binding, resource: wgpu::BindingResource::TextureView(&self.cue_view) })
    }
    pub(crate) fn entries(&self) -> [wgpu::BindGroupEntry<'_>; 3] {
        [
            wgpu::BindGroupEntry { binding: BINDING_UNIFORM, resource: self.uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: BINDING_MAPS, resource: wgpu::BindingResource::TextureView(&self.view) },
            wgpu::BindGroupEntry { binding: BINDING_SAMPLER, resource: wgpu::BindingResource::Sampler(&self.sampler) },
        ]
    }
    pub(crate) fn gpu_bytes(&self) -> u64 {
        u64::from(self.extent) * u64::from(self.extent) * 2 * 2 * u64::from(self.capacity) + cue_bytes(self.cue_extent, self.capacity) + UNIFORM_BYTES
    }
    fn slot_of(&self, ticket: Ticket) -> Option<u32> {
        self.slots.iter().position(|s| s.as_ref().is_some_and(|s| s.ticket == ticket)).map(|i| i as u32)
    }
    /// Commit gate: a requested receipt must be in its own authenticated slot.
    pub(crate) fn ready_for(&self, ticket: Ticket) -> Result<()> {
        let Some(digest) = self.expected.get(&ticket) else { return Ok(()) };
        let slot = self.slot_of(ticket).context("requested Source ground relief not uploaded before page commit")?;
        let s = self.slots[slot as usize].as_ref().unwrap();
        ensure!(&s.digest == digest, "ground relief slot holds another receipt");
        Ok(())
    }
    fn write_entry(uniform: &wgpu::Buffer, counters: &mut Counters, queue: &wgpu::Queue, k: u32, value: [i32; 4]) {
        queue.write_buffer(uniform, HEAD_BYTES + u64::from(k) * ENTRY_BYTES, bytemuck::bytes_of(&value));
        counters.directory_writes += 1;
    }
    /// The page became visible: point its tile's directory entry at its slot.
    pub(crate) fn publish(&mut self, ticket: Ticket, queue: &wgpu::Queue) {
        let Some(slot) = self.slot_of(ticket) else {
            self.counters.unrelieved += u64::from(self.enabled);
            return;
        };
        let k = bucket(&self.published, ticket.tile);
        self.slots[slot as usize].as_mut().unwrap().committed = true;
        if self.published.insert(k, (ticket.tile, slot)).is_some() {
            self.counters.republished += 1;
        }
        Self::write_entry(&self.uniform, &mut self.counters, queue, k, entry(ticket.tile, slot));
        self.counters.published += 1;
    }
    pub(crate) fn retire(&mut self, ticket: Ticket, queue: &wgpu::Queue) {
        self.expected.remove(&ticket);
        let Some(slot) = self.slot_of(ticket) else { return };
        self.slots[slot as usize] = None;
        self.counters.retired += 1;
        let k = bucket(&self.published, ticket.tile);
        if self.published.get(&k).is_some_and(|&(_, s)| s == slot) {
            // Another visible generation of the same tile keeps its relief.
            let other = self.slots.iter().position(|s| s.as_ref().is_some_and(|s| s.committed && s.ticket.tile == ticket.tile));
            match other {
                Some(o) => {
                    self.published.insert(k, (ticket.tile, o as u32));
                    Self::write_entry(&self.uniform, &mut self.counters, queue, k, entry(ticket.tile, o as u32));
                    self.counters.republished += 1;
                }
                None => {
                    remove_bucket(&mut self.published, k, |index, value| {
                        Self::write_entry(&self.uniform, &mut self.counters, queue, index, value);
                    });
                }
            }
        }
    }
    pub(crate) fn clear(&mut self, queue: &wgpu::Queue) {
        for s in &mut self.slots {
            *s = None;
        }
        self.expected.clear();
        for k in std::mem::take(&mut self.published).into_keys() {
            Self::write_entry(&self.uniform, &mut self.counters, queue, k, [0; 4]);
        }
    }
    fn upload(&mut self, queue: &wgpu::Queue, ticket: Ticket, p: &Prepared) -> Result<()> {
        ensure!(self.enabled, "Source ground relief atlas not prepared");
        ensure!(p.tile == ticket.tile, "ground relief receipt belongs to another tile");
        let digest = self.expected.get(&ticket).context("ground relief upload without its page expectation")?;
        ensure!(*digest == p.source_digest, "ground relief receipt differs from the expected one");
        ensure!(self.slot_of(ticket).is_none(), "ground relief already uploaded for this page");
        let e = self.extent;
        for (layer, name) in [(&p.relief, "relief"), (&p.sky, "sky")] {
            ensure!(
                layer.extent[0] >= 2 && layer.extent[1] >= 2 && layer.extent[0] <= e && layer.extent[1] <= e
                    && layer.texels.len() == layer.extent[0] as usize * layer.extent[1] as usize
                    && layer.box_.iter().all(|v| v.is_finite()) && layer.box_[2] > layer.box_[0] && layer.box_[3] > layer.box_[1],
                "ground relief {name} layer exceeds the atlas"
            );
        }
        // The receipt's own tile must lie on the directory's grid.
        let [gx, gy, t] = self.grid;
        let corner = [p.sky.box_[0], p.sky.box_[1]];
        let expect = [f64::from(ticket.tile.0) * t + gx, f64::from(ticket.tile.1) * t + gy];
        ensure!(
            (corner[0] - expect[0]).abs() <= 1e-6 * t.max(1.) * 64. && (corner[1] - expect[1]).abs() <= 1e-6 * t.max(1.) * 64.,
            "ground relief tile is off the map tile grid"
        );
        let slot = self.slots.iter().position(Option::is_none).context("ground relief atlas full (capacity below resident pages)")? as u32;
        for (i, layer) in [&p.relief, &p.sky].into_iter().enumerate() {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: 0, y: 0, z: 2 * slot + i as u32 },
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(&layer.texels),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(layer.extent[0] * 2), rows_per_image: Some(layer.extent[1]) },
                wgpu::Extent3d { width: layer.extent[0], height: layer.extent[1], depth_or_array_layers: 1 },
            );
        }
        if self.cue_extent > 1 {
            let side = self.cue_extent;
            let plain;
            let texels = match &p.cues {
                Some(c) => {
                    ensure!(c.side == side && c.texels.len() == side as usize * side as usize * 4, "ground cue layer exceeds the atlas");
                    &c.texels[..]
                }
                None => {
                    plain = [0, 255, 128, 255].repeat(side as usize * side as usize);
                    &plain[..]
                }
            };
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.cues,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: 0, y: 0, z: slot },
                    aspect: wgpu::TextureAspect::All,
                },
                texels,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side * 4), rows_per_image: Some(side) },
                wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
            );
        }
        let record: [f32; 12] = [
            p.relief.box_[0] as f32, p.relief.box_[1] as f32, p.relief.box_[2] as f32, p.relief.box_[3] as f32,
            p.sky.box_[0] as f32, p.sky.box_[1] as f32, p.sky.box_[2] as f32, p.sky.box_[3] as f32,
            p.relief.extent[0] as f32, p.relief.extent[1] as f32, p.sky.extent[0] as f32, p.sky.extent[1] as f32,
        ];
        queue.write_buffer(&self.uniform, HEAD_BYTES + ENTRIES as u64 * ENTRY_BYTES + u64::from(slot) * TILE_BYTES, bytemuck::cast_slice(&record));
        self.slots[slot as usize] = Some(Slot { ticket, digest: p.source_digest, committed: false, kind: p.kind, stats: p.stats });
        self.counters.uploads += 1;
        self.counters.upload_bytes += p.upload_bytes() as u64 + TILE_BYTES;
        Ok(())
    }
    fn status(&self) -> Status {
        Status {
            enabled: self.enabled,
            capacity: self.capacity,
            extent: self.extent,
            grid: self.grid,
            gpu_bytes: self.gpu_bytes(),
            expected: self.expected.len(),
            uploaded: self.slots.iter().flatten().count(),
            committed: self.slots.iter().flatten().filter(|s| s.committed).count(),
            published: self
                .published
                .values()
                .map(|&(t, s)| {
                    let slot = self.slots[s as usize].as_ref();
                    TileStatus { tile: [t.0, t.1], slot: s, kind: slot.map(|s| s.kind), stats: slot.map(|s| s.stats) }
                })
                .collect(),
            counters: self.counters,
            consumers: "asphalt/area/sheltered, setts/area, pavement, land use (all ids incl. road), Charles stone, mapped water (open + paved banks), tram bed",
        }
    }
}
impl crate::Renderer {
    /// The atlas for `capacity` resident pages on the map tile grid
    /// (`[-origin.x, -origin.y, tile]`). Must precede every Source ground
    /// material: their group 2 bind groups hold it for their lifetime.
    pub async fn prepare_ground_relief(&mut self, capacity: u32, grid: [f64; 3]) -> Result<()> {
        ensure!(self.ground_mirror.is_none() && self.ground_relief.is_none(), "prepare ground relief before any Source ground material");
        ensure!((1..=MAX_TILES).contains(&capacity), "ground relief capacity");
        ensure!(grid.iter().all(|v| v.is_finite()) && grid[0].abs() <= 1e7 && grid[1].abs() <= 1e7, "ground relief map grid");
        self.device_loss.poll_and_check(&self.device, &self.lighting_owner)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let atlas = Atlas::new(&self.device, &self.queue, capacity, Some(grid));
        let validation = validation.pop();
        let oom = oom.pop();
        let (validation, oom) = (validation.await, oom.await);
        let atlas = atlas?;
        ensure!(validation.is_none() && oom.is_none(), "ground relief atlas preparation {validation:?} {oom:?}");
        self.ground_relief = Some(atlas);
        Ok(())
    }
    /// The ground hook's own stand-in when no host prepared the atlas: every
    /// lookup misses (Source's no-relief branch) and status says so.
    pub(crate) fn ensure_ground_relief_layout(&mut self) -> Result<()> {
        if self.ground_relief.is_none() {
            self.ground_relief = Some(Atlas::new(&self.device, &self.queue, 1, None)?);
        }
        Ok(())
    }
    pub(crate) fn ground_relief_atlas(&self) -> Result<&Atlas> {
        self.ground_relief.as_ref().context("ground relief atlas absent")
    }
    pub fn ground_relief_ready(&self) -> bool {
        self.ground_relief.as_ref().is_some_and(|a| a.enabled)
    }
    /// Before the page's first upload: the receipt this page must show. None
    /// (unrequested / failed receipt) leaves the page on Source's no-relief
    /// branch, reported by status, and never blocks it.
    pub fn expect_tile_ground_relief(&mut self, ticket: Ticket, prepared: Option<&Arc<Prepared>>) -> Result<()> {
        ensure!(self.pages.get(&ticket).is_none_or(|p| !p.ready), "ground relief expectation after page commit");
        let Some(p) = prepared else { return Ok(()) };
        let atlas = self.ground_relief.as_mut().context("ground relief receipt without an atlas")?;
        ensure!(atlas.enabled, "ground relief receipt but the atlas was never prepared");
        ensure!(p.tile == ticket.tile, "ground relief expectation for another tile");
        if let Some(old) = atlas.expected.insert(ticket, p.source_digest) {
            ensure!(old == p.source_digest, "ground relief expectation changed for one page");
        }
        Ok(())
    }
    /// One bounded write of both layers plus the slot record (the host
    /// charges `Prepared::upload_bytes` in its per-frame upload budget).
    pub fn upload_ground_relief(&mut self, ticket: Ticket, prepared: &Prepared) -> Result<()> {
        self.poll_device_loss()?;
        ensure!(self.pages.get(&ticket).is_none_or(|p| !p.ready), "ground relief upload into committed tile");
        let atlas = self.ground_relief.as_mut().context("ground relief atlas absent")?;
        atlas.upload(&self.queue, ticket, prepared)?;
        if self.profiling {
            let mut u = self.uploads.lock().unwrap();
            u.0 += prepared.upload_bytes() as u64;
            u.1 += 3;
        }
        Ok(())
    }
    pub fn ground_relief_uploaded(&self, ticket: Ticket) -> bool {
        self.ground_relief.as_ref().is_some_and(|a| a.slot_of(ticket).is_some())
    }
    pub fn ground_relief_status(&self) -> Option<Status> {
        self.ground_relief.as_ref().map(Atlas::status)
    }
    pub fn retained_ground_relief_gpu_bytes(&self) -> u64 {
        self.ground_relief.as_ref().map_or(0, Atlas::gpu_bytes)
    }
    pub(crate) fn ground_relief_commit_gate(&self, ticket: Ticket) -> Result<()> {
        self.ground_relief.as_ref().map_or(Ok(()), |a| a.ready_for(ticket))
    }
    pub(crate) fn publish_ground_relief(&mut self, ticket: Ticket) {
        if let Some(a) = self.ground_relief.as_mut() {
            a.publish(ticket, &self.queue);
        }
    }
    pub(crate) fn retire_ground_relief(&mut self, ticket: Ticket) {
        if let Some(a) = self.ground_relief.as_mut() {
            a.retire(ticket, &self.queue);
        }
    }
    pub(crate) fn clear_ground_relief(&mut self) {
        if let Some(a) = self.ground_relief.as_mut() {
            a.clear(&self.queue);
        }
    }
}
#[cfg(all(test, target_os = "windows"))]
#[path = "ground_relief_device.rs"]
mod device;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_directory_survives_remote_tiles_wrap_and_generation_changes() {
        let mut rows = Directory::new();
        let mut gpu = [[0; 4]; ENTRIES as usize];
        let verify = |rows: &Directory, gpu: &[[i32; 4]; ENTRIES as usize]| {
            assert_eq!(gpu.iter().filter(|e| e[3] != 0).count(), rows.len());
            for (&k, &(t, slot)) in rows {
                assert_eq!(bucket(rows, t), k);
                assert_eq!(gpu[k as usize], [t.0, t.1, slot as i32, 1]);
            }
        };
        // Same old hash, including negative and >1024 offsets. Interleave
        // another home bucket so the wrong backward shift loses a live tile.
        for mixed in [false, true] {
            let tiles: [_; MAX_TILES as usize] = std::array::from_fn(|i| {
                let x = if mixed && i % 3 == 1 { 0 } else { -1 };
                TileId(x + (i as i32 - 24) * 32, -1)
            });
            for (slot, &tile) in tiles.iter().enumerate() {
                let at = bucket(&rows, tile);
                assert!(rows.insert(at, (tile, slot as u32)).is_none());
                gpu[at as usize] = entry(tile, slot as u32);
            }
            verify(&rows, &gpu);
            let missing = TileId(4095, -1);
            assert!(!rows.contains_key(&bucket(&rows, missing)));
            for n in 0..MAX_TILES as usize {
                let tile = tiles[n * 17 % tiles.len()];
                let at = bucket(&rows, tile);
                remove_bucket(&mut rows, at, |k, v| gpu[k as usize] = v);
                verify(&rows, &gpu);
                assert!(!rows.contains_key(&bucket(&rows, tile)));
            }
        }
        let tile = TileId(61, 62);
        let at = bucket(&rows, tile);
        rows.insert(at, (tile, 17));
        let next = bucket(&rows, tile);
        assert_eq!(rows.insert(next, (tile, 0)), Some((tile, 17)));
        assert_eq!(rows.len(), 1);
        assert_eq!(UNIFORM_BYTES, 32 + 4096 + 64 * 48);
    }
}
