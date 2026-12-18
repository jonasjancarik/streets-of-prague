//! Source portraits.ts mission illustrations. No mission/actor/save authority.
use crate::native_mission_dialog::PictureKey;
use anyhow::{Result, ensure};
use sop_render::{
    RendererOwner,
    mission_portraits::{self as pictures, Image, Speaker},
    portraits::Instance,
};
use sop_world::streaming::TemporaryCpu;
use std::{mem::size_of, time::Instant};
pub(super) const ROWS: usize = 32;
pub(super) const COLUMNS: usize = 128;
/// Prepaid before Box, String buffers or instance staging are allocated.
pub(super) const CPU_BYTES: usize = size_of::<Owned>()
    + ROWS * COLUMNS * 4
    + crate::native_mission_portraits::MAX_INSTANCES * size_of::<Instance>()
    + 512
    + 2 * size_of::<usize>(); // escaped dialog identity Arc header
const MAX_INSTANCES: usize = 16;
pub(super) struct Request {
    pub key: PictureKey,
    pub epoch: u32,
    pub renderer: RendererOwner,
    pub serial: u64,
    pub image: Image,
}
pub(super) struct Decoded {
    pub request: Request,
    pub result: Result<pictures::Decoded, String>,
    pub credit: TemporaryCpu,
}
/// CPU rows precede the loan which funded their real allocation.
pub(super) struct Owned {
    rows: [String; ROWS],
    count: usize,
    instances: Vec<Instance>,
    last: [Instance; MAX_INSTANCES],
    last_count: usize,
    key: PictureKey,
    epoch: u32,
    renderer: RendererOwner,
    viewport: (u32, u32, u64, bool),
    layout: Option<Layout>,
    fade: Option<Instant>,
    draw_start: u64,
    image_rect: Option<[f32; 4]>,
    shown_alpha: f32,
    error: String,
    credit: TemporaryCpu,
}
#[derive(Clone, Copy)]
struct Layout {
    hit: [f32; 4],
    text: sop_render::HudPlacement,
    frame: [f32; 4],
    body: [f32; 4],
    border: f32,
}
#[derive(Default)]
pub(super) struct State {
    pub(super) owned: Option<Box<Owned>>,
    pub(super) pending: Option<Decoded>,
    pub(super) loading: Option<u64>,
    pub(super) gpu_request: Option<crate::streaming::ActorGpuRequest>,
    serial: u64,
    pub(super) failed: bool,
    pub(super) wait: Option<&'static str>,
    pub workers: usize,
    pub worker_bytes: usize,
    pub published: bool,
    // The text fallback is actionable even when no portrait has uploaded.
    pub dialogue: Option<PictureKey>,
}
impl State {
    pub(super) fn note(&mut self, message: &str) {
        let mut end = message.len().min(512);
        while !message.is_char_boundary(end) {
            end -= 1;
        }
        if let Some(o) = &mut self.owned {
            o.error.clear();
            o.error.push_str(&message[..end]);
        }
        self.failed = true;
    }

