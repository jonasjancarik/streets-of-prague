//! Browser minimap: the shared Source minimap (sop_app::minimap: cadence,
//! retained street picture, placement) fed from the streamed Source tiles' own
//! prepared drive streets, and drawn by the shared renderer's retained minimap
//! (sop_render::minimap) in the same display pass as native. The browser has
//! no drive graph or directions yet, so there is no route line or goal dot.
//! The CPU picture belongs to the application and survives GPU loss: a
//! recovered renderer rebuilds its road masks from it on the next frame.
//!
//! Ownership, all from the SAME Source tile cache and always BEFORE the
//! storage exists (each loan is dropped only after the storage it pays for):
//! - header (this struct incl. the shared State header, the nearby-tile
//!   scratch and the two bounded error lines): one loan for the Minimap's
//!   life (`charge`, last field);
//! - accepted picture: its exact segments, held by the shared State with its
//!   own loan, replaced (old freed, then returned) when a newer one is
//!   accepted and freed on a scene reset;
//! - candidate (tagged staging picture + street-key table): a phase loan
//!   only inside one admitted rebuild, returned before `update` returns.
//!   While a required tile job holds the cache, that loan is refused and the
//!   rebuild is deferred to the next look: the accepted map and arrow stay
//!   live, physics and streaming never wait for the minimap.
//!
//! The renderer's minimap buffers/masks plus one Queue staging of its
//! segment buffers are prepaid in the Source presentation GPU admission
//! (`source::State::charge_presentation_gpu`) before the renderer exists.
use anyhow::{Context, Result, ensure};
use sop_app::minimap::{Actor, KnownRoads, Rebuild, State};
use sop_render::minimap::{Frame, Layer, Segment};
use sop_world::{
    streaming::{Cache, Coverage, NearbyTiles, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::fmt::Write;

// The shared picture and the renderer's buffers agree on Source R and the cap.
const _: () = assert!(sop_app::minimap::RADIUS == sop_render::minimap::RADIUS);
const _: () = assert!(sop_app::minimap::MAX_SEGMENTS == sop_render::minimap::MAX_SEGMENTS);
/// Source RADIUS*LAYER*0.75 around the player covers far fewer tiles; this is
/// the existing fixed nearby-query cap, retained once.
const NEARBY: usize = 4096;
/// Each retained error line is truncated to this many bytes (status only).
const ERROR_BYTES: usize = 256;

fn segment(a: [f32; 2], b: [f32; 2]) -> Segment {
    Segment { a, b }
}

/// A preallocated status line: overwritten in place, never grown.
struct Line {
    text: String,
    set: bool,
}
impl Line {
    fn new() -> Result<Self> {
        let mut text = String::new();
        text.try_reserve_exact(ERROR_BYTES)?;
        Ok(Self { text, set: false })
    }
    fn clear(&mut self) {
        self.text.clear();
        self.set = false;
    }
    fn record(&mut self, error: &anyhow::Error) {
        struct Bounded<'a>(&'a mut String);
        impl Write for Bounded<'_> {
            fn write_str(&mut self, s: &str) -> std::fmt::Result {
                let room = ERROR_BYTES - self.0.len();
                let mut end = s.len().min(room);
                while !s.is_char_boundary(end) {
                    end -= 1;
                }
                self.0.push_str(&s[..end]);
                if end < s.len() {
                    Err(std::fmt::Error)
                } else {
                    Ok(())
                }
            }
        }
        self.text.clear();
        // Truncation is the only way this write fails; the prefix is kept.
        let _ = write!(Bounded(&mut self.text), "{error:#}");
        self.set = true;
    }
    fn get(&self) -> Option<&str> {
        self.set.then_some(self.text.as_str())
    }
}

