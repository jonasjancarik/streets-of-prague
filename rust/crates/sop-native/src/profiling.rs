//! Native qualification records wall-clock intervals independently of simulation dt.
//! No report serialization or blocking GPU readback occurs in the measured frame.
use serde::Serialize;
use serde_json::{Value, json};
use sop_core::driving::{Aim, Controls};
use sop_render::diagnostics::{DrawStats, GpuSample, SourceGpuSample};
use std::{
    io::{BufWriter, Write},
    path::Path,
    sync::{Arc, Mutex},
    time::Instant,
};

// Hold only continuous controls between live feedback requests. A transition
// between pedestrian, road driver and cab must never transfer controls.
pub type Cab = (u32, u64); // scene, tram
#[derive(Clone, Copy)]
pub enum Axes {
    Drive(f64, f64, bool),
    Tram(Cab, f64, bool),
    Walk(Aim),
}
impl Axes {
    pub fn from_input(input: Controls, driving: bool, cab: Option<Cab>) -> Option<Self> {
        match (driving, cab) {
            (true, None) => Some(Self::Drive(input.throttle, input.steer, input.handbrake)),
            (false, Some(id)) => Some(Self::Tram(id, input.throttle, input.handbrake)),
            (false, None) => input.aim.map(Self::Walk),
            (true, Some(_)) => None,
        }
    }
    pub fn apply(self, driving: bool, cab: Option<Cab>, input: &mut Controls) -> bool {
        match (self, driving, cab) {
            (Self::Drive(throttle, steer, brake), true, None) => {
                input.throttle = throttle;
                input.steer = steer;
                input.handbrake = brake;
            }
            (Self::Tram(id, throttle, brake), false, Some(here)) if id == here => {
                input.throttle = throttle;
                input.handbrake = brake;
            }
            (Self::Walk(aim), false, None) => input.aim = Some(aim),
            _ => return false,
        }
        true
    }
}

