//! Native host for the Source picker's pictures (characters.ts pickCharacter):
//! the cast's authored heads on its fifteen tiles and the one in view large,
//! as the browser poster draws them. Pure state and layout; the App owns the
//! workers, the CPU credit and the renderer (native_character_portraits_main).
//!
//! Source: the dialog's heads load when it is first built (`box ??= build()`)
//! and stay for the page; the large picture follows the focused/pointed tile
//! (`big.src = bigOf(c)`, the latest wins) and is hidden until it has loaded;
//! someone new each game shows "?". Here the heads load once per start screen
//! when the picker first opens, at most one large decode runs (a stale one is
//! dropped, never shown), every result carries the generation it was asked in
//! and anything from before a release is dropped with its credit.
use sop_app::character::{self, Character, Picker};
use sop_render::portraits::{self as pictures, Fill, Quad, Rgba};

/// Consecutive frames a job may wait for its CPU credit (about ten seconds at
/// 60 Hz); then that picture stays absent and the error is said in status.
pub const MAX_DEFERRALS: u32 = 600;
/// Heads uploaded per frame (262,144 bytes each).
pub const HEADS_PER_FRAME: usize = 7;
/// CPU credit per job, reserved before its worker starts and held until its
/// pictures are on the renderer (or dropped): every decoded picture the job
/// keeps, plus one file's encoded bytes and bleed mask (files decode one at a
/// time). Heads 3,801,088 B; large 2,962,144 B.
pub const HEADS_CREDIT: usize = pictures::SLOTS as usize * pictures::HEAD_CPU_BYTES
    + pictures::Kind::Head.decode_scratch_bytes();
pub const LARGE_CREDIT: usize =
    pictures::LARGE_CPU_BYTES + pictures::Kind::Large.decode_scratch_bytes();