type Picture = State<Segment, TemporaryCpu>;
pub struct Minimap {
    state: Picture,
    nearby: NearbyTiles,
    error: Line,
    draw_error: Line,
    /// Same-cache loan for the header storage above; declared last so it is
    /// released only after that storage has been freed. The accepted
    /// picture's loan lives inside `state`, next to the picture.
    charge: TemporaryCpu,
}
impl Minimap {
    /// What a Minimap retains for its whole life (checked, no allocation):
    /// this struct (which contains the shared State header), the nearby-tile
    /// scratch and the two bounded error lines.
    pub fn retained_bytes_bound() -> Result<usize> {
        NearbyTiles::retained_bytes_bound(NEARBY)?
            .checked_add(2 * ERROR_BYTES)
            .and_then(|n| n.checked_add(std::mem::size_of::<Self>()))
            .context("browser minimap invoice overflow")
    }
    /// The phase loan of one rebuild and the largest accepted picture, for
    /// the admission ledger (no allocation).
    pub fn candidate_bytes_bound() -> Result<usize> {
        Picture::candidate_bytes_bound()
    }
    pub fn picture_bytes_bound() -> Result<usize> {
        Picture::picture_bytes_bound()
    }
    /// Pays the header from the Source cache first; a refusal is an admission
    /// error for the caller, never a hidden map or a smaller one.
    pub fn new(cache: &Cache<PreparedTile>) -> Result<Self> {
        let bound = Self::retained_bytes_bound()?;
        let charge = cache
            .reserve_temporary_cpu(bound)
            .with_context(|| format!("Source minimap retained CPU admission ({bound} B)"))?;
        ensure!(cache.owns_temporary_cpu(&charge), "minimap loan owner");
        let map = Self {
            state: State::new(segment)?,
            nearby: NearbyTiles::new(NEARBY)?,
            error: Line::new()?,
            draw_error: Line::new()?,
            charge,
        };
        ensure!(
            map.header_bytes() <= map.charge.bytes(),
            "browser minimap storage exceeds its paid invoice"
        );
        Ok(map)
    }
    fn header_bytes(&self) -> usize {
        self.nearby.retained_bytes()
            + self.error.text.capacity()
            + self.draw_error.text.capacity()
            + std::mem::size_of::<Self>()
    }
    fn picture_credit(&self) -> usize {
        self.state.picture_credit().map_or(0, TemporaryCpu::bytes)
    }
    /// A shown picture whose rebuild was refused room at its last look.
    pub fn waiting_for_room(&self) -> bool {
        let s = self.state.status();
        s.visible && s.pending && s.last == Rebuild::Deferred
    }
    /// Named same-cache CPU this owner holds between frames: (header loan,
    /// accepted picture loan). No candidate loan survives `update`.
    pub fn cpu_loans(&self) -> (usize, usize) {
        (self.charge.bytes(), self.picture_credit())
    }
    /// Source g.count stand-in: changes whenever the set of resident tiles
    /// whose streets are known changes (the picture is then redrawn, at most
    /// every 2 s). Bounded by the resident cache, no allocation.
    fn learnt(cache: &Cache<PreparedTile>) -> u64 {
        cache
            .residents()
            .filter(|r| r.payload.as_ref().is_some_and(|p| p.navigation.is_ok()))
            .fold(0u64, |sum, r| {
                let t = r.ticket;
                let id = ((u64::from(t.tile.0 as u32) << 32) | u64::from(t.tile.1 as u32))
                    ^ t.generation.wrapping_mul(0x9e3779b97f4a7c15);
                sum.wrapping_add(id.wrapping_mul(0xbf58476d1ce4e5b9) | 1)
            })
    }
    /// Source minimap.update(dt, minimapOn() && ..., me, drawn, target) once
    /// a frame. `target` is the Satnav's actual destination (goal dot).
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f64,
        show: bool,
        actor: Actor,
        dpr: f32,
        target: Option<[f64; 2]>,
        cache: &Cache<PreparedTile>,
        coverage: &Coverage,
    ) {
        let count = Self::learnt(cache);
        let nearby = &mut self.nearby;
        // Same-cache credit, asked for before the candidate and before the
        // accepted picture are allocated; refused while a tile job's loan
        // leaves no room (a deferral, not an error).
        let admit = |bytes: usize| {
            cache
                .reserve_temporary_cpu(bytes)
                .filter(|credit| cache.owns_temporary_cpu(credit))
        };
        let result = self
            .state
            .update(dt, show, actor, count, dpr, target, admit, |centre, radius, b| {
                coverage.around(centre, radius, nearby)?;
                let mut known = KnownRoads::default();
                for &(_, tile) in nearby.entries() {
                    let streets = cache
                        .resident(tile)
                        .and_then(|r| r.payload.as_ref())
                        .and_then(|p| p.navigation.as_ref().ok());
                    match streets {
                        Some(input) => {
                            known.known_tiles += 1;
                            for edge in &input.drive {
                                b.add_raw(edge)?;
                            }
                        }
                        // Not loaded (or no street receipt): not an empty street.
                        None => known.missing_tiles += 1,
                    }
                }
                Ok(known)
            });
        match result {
            Ok(true) if self.state.status().last == Rebuild::Accepted => self.error.clear(),
            Ok(_) => {}
            Err(error) => self.error.record(&error),
        }
    }
    /// Hand the retained picture and this frame's placement to the renderer.
    /// No placement (hidden, nothing learnt yet) hides the panel. The Queue
    /// staging of one call is at most `sop_render::minimap::QUEUE_BYTES`,
    /// prepaid with the renderer's minimap in the presentation GPU charge.
    /// The actor position of the last look (the route line's reference point).
    pub fn sampled_actor(&self) -> Option<Actor> {
        self.state.sampled_actor()
    }
    pub fn draw(
        &mut self,
        renderer: &mut sop_render::Renderer,
        width: u32,
        height: u32,
        route: Option<sop_render::minimap::Route<'_>>,
        job: bool,
    ) {
        let layer = self.state.layer().map(|(revision, segments, ends)| Layer {
            revision,
            segments,
            ends,
        });
        let frame = self.state.placement().map(|p| Frame {
            width,
            height,
            dpr: p.dpr,
            touch: false,
            magnification: 1.,
            offset: p.offset,
            heading: p.heading,
            goal: p.goal,
        });
        match renderer.update_minimap_navigation(layer, frame, route, job) {
            Ok(()) => self.draw_error.clear(),
            Err(error) => self.draw_error.record(&error),
        }
    }
    /// A whole scene replacement (Source load): the next look starts again.
    /// The accepted picture is freed and its loan returned; the header stays.
    pub fn reset_scene(&mut self) {
        self.state.reset_scene();
        self.error.clear();
        self.draw_error.clear();
    }
    pub fn status(&self, renderer: Option<&sop_render::Renderer>) -> serde_json::Value {
        serde_json::json!({"state":self.state.status(),"placement":self.state.placement().map(|p|serde_json::json!({"dpr":p.dpr,"offset":p.offset,"heading":p.heading})),
            "header_cpu_bytes":self.header_bytes(),"cpu_charge":self.charge.bytes(),"picture_cpu_bytes":self.state.picture_bytes(),"picture_charge":self.picture_credit(),
            "candidate_invoice":Self::candidate_bytes_bound().ok(),"picture_bound":Self::picture_bytes_bound().ok(),"state_cpu_bytes":self.header_bytes()+self.state.picture_bytes(),
            "gpu_invoice":sop_render::minimap::GPU_BYTES,"queue_invoice":sop_render::minimap::QUEUE_BYTES,
            "error":self.error.get(),"draw_error":self.draw_error.get(),
            "render":renderer.and_then(|r|r.minimap_status())})
    }
}

/// The renderer's actual minimap resources stay inside the prepaid invoice.
/// Called after every renderer creation (initial and GPU recovery).
pub fn check_renderer(renderer: &sop_render::Renderer) -> Result<()> {
    let actual = renderer
        .minimap_status()
        .map_or(0, |m| m.buffer_bytes + m.texture_bytes);
    ensure!(
        actual <= sop_render::minimap::GPU_BYTES,
        "renderer minimap {actual} B exceeds its prepaid {} B",
        sop_render::minimap::GPU_BYTES
    );
    Ok(())
}