    pub(super) fn handoff_prepare<T>(
        &self,
        cache: &sop_world::streaming::Cache<T>,
    ) -> Result<Option<TemporaryCpu>> {
        self.owned
            .as_ref()
            .filter(|o| !cache.owns_temporary_cpu(&o.credit))
            .map(|_| {
                cache
                    .reserve_temporary_cpu(CPU_BYTES)
                    .ok_or_else(|| anyhow::anyhow!("incoming Cache mission dialog rows"))
            })
            .transpose()
    }
    pub(super) fn handoff_publish(&mut self, credit: Option<TemporaryCpu>) {
        if let Some(c) = credit {
            self.owned.as_mut().expect("same dialog owner").credit = c;
        }
    }
    pub(super) fn same_dialog(
        &self,
        runtime: &crate::native_mission_runtime::NativeMissionRuntime,
        epoch: u32,
    ) -> bool {
        self.owned
            .as_ref()
            .is_some_and(|o| o.epoch == epoch && runtime.picture_matches(&o.key))
    }
    pub(super) fn rebind_renderer(&mut self, renderer: RendererOwner) {
        self.pending = None;
        self.published = false;
        self.failed = false;
        let o = self.owned.as_mut().expect("same actual dialog");
        o.renderer = renderer;
        o.last_count = 0;
        o.image_rect = None;
        o.draw_start = 0;
        // Real UI fade/rows survive same-dialog device recovery; no actor lookup.
    }
    pub fn matches(
        &self,
        runtime: &crate::native_mission_runtime::NativeMissionRuntime,
        epoch: u32,
        renderer: &sop_render::Renderer,
    ) -> bool {
        self.owned.as_ref().is_some_and(|o| {
            o.epoch == epoch && o.renderer.current(renderer) && runtime.picture_matches(&o.key)
        })
    }
    pub fn begin(
        &mut self,
        key: PictureKey,
        epoch: u32,
        renderer: RendererOwner,
        credit: TemporaryCpu,
        draw_start: u64,
    ) -> Result<()> {
        ensure!(credit.bytes() >= CPU_BYTES, "mission CPU rows prepayment");
        let candidate = Box::new(Owned {
            rows: std::array::from_fn(|_| String::with_capacity(COLUMNS * 4)),
            count: 0,
            instances: Vec::with_capacity(MAX_INSTANCES),
            last: [Instance {
                rect: [0.; 4],
                uv: [0.; 4],
                color: [0.; 4],
                mode: 0,
                slope: 0.,
                shear: 0.,
                pad: 0,
            }; MAX_INSTANCES],
            last_count: 0,
            key,
            epoch,
            renderer,
            viewport: (0, 0, 0, false),
            layout: None,
            fade: None,
            draw_start,
            image_rect: None,
            shown_alpha: 0.,
            error: String::with_capacity(512),
            credit,
        });
        let o = &candidate;
        ensure!(
            size_of::<Owned>()
                + o.rows.iter().map(String::capacity).sum::<usize>()
                + o.instances.capacity() * size_of::<Instance>()
                + o.error.capacity()
                <= o.credit.bytes(),
            "actual mission CPU row capacities"
        );
        self.owned = Some(candidate);
        self.failed = false;
        self.wait = None;
        self.published = false;
        Ok(())
    }
    pub fn request(&mut self, image: Image) -> Option<Request> {
        if self.loading.is_some() || self.pending.is_some() || self.failed {
            return None;
        }
        let Some(serial) = self.serial.checked_add(1) else {
            self.note("mission picture request serial exhausted");
            return None;
        };
        let o = self.owned.as_ref()?;
        self.serial = serial;
        self.loading = Some(serial);
        self.workers += 1;
        self.worker_bytes += pictures::DECODE_PREPARATION_BYTES;
        Some(Request {
            key: o.key.clone(),
            epoch: o.epoch,
            renderer: o.renderer.clone(),
            serial,
            image,
        })
    }
    pub fn decoded(&mut self, result: Decoded) {
        if self.loading != Some(result.request.serial) {
            return;
        }
        self.loading = None;
        self.workers -= 1;
        self.worker_bytes -= pictures::DECODE_PREPARATION_BYTES;
        let valid = self.owned.as_ref().is_some_and(|o| {
            o.key == result.request.key
                && o.epoch == result.request.epoch
                && o.renderer.same(&result.request.renderer)
        });
        if !valid {
            return;
        }
        match &result.result {
            Ok(d) if d.image == result.request.image => self.pending = Some(result),
            Ok(_) => self.note("foreign mission image result"),
            Err(e) => self.note(e),
        }
    }

