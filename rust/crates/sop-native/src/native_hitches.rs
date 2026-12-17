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
                self.counts[w.parts.cause(w.interval)] += 1;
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
    session: u64,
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
    pub fn submitted(&mut self, device: u64, id: (u64, u64)) {
        self.parts.submission = Some((device, id.0, id.1));
    }
    pub fn finish(mut self, stats: &mut Statistics, scene: u32, joined: u64) {
        let Some(s) = stats.session.as_mut().filter(|s| s.nonce == self.session) else {
            return;
        };
        let now = Instant::now();
        if let Some((start, before)) = self.render_start {
            self.parts.drawing = now.duration_since(start).as_secs_f64() * 1000.;
            self.parts.built = before != sop_render::pipeline_builds::count();
        }
        self.parts.work = now.duration_since(self.begin).as_secs_f64() * 1000.;
        let h = &mut s.totals.hitches;
        self.parts.joined = h
            .joined
            .replace((scene, joined))
            .is_some_and(|(old, n)| scene == old && joined != n);
        h.previous = Some(self.parts);
    }
}
impl Statistics {
    pub fn begin_measure(
        &mut self,
        ready: bool,
        now: Instant,
        dt: f64,
        device: u64,
        metrics: Option<&Metrics>,
    ) -> Option<Measure> {
        let s = self.session.as_mut()?;
        let h = &mut s.totals.hitches;
        if !ready {
            h.previous = None;
            h.joined = None;
            return None;
        }
        h.begin(now, dt * 1000., device, metrics);
        Some(Measure {
            session: s.nonce,
            begin: now,
            tile_start: None,
            render_start: None,
            parts: Parts::default(),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