#[derive(Serialize)]
pub struct Span {
    name: String,
    start_ms: f64,
    duration_ms: f64,
    bytes: Option<usize>,
}
pub struct Trace {
    pub start: Instant,
    pub enabled: bool,
    spans: Mutex<Vec<Span>>,
}
impl Trace {
    pub fn new(enabled: bool) -> Self {
        Self {
            start: Instant::now(),
            enabled,
            spans: Mutex::new(Vec::new()),
        }
    }
    pub fn ms(&self) -> f64 {
        self.start.elapsed().as_secs_f64() * 1000.
    }
    pub fn span(&self, name: impl Into<String>, start: Instant, bytes: Option<usize>) {
        if self.enabled {
            let mut spans = self.spans.lock().unwrap();
            if spans.len() < 4096 {
                spans.push(Span {
                    name: name.into(),
                    start_ms: start.duration_since(self.start).as_secs_f64() * 1000.,
                    duration_ms: start.elapsed().as_secs_f64() * 1000.,
                    bytes,
                });
            }
        }
    }
}
pub struct TrackedAssets {
    pub inner: crate::assets::Assets,
    pub trace: Arc<Trace>,
    pub kind: &'static str,
}
impl sop_world::AssetSource for TrackedAssets {
    fn countryside(&self)->Option<Arc<sop_world::countryside::Extent>>{self.inner.countryside()}
    async fn read_optional(&self, path: &str) -> anyhow::Result<Option<Vec<u8>>> {
        let started = Instant::now();
        let result = self.inner.read_optional(path).await;
        self.trace.span(
            format!("{}:{path}", self.kind),
            started,
            result.as_ref().ok().and_then(|r| r.as_ref().map(Vec::len)),
        );
        result
    }
    async fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
        let started = Instant::now();
        let result = self.inner.read(path).await;
        self.trace.span(
            format!("{}:{path}", self.kind),
            started,
            result.as_ref().ok().map(Vec::len),
        );
        result
    }
}
#[derive(Default, Serialize)]
pub struct Frame {
    pub frame: u64,
    pub reused_ground_fits: u64,
    pub at_ms: f64,
    pub phase: String,
    pub interval_valid: bool,
    pub interval_ms: f64,
    pub simulation_dt_ms: f64,
    // Observed at submission. A redraw can spend its whole budget on
    // preparation. Only actual fixed-step readbacks count as progress.
    pub scene_epoch: u32,
    pub physics_step: Option<u64>,
    /// Wall time still available to the fixed clock after admission.
    #[serde(skip_serializing_if="Option::is_none")]
    pub physics_remainder_ms: Option<f64>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub(crate) motion: Option<crate::native_presentation_motion::Trace>,
    // A held post-solve city continuation may have advanced Rapier while
    // the same world step is still awaiting its remaining Source consumers.
    #[serde(skip_serializing_if="Option::is_none")]
    pub completed_world_steps: Option<u64>,
    pub graphics_choice: &'static str,
    pub graphics_tier: &'static str,
    pub fixed_step_held: bool,
    #[serde(skip_serializing_if="Option::is_none")]
    pub consumer_wait: Option<&'static str>,
    /// Actual real-time refusal, including before fixed credit is issued.
    /// Keep the narrower prefix fields above comparable with older traces.
    #[serde(skip_serializing_if="Option::is_none")]
    pub simulation_wait: Option<&'static str>,
    pub pose_uploads_after_present: u32,
    pub latest_queue_ack: Option<(u64, f64)>,
    pub required_tiles_missing: usize,
    pub driver_ms: f64,
    pub stream_install_ms: f64,
    pub simulation_ms: f64,
    pub extraction_ms: f64,
    pub audio_ms: f64,
    /// Time actually blocked on the host. A concurrent FIFO wait is
    /// reported separately and never added to CPU work or frame time.
    pub acquire_ms: f64,
    pub fifo_worker_ms: Option<f64>,
    pub picture_ms: f64,
    // Split pre-acquire picture work. A delayed Queue acknowledgement
    // and a slow producer can otherwise have identical frame totals.
    pub pose_poll_ms: f64,
    pub city_picture_ms: f64,
    pub people_picture_ms: f64,
    pub surface_picture_ms: f64,
    pub packet_ms: f64,
    pub redraw_work_ms: Option<f64>,
    pub unpresented_work_ms: f64,
    pub unpresented_redraws: u64,
    pub unpresented_acquire_ms: f64,
    pub draw: DrawStats,
    pub present_ms: f64,
    pub diagnostics_ms: f64,
    pub cpu_work_ms: f64,
    pub size: [u32; 2],
    pub position: [f64; 2],
    pub ground: f64,
    pub ground_valid: bool,
    pub camera_clear: bool,
}
#[derive(Serialize)]
pub struct Input {
    sequence: u64,
    source: String,
    received_ms: f64,
    frame: u64,
    event_to_sim_ms: f64,
    event_to_submit_ms: f64,
}
#[derive(Serialize)]
pub struct Completion {
    pub frame: u64,
    pub at_ms: f64,
    pub submit_to_completion_ms: f64,
}
// Count RedrawRequested work through presentation, even on earlier returns
// before submission. Keep the historical phase sum for matched old traces.
// Exclude acquisition on both paths. These are elapsed times on the main
// thread, so worker CPU, event handling and driver time outside redraw are
// outside the measurement.
#[derive(Default)]
struct Deferred {
    work_ms: f64,
    acquire_ms: f64,
    count: u64,
}
pub struct Redraw {
    pending: Arc<Mutex<Deferred>>,
    began: Instant,
    pub acquire_ms: f64,
    submitted: bool,
}
impl Redraw {
    fn work_ms(&self) -> f64 {
        (self.began.elapsed().as_secs_f64() * 1000. - self.acquire_ms).max(0.)
    }
    pub fn record(&mut self, frame: &mut Frame) {
        let prior = std::mem::take(&mut *self.pending.lock().unwrap());
        frame.redraw_work_ms = Some(prior.work_ms + self.work_ms());
        frame.unpresented_redraws = prior.count;
        frame.unpresented_work_ms = prior.work_ms;
        frame.unpresented_acquire_ms = prior.acquire_ms;
        self.submitted = true;
    }
}
impl Drop for Redraw {
    fn drop(&mut self) {
        if self.submitted { return; }
        let mut p = self.pending.lock().unwrap();
        p.work_ms += self.work_ms();
        p.acquire_ms += self.acquire_ms;
        p.count += 1;
    }
}

// A single long drive can hold hundreds of MiB of diagnostic rows. Growing
// one contiguous Vec copied the whole history on redraw 16,384 and 32,768.
// Only the small directory can move. Keep the report a flat JSON array.
struct Rows<T>(Vec<Vec<T>>);

impl<T> Rows<T> {
    const PAGE: usize = 512;