    pub(super) fn invalidate_context(&mut self) {
        self.dialogue = None;
        self.owned = None;
        self.pending = None;
        self.published = false;
        self.failed = false;
        self.wait = None;
        // A running worker retains its own real loan and serial until completion.
    }
    pub fn reset_line(&mut self) {
        self.pending = None;
        self.published = false;
    }
    pub fn hit(&self, x: f64, y: f64) -> bool {
        self.published
            && self.owned.as_ref().is_some_and(|o| {
                o.layout.is_some_and(|l| {
                    let [a, b, c, d] = l.hit;
                    x.is_finite()
                        && y.is_finite()
                        && x >= f64::from(a)
                        && x < f64::from(c)
                        && y >= f64::from(b)
                        && y < f64::from(d)
                }) || o.image_rect.is_some_and(|[a, b, c, d]| {
                    x.is_finite()
                        && y.is_finite()
                        && x >= f64::from(a)
                        && x < f64::from(c)
                        && y >= f64::from(b)
                        && y < f64::from(d)
                })
            })
    }
    pub fn status(
        &self,
        renderer: Option<&sop_render::Renderer>,
        runtime: Option<&crate::native_mission_runtime::NativeMissionRuntime>,
        epoch: u32,
    ) -> serde_json::Value {
        let ready = self.owned.as_ref().zip(renderer).is_some_and(|(o, r)| {
            o.epoch == epoch
                && runtime.is_some_and(|m| m.picture_matches(&o.key))
                && o.renderer.current(r)
                && Speaker::from_id(o.key.who).is_some_and(|s| r.mission_portraits_ready(s))
        });
        serde_json::json!({"opacity":self.owned.as_ref().map_or(0.,|o|o.shown_alpha),"speaker":self.owned.as_ref().map(|o|o.key.who),"run":self.owned.as_ref().map(|o|o.key.run),"line":self.owned.as_ref().map(|o|o.key.line+1),"ready":ready,"pending":self.loading.is_some()||self.pending.is_some()||renderer.is_some_and(|r|r.mission_portraits_pending()),"text_published":self.published,"published":self.published&&self.owned.as_ref().zip(renderer).is_some_and(|(o,r)|o.last_count>0&&r.mission_portraits_status().is_some_and(|s|s.quads>0&&s.drawn_source.saturating_add(s.drawn_hud)>o.draw_start)),"error":if self.failed{self.owned.as_ref().map(|o|o.error.as_str())}else{None},"wait":self.wait,"workers":self.workers,"worker_cpu_bytes":self.worker_bytes,"retained_cpu_bytes":self.owned.as_ref().map_or(0,|o|o.credit.bytes()),"gpu":renderer.and_then(|r|r.mission_portraits_status()),"credit":renderer.and_then(|r|r.mission_portrait_credits()),"scope":"native_mission_illustration"})
    }
}
fn push(
    out: &mut Vec<Instance>,
    rect: [f32; 4],
    uv: [f32; 4],
    color: [f32; 4],
    mode: u32,
    w: f32,
    h: f32,
) {
    out.push(Instance {
        rect: [
            2. * rect[0] / w - 1.,
            1. - 2. * rect[1] / h,
            2. * rect[2] / w - 1.,
            1. - 2. * rect[3] / h,
        ],
        uv,
        color,
        mode,
        slope: 0.,
        shear: 0.,
        pad: 0,
    });
}
#[allow(clippy::too_many_arguments)] // One retained dialog reflow; no independent resource/actor authority.
fn rows(
    o: &mut Owned,
    runtime: &crate::native_mission_runtime::NativeMissionRuntime,
    width: u32,
    height: u32,
    dpr: f64,
    footer: &str,
    using_pad: bool,
) -> Result<()> {
    let line = runtime
        .current_line()
        .ok_or_else(|| anyhow::anyhow!("current mission line absent"))?;
    let ratio = dpr as f32;
    ensure!(
        ratio.is_finite() && ratio > 0. && width > 0 && height > 0,
        "mission dialog viewport"
    );
    let mobile = width as f64 / dpr <= 640.;
    let border = if mobile { 3. } else { 4. } * ratio;
    let frame_w = if mobile { 110. } else { 210. } * ratio + 2. * border;
    let frame_h = if mobile { 110. } else { 200. } * ratio + 2. * border;
    let total = (1040. * ratio)
        .min(width as f32 - 32. * ratio)
        .max(frame_w + 72. * ratio);
    let left = (width as f32 - total) / 2.;
    let body_left = left + frame_w - 14. * ratio;
    let size = if mobile { 14. } else { 18. } * ratio;
    let text_left = body_left + (6. + if mobile { 22. } else { 34. }) * ratio;
    let text_right = left + total - if mobile { 12. } else { 22. } * ratio;
    let cols = ((text_right - text_left) / (size * 0.6))
        .floor()
        .clamp(8., COLUMNS as f32) as usize;
    for r in &mut o.rows {
        r.clear();
    }
    o.rows[0].push_str(line.name);
    let mut row = 2;
    let mut col = 0;
    for paragraph in std::iter::once(line.text.as_str()).chain(line.objective) {
        if col>0 { row+=2; col=0; }
        for word in paragraph.split_whitespace() {
            let n = word.chars().count();
            ensure!(n <= cols, "mission word exceeds readable viewport");
            if col > 0 && col + 1 + n > cols {
                row += 1;
                col = 0;
            }
            ensure!(row + 3 < ROWS, "mission text exceeds fixed HUD rows");
            if col > 0 {
                o.rows[row].push(' ');
                col += 1;
            }
            o.rows[row].push_str(word);
            col += n;
        }
    }
    row += 2;
    o.rows[row].push_str(footer);
    o.count = row + 1;
    let padding = if mobile { 10. } else { 16. } * ratio;
    let bottom = height as f32 - if mobile { 12. } else { 24. } * ratio;
    let text = sop_render::HudPlacement::mission(
        &o.rows[..o.count],
        [text_left, 8.*ratio + padding, text_right, bottom - if mobile {10.} else {14.} * ratio],
        mobile, ratio,
    );
    let body = [body_left, text.origin[1] - padding, left + total, bottom];
    let frame = [left, bottom - frame_h, left + frame_w, bottom];
    o.layout = Some(Layout {
        hit: [left, frame[1].min(body[1]), left + total, bottom],
        text,
        frame,
        body,
        border,
    });
    o.viewport = (width, height, dpr.to_bits(), using_pad);
    Ok(())
}
/// Same dialog rows/actions remain usable with pending/failed images. Source CSS
/// 400ms opacity starts only after actual texture upload ACK, never from decode.
pub(super) fn present<T>(
    state: &mut State,
    runtime: &crate::native_mission_runtime::NativeMissionRuntime,
    renderer: &mut sop_render::Renderer,
    extent: (u32, u32),
    policy: (f64, bool, bool),
    cache: &sop_world::streaming::Cache<T>,
    hints: &mut crate::native_gamepad::Hints,
) -> Result<()> {
    let (width, height) = extent;
    let (dpr, using_pad, touch) = policy;
    let source_rows = hints.dialogue(runtime.dialog_rows(), using_pad, touch);
    state.published = false;
    let Some(o) = &mut state.owned else {
        renderer.hud(source_rows, width, height);
        return Ok(());
    };
    if !runtime.picture_matches(&o.key) || !o.renderer.current(renderer) {
        renderer.hud(source_rows, width, height);
        return Ok(());
    }
    if o.viewport != (width, height, dpr.to_bits(), using_pad)
        || o.rows[o.count.saturating_sub(1)] != source_rows[13]
    {
        rows(o, runtime, width, height, dpr, &source_rows[13], using_pad)?;
        // Until the replacement quads are admitted only the new text is live.
        o.image_rect = None;
        o.last_count = 0;
        o.draw_start = renderer
            .mission_portraits_status()
            .map_or(0, |s| s.drawn_source.saturating_add(s.drawn_hud));
    }
    let l = o.layout.expect("prepared layout");
    state.published = renderer.hud_at(&o.rows[..o.count], width, height, l.text);
    if !state.published {
        renderer.hud(source_rows, width, height);
        return Ok(());
    }
    let Some(speaker) = Speaker::from_id(o.key.who) else {
        return Ok(());
    };
    if !renderer.mission_skyline_ready() || renderer.mission_speaker_ready() != Some(speaker) {
        return Ok(());
    }

    let fade = o
        .fade
        .get_or_insert_with(Instant::now)
        .elapsed()
        .as_secs_f32()
        / 0.4;
    let alpha = fade.min(1.);
    let (w, h) = (width as f32, height as f32);
    o.instances.clear();
    let black = [20. / 255., 13. / 255., 12. / 255., 0.93];
    let paper = [236. / 255., 228. / 255., 214. / 255., 1.];
    let red = [200. / 255., 36. / 255., 29. / 255., 1.];
    // The portrait frame overlaps the body by 14 CSS pixels.
    push(&mut o.instances, l.body, [0.; 4], black, 0, w, h);
    let mut strip = l.body;
    strip[2] = strip[0] + 6. * dpr as f32;
    push(&mut o.instances, strip, [0.; 4], red, 0, w, h);
    let [a, b, c, d] = l.frame;
    let z = l.border;
    push(
        &mut o.instances,
        [a + 1.5 * z, b + 1.5 * z, c + 1.5 * z, d + 1.5 * z],
        [0.; 4],
        red,
        0,
        w,
        h,
    );
    push(&mut o.instances, l.frame, [0.; 4], paper, 0, w, h);
    let inner = [a + z, b + z, c - z, d - z];
    let sh = (inner[3] - inner[1]) * 1.8;
    let sw = sh * 2560. / 1440.;
    let u = (sw - (inner[2] - inner[0])) * 0.3 / sw;
    let v = (sh - (inner[3] - inner[1])) * 0.7 / sh;
    push(
        &mut o.instances,
        inner,
        [
            u,
            v,
            u + (inner[2] - inner[0]) / sw,
            v + (inner[3] - inner[1]) / sh,
        ],
        [1.; 4],
        1,
        w,
        h,
    );
    let desc = speaker.descriptor();
    let pw = inner[2] - inner[0];
    let ph = pw * desc.height as f32 / desc.width as f32;
    push(
        &mut o.instances,
        [inner[0], inner[3] - ph, inner[2], inner[3]],
        [
            0.5 / 587.,
            0.5 / 998.,
            (desc.width as f32 - 0.5) / 587.,
            (desc.height as f32 - 0.5) / 998.,
        ],
        [1., 1., 1., alpha],
        2,
        w,
        h,
    );

    if o.last_count > 0 {
        renderer.show_mission_portraits();
    }
    if o.last_count != o.instances.len() || o.last[..o.last_count] != *o.instances {
        if renderer.mission_portraits_pending() {
            return Ok(());
        }
        let Some(queue) =
            cache.reserve_temporary_gpu(sop_render::portraits::INSTANCE_BYTES as usize)
        else {
            state.wait = Some("mission quad Queue credit");
            return Ok(());
        };
        renderer.mission_portrait_instances(&o.instances, queue)?;
        o.shown_alpha = alpha;
        o.image_rect = Some([inner[0], inner[3] - ph, inner[2], inner[3]]);
        o.last_count = o.instances.len();
        o.last[..o.last_count].copy_from_slice(&o.instances);
        state.wait = None;
    }
    Ok(())
}
