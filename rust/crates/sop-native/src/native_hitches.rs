//! src/hitches.ts attributes each interval to the previous frame. Native
//! has no browser script observer. Keep unmeasured gaps unknown.
use super::Statistics;
use crate::native_auto_metrics::Metrics;
use std::time::{Duration, Instant};

const KEYS: [&str; 8] = [
    "hitchShaders",
    "hitchTiles",
    "hitchDrawing",
    "hitchGame",
    "hitchScripts",
    "hitchGpu",
    "hitchWaiting",
    "hitchUnknown",
];
#[derive(Default, Clone, Copy)]
struct Parts {
    work: f64,
    tiles: f64,
    drawing: f64,
    joined: bool,
    built: bool,
    gpu: f64,
    submission: Option<(u64, u64, u64)>,
}
impl Parts {
    fn cause(self, interval: f64) -> usize {
        let enough = interval * 0.4;
        let mut times = [0., self.tiles, 0., self.work - self.tiles - self.drawing];
        times[if self.built {
            0
        } else if self.joined {
            1
        } else {
            2
        }] += self.drawing;
        let mut best = None;
        for (i, &ms) in times.iter().enumerate() {
            if ms >= enough && best.is_none_or(|j| ms > times[j]) {
                best = Some(i);
            }
        }
        best.unwrap_or(if self.gpu >= enough { 5 } else { 7 })
    }
}
struct Waiting {
    at: Instant,
    interval: f64,
    parts: Parts,
}
#[derive(Default)]
pub(super) struct Hitches {
    previous: Option<Parts>,
    joined: Option<(u32, u64)>,
    // At most ten intervals longer than 100ms can end in one second.
    waiting: [Option<Waiting>; 12],
    counts: [u64; 8],
    recent: std::collections::VecDeque<(Instant, f64, &'static str)>,
}
impl Hitches {
    pub(super) fn write(&self, frames: &mut serde_json::Value) {
        for (key, n) in KEYS.into_iter().zip(self.counts) {
            frames[key] = n.into();
        }
    }
    fn begin(&mut self, now: Instant, interval: f64, device: u64, metrics: Option<&Metrics>) {
        for row in &mut self.waiting {
            let Some(w) = row else { continue };
            if now.saturating_duration_since(w.at) > Duration::from_secs(1) {
                let cause = w.parts.cause(w.interval);
                self.counts[cause] += 1;
                if self.recent.len() == 8 {
                    self.recent.pop_front();
                }
                self.recent.push_back((w.at, w.interval, &KEYS[cause][5..]));
                *row = None;
            }
        }
        if let Some(parts) = self.previous.take()
            && interval > 100.
            && interval <= 2000.
            && let Some(slot) = self.waiting.iter_mut().find(|r| r.is_none())
        {
            *slot = Some(Waiting {
                at: now,
                interval,
                parts,
            });
        }
        for w in self.waiting.iter_mut().flatten() {
            if let Some((id, epoch, frame)) = w.parts.submission
                && id == device
                && let Some(ms) = metrics.and_then(|m| m.ack(epoch, frame))
            {
                w.parts.gpu = ms;
                w.parts.submission = None;
            }
        }
    }
}

pub(crate) struct Measure {
    session: Option<u64>,
    local: Option<(Weak<Ring>, usize)>,
    begin: Instant,
    tile_start: Option<Instant>,
    render_start: Option<(Instant, u64)>,
    parts: Parts,
}
impl Measure {
    pub fn tiles(&mut self) {
        self.tile_start = Some(Instant::now());
    }
    pub fn installed(&mut self) {
        if let Some(t) = self.tile_start.take() {
            self.parts.tiles = t.elapsed().as_secs_f64() * 1000.;
        }
    }
    pub fn render(&mut self) {
        self.render_start = Some((Instant::now(), sop_render::pipeline_builds::count()));
    }
    pub fn submitted(&mut self, device: u64, id: (u64, u64)) -> Option<Ack> {
        self.parts.submission = Some((device, id.0, id.1));
        self.local.as_ref().map(|(ring, slot)| Ack {
            ring: ring.clone(),
            slot: *slot,
            at: self.begin,
            sent: Instant::now(),
        })
    }
    pub fn finish(mut self, stats: &mut Statistics, scene: u32, joined: u64) {
        let now = Instant::now();
        if let Some((start, before)) = self.render_start {
            self.parts.drawing = now.duration_since(start).as_secs_f64() * 1000.;
            self.parts.built = before != sop_render::pipeline_builds::count();
        }
        self.parts.work = now.duration_since(self.begin).as_secs_f64() * 1000.;
        if let Some((_, slot)) = self.local
            && let Some(s) = stats.local.ring.lock().unwrap().get_mut(slot)
            && s.at == self.begin
        {
            s.work = self.parts.work as f32;
        }
        let finish = |h: &mut Hitches| {
            let mut parts = self.parts;
            parts.joined = h
                .joined
                .replace((scene, joined))
                .is_some_and(|(old, n)| scene == old && joined != n);
            h.previous = Some(parts);
        };
        if self.local.is_some() {
            finish(&mut stats.local.hitches);
        }
        if let Some(s) = stats
            .session
            .as_mut()
            .filter(|s| Some(s.nonce) == self.session)
        {
            finish(&mut s.totals.hitches);
        }
    }
}
impl Statistics {
    pub fn begin_measure(
        &mut self,
        ready: bool,
        paused: bool,
        now: Instant,
        dt: f64,
        device: u64,
        metrics: Option<&Metrics>,
    ) -> Option<Measure> {
        // Keep the raw wall interval in the local log, even above the two-second
        // statistics cutoff. Match the PREVIOUS submission only. A missing
        // queue callback is unknown, never a zero or an inferred GPU stall.
        if ready && !paused && dt > 0.100 {
            let previous = self.local.hitches.previous;
            let queue_ms = previous.and_then(|parts| parts.submission)
                .filter(|&(id, _, _)| id == device)
                .and_then(|(_, epoch, frame)| metrics?.ack(epoch, frame));
            tracing::warn!(
                interval_ms = dt * 1000.,
                previous_work_ms = previous.map(|p| p.work),
                stream_install_ms = previous.map(|p| p.tiles),
                draw_present_ms = previous.map(|p| p.drawing),
                pipeline_built = previous.map(|p| p.built),
                tiles_joined = previous.map(|p| p.joined),
                queue_ack_ms = queue_ms,
                "slow gameplay frame"
            );
        }
        let begin = |h: &mut Hitches, active: bool| {
            if active {
                h.begin(now, dt * 1000., device, metrics);
            } else {
                h.previous = None;
                h.joined = None;
            }
        };
        if let Some(s) = self.session.as_mut() {
            begin(&mut s.totals.hitches, ready);
        }
        let playing = ready && !paused;
        begin(&mut self.local.hitches, playing);
        if !ready || (!playing && self.session.is_none()) {
            return None;
        }
        let local = if playing {
            self.local
                .record(now, dt)
                .map(|i| (Arc::downgrade(&self.local.ring), i))
        } else {
            None
        };
        Some(Measure {
            session: self.session.as_ref().map(|s| s.nonce),
            local,
            begin: now,
            tile_start: None,
            render_start: None,
            parts: Parts::default(),
        })
    }
}

// Local frame history for an explicit feedback export. Never serialized
// by Totals::flush, including when anonymous statistics are enabled.
use std::{
    collections::VecDeque,
    fmt::Write as _,
    sync::{Arc, Mutex, Weak},
};
const MOST: usize = 60 * 240;
struct Sample {
    at: Instant,
    interval: f32,
    work: f32,
    gpu: f32,
}
type Ring = Mutex<Vec<Sample>>;
type Loss = (Instant, String, Option<(usize, usize)>);
#[derive(Default)]
pub(super) struct History {
    origin: Option<Instant>,
    all: super::Frames,
    ring: Arc<Ring>,
    hitches: Hitches,
    tiers: VecDeque<(Instant, &'static str)>,
    losses: VecDeque<Loss>,
}
pub(crate) struct Ack {
    ring: Weak<Ring>,
    slot: usize,
    at: Instant,
    sent: Instant,
}
impl Ack {
    pub fn complete(self, now: Instant) {
        if let Some(ring) = self.ring.upgrade()
            && let Some(s) = ring.lock().unwrap().get_mut(self.slot)
            && s.at == self.at
        {
            s.gpu = now.saturating_duration_since(self.sent).as_secs_f32() * 1000.;
        }
    }
}
impl History {
    fn record(&mut self, now: Instant, dt: f64) -> Option<usize> {
        if !(dt > 0. && dt <= 2.) {
            return None;
        }
        let mut rows = self.ring.lock().unwrap();
        if rows.is_empty() {
            rows.reserve_exact(MOST);
        }
        let slot = (self.all.count % MOST as u64) as usize;
        let sample = Sample {
            at: now,
            interval: (dt * 1000.) as f32,
            work: f32::NAN,
            gpu: f32::NAN,
        };
        if slot == rows.len() {
            rows.push(sample);
        } else {
            rows[slot] = sample;
        }
        self.all.add(dt * 1000., dt);
        Some(slot)
    }
}
fn ms(v: f32) -> String {
    if v < 10. {
        format!("{v:.1}")
    } else {
        v.round().to_string()
    }
}
fn spread(values: &mut [f32]) -> [String; 4] {
    values.sort_unstable_by(f32::total_cmp);
    [0.5, 0.95, 0.99, 1.]
        .map(|q| ms(values[((q * values.len() as f64) as usize).min(values.len() - 1)]))
}
impl Statistics {
    pub fn feedback_level(&mut self, now: Instant, tier: &'static str) {
        self.local.origin.get_or_insert(now);
        let levels = &mut self.local.tiers;
        if levels.back().is_none_or(|v| v.1 != tier) {
            if levels.len() == 8 {
                levels.remove(1);
            }
            levels.push_back((now, tier));
        }
    }
    pub fn graphics_lost(&mut self, reason: &str, memory: Option<(usize, usize)>) {
        let now = Instant::now();
        self.local.origin.get_or_insert(now);
        let losses = &mut self.local.losses;
        if losses.len() == 3 {
            losses.pop_front();
        }
        losses.push_back((now, reason.chars().take(200).collect(), memory));
    }
    pub fn feedback_report(&self, now: Instant) -> String {
        let log = &self.local;
        let sec = |at: Instant| {
            at.saturating_duration_since(log.origin.unwrap_or(now))
                .as_secs_f64()
                .round() as u64
        };
        let mut out = String::new();
        let all = &log.all;
        let (mut frames, mut cpu, mut gpu) = (Vec::new(), Vec::new(), Vec::new());
        let (mut slow, mut stalls) = (0, 0);
        {
            let rows = log.ring.lock().unwrap();
            for s in rows
                .iter()
                .filter(|s| now.saturating_duration_since(s.at) <= Duration::from_secs(60))
            {
                frames.push(s.interval);
                if s.interval > 250. {
                    stalls += 1;
                } else if s.interval > 100. {
                    slow += 1;
                }
                if s.work.is_finite() {
                    cpu.push(s.work);
                }
                if s.gpu.is_finite() {
                    gpu.push(s.gpu);
                }
            }
        }
        if all.count == 0 {
            out.push_str("No play frames yet\n");
        } else {
            if frames.is_empty() {
                out.push_str("No play frames in the last minute\n");
            } else {
                let [mid, p95, p99, max] = spread(&mut frames);
                let _ = writeln!(
                    out,
                    "Last minute, {} frames, median {mid} ms, p95 {p95}, p99 {p99}, slowest {max}, {slow} hitches, {stalls} stalls",
                    frames.len()
                );
                for (name, values) in [("Main thread", &mut cpu), ("GPU queue", &mut gpu)] {
                    if values.is_empty() {
                        continue;
                    }
                    let [mid, p95, _, _] = spread(values);
                    let _ = writeln!(out, "{name} median {mid} ms, p95 {p95} ms");
                }
            }
            let _ = writeln!(
                out,
                "Session, {} s of play, {} frames, median {} ms, p95 {} ms, {} hitches over 100 ms, {} stalls over 250 ms",
                all.seconds.round(),
                all.count,
                all.percentile(0.5),
                all.percentile(0.95),
                all.hitches,
                all.stalls
            );
            for &(at, d, cause) in log.hitches.recent.iter().rev() {
                let _ = writeln!(out, "{} s, {} ms stutter ({})", sec(at), d.round(), cause);
            }
        }
        for &(at, tier) in &log.tiers {
            let _ = writeln!(out, "{} s, graphics level {tier}", sec(at));
        }
        if log.losses.is_empty() {
            out.push_str("No graphics device loss observed");
        }
        for (at, reason, memory) in &log.losses {
            let _ = write!(out, "{} s, graphics device lost ({reason})", sec(*at));
            if let Some((used, limit)) = memory {
                let _ = write!(out, ", streamed GPU bytes {used} of {limit}");
            }
            out.push('\n');
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_frames_do_not_enable_upload_or_accept_a_recycled_gpu_slot() {
        let mut stats = Statistics::default();
        let start = Instant::now();
        stats.feedback_level(start, "low");
        assert!(
            stats
                .begin_measure(true, true, start, 0.2, 0, None)
                .is_none()
        );
        let mut first = stats
            .begin_measure(true, false, start, 0.101, 0, None)
            .unwrap();
        let ack = first.submitted(0, (0, 1)).unwrap();
        for n in 1..=MOST {
            stats
                .local
                .record(start + Duration::from_millis(n as u64), 0.001);
        }
        ack.complete(start + Duration::from_secs(30));
        let report = stats.feedback_report(start + Duration::from_secs(31));
        assert!(report.contains("14400 frames") && report.contains("14401 frames"));
        assert!(!report.contains("GPU queue") && stats.session.is_none());
        assert!(
            stats
                .feedback_report(start + Duration::from_secs(76))
                .contains("No play frames in")
        );
    }
    #[test]
    fn source_cause_priority_and_settle() {
        let mut p = Parts {
            work: 200.,
            tiles: 90.,
            drawing: 90.,
            gpu: 190.,
            ..Default::default()
        };
        assert_eq!(p.cause(200.), 1);
        p.built = true;
        assert_eq!(p.cause(200.), 0);
        p.built = false;
        p.joined = true;
        assert_eq!(p.cause(300.), 1);
        p.joined = false;
        assert_eq!(p.cause(300.), 5);
        let mut h = Hitches {
            previous: Some(p),
            ..Default::default()
        };
        let now = Instant::now();
        h.begin(now, 300., 0, None);
        h.begin(now + Duration::from_secs(1), 15., 0, None);
        assert_eq!(h.counts[5], 0);
        h.begin(now + Duration::from_millis(1001), 15., 0, None);
        assert_eq!(h.counts[5], 1);
    }
}