    fn len(&self) -> usize {
        self.0.last().map_or(0, |p| (self.0.len() - 1) * Self::PAGE + p.len())
    }

    fn capacity(&self) -> usize {
        self.0.iter().map(Vec::capacity).sum()
    }

    fn push(&mut self, value: T) {
        if self.0.last().is_none_or(|p| p.len() == Self::PAGE) {
            self.0.push(Vec::with_capacity(Self::PAGE));
        }
        self.0.last_mut().unwrap().push(value);
    }

    fn iter(&self) -> impl Iterator<Item = &T> {
        self.0.iter().flatten()
    }
}

impl<T: Serialize> Serialize for Rows<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter())
    }
}

pub struct Profiler {
    deferred: Arc<Mutex<Deferred>>,
    pub trace: Arc<Trace>,
    pub detailed: bool,
    frames: Rows<Frame>,
    gpu: Rows<GpuSample>,
    source_gpu: Rows<SourceGpuSample>,
    pub completions: Arc<Mutex<Vec<Completion>>>,
    pub events: Vec<Value>,
    placement: Option<(u32, &'static str, [[f64; 2]; 2])>,
    placement_events: usize,
    pub memories: Vec<Value>,
    next_memory_ms: f64,
    pub inputs: Vec<Input>,
    pending: Vec<(u64, String, Instant)>,
    sequence: u64,
    pub dropped_frames: u64,
    pub dropped_gpu_samples: u64,
    pub dropped_inputs: u64,
}
impl Profiler {
    pub fn new(trace: Arc<Trace>, detailed: bool) -> Self {
        Self {
            trace,
            detailed,
            deferred: Default::default(),
            frames: Rows(Vec::new()),
            gpu: Rows(Vec::new()),
            source_gpu: Rows(Vec::new()),
            completions: Arc::new(Mutex::new(Vec::new())),
            events: Vec::new(),
            placement: None,
            placement_events: 0,
            memories: Vec::new(),
            next_memory_ms: 0.,
            inputs: Vec::new(),
            pending: Vec::new(),
            sequence: 0,
            dropped_frames: 0,
            dropped_gpu_samples: 0,
            dropped_inputs: 0,
        }
    }
    pub fn redraw(&self) -> Option<Redraw> {
        self.clock().map(|began| Redraw {
            pending: self.deferred.clone(),
            began,
            acquire_ms: 0.,
            submitted: false,
        })
    }
    pub fn clock(&self) -> Option<Instant> {
        (self.trace.enabled && self.detailed).then(Instant::now)
    }
    pub fn input(&mut self, source: &str) {
        if self.trace.enabled
            && self.pending.len() < 64
            && self.inputs.len() + self.pending.len() < 4096
            && self.frames.len() < 216_000
        {
            self.sequence += 1;
            self.pending
                .push((self.sequence, source.into(), Instant::now()));
        } else if self.trace.enabled {
            self.dropped_inputs += 1;
        }
    }
    pub fn collect_gpu(&mut self, samples: Vec<GpuSample>) {
        let room = 216_000 - self.gpu.len() - self.source_gpu.len();
        self.dropped_gpu_samples += samples.len().saturating_sub(room) as u64;
        for sample in samples.into_iter().take(room) { self.gpu.push(sample); }
    }
    pub fn collect_source_gpu(&mut self, samples: Vec<SourceGpuSample>) {
        // The two labelled streams share the original total diagnostic cap.
        let room = 216_000 - self.gpu.len() - self.source_gpu.len();
        self.dropped_gpu_samples += samples.len().saturating_sub(room) as u64;
        for sample in samples.into_iter().take(room) { self.source_gpu.push(sample); }
    }
    // At most 512 changes in the existing bounded event stream. No JSON,
    // graph scans or tile enumeration during ordinary play or repeated holds.
    pub fn placement_changed(&mut self, epoch: u32, region: Option<(&'static str, [[f64; 2]; 2])>) -> bool {
        if !self.trace.enabled || self.placement_events >= 512 || self.events.len() >= 4096 {
            return false;
        }
        let next = region.map(|(owner, bounds)| (epoch, owner, bounds));
        if self.placement == next { return false; }
        self.placement = next;
        self.placement_events += 1;
        true
    }
    pub fn marker(&mut self, name: &str, value: Value) {
        if self.trace.enabled && self.events.len() < 4096 {
            self.events
                .push(json!({"name":name,"at_ms":self.trace.ms(),"value":value}));
        }
    }
    pub fn frame(&mut self, mut frame: Frame, sim_at: Instant, queue: &wgpu::Queue) {
        if !self.trace.enabled {
            return;
        }
        frame.at_ms = self.trace.ms();
        let submit_at = Instant::now();
        let completion = frame.frame == 0 || !self.pending.is_empty();
        for (sequence, source, received) in self.pending.drain(..) {
            self.inputs.push(Input {
                sequence,
                source,
                received_ms: received.duration_since(self.trace.start).as_secs_f64() * 1000.,
                frame: frame.frame,
                event_to_sim_ms: sim_at.saturating_duration_since(received).as_secs_f64() * 1000.,
                event_to_submit_ms: submit_at.duration_since(received).as_secs_f64() * 1000.,
            });
        }
        if completion {
            let completions = self.completions.clone();
            let start = self.trace.start;
            let index = frame.frame;
            queue.on_submitted_work_done(move || {
                let now = Instant::now();
                let mut c = completions.lock().unwrap();
                if c.len() < 4096 {
                    c.push(Completion {
                        frame: index,
                        at_ms: now.duration_since(start).as_secs_f64() * 1000.,
                        submit_to_completion_ms: now.duration_since(submit_at).as_secs_f64()
                            * 1000.,
                    });
                }
            });
        }
        if self.frames.len() < 216_000 {
            self.frames.push(frame);
        } else {
            self.dropped_frames += 1;
        }
    }
    pub fn play_sample_due(&self) -> bool {
        // Reserve room for the final measurement.
        self.trace.enabled && self.memories.len() < 255 && self.trace.ms() >= self.next_memory_ms
    }
    pub fn memory(
        &mut self,
        label: &str,
        renderer: &sop_render::Renderer,
        host_hdr_texture_bytes: u64,
        city: Option<sop_world::streaming::Counts>,
    ) {
        if !self.trace.enabled || self.memories.len() >= 256 {
            return;
        }
        self.next_memory_ms = self.trace.ms() + 10_000.;
        let allocator = renderer.device.generate_allocator_report();
        let trace_capacity_bytes = self.frames.capacity() * std::mem::size_of::<Frame>()
            + self.gpu.capacity() * std::mem::size_of::<GpuSample>()
            + self.source_gpu.capacity() * std::mem::size_of::<SourceGpuSample>();
        // Renderer totals include its source Grade48 and shared lighting, but
        // not the host-owned HDR color/depth target or native surface buffers.
        self.marker("host_hdr_texture_memory", json!({"phase":label,"host_hdr_texture_bytes":host_hdr_texture_bytes,"renderer_and_hdr_texture_bytes":renderer.retained_texture_bytes()+host_hdr_texture_bytes}));
        self.memories.push(json!({
            "phase": label, "at_ms": self.trace.ms(), "process": process_memory(), "city": city,
            "trace_capacity_bytes": trace_capacity_bytes,
            "retained_buffer_bytes": renderer.retained_buffer_bytes(),
            "retained_texture_bytes": renderer.retained_texture_bytes(),
            "lighting_buffer_bytes": renderer.retained_lighting_buffer_bytes(),
            "lighting_texture_bytes": renderer.retained_lighting_texture_bytes(),
            "atmosphere_buffer_bytes": renderer.retained_atmosphere_buffer_bytes(),
            "atmosphere_texture_bytes": renderer.retained_atmosphere_texture_bytes(),
            "actor_texture_gpu_bytes": renderer.retained_actor_texture_bytes(),
            "hatch_texture_gpu_bytes": renderer.retained_hatch_texture_bytes(),
            "tunnel_texture_gpu_bytes": renderer.retained_tunnel_texture_bytes(),
            "gpu_allocator": allocator.map(|a|json!({"allocated_bytes":a.total_allocated_bytes,
                "reserved_bytes":a.total_reserved_bytes,"allocation_count":a.allocations.len(),"blocks":a.blocks.len()}))
        }));
    }
    pub fn write(&self, path: &Path, metadata: Value) -> anyhow::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut writer = BufWriter::with_capacity(256 * 1024, std::fs::File::create(path)?);
        self.write_to(&mut writer, metadata)?;
        writer.flush()?;
        Ok(())
    }
    fn write_to(&self, writer: impl Write, metadata: Value) -> serde_json::Result<()> {
        // Long journeys can contain hundreds of MB of frame data. Serialize
        // borrowed slices once without a JSON tree or a second output buffer.
        #[derive(Serialize)]
        struct Report<'a> {
            schema: u32,
            metadata: Value,
            startup: &'a Mutex<Vec<Span>>,
            events: &'a [Value],
            memory: &'a [Value],
            inputs: &'a [Input],
            gpu_completions: &'a Mutex<Vec<Completion>>,
            frames: &'a Rows<Frame>,
            gpu_samples: &'a Rows<GpuSample>,
            source_gpu_samples: &'a Rows<SourceGpuSample>,
            dropped_frames: u64,
            dropped_gpu_samples: u64,
            dropped_inputs: u64,
            summary: Value,
        }
        let values = |get: fn(&Frame) -> f64| {
            if !self.detailed {
                Value::Null
            } else {
                summary(&self.frames.iter().map(get).collect::<Vec<_>>())
            }
        };
        let report = Report {
            schema: 1,
            metadata,
            startup: &self.trace.spans,
            events: &self.events,
            memory: &self.memories,
            inputs: &self.inputs,
            gpu_completions: &self.completions,
            frames: &self.frames,
            gpu_samples: &self.gpu,
            source_gpu_samples: &self.source_gpu,
            dropped_frames: self.dropped_frames,
            dropped_gpu_samples: self.dropped_gpu_samples,
            dropped_inputs: self.dropped_inputs,
            summary: json!({
                "interval_ms": summary(&self.frames.iter().filter(|f| f.interval_valid).map(|f| f.interval_ms).collect::<Vec<_>>()),
                "driver_ms": values(|f| f.driver_ms),
                "stream_install_ms": values(|f| f.stream_install_ms),
                "simulation_ms": values(|f| f.simulation_ms),
                "extraction_ms": values(|f| f.extraction_ms),
                "audio_ms": values(|f| f.audio_ms),
                "acquire_ms": values(|f| f.acquire_ms),
                "encoding_ms": values(|f| f.draw.encode_ms),
                "submit_ms": values(|f| f.draw.submit_ms),
                "present_ms": values(|f| f.present_ms),
                "cpu_work_ms": values(|f| f.cpu_work_ms),
                "gpu_scene_ms": summary(&self.gpu.iter().map(|s| s.scene_ms).collect::<Vec<_>>()),
                "gpu_hud_ms": summary(&self.gpu.iter().filter_map(|s| s.hud_ms).collect::<Vec<_>>()),
                "source_hdr_scene_ms": summary(&self.source_gpu.iter().map(|s| s.hdr_scene_ms).collect::<Vec<_>>()),
                "source_output_hud_ms": summary(&self.source_gpu.iter().map(|s| s.output_hud_ms).collect::<Vec<_>>()),
            }),
        };
        serde_json::to_writer(writer, &report)
    }
}
pub fn elapsed(clock: Option<Instant>) -> f64 {
    clock
        .map(|t| t.elapsed().as_secs_f64() * 1000.)
        .unwrap_or(0.)
}
pub fn summary(values: &[f64]) -> Value {
    let mut v: Vec<_> = values
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v >= 0.)
        .collect();
    v.sort_by(f64::total_cmp);
    if v.is_empty() {
        return Value::Null;
    }
    let at = |q: f64| v[((v.len() - 1) as f64 * q).ceil() as usize];
    json!({"count":v.len(),"mean":v.iter().sum::<f64>()/v.len()as f64,"p50":at(0.5),"p95":at(0.95),"p99":at(0.99),"max":v.last(),"over_50_ms":v.iter().filter(|&&v|v>50.).count(),"over_100_ms":v.iter().filter(|&&v|v>100.).count()})
}
#[cfg(windows)]
fn process_memory() -> Value {
    #[repr(C)]
    #[derive(Default)]
    struct Memory {
        cb: u32,
        faults: u32,
        peak_working: usize,
        working: usize,
        peak_paged: usize,
        paged: usize,
        peak_nonpaged: usize,
        nonpaged: usize,
        pagefile: usize,
        peak_pagefile: usize,
        private: usize,
    }
    #[repr(C)]
    #[derive(Default)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
        fn GetProcessTimes(
            process: *mut std::ffi::c_void,
            created: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
    }
    #[link(name = "psapi")]
    unsafe extern "system" {
        fn GetProcessMemoryInfo(
            process: *mut std::ffi::c_void,
            memory: *mut Memory,
            cb: u32,
        ) -> i32;
    }
    let mut m = Memory {
        cb: std::mem::size_of::<Memory>() as u32,
        ..Default::default()
    };
    let (mut c, mut e, mut k, mut u) = (
        FileTime::default(),
        FileTime::default(),
        FileTime::default(),
        FileTime::default(),
    );
    // Read-only process counters; the pseudo handle needs no CloseHandle.
    unsafe {
        let process = GetCurrentProcess();
        if GetProcessMemoryInfo(process, &mut m, std::mem::size_of::<Memory>() as u32) == 0 {
            return Value::Null;
        }
        let cpu = if GetProcessTimes(process, &mut c, &mut e, &mut k, &mut u) != 0 {
            Some(
                (((k.high as u64) << 32 | k.low as u64) + ((u.high as u64) << 32 | u.low as u64))
                    as f64
                    / 10_000.,
            )
        } else {
            None
        };
        json!({"working_set_bytes":m.working,"peak_working_set_bytes":m.peak_working,"private_bytes":m.private,"cpu_total_ms":cpu})
    }
}
#[cfg(not(windows))]
fn process_memory() -> Value {
    Value::Null
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_trace_keeps_previous_rows_in_place_and_serializes_in_order() {
        let mut rows = Rows(Vec::new());
        assert_eq!(rows.len(), 0);
        assert_eq!(json!(rows), json!([]));
        rows.push(0usize);
        let first = rows.iter().next().unwrap() as *const usize;
        let n = 2 * Rows::<usize>::PAGE + 1;
        for i in 1..n { rows.push(i); }
        assert_eq!(rows.len(), n);
        assert_eq!(rows.iter().next().unwrap() as *const usize, first);
        assert_eq!(json!(rows), json!((0..n).collect::<Vec<_>>()));
    }

    #[test]
    fn held_controls_do_not_repeat_edges_or_transfer_between_modes() {
        let input = Controls {
            aim: Some(Aim { h: 1.2, mag: 0.8 }),
            throttle: 0.5,
            steer: -0.75,
            handbrake: true,
            jump: true,
            ..Default::default()
        };
        let walk = Axes::from_input(input, false, None).unwrap();
        let drive = Axes::from_input(input, true, None).unwrap();
        let mut out = Controls::default();
        assert!(!walk.apply(true, None, &mut out));
        assert!(!drive.apply(false, None, &mut out));
        assert!(out.aim.is_none() && !out.handbrake && !out.jump);
        assert!(walk.apply(false, None, &mut out));
        assert_eq!(out.aim.unwrap().h, 1.2);
        assert_eq!(out.throttle, 0.);
        assert!(!out.jump && !out.handbrake);
        let mut out = Controls::default();
        assert!(drive.apply(true, None, &mut out));
        assert_eq!((out.throttle, out.steer), (0.5, -0.75));
        assert!(out.aim.is_none() && out.handbrake && !out.jump);
        assert!(Axes::from_input(Controls::default(), false, None).is_none());
        let mut out = Controls::default();
        let cab = Some((2, 81));
        let tram = Axes::from_input(input, false, cab).unwrap();
        assert!(!drive.apply(false, cab, &mut out));
        assert!(!walk.apply(false, cab, &mut out));
        assert!(!tram.apply(false, None, &mut out));
        assert!(!tram.apply(true, None, &mut out));
        assert!(!tram.apply(false, Some((3, 81)), &mut out));
        assert!(!tram.apply(false, Some((2, 82)), &mut out));
        assert_eq!(out.throttle, 0.);
        assert!(tram.apply(false, cab, &mut out));
        assert_eq!((out.throttle, out.steer), (0.5, 0.));
        assert!(out.aim.is_none() && out.handbrake && !out.jump);
    }

    #[test]
    fn borrowed_report_preserves_the_trace_and_separate_gpu_streams() {
        let mut p = Profiler::new(Arc::new(Trace::new(true)), true);
        p.trace.span("startup", Instant::now(), Some(9));
        p.marker("visit", json!(5));
        p.memories.push(json!({"phase":"play"}));
        p.frames.push(Frame { frame: 17, interval_valid: true, interval_ms: 12.5,
            physics_step: Some(84), simulation_wait: Some("city"), ..Default::default() });
        p.gpu.push(GpuSample { frame: 17, scene_ms: 1., hud_ms: None, readback_latency_ms: 0. });
        p.source_gpu.push(SourceGpuSample {
            frame: 17, profile: sop_render::source_scene::SourceProfile::BaseLightingAtmosphereNoPost,
            hdr_scene_ms: 2., output_hud_ms: 0.1, timeline: None, readback_latency_ms: 1.,
        });
        let mut bytes = vec![];
        p.write_to(&mut bytes, json!({"journey":true})).unwrap();
        let r: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(r["schema"], 1);
        assert_eq!(r["metadata"]["journey"], true);
        assert_eq!(r["startup"][0]["bytes"], 9);
        assert_eq!(r["events"][0]["value"], 5);
        assert_eq!(r["memory"], json!(p.memories));
        assert_eq!(r["frames"], json!(p.frames));
        assert_eq!(r["gpu_samples"], json!(p.gpu));
        assert_eq!(r["source_gpu_samples"], json!(p.source_gpu));
        assert_eq!(r["summary"]["interval_ms"]["p95"], 12.5);
        assert_eq!(r["summary"]["gpu_scene_ms"]["mean"], 1.);
        assert_eq!(r["summary"]["source_hdr_scene_ms"]["mean"], 2.);
        assert!(r["summary"]["gpu_hud_ms"].is_null());
        assert!(p.write_to(&mut [0u8; 8][..], Value::Null).is_err());
    }
    #[test]
    fn percentiles_keep_stalls_and_empty_is_missing() {
        assert!(summary(&[]).is_null());
        let s = summary(&[1., 2., 3., 100., 120., f64::NAN]);
        assert_eq!(s["count"], 5);
        assert_eq!(s["p99"], 120.);
        assert_eq!(s["over_50_ms"], 2);
        assert_eq!(s["over_100_ms"], 1);
    }
    #[test]
    fn pre_submission_redraws_are_charged_once_to_the_next_frame() {
        let p = Profiler::new(Arc::new(Trace::new(true)), true);
        let mut sample = Frame::default();
        for _ in 0..3 {
            let mut work = p.redraw().unwrap();
            work.began -= std::time::Duration::from_millis(8);
            work.acquire_ms = 3.;
        }
        p.redraw().unwrap().record(&mut sample);
        assert!(sample.unpresented_work_ms >= 15.);
        assert_eq!(sample.unpresented_redraws, 3);
        assert_eq!(sample.unpresented_acquire_ms, 9.);
        assert!(sample.redraw_work_ms.unwrap() >= sample.unpresented_work_ms);
        p.redraw().unwrap().record(&mut sample);
        assert_eq!(sample.unpresented_redraws, 0);
        assert_eq!(sample.unpresented_work_ms, 0.);
        assert_eq!(sample.unpresented_acquire_ms, 0.);
        assert!(Profiler::new(Arc::new(Trace::new(true)), false).redraw().is_none());
    }
    #[test]
    fn diagnostic_buffers_have_hard_limits() {
        let mut p = Profiler::new(Arc::new(Trace::new(true)), true);
        for _ in 0..100 {
            p.input("test");
        }
        assert_eq!(p.pending.len(), 64);
        assert_eq!(p.dropped_inputs, 36);
        let sample = GpuSample {
            frame: 0,
            scene_ms: 1.,
            hud_ms: None,
            readback_latency_ms: 0.,
        };
        p.collect_gpu(vec![sample.clone(); 215_999]);
        p.collect_gpu(vec![sample; 3]);
        assert_eq!(p.gpu.len(), 216_000);
        assert_eq!(p.dropped_gpu_samples, 2);
        let source = SourceGpuSample {
            frame: 7,
            profile: sop_render::source_scene::SourceProfile::BaseLightingAtmosphereNoPost,
            hdr_scene_ms: 2.,
            output_hud_ms: 0.1,
            timeline: None,
            readback_latency_ms: 1.,
        };
        p.collect_source_gpu(vec![source.clone()]);
        assert_eq!(p.source_gpu.len(), 0);
        assert_eq!(p.dropped_gpu_samples, 3);
        p.gpu.0.last_mut().unwrap().pop();
        p.collect_source_gpu(vec![source; 2]);
        assert_eq!(p.source_gpu.len(), 1);
        assert_eq!(p.source_gpu.iter().next().unwrap().frame, 7);
        assert_eq!(p.gpu.len() + p.source_gpu.len(), 216_000);
        assert_eq!(p.dropped_gpu_samples, 4);
    }
}