/// Bytes handed to the queue in one frame at most (transient staging that
/// wgpu frees after submission): a bounded batch of heads, one large
/// portrait and the full quad buffer.
pub const MAX_FRAME_UPLOAD_BYTES: u64 = (HEADS_PER_FRAME * pictures::HEAD_CPU_BYTES
    + pictures::LARGE_CPU_BYTES) as u64
    + pictures::INSTANCE_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    /// All fourteen heads (Source headOf), in AVATARS order.
    Heads,
    /// Source bigOf(c).
    Large(u8),
}
impl Job {
    pub fn credit(self) -> usize {
        match self {
            Self::Heads => HEADS_CREDIT,
            Self::Large(_) => LARGE_CREDIT,
        }
    }
    /// The Source asset paths this job reads, with their picture kind.
    pub fn paths(self) -> Vec<(u8, String, pictures::Kind)> {
        match self {
            Self::Heads => (0..pictures::SLOTS)
                .map(|n| (n, character::head(n), pictures::Kind::Head))
                .collect(),
            Self::Large(n) => vec![(n, character::portrait(n), pictures::Kind::Large)],
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub generation: u64,
    pub job: Job,
}
/// A worker's finished job, with the credit that funded it.
pub struct Decoded<C> {
    pub generation: u64,
    pub job: Job,
    pub images: Vec<(u8, Result<Rgba, String>)>,
    pub credit: C,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize)]
#[serde(rename_all = "snake_case")]
enum Heads {
    #[default]
    Wanted,
    Loading,
    Done,
}

pub struct Portraits<C> {
    generation: u64,
    /// The renderer's picture resources exist (prepared for this screen).
    prepared: bool,
    /// Preparing them failed: the picker stays text-only, said in status.
    unavailable: Option<String>,
    heads: Heads,
    large_loading: Option<u8>,
    large_failed: Option<u8>,
    /// Decoded and awaiting upload, with the credit that funded them.
    pending_heads: Vec<(u8, Rgba)>,
    heads_credit: Option<C>,
    pending_large: Option<(u8, Rgba, C)>,
    /// On the renderer now.
    resident_heads: u16,
    resident_large: Option<u8>,
    failed_heads: u16,
    deferred: u32,
    error: Option<String>,
    /// Tile size the last layout found room for (0: text-only fallback).
    tile: f32,
    pointer_tiles:[Option<[f32;4]>;15],
    pointer_published:bool,
    /// Workers running and the credit they hold, of any generation: a release
    /// does not reset these, so a cancelled job's credit stays counted (old
    /// beside new) until its late result arrives and drops it.
    workers: u32,
    worker_bytes: usize,
}
impl<C> Default for Portraits<C> {
    fn default() -> Self {
        Self {
            workers: 0,
            worker_bytes: 0,
            generation: 0,
            prepared: false,
            unavailable: None,
            heads: Heads::Wanted,
            large_loading: None,
            large_failed: None,
            pending_heads: Vec::new(),
            heads_credit: None,
            pending_large: None,
            resident_heads: 0,
            resident_large: None,
            failed_heads: 0,
            deferred: 0,
            error: None,
            tile: 0.,
            pointer_tiles:[None;15],pointer_published:false,
        }
    }
}
impl<C> Portraits<C> {
    pub fn pointer_presented(&mut self,accepted:bool){self.pointer_published=accepted;}
    pub fn pointer_rects(&self)->[Option<[f32;4]>;15]{if self.pointer_published{self.pointer_tiles}else{[None;15]}}
    pub fn pointer_tile(&self,x:f64,y:f64)->Option<usize>{
        if !self.pointer_published||!x.is_finite()||!y.is_finite(){return None;}
        self.pointer_tiles.iter().enumerate().rev().find_map(|(i,r)|r.filter(|r|x>=f64::from(r[0])&&y>=f64::from(r[1])&&x<f64::from(r[2])&&y<f64::from(r[3])).map(|_|i))
    }
    pub fn prepared(&self) -> bool {
        self.prepared
    }
    /// The renderer prepared (Ok) or refused (Err) the picture resources.
    pub fn set_prepared(&mut self, result: Result<(), String>) {
        match result {
            Ok(()) => self.prepared = true,
            Err(error) => self.unavailable = Some(error),
        }
    }
    /// Whether preparation should be attempted now.
    pub fn wants_preparation(&self) -> bool {
        !self.prepared && self.unavailable.is_none()
    }
    /// The start screen closed (or the renderer was replaced): every job in
    /// flight is cancelled by generation, pending pictures and their credit
    /// drop now, and the next screen starts again from the files.
    pub fn release(&mut self) {
        let generation = self.generation.wrapping_add(1);
        *self = Self {
            generation,
            workers: self.workers,
            worker_bytes: self.worker_bytes,
            ..Self::default()
        };
    }
    /// A funded worker starts `request`; its result must come back through
    /// `decoded` (whatever its generation by then).
    pub fn started(&mut self, request: Request) {
        self.workers += 1;
        self.worker_bytes += request.job.credit();
    }
    /// The next job to start for this picker, if any (one heads batch, one
    /// large decode at a time).
    pub fn request(&mut self, picker: Option<&Picker>) -> Option<Request> {
        let picker = picker?;
        if !self.prepared {
            return None;
        }
        if self.heads == Heads::Wanted {
            self.heads = Heads::Loading;
            return Some(self.make(Job::Heads));
        }
        let c = picker.shown()?;
        if self.large_loading.is_some()
            || self.resident_large == Some(c)
            || self.pending_large.as_ref().is_some_and(|(n, ..)| *n == c)
            || self.large_failed == Some(c)
        {
            return None;
        }
        self.large_loading = Some(c);
        Some(self.make(Job::Large(c)))
    }
    fn make(&self, job: Job) -> Request {
        Request {
            generation: self.generation,
            job,
        }
    }
    /// The job could not be funded this frame; retried next frame, until
    /// MAX_DEFERRALS consecutive refusals.
    pub fn defer(&mut self, request: Request) {
        if request.generation != self.generation {
            return;
        }
        self.deferred = self.deferred.saturating_add(1);
        let exhausted = self.deferred >= MAX_DEFERRALS;
        match request.job {
            Job::Heads => {
                self.heads = if exhausted {
                    Heads::Done
                } else {
                    Heads::Wanted
                };
                if exhausted {
                    self.failed_heads = (1 << pictures::SLOTS) - 1;
                }
            }
            Job::Large(c) => {
                self.large_loading = None;
                if exhausted {
                    self.large_failed = Some(c);
                }
            }
        }
        if exhausted {
            self.deferred = 0;
            self.error = Some("portrait CPU credit unavailable".into());
        }
    }
    /// A worker finished. Results from before a release drop here (with
    /// their credit); failures are kept per picture, never retried in a loop.
    pub fn decoded(&mut self, d: Decoded<C>) {
        self.workers = self.workers.saturating_sub(1);
        self.worker_bytes = self.worker_bytes.saturating_sub(d.job.credit());
        if d.generation != self.generation {
            return;
        }
        self.deferred = 0;
        match d.job {
            Job::Heads => {
                self.heads = Heads::Done;
                for (n, image) in d.images {
                    match image {
                        Ok(image) if n < pictures::SLOTS => self.pending_heads.push((n, image)),
                        Ok(_) => {}
                        Err(error) => {
                            self.failed_heads |= 1 << n;
                            self.error = Some(error);
                        }
                    }
                }
                self.heads_credit = (!self.pending_heads.is_empty()).then_some(d.credit);
            }
            Job::Large(c) => {
                if self.large_loading == Some(c) {
                    self.large_loading = None;
                }
                match d.images.into_iter().next() {
                    Some((n, Ok(image))) if n == c => {
                        self.pending_large = Some((c, image, d.credit))
                    }
                    Some((_, Err(error))) => {
                        self.large_failed = Some(c);
                        self.error = Some(error);
                    }
                    _ => {
                        self.large_failed = Some(c);
                        self.error = Some("large portrait job returned no picture".into());
                    }
                }
            }
        }
    }
    /// Move decoded pictures to the renderer: a bounded number of heads per
    /// frame, and the large one only if it is still the one in view (latest
    /// wins: a stale one is dropped unseen). Credit returns as CPU copies drop.
    /// `sink` receives AVATARS index and picture (its `kind` says the slot).
    pub fn upload(
        &mut self,
        shown: Character,
        mut sink: impl FnMut(u8, &Rgba) -> anyhow::Result<()>,
    ) {
        if !self.prepared {
            return;
        }
        let take = self.pending_heads.len().min(HEADS_PER_FRAME);
        for (n, image) in self.pending_heads.drain(..take) {
            match sink(n, &image) {
                Ok(()) => self.resident_heads |= 1 << n,
                Err(error) => {
                    self.failed_heads |= 1 << n;
                    self.error = Some(format!("{error:#}"));
                }
            }
        }
        if self.pending_heads.is_empty() {
            self.heads_credit = None;
        }
        if let Some((c, image, credit)) = self.pending_large.take() {
            if shown == Some(c) {
                match sink(c, &image) {
                    Ok(()) => self.resident_large = Some(c),
                    Err(error) => {
                        self.large_failed = Some(c);
                        self.error = Some(format!("{error:#}"));
                    }
                }
            }
            drop((image, credit));
        }
    }
    /// A presentation error (renderer refused quads), said in status.
    pub fn note(&mut self, error: String) {
        self.error = Some(error);
    }
    /// Held CPU bytes of decoded pictures awaiting upload.
    pub fn pending_bytes(&self) -> usize {
        self.pending_heads
            .iter()
            .map(|(_, i)| i.retained_bytes())
            .sum::<usize>()
            + self
                .pending_large
                .as_ref()
                .map_or(0, |(_, i, _)| i.retained_bytes())
    }
    /// CPU credit held for decoded pictures not yet on the renderer.
    pub fn held_credit_bytes(&self) -> usize {
        usize::from(self.heads_credit.is_some()) * HEADS_CREDIT
            + usize::from(self.pending_large.is_some()) * LARGE_CREDIT
    }
    /// Whether every picture this picker can show is on the renderer (or has
    /// failed, said in status).
    pub fn ready(&self, picker: &Picker) -> bool {
        let all = (1u16 << pictures::SLOTS) - 1;
        self.prepared
            && (self.resident_heads | self.failed_heads) == all
            && picker
                .shown()
                .is_none_or(|c| self.resident_large == Some(c) || self.large_failed == Some(c))
    }
    pub fn status(&self, picker: Option<&Picker>) -> serde_json::Value {
        let ids = |mask: u16| {
            (0..pictures::SLOTS)
                .filter(|n| mask & (1 << n) != 0)
                .map(|n| character::AVATARS[usize::from(n)])
                .collect::<Vec<_>>()
        };
        serde_json::json!({
            "prepared": self.prepared,
            "unavailable": self.unavailable,
            "generation": self.generation,
            "heads": self.heads,
            "heads_resident": self.resident_heads.count_ones(),
            "heads_failed": ids(self.failed_heads),
            "large": self.resident_large.map(|c| character::AVATARS[usize::from(c)]),
            "large_loading": self.large_loading.map(|c| character::AVATARS[usize::from(c)]),
            "large_failed": self.large_failed.map(|c| character::AVATARS[usize::from(c)]),
            "pending_bytes": self.pending_bytes(),
            "tile": self.tile,
            "ready": picker.is_some_and(|p| self.ready(p)),
            "error": self.error,
            "invoice": {
                "gpu_bytes": if self.prepared { pictures::GPU_BYTES } else { 0 },
                "workers": self.workers,
                "worker_credit_bytes": self.worker_bytes,
                "held_credit_bytes": self.held_credit_bytes(),
                "max_frame_upload_bytes": MAX_FRAME_UPLOAD_BYTES,
                "pointer_metadata_bytes_bound":320,
            },
        })
    }

    /// Source `.cp` poster for the open picker, beside the native text panel
    /// (whose rows stay the accessible list): the held city under the sky's
    /// 0.7, the dark wedge, the one in view large (or "?"), the paper stripe
    /// and red band, then the cast's tiles. `text` is the published HUD panel
    /// (columns, rows). Pictures not yet resident are simply not drawn.
    pub fn layout(
        &mut self,
        picker: &Picker,
        text: (usize, usize),
        width: u32,
        height: u32,
        out: &mut Vec<Quad>,
    ) {
        out.clear();
        self.pointer_tiles=[None;15];self.pointer_published=false;
        self.tile = 0.;
        if !self.prepared || width == 0 || height == 0 {
            return;
        }
        let (w, h) = (width as f32, height as f32);
        let (vw, vh) = (w / 100., h / 100.);
        // Source --u: the poster unit, about a vh on a landscape screen.
        let u = vh.min(vw * 16. / 9.);
        // Sky (the held city) at 0.7 over poster black, then the wedge.
        out.push(Quad::solid([0., 0., w, h], with(BLACK, 0.3)));
        out.push(Quad {
            shear: -0.1 * w / h,
            ..Quad::solid([0., 0., 0.6 * w, h], with(BLACK, 0.94))
        });
        // .cp-hero: right 3vw, top 5vh, bottom 9vh, 40vw wide, bottom-aligned.
        let (right, top, bottom) = (w - 3. * vw, 5. * vh, h - 9. * vh);
        let left = right - 40. * vw;
        match picker.shown() {
            Some(c) if self.resident_large == Some(c) => {
                let mut ih = bottom - top;
                let mut iw = ih * pictures::LARGE_WIDTH as f32 / pictures::LARGE_HEIGHT as f32;
                if iw > 40. * vw {
                    iw = 40. * vw;
                    ih = iw * pictures::LARGE_HEIGHT as f32 / pictures::LARGE_WIDTH as f32;
                }
                let x = (left + right - iw) / 2.;
                out.push(Quad {
                    fill: Fill::Large,
                    taper: true,
                    ..Quad::solid([x, bottom - ih, x + iw, bottom], [1.; 4])
                });
            }
            Some(_) => {}
            // .cp-unknown: "?" in paper with a 2vh red shadow, centred.
            None => {
                let size = (56. * vh).min(34. * vw) * 0.7;
                let (cx, cy) = ((left + right) / 2., (top + bottom) / 2.);
                for (color, offset) in [(RED, 2. * vh), (PAPER, 0.)] {
                    question(out, cx + offset, cy + offset, size, color);
                }
            }
        }
        // .cp-stripe: paper, 1.4vh at bottom 21vh, rotate(-4deg) from the left.
        let slope = -(4f32.to_radians().tan());
        let y = h - 21. * vh;
        out.push(Quad {
            slope,
            ..Quad::solid([0., y - 1.4 * vh, 1.2 * w, y], with(PAPER, 1.))
        });
        // .cp-band: red, 36vh from bottom -14vh, rotate(-4deg) about its centre,
        // with its black shadow 2vh above.
        let (bx0, bx1) = (-0.05 * w, 1.05 * w);
        let lift = -slope * (w / 2. - bx0);
        let (by0, by1) = (h - 22. * vh + lift, h + 14. * vh + lift);
        out.push(Quad {
            slope,
            ..Quad::solid([bx0, by0 - 2. * vh, bx1, by0], with(BLACK, 1.))
        });
        out.push(Quad {
            slope,
            ..Quad::solid([bx0, by0, bx1, by1], with(RED, 1.))
        });
        self.tiles(picker, text, (w, h, u, left), out);
    }
    /// .cp-grid: five columns of square tiles, beside the text panel or below
    /// it, whichever has more room; none if neither fits a readable head.
    fn tiles(
        &mut self,
        picker: &Picker,
        text: (usize, usize),
        screen: (f32, f32, f32, f32),
        out: &mut Vec<Quad>,
    ) {
        let (_, h, u, hero) = screen;
        let gap = (1.2 * u).max(4.);
        // The native HUD panel: origin 10, scale 2, 6x10 cells.
        let (tw, th) = (
            (text.0 as f32 * 6. + 4.) * 2.,
            (text.1 as f32 * 10. + 3.) * 2.,
        );
        let floor = h - 22. * u - gap;
        let fit = |x0: f32, y0: f32, x1: f32, y1: f32| {
            let across = (x1 - x0 - 4. * gap) / 5.;
            let down = (y1 - y0 - 2. * gap) / 3.;
            (across.min(down).min(160.).floor(), x0, y0)
        };
        let beside = fit(10. + tw + 2. * gap, 10., hero - gap, floor);
        let below = fit(10., 10. + th + gap, hero - gap, floor);
        let (t, x0, y0) = if beside.0 >= below.0 { beside } else { below };
        if t < 32. {
            return;
        }
        self.tile = t;
        let b = (0.35 * u).max(2.);
        for (i, c) in std::iter::once(None)
            .chain((0..pictures::SLOTS).map(Some))
            .enumerate()
        {
            let (col, row) = ((i % 5) as f32, (i / 5) as f32);
            let mut x = x0 + col * (t + gap);
            let mut y = y0 + row * (t + gap);
            let focused = picker.focused() == Some(c);
            let checked = picker.picked() == c;
            if focused {
                x -= 0.25 * u;
                y -= 0.25 * u;
            }
            // Shadow: red on the pick (its rule comes later), black on focus.
            if checked {
                let o = 0.7 * u;
                out.push(Quad::solid(
                    [x + o, y + o, x + t + o, y + t + o],
                    with(RED, 1.),
                ));
            } else if focused {
                let o = 0.6 * u;
                out.push(Quad::solid(
                    [x + o, y + o, x + t + o, y + t + o],
                    with(BLACK, 1.),
                ));
            }
            let border = if focused || checked {
                with(PAPER, 1.)
            } else {
                with(PAPER, 0.3)
            };
            let rect=[x,y,x+t,y+t];
            self.pointer_tiles[i]=Some(rect);
            out.push(Quad::solid(rect, border));
            let inner = [x + b, y + b, x + t - b, y + t - b];
            match c {
                None => {
                    out.push(Quad::solid(inner, with(RED, 1.)));
                    let size = (9. * u).min(t - 2. * b) * 0.7;
                    question(out, x + t / 2., y + t / 2., size, PAPER);
                }
                Some(n) => {
                    out.push(Quad::solid(inner, with(TILE, 1.)));
                    if self.resident_heads & (1 << n) != 0 {
                        out.push(Quad {
                            fill: Fill::Head(n),
                            dim: !(focused || checked),
                            ..Quad::solid(inner, [1.; 4])
                        });
                    }
                }
            }
        }
    }
}
/// Source poster colours (index.html :root) and the tile ground (#2c2220).
const BLACK: [f32; 3] = [20. / 255., 13. / 255., 12. / 255.];
const PAPER: [f32; 3] = [236. / 255., 228. / 255., 214. / 255.];
const RED: [f32; 3] = [200. / 255., 36. / 255., 29. / 255.];
const TILE: [f32; 3] = [44. / 255., 34. / 255., 32. / 255.];
fn with(c: [f32; 3], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], a]
}
/// "?" (Source .cp-q / .cp-unknown) as the HUD's own 5x7 cell shape, `size`
/// tall, centred at (cx, cy).
fn question(out: &mut Vec<Quad>, cx: f32, cy: f32, size: f32, color: [f32; 3]) {
    const ROWS: [u8; 7] = [14, 17, 1, 2, 4, 0, 4];
    let cell = size / 7.;
    let (x0, y0) = (cx - 2.5 * cell, cy - 3.5 * cell);
    for (r, bits) in ROWS.iter().enumerate() {
        for col in 0..5 {
            if bits & (1 << (4 - col)) != 0 {
                let (x, y) = (x0 + col as f32 * cell, y0 + r as f32 * cell);
                out.push(Quad::solid([x, y, x + cell, y + cell], with(color, 1.)));
            }
        }
    }
}

#[cfg(test)]
#[path = "native_character_portraits_tests.rs"]
mod tests;
