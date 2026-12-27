//! Walking through the metro in the game: down the real stairs, along the platforms,
//! in the train and up again elsewhere. The surface walker waits at the exit the player
//! would come out of, so the city there is already loaded when they do.
use crate::{App, Controls, GroundView, native_metro_trip, native_onfoot_arrival::{self, Arrival}};
use anyhow::{Context, Result, ensure};
use glam::{DMat4, DVec3, Mat4, Vec2, Vec3, vec3};
use sop_app::persistence::{live::TicketCapture, preferences::Lang};
use sop_core::{Camera, money::TICKETS, play::{Ground, View}};
use sop_metro::{desc::{self, Desc, Kind}, draw::{self, Cast, Drawn, Echo, Painter}, mesh, text::Atlas, things, world::{Event, Line, Model, Phase, Place, Saved, World}, sky::{City, Day}};
use std::{collections::HashMap, sync::{Arc, OnceLock}, thread::JoinHandle};
use winit::keyboard::KeyCode as K;
use sop_core::player::AnimationState;
use sop_world::models::avatar::{AvatarAction, AvatarController, AvatarIdleDraw, AvatarVisualInput};
use sop_render::source_scene::{OutputAttachment, OutputFormat, ReadySourceTarget, SourceExtent, SourceOverlays};

/// Metres from an entrance at which its station starts to load.
const NEAR: f64 = 120.;
const EYE: f32 = 1.68;
const WALK: f32 = 2.0;
const RUN: f32 = 5.4;

fn atlas() -> &'static Arc<Atlas> {
    static ALL: OnceLock<Arc<Atlas>> = OnceLock::new();
    ALL.get_or_init(|| Arc::new(Atlas::new()))
}
/// From a station's own metres to the city's picture and back.
#[derive(Clone, Copy)]
struct Site {
    origin: [f64; 2],
    height: f64,
}
impl Site {
    fn of(d: &Desc, reference: f64) -> Self {
        Self { origin: d.origin, height: d.asl - reference }
    }
    fn city(&self, p: Vec3) -> [f64; 3] {
        [self.origin[0] + p.x as f64, p.z as f64 + self.height, -(self.origin[1] + p.y as f64)]
    }
    fn local(&self, p: [f64; 3]) -> DVec3 {
        DVec3::new(p[0] - self.origin[0], -p[2] - self.origin[1], p[1] - self.height)
    }
    /// From the station's metres to where a matrix takes the city's.
    fn under(&self, m: [[f32; 4]; 4]) -> Mat4 {
        let to = glam::DMat4::from_cols_array(&[1., 0., 0., 0., 0., 0., -1., 0., 0., 1., 0., 0., self.origin[0], self.height, -self.origin[1], 1.]);
        (Mat4::from_cols_array_2d(&m).as_dmat4() * to).as_mat4()
    }
    fn matrix(&self, c: Camera, aspect: f32) -> (Mat4, Vec3) {
        let up = DVec3::new(c.up[0], -c.up[2], c.up[1]);
        let eye = self.local(c.eye);
        let (projection, _) = c.matrices(aspect);
        ((projection * DMat4::look_at_rh(eye, self.local(c.target), up)).as_mat4(), eye.as_vec3())
    }
}
#[derive(Default)]
pub(super) struct State {
    /// Controls sent through the test port, held while the game runs in real time.
    pub(super) sent: Option<Controls>,
    /// Seconds the clock has yet to be given.
    owed: f64,
    painter: Option<Painter>,
    painting: Option<JoinHandle<Result<Painter>>>,
    loading: Option<(String, JoinHandle<Place>)>,
    near: Option<Arc<Place>>,
    drawn: HashMap<String, (Drawn, Echo)>,
    models: HashMap<Model, Drawn>,
    pub live: Option<Box<Live>>,
    /// False until the player has stepped away from the stairs they came up.
    armed: bool,
    pub resume: Option<Saved>,
    error: Option<String>,
    pub entered: u64,
    pub surfaced: u64,
}
pub(super) struct Live {
    pub world: World,
    look: f32,
    pitch: f32,
    /// The view from above as it was over the street, from the player's feet.
    above: Option<Camera>,
    /// Seconds spent at the top of the stairs for a street that is not there yet.
    waiting: f32,
    height: f32,
    glide: Vec3,
    /// Station and exit where the surface walker stands.
    at: Option<(String, usize)>,
    arrival: Option<Arrival>,
    hold: Option<&'static str>,
    /// Seconds for which the street above is still worth drawing.
    open: f32,
    fade: f32,
    exposure: f32,
    moving: f32,
    dodging: bool,
    checked: bool,
    note: Option<(String, f32)>,
    /// What happened since sound last asked.
    pub heard: Vec<Event>,
    /// Metres walked at the last step that was heard.
    trod: f32,
    /// The room by its echo: seconds, share, brightness; and when it was last measured.
    room: [f32; 3],
    measured: f32,
    bought: bool,
    travelled: bool,
    rows: Vec<String>,
    figure: Option<Figure>,
    /// Full bodies of whoever stands near, by their seed, and the light on them.
    close: std::collections::BTreeMap<u32, (Figure, glam::Vec4)>,
}
/// The same body as in the street, moved by what the player does down here.
struct Figure {
    kind: u8,
    who: sop_world::models::ModelIdentity,
    controller: AvatarController,
    motion: AnimationState,
    pose: Vec<u8>,
    draws: u64,
}
impl Live {
    fn say(&mut self, text: impl Into<String>, seconds: f32) {
        self.note = Some((text.into(), seconds));
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Deed {
    Skip,
    Ticket,
    Menu,
}
fn within(edge: &[Vec3], p: Vec2, room: f32) -> bool {
    edge.len() > 2 && {
        let turn: f32 = (0..edge.len()).map(|i| edge[i].truncate().perp_dot(edge[(i + 1) % edge.len()].truncate())).sum();
        (0..edge.len()).all(|i| {
            let (a, b) = (edge[i].truncate(), edge[(i + 1) % edge.len()].truncate());
            (b - a).normalize_or_zero().perp_dot(p - a) * turn.signum() > -room
        })
    }
}
/// The holes in the pavement that this picture can see, nearest first.
fn holes(s: &sop_metro::layout::Station, vp: Mat4, eye: Vec3) -> Vec<&[Vec3]> {
    let mut all: Vec<_> = s.exits.iter().filter(|e| e.opening.len() > 2 && e.opening.iter().any(|p| {
        // At the top step the hole lies behind the eye and still says where the street begins.
        if p.distance_squared(eye) < 64. { return true; }
        let q = vp * p.extend(1.);
        q.w > -2. && q.x.abs() < q.w.abs() * 1.6 + 2. && q.y.abs() < q.w.abs() * 1.6 + 2.
    })).collect();
    all.sort_by(|a, b| a.at.distance_squared(eye).total_cmp(&b.at.distance_squared(eye)));
    all.into_iter().take(4).map(|e| &e.opening[..]).collect()
}
fn valid(minutes: impl Into<f64>) -> String {
    let m = minutes.into();
    if m < 120. { format!("{m:.0} min") } else { format!("{:.0} h", m / 60.) }
}
fn minutes(seconds: f64, cs: bool) -> String {
    if seconds < 25. { if cs { "teď" } else { "now" }.into() } else { format!("{} min", (seconds / 60.).ceil().max(1.) as i64) }
}
impl State {
    pub fn below(&self) -> bool {
        self.live.is_some()
    }
    pub fn arriving(&self) -> bool {
        self.live.as_ref().is_some_and(|l| l.arrival.is_some())
    }
    /// The whole picture is underground: no city behind it.
    pub fn hides_city(&self) -> bool {
        self.live.as_ref().is_some_and(|l| l.open <= 0.)
    }
    pub fn reset(&mut self) {
        self.live = None;
        self.near = None;
        self.armed = false;
        self.resume = None;
        if let Some(p) = &mut self.painter { p.rest(); }
    }
    pub fn save(&self) -> Option<Saved> {
        self.live.as_ref().map(|l| l.world.save()).or_else(|| self.resume.clone())
    }
    pub fn rows(&self) -> &[String] {
        self.live.as_ref().map_or(&[], |l| &l.rows)
    }
    /// The station through its opening and the panels, over a finished city.
    pub fn join(&mut self, r: &sop_render::Renderer, city: &ReadySourceTarget, out: (&wgpu::TextureView, OutputFormat), size: [u32; 2], camera: Camera, (reference, day, view, overlays): (f64, &Day, View, SourceOverlays)) -> Result<()> {
        self.paint(&r.device, &r.queue, (out.0, out.1.format()), size, camera, view, reference, day, city.depth(), r.sun_map().as_ref());
        if !matches!(overlays, SourceOverlays::None) {
            r.draw_hud_over(OutputAttachment { view: out.0, extent: SourceExtent::new(size[0], size[1])?, format: out.1 }, matches!(overlays, SourceOverlays::Game) && self.live.is_none())?;
        }
        Ok(())
    }
    fn keep(&mut self, ids: &[&str]) {
        self.drawn.retain(|k, _| ids.contains(&k.as_str()));
    }
    fn upload(&mut self, place: &Place, device: &wgpu::Device) {
        let id = &place.s.desc.id;
        if let Some(painter) = &self.painter && !self.drawn.contains_key(id) {
            self.drawn.insert(id.clone(), (painter.upload(device, &place.mesh), painter.echo(device, &place.s)));
        }
    }
    /// One picture of the surroundings a frame until polished surfaces have them all.
    fn listen(&mut self, place: &Place, device: &wgpu::Device, queue: &wgpu::Queue, day: &Day) {
        if let (Some(painter), Some((part, echo))) = (&self.painter, self.drawn.get_mut(&place.s.desc.id))
            && let Some(c) = painter.listen(device, queue, echo, &place.s, &[&*part], day, 1)
        {
            queue.submit([c]);
        }
    }
    /// What a picture needs, whether or not anybody is underground.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, out: (&wgpu::TextureView, wgpu::TextureFormat), size: [u32; 2], camera: Camera, view: View, reference: f64, day: &Day, city: Option<(&wgpu::TextureView, u32)>, shadows: Option<&(wgpu::TextureView, [[f32; 4]; 4], f32)>) -> bool {
        let sun = |site: Site| shadows.map(|s| (&s.0, site.under(s.1), s.2));
        let State { painter: Some(painter), live, near, drawn, models, .. } = self else { return false };
        let aspect = size[0] as f32 / size[1].max(1) as f32;
        let top = view == View::Overhead;
        if let Some(l) = live {
            let w = &l.world;
            let riding = w.ride.is_some();
            let site = if riding { Site { origin: [0.; 2], height: 0. } } else { Site::of(&w.place.s.desc, reference) };
            let (vp, eye) = site.matrix(camera, aspect);
            let list = w.things();
            for (m, _) in &list {
                models.entry(*m).or_insert_with(|| painter.upload(device, &match m {
                    Model::Car { kind, cab, way } => {
                        let line = &w.lines[way.line];
                        things::car(*kind, *cab, &line.letter, &line.stops.iter().map(|s| s.0.clone()).collect::<Vec<_>>(), w.towards(*way), atlas())
                    }
                    Model::Cabin(turned) => things::cabin(*turned),
                    Model::LiftDoor => things::lift_door(),
                    Model::Tube => things::tube(),
                }));
            }
            let things: Vec<_> = list.iter().map(|(m, t)| (&models[m], *t)).collect();
            let seeds: Vec<u32> = l.close.keys().copied().collect();
            let mut missed: Vec<u32> = vec![];
            let mut people = w.people(painter.members(), &seeds);
            let mut kinds: Vec<u8> = Vec::with_capacity(draw::BODIES);
            if view != View::Eye {
                if l.figure.as_ref().is_some_and(|f| painter.pose_own(queue, 0, draw::PLAYER, &f.pose, w.own_light().max(glam::Vec4::splat(0.01)))) {
                    kinds.push(draw::PLAYER);
                } else {
                    people.extend(w.figure(painter.members(), 1, l.moving));
                }
            }
            for (seed, (f, light)) in &l.close {
                if painter.pose_own(queue, kinds.len(), f.kind, &f.pose, light.max(glam::Vec4::splat(0.01))) { kinds.push(f.kind); } else { missed.push(*seed); }
            }
            if !missed.is_empty() {
                let rest: Vec<u32> = seeds.iter().copied().filter(|s| !missed.contains(s)).collect();
                people = w.people(painter.members(), &rest);
                if view != View::Eye && kinds.first() != Some(&draw::PLAYER) { people.extend(w.figure(painter.members(), 1, l.moving)); }
            }
            let holes = if city.is_some() && !riding { holes(&w.place.s, vp, eye) } else { vec![] };
            let v = draw::View { vp, eye, player: w.p, yaw: w.yaw, top, cut: 2.3, time: w.beat(), day: *day, graded: if riding { 0. } else { mesh::outdoors(&w.place.s, w.p) }, exposure: l.exposure, fade: l.fade.clamp(0., 1.), city: city.filter(|_| !riding), openings: &holes, sun: sun(site), own: &kinds };
            let station = if riding { None } else { drawn.get(&w.place.s.desc.id).map(|(d, e)| (&w.place.s, d, e)) };
            let part = station.map(|s| [s.1]);
            queue.submit([painter.draw(device, queue, out, size, &v, station.zip(part.as_ref()).map(|((s, _, e), p)| (s, &p[..], e)), &things, &people)]);
            return true;
        }
        // From the street only the hole with its stairs shows, and what stands about it.
        let (Some(place), Some(city)) = (near, city) else { return false };
        let Some((part, echo)) = drawn.get(&place.s.desc.id) else { return false };
        let site = Site::of(&place.s.desc, reference);
        let (vp, eye) = site.matrix(camera, aspect);
        // Where the street slopes, a hole farther up it may lie above the eye. It can't be looked
        // into, and to the seam such an eye would be one underground.
        let mut holes = holes(&place.s, vp, eye);
        holes.retain(|o| o[0].z < eye.z - 0.05);
        let Some(e) = place.s.exits.iter().filter(|e| e.opening.len() > 2 && e.opening[0].z < eye.z - 0.05).min_by(|a, b| a.at.distance(eye).total_cmp(&b.at.distance(eye))) else { return false };
        if holes.is_empty() || e.at.distance(eye) > if top { 220. } else { 90. } { return false; }
        let stand = e.threshold();
        let v = draw::View { vp, eye, player: stand, yaw: 0., top, cut: 12., time: 0., day: *day, graded: 1., exposure: mesh::adapt_near(&place.s, &place.light, stand, day), fade: 0., city: Some(city), openings: &holes, sun: sun(site), own: &[] };
        queue.submit([painter.draw(device, queue, out, size, &v, Some((&place.s, &[part][..], echo)), &[], &[])]);
        true
    }
}
/// Metres a person could walk from a point in a direction before something stops them.
fn open_ahead(world: &GroundView<'_>, support: &sop_core::support::Support, x: f64, y: f64, h: f64) -> f64 {
    let (dy, dx) = h.sin_cos();
    let mut r = 0.4;
    while r < 20. {
        let (x, y) = (x + dx * r, y + dy * r);
        if !world.ready(x, y) || sop_core::play::foot_blocked(&support.view(world), x, y) { break; }
        r += 0.4;
    }
    r
}
impl Figure {
    fn new(source: &sop_world::models::avatar::PreparedAvatar, kind: u8, seed: u32) -> Result<Self> {
        let controller = if kind == draw::PLAYER { source.controller(0, 0)? } else { source.civilian_controller(1, seed & 0xffff)? };
        Ok(Self { kind, who: source.source.identity(), controller, motion: AnimationState::default(), pose: vec![], draws: seed as u64 })
    }
    #[allow(clippy::too_many_arguments)]
    fn step(&mut self, source: &sop_world::models::avatar::PreparedAvatar, dt: f32, speed: f32, p: Vec3, yaw: f32, look: (f32, f32), ground: &dyn Fn(Vec2) -> Option<f32>) -> Result<()> {
        self.motion.locomote(dt as f64, speed as f64, 1.35);
        let a = self.motion;
        let (level, turn) = (f64::from(look.1).cos(), f64::from(look.0));
        let ahead = DVec3::new(turn.cos() * level, f64::from(look.1).sin(), -turn.sin() * level).normalize();
        let mut floor = |x: f64, z: f64| ground(Vec2::new(x as f32, -z as f32)).map_or(f64::NAN, f64::from);
        let draws = &mut self.draws;
        self.controller.update_with_idle_choice(&source.source, &source.clips, AvatarVisualInput {
            target: DMat4::from_translation(DVec3::new(p.x as f64, p.z as f64, -p.y as f64)) * DMat4::from_rotation_y(yaw as f64),
            action: AvatarAction {
                name: a.name.as_str(), time: a.t, from: a.from.map(|c| c.as_str()), from_time: a.ft, from_weight: a.w,
                looped: a.name.looping(), from_looped: a.from.is_some_and(|c| c.looping()), blend: a.blend, gait: a.gait, phase: a.phase, foot_down: 0.,
            },
            seat: None, dt: dt as f64, camera_forward: ahead.to_array(), idle_choice: 0.,
        }, Some(&mut floor), &mut || {
            *draws = draws.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            AvatarIdleDraw::from_u64(*draws)
        })?;
        self.pose.clear();
        self.pose.extend_from_slice(source.pose(&self.controller)?.bytes());
        Ok(())
    }
}
impl App {
    /// Moves the bodies: the player's own by the pace they really have, and of those who stand near.
    fn pose_metro_walker(&mut self, dt: f32, speed: f32) -> Result<()> {
        const NEAR: f32 = 13.;
        let Some(l) = &mut self.metro_walk.live else { return Ok(()) };
        let w = &l.world;
        let look = (l.look, l.pitch);
        if let Some(source) = self.mvp.as_ref().and_then(|m| m.detailed_avatar.as_ref()) {
            if l.figure.as_ref().is_none_or(|f| !source.source.owns(&f.who)) { l.figure = Some(Figure::new(source, draw::PLAYER, 0)?); }
            let at = w.p.truncate().extend(l.height + if w.aboard.is_some() { 0. } else { w.lift(w.p) });
            l.figure.as_mut().context("a figure")?.step(source, dt, speed, at, w.yaw, look, &|p| w.foothold(p))?;
        }
        let Some(cycles) = &self.cycle_visuals else { return Ok(()) };
        let painter = self.metro_walk.painter.as_ref();
        let near: Vec<_> = w.bodies().into_iter().filter(|b| b.p.distance(w.p) < NEAR + if l.close.contains_key(&b.seed) { 1.5 } else { 0. }
            && painter.is_some_and(|p| p.knows((b.member % 14) as u8))).take(draw::BODIES - 1).collect();
        l.close.retain(|seed, _| near.iter().any(|b| b.seed == *seed));
        for b in near {
            let kind = b.member % 14;
            let Some(source) = cycles.donor(kind) else { continue };
            let (f, light) = match l.close.entry(b.seed) {
                std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::btree_map::Entry::Vacant(e) => {
                    let mut f = Figure::new(source, kind as u8, b.seed)?;
                    f.motion.phase = f64::from(b.stride.rem_euclid(1.));
                    e.insert((f, b.light))
                }
            };
            *light = light.lerp(b.light, 1. - (-8. * dt).exp());
            f.step(source, dt, b.speed, b.p + Vec3::Z * w.lift(b.p), b.yaw, (b.yaw, 0.), &|p| w.step_under(p, b.p.z).filter(|z| (z - b.p.z).abs() < 0.4).or(Some(b.p.z)))?;
        }
        Ok(())
    }
    pub(super) fn metro_reference(&self) -> f64 {
        self.mvp.as_ref().map_or(180., |m| m.world.index.reference())
    }
    fn metro_lines(&self) -> Option<Vec<Line>> {
        let p = self.metro_trip.prepared.as_ref()?;
        Some(p.network.lines().iter().filter(|l| l.rail.is_none()).map(|l| Line {
            letter: l.reference.clone(),
            stops: l.stops.iter().map(|s| (s.name.clone(), s.time)).collect(),
            per_hour: l.schedule.per_hour(&self.progress.clock).unwrap_or(0.),
        }).collect())
    }
    /// The nearest way down and how far it is.
    fn metro_mouth(&self) -> Option<(&'static Desc, f64)> {
        let [x, y] = [self.game.walker.x, self.game.walker.y];
        desc::network().stations.iter().flat_map(|d| {
            d.nodes.iter().filter(|n| n.kind == Kind::Exit).map(move |n| (d, (d.origin[0] + n.at[0] as f64 - x).hypot(d.origin[1] + n.at[1] as f64 - y)))
        }).min_by(|a, b| a.1.total_cmp(&b.1))
    }
    fn load_metro_place(&mut self, d: &'static Desc) {
        if self.metro_walk.near.as_ref().is_some_and(|p| p.s.desc.id == d.id) || self.metro_walk.loading.is_some() {
            return;
        }
        let Some(mvp) = &self.mvp else { return };
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        let reference = mvp.world.index.reference();
        const ABOUT: usize = 29;
        const MID: usize = ABOUT / 2;
        let street: HashMap<String, (f32, Vec<f32>)> = d.nodes.iter().filter(|n| n.kind == Kind::Exit).filter_map(|n| {
            let (x, y) = (d.origin[0] + n.at[0] as f64, d.origin[1] + n.at[1] as f64);
            let high = |x: f64, y: f64| if world.ready(x, y) { (world.height(x, y) + reference - d.asl) as f32 } else { f32::NAN };
            // Where the entrance is modelled its paving follows the street, which lies a kerb below the terrain where it is a roadway.
            let about = if n.entrance.look == desc::Look::Plain { vec![] } else { (0..ABOUT * ABOUT).map(|k| high(x + (k % ABOUT) as f64 - MID as f64, y + (k / ABOUT) as f64 - MID as f64)).collect() };
            Some((n.id.clone(), (high(x, y), about))).filter(|r| r.1.0.is_finite())
        }).collect();
        let job = std::thread::Builder::new().name("metro station".into()).spawn(move || Place::load(d, atlas(), &|i, p| {
            let n = d.nodes.get(i)?;
            let (z, about) = street.get(&n.id)?;
            let q = p - Vec2::from(n.at) + MID as f32;
            if about.is_empty() || p.distance(n.at.into()) < 0.01 { return Some(*z); }
            let (c, f) = (q.floor(), q.fract());
            if c.min_element() < 0. || c.max_element() > ABOUT as f32 - 2. { return None; }
            let at = |a: usize, b: usize| about[(c.y as usize + b) * ABOUT + c.x as usize + a];
            let h = (at(0, 0) * (1. - f.x) + at(1, 0) * f.x) * (1. - f.y) + (at(0, 1) * (1. - f.x) + at(1, 1) * f.x) * f.y;
            h.is_finite().then_some(h)
        }));
        match job {
            Ok(job) => self.metro_walk.loading = Some((d.id.clone(), job)),
            Err(e) => self.metro_walk.error = Some(e.to_string()),
        }
    }
    /// Loads ahead of the player and notices when they walk down the stairs. Every redraw.
    pub(super) fn prepare_metro_walk(&mut self) {
        let Some(gpu) = &self.gpu else { return };
        let (device, queue) = (gpu.renderer.device.clone(), gpu.renderer.queue.clone());
        if let (Some(p), true) = (&mut self.metro_walk.painter, self.metro_walk.live.is_some()) {
            let parts = |f: sop_render::avatar::FigureParts| draw::OwnParts { pose_layout: f.pose_layout, material_layout: f.material_layout, vertices: f.vertices, indices: f.indices, draws: f.draws, buffers: sop_render::avatar::vertex_layouts() };
            if gpu.renderer.figure_indices().is_some_and(|i| !p.owns(i)) && let Some(f) = gpu.renderer.figure_parts() {
                p.set_own(&device, draw::PLAYER, parts(f));
            }
            for kind in 0..14u8 {
                if p.knows(draw::PLAYER) && !p.knows(kind) && let Some(f) = self.cycle_visuals.as_ref().and_then(|v| v.donor(kind as usize)).and_then(|s| gpu.renderer.donor_parts(&s.source)) {
                    p.set_own(&device, kind, parts(f));
                }
            }
        }
        let day = self.metro_day();
        let state = &mut self.metro_walk;
        if state.painting.as_ref().is_some_and(JoinHandle::is_finished) {
            match state.painting.take().expect("a painter").join() {
                Ok(Ok(p)) => state.painter = Some(p),
                Ok(Err(e)) => state.error = Some(format!("{e:#}")),
                Err(_) => state.error = Some("the metro painter failed".into()),
            }
        }
        if state.loading.as_ref().is_some_and(|l| l.1.is_finished()) {
            match state.loading.take().expect("a station").1.join() {
                Ok(p) => state.near = Some(Arc::new(p)),
                Err(_) => state.error = Some("the metro station failed to build".into()),
            }
        }
        if let Some(live) = &mut state.live {
            let here = live.world.place.clone();
            let next = live.world.ahead().cloned();
            let ids: Vec<&str> = [Some(&here), next.as_ref()].into_iter().flatten().map(|p| p.s.desc.id.as_str()).collect();
            state.keep(&ids);
            for p in [next.as_ref(), Some(&here)].into_iter().flatten() {
                state.upload(p, &device);
            }
            let p = next.as_ref().filter(|_| state.drawn.get(&here.s.desc.id).is_some_and(|d| d.1.ready())).unwrap_or(&here);
            state.listen(p, &device, &queue, &day);
            return;
        }
        if !self.transit_on_foot() || self.mvp.is_none() || self.started.is_none() || self.menu_loading {
            return;
        }
        if let Some(s) = &self.metro_walk.resume {
            match desc::by_id(&s.station) {
                Some(d) => {
                    self.load_metro_place(d);
                    self.start_metro_painter(&device, &queue);
                }
                None => self.metro_walk.resume = None,
            }
            let ready = self.metro_walk.resume.as_ref().is_some_and(|s| self.metro_walk.near.as_ref().is_some_and(|p| p.s.desc.id == s.station)) && self.metro_walk.painter.is_some() && self.metro_trip.prepared.is_some();
            if let Some(s) = self.metro_walk.resume.take_if(|_| ready)
                && let Err(error) = self.enter_metro_walk(None, Some(s))
            {
                tracing::warn!(%error, "saved place in the metro");
            }
            return;
        }
        let Some((d, far)) = self.metro_mouth() else { return };
        if far > NEAR * 2. {
            if self.metro_walk.near.take().is_some() {
                self.metro_walk.drawn.clear();
                if let Some(p) = &mut self.metro_walk.painter { p.rest(); }
            }
            return;
        }
        if far < NEAR {
            self.load_metro_place(d);
            self.start_metro_painter(&device, &queue);
        }
        let Some(place) = self.metro_walk.near.clone() else { return };
        self.metro_walk.keep(&[&place.s.desc.id]);
        self.metro_walk.upload(&place, &device);
        let day = self.metro_day();
        self.metro_walk.listen(&place, &device, &queue, &day);
        let free = !self.game.paused && !self.game.boarding.active() && self.game.walker.flight.is_none() && !self.metro_trip.active()
            && crate::native_interaction::street_level(&self.game) && !self.police.active() && self.recovery.pending.is_none()
            && !self.photo.active() && !self.navigation_map.active();
        let site = Site::of(&place.s.desc, self.metro_reference());
        if let Some(metro) = &mut self.metro {
            metro.beside.clear();
            let world = self.mvp.as_ref().map(|m| GroundView::new(&m.world, self.streaming.as_ref()));
            metro.beside.extend(place.s.exits.iter().filter(|e| e.opening.len() > 2).map(|e| {
                let side = e.dir.perp();
                let half = e.opening.iter().map(|p| (p.truncate() - e.at.truncate()).dot(side)).fold(0., f32::max);
                let at = |turn: f32| [e.at.truncate(), e.at.truncate() + side * turn * (half + 0.75) - e.dir * 0.6].map(|p| { let c = site.city(p.extend(e.at.z)); [c[0], -c[2]] });
                // On the side of the street, where a house stands on the other.
                let blocked = |[_, p]: [[f64; 2]; 2]| world.as_ref().is_some_and(|w| w.ready(p[0], p[1]) && sop_core::play::foot_blocked(w, p[0], p[1]));
                if e.wall > 0 || blocked(at(1.)) && !blocked(at(-1.)) { at(-1.) } else { at(1.) }
            }));
        }
        let p = site.local([self.game.walker.x, site.height, -self.game.walker.y]).as_vec3().truncate();
        if let Some(crowd) = &mut self.city_crowd {
            crowd.stairs.clear();
            crowd.stairs.extend(place.s.inclines.iter().filter_map(|i| {
                let e = &place.s.exits[i.exit?];
                if e.opening.len() < 3 { return None; }
                let [top, size] = sop_metro::entrance::mouth(e);
                let c = site.city(e.at);
                // The sides of the escalators.
                let mut rails = [f64::NAN; 6];
                let sides = i.lanes.iter().filter(|l| l.kind != sop_metro::layout::LaneKind::Stairs).flat_map(|l| [l.v - l.half - 0.05, l.v + l.half + 0.05]);
                for (r, v) in rails.iter_mut().zip(sides) { *r = v as f64; }
                let (thick, lip) = sop_metro::entrance::wall(e);
                Some(crate::native_crowd::Stairs { rails, thick: thick as f64, lip: lip as f64, at: [c[0], -c[2]], down: [-e.dir.x as f64, -e.dir.y as f64], half: size.z as f64, long: top.w as f64, slope: ((i.b.z - i.a.z) / i.run()) as f64 })
            }));
        }
        // The walls about the stairs stand in nobody's map: whoever walks into them slides along.
        if free && self.metro_walk.armed && let Some(q) = place.s.exits.iter().find_map(|e| sop_metro::entrance::aside(e, p)) {
            let c = site.city(q.extend(0.));
            (self.game.walker.x, self.game.walker.y) = (c[0], -c[2]);
            return;
        }
        let inside = place.s.exits.iter().position(|e| within(&e.opening, p, 0.1));
        if self.metro_trip.active() { self.metro_walk.armed = false; }
        if !self.metro_walk.armed {
            // A trip by the map or an old save can end over the stairs: beside them there is pavement.
            if free && let Some(e) = inside.map(|i| &place.s.exits[i]) {
                let c = site.city(e.at + (e.dir * 1.1).extend(0.));
                self.game.walker.h = f64::from(e.dir.y.atan2(e.dir.x));
                if let Err(error) = self.place_metro_walker([c[0], -c[2]]) { tracing::warn!(%error, "pavement by the metro stairs"); }
            }
            self.metro_walk.armed = !place.s.exits.iter().any(|e| within(&e.opening, p, 0.9));
        } else if free && let Some(exit) = inside
            && let Err(error) = self.enter_metro_walk(Some((exit, true)), None)
        {
            tracing::warn!(%error, "metro stairs");
            self.metro_walk.armed = false;
        }
    }
    fn start_metro_painter(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.metro_walk.painter.is_some() || self.metro_walk.painting.is_some() || self.metro_walk.error.is_some() {
            return;
        }
        let (device, queue, folder, io) = (device.clone(), queue.clone(), self.options.assets.clone(), self.runtime.handle().clone());
        self.metro_walk.painting = std::thread::Builder::new().name("metro painter".into()).spawn(move || {
            let at = std::time::Instant::now();
            let mut painter = Painter::new(&device, &queue);
            tracing::info!(ms = at.elapsed().as_millis() as u64, "metro shaders ready");
            let people = io.block_on(async {
                let source = crate::assets::Assets::new(&folder)?;
                anyhow::Ok((source.read_bounded("rocketbox/crowd.bin.gz", 3 * 1024 * 1024).await?, source.read_bounded("rocketbox/crowd.webp", 1024 * 1024).await?))
            }).and_then(|(motion, cloth)| Ok(Cast::street(sop_world::models::avatar::middle::Atlas::decode(&motion)?, sop_render::simple_people::middle::atlas_pixels(&cloth)?)));
            match people {
                Ok(cast) => painter.set_cast(&device, &queue, &cast),
                // An empty station is still a station.
                Err(error) => tracing::warn!(%error, "metro passengers unavailable"),
            }
            Ok(painter)
        }).inspect_err(|e| self.metro_walk.error = Some(e.to_string())).ok();
    }
    /// Down from the street: `exit` and whether the player walked there themselves.
    fn enter_metro_walk(&mut self, exit: Option<(usize, bool)>, saved: Option<Saved>) -> Result<()> {
        let place = self.metro_walk.near.clone().context("station is preparing")?;
        ensure!(self.metro_walk.painter.is_some(), "station picture is preparing");
        let lines = self.metro_lines().context("metro timetable is preparing")?;
        let site = Site::of(&place.s.desc, self.metro_reference());
        let mut world = World::new(place.clone(), lines, atlas().clone(), self.progress.clock.t);
        let mut glide = Vec3::ZERO;
        let mut look = None;
        if let Some((e, walked)) = exit {
            world.enter(e);
            if walked && let Some(c) = self.camera && self.game.view != View::Overhead {
                let d = site.local(c.target) - site.local(c.eye);
                look = Some((d.y.atan2(d.x) as f32, (d.z / d.length().max(1e-6)).asin() as f32));
                if self.game.view == View::Eye { glide = (site.local(c.eye).as_vec3() - (world.p + Vec3::Z * EYE)).clamp_length_max(3.); }
            }
        }
        if let Some(s) = &saved { world.restore(s); }
        let (look, pitch) = look.unwrap_or((world.yaw, if exit.is_some() { -0.3 } else { 0. }));
        world.yaw = look;
        let height = world.p.z;
        let ghost = self.game.walker_support.height.unwrap_or(0.);
        let above = self.camera.filter(|_| self.game.view == View::Overhead && exit.is_some()).map(|mut c| {
            let feet = [self.game.walker.x, ghost, -self.game.walker.y];
            for i in 0..3 { c.eye[i] -= feet[i]; c.target[i] -= feet[i]; }
            c
        });
        let exposure = mesh::adapt_near(&place.s, &place.light, world.p, &self.metro_day());
        let at = exit.map(|e| (place.s.desc.id.clone(), e.0));
        self.metro_walk.live = Some(Box::new(Live {
            world, look, pitch, above, waiting: 0., height, glide, at, arrival: None, hold: None, open: if exit.is_some_and(|e| e.1) { 0.6 } else { 0. },
            fade: if exit.is_some_and(|e| e.1) { 0. } else { 1. }, exposure, moving: 0., dodging: false, checked: false, note: None, heard: vec![], trod: 0., room: [1., 0.4, 0.6], measured: 9., bought: false, travelled: false, rows: vec![], figure: None, close: Default::default(),
        }));
        self.metro_walk.entered += 1;
        self.statistics.did(crate::native_statistics::Event::MetroEntrance);
        self.pistol.clear();
        self.input = Default::default();
        self.game.walker.vx = 0.;
        self.game.walker.vy = 0.;
        Ok(())
    }
    /// `E` at an entrance. False while the station is not ready, so the ride menu can open instead.
    pub(super) fn try_metro_walk(&mut self, name: &str) -> Result<bool> {
        let Some(place) = self.metro_walk.near.clone().filter(|p| p.s.desc.name == name && self.metro_walk.painter.is_some() && self.metro_trip.prepared.is_some()) else { return Ok(false) };
        let site = Site::of(&place.s.desc, self.metro_reference());
        let p = site.local([self.game.walker.x, site.height, -self.game.walker.y]).as_vec3().truncate();
        let exit = (0..place.s.exits.len()).filter(|&i| place.s.exits[i].leads != desc::Leads::Shop).min_by(|&a, &b| {
            let far = |i: usize| place.s.exits[i].at.truncate().distance(p);
            far(a).total_cmp(&far(b))
        }).context("a station without exits")?;
        self.enter_metro_walk(Some((exit, false)), None)?;
        Ok(true)
    }
    pub(super) fn metro_look(&mut self, right: f64, down: f64) -> bool {
        let k = (self.audio_preferences.first_person().sensitivity / 100.).to_radians() as f32;
        let Some(l) = &mut self.metro_walk.live else { return false };
        l.look -= right as f32 * k;
        l.pitch = (l.pitch - down as f32 * k).clamp(-1.43, 1.43);
        true
    }
    /// Which of the ordinary keys mean something underground. True when the key was used up.
    pub(super) fn metro_walk_key(&mut self, key: K, pressed: bool, repeat: bool) -> bool {
        if !self.metro_walk.below() || self.metro_trip.active() {
            return false;
        }
        match key {
            K::KeyW | K::KeyA | K::KeyS | K::KeyD | K::ArrowUp | K::ArrowDown | K::ArrowLeft | K::ArrowRight | K::ShiftLeft | K::ShiftRight
            | K::KeyE | K::Enter | K::KeyV | K::Escape | K::KeyP | K::KeyH | K::F1 | K::F5 | K::F11 | K::F12 => false,
            K::Digit1 | K::Digit2 | K::Digit3 | K::Digit4 if self.metro_deed() == Some(Deed::Ticket) => {
                if pressed && !repeat {
                    self.buy_metro_ticket(match key { K::Digit1 => 0, K::Digit2 => 1, K::Digit3 => 2, _ => 3 });
                }
                true
            }
            K::Digit1 | K::Digit2 | K::Digit3 => false,
            K::KeyM => {
                if pressed && !repeat && let Err(error) = self.open_metro_map() {
                    tracing::warn!(%error, "metro map");
                }
                true
            }
            _ => true,
        }
    }
    fn metro_deed(&self) -> Option<Deed> {
        let w = &self.metro_walk.live.as_ref()?.world;
        if w.ride.is_some() {
            return Some(Deed::Skip);
        }
        if w.aboard.is_some() {
            return None;
        }
        if w.place.s.machines.iter().any(|(p, n)| {
            let d = w.p - *p;
            d.z.abs() < 0.6 && d.truncate().length() < 1.9 && d.truncate().dot(*n) > 0.
        }) {
            return Some(Deed::Ticket);
        }
        w.on_platform().then_some(Deed::Menu)
    }
    pub(super) fn metro_walk_action(&mut self) -> Result<bool> {
        if self.game.paused { return Ok(false); }
        match self.metro_deed() {
            Some(Deed::Skip) => {
                let Some(l) = &mut self.metro_walk.live else { return Ok(false) };
                let seconds = l.world.skip();
                l.fade = 1.;
                self.metro_walk.owed += seconds;
                Ok(true)
            }
            Some(Deed::Ticket) => Ok(self.buy_metro_ticket(0)),
            Some(Deed::Menu) => self.open_metro_map(),
            None => Ok(false),
        }
    }
    fn buy_metro_ticket(&mut self, i: usize) -> bool {
        let cs = self.pause_menu.status().language == Lang::Cs;
        self.progress.observe_ticket();
        let bought = self.progress.wallet.buy_ticket(self.progress.clock.t, TICKETS[i]);
        if bought { self.progress.ticket_capture = TicketCapture::Purchased; }
        if let Some(l) = &mut self.metro_walk.live {
            if bought { l.dodging = false; l.bought = true; }
            l.say(match (bought, cs) {
                (true, true) => format!("Jízdenka na {}", valid(TICKETS[i].minutes)),
                (true, false) => format!("Ticket for {}", valid(TICKETS[i].minutes)),
                (false, true) => "Na jízdenku nemáš dost peněz".into(),
                (false, false) => "Not enough money for a ticket".into(),
            }, 3.5);
        }
        bought
    }
    /// The quick way: pick a station and watch the train on the map.
    fn open_metro_map(&mut self) -> Result<bool> {
        let Some(l) = &self.metro_walk.live else { return Ok(false) };
        if l.world.ride.is_some() || l.world.aboard.is_some() || l.arrival.is_some() || !self.metro_trip_ready() {
            return Ok(false);
        }
        let name = l.world.place.s.desc.name.clone();
        let Some(station) = self.metro.as_ref().and_then(|m| m.prepared().catalogue.stations().iter().position(|s| s.name == name && !s.train)) else { return Ok(false) };
        self.open_metro_trip(station)
    }
    /// Once a trip picked on the map is under way, the player is out of the station.
    pub(super) fn leave_metro_for_trip(&mut self) {
        if self.metro_walk.below() && !self.metro_station_shown() {
            self.metro_walk.live = None;
            self.metro_walk.armed = false;
            self.street_camera();
        }
    }
    /// One frame underground. The city above has its own steps.
    pub(super) fn tick_metro_walk(&mut self, dt: f32, input: Controls) -> Result<()> {
        if !self.metro_walk.below() || self.metro_trip.active() {
            return Ok(());
        }
        let cs = self.pause_menu.status().language == Lang::Cs;
        let view = self.game.view;
        let day = self.metro_day();
        let paid = self.progress.wallet.ticket_left(self.progress.clock.t) > 0.;
        let l = self.metro_walk.live.as_mut().expect("underground");
        let forward = Vec2::from_angle(l.look);
        let motion = if view == View::Overhead {
            match input.aim {
                Some(a) => Vec2::from_angle(a.h as f32) * a.mag as f32,
                None => Vec2::new(-input.steer as f32, input.throttle as f32),
            }
        } else {
            let (ahead, left) = match input.aim {
                Some(a) => ((a.h.sin() * a.mag) as f32, (-a.h.cos() * a.mag) as f32),
                None => (input.throttle as f32, input.steer as f32),
            };
            forward * ahead + forward.perp() * left
        }.clamp_length_max(1.);
        let run = input.run || input.aim.is_some_and(|a| a.mag > 0.9);
        if view == View::Eye {
            l.world.yaw = l.look;
        } else if motion.length_squared() > 1e-4 {
            let turn = (motion.y.atan2(motion.x) - l.world.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            l.world.yaw += turn * (1. - (-12. * dt).exp());
        }
        let (yaw, aboard, riding) = (l.world.yaw, l.world.aboard, l.world.ride.is_some());
        let walked = l.world.walked;
        let extra = l.world.tick(dt, motion * if run { RUN } else { WALK });
        // A train that turns, or its own frame during a ride, turns the look as well.
        if l.world.ride.is_some() != riding {
            l.look += l.world.yaw - yaw;
            l.height = l.world.p.z;
            l.glide = Vec3::ZERO;
        }
        self.metro_walk.owed += extra.max(0.);
        self.settle_metro_clock();
        let l = self.metro_walk.live.as_mut().expect("underground");
        let pace = if dt > 0. { ((l.world.walked - walked) / dt / WALK).clamp(0., 1.) } else { 0. };
        let speed = if dt > 0. { ((l.world.walked - walked) / dt).clamp(0., RUN) } else { 0. };
        l.moving += (pace - l.moving) * (1. - (-9. * dt).exp());
        l.height += (l.world.p.z - l.height) * (1. - (-14. * dt).exp());
        if (l.height - l.world.p.z).abs() > 1. { l.height = l.world.p.z; }
        l.glide *= (-5. * dt).exp();
        l.fade = (l.fade - dt * 2.2).max(0.);
        let adapted = if l.world.ride.is_some() || l.world.aboard.is_some() { 0.9 } else { mesh::adapt_near(&l.world.place.s, &l.world.place.light, l.world.p, &day) };
        l.exposure += (adapted - l.exposure) * (1. - (-1.6 * dt).exp());
        l.note = l.note.take().and_then(|(t, left)| (left > dt).then_some((t, left - dt)));
        if aboard.is_none() && l.world.aboard.is_some() && !l.checked {
            l.checked = true;
            l.dodging = !paid;
            if !paid { l.say(if cs { "Jedeš bez jízdenky" } else { "You are riding without a ticket" }, 4.); }
        }
        for e in std::mem::take(&mut l.world.events) {
            // Everything that is told by sound is told in writing as well.
            match &e {
                Event::Coming(i) => {
                    let t = &l.world.trains[*i];
                    if let Some(w) = t.way && !riding && l.world.on_platform() {
                        let to = l.world.towards(w).to_owned();
                        l.say(if cs { format!("Přijíždí vlak směr {to}") } else { format!("Train to {to} is coming") }, 4.);
                    }
                }
                Event::Closing if l.world.near_train().is_some_and(|t| t.1 < 6.) => l.say(if cs { "Ukončete výstup a nástup, dveře se zavírají" } else { "Doors are closing" }, 3.),
                Event::Next { name, change, last } => {
                    let mut text = if cs { format!("Příští stanice: {name}") } else { format!("Next station: {name}") };
                    if *change { text += if cs { "   přestup" } else { "   change here" }; }
                    if *last { text += if cs { "   konečná" } else { "   last stop" }; }
                    l.say(text, 7.);
                    l.travelled = true;
                }
                Event::Arrived { name } => l.say(name.clone(), 6.),
                _ => {}
            }
            if l.heard.len() < 16 { l.heard.push(e); }
        }
        self.pose_metro_walker(dt, speed)?;
        self.follow_metro_walker()?;
        self.surface_from_metro(dt)
    }
    /// Time a ride takes beyond what is played. The city above finishes every
    /// step under one time, so it is added between them.
    fn settle_metro_clock(&mut self) {
        if self.metro_walk.owed > 0. && !self.retained_r2_frame() {
            self.progress.clock.advance(std::mem::take(&mut self.metro_walk.owed));
        }
    }
    /// Keeps the surface walker at the exit the player is likeliest to use.
    fn follow_metro_walker(&mut self) -> Result<()> {
        let Some(l) = &self.metro_walk.live else { return Ok(()) };
        if l.arrival.is_some() {
            return Ok(());
        }
        let w = &l.world;
        let (id, exit, d, node) = if let Some(r) = &w.ride {
            let Some(d) = desc::by_name(&w.lines[r.way.line].stops[r.to].0) else { return Ok(()) };
            let hall = Vec2::from(d.halls[0].at);
            let Some((i, node)) = d.nodes.iter().enumerate().filter(|(_, n)| n.kind == Kind::Exit && n.leads != desc::Leads::Shop).min_by(|a, b| {
                Vec2::from(a.1.at).distance(hall).total_cmp(&Vec2::from(b.1.at).distance(hall))
            }) else { return Ok(()) };
            // Whichever exit it is, the player sees none of this street yet.
            if l.at.as_ref().is_some_and(|a| a.0 == d.id) { return Ok(()); }
            (d.id.clone(), usize::MAX, d, (Vec2::from(node.out.unwrap_or(node.at)), Vec2::ZERO, i))
        } else {
            let s = &w.place.s;
            let far = |i: usize| (s.exits[i].at - w.p).length();
            let Some(best) = (0..s.exits.len()).filter(|&i| s.exits[i].leads != desc::Leads::Shop).min_by(|&a, &b| far(a).total_cmp(&far(b))) else { return Ok(()) };
            if let Some((id, i)) = &l.at && *id == s.desc.id && (*i == best || s.exits.get(*i).is_some_and(|_| far(*i) < far(best) + 4.)) { return Ok(()); }
            // Moving the city about for somebody deep below would only cost time.
            if l.at.as_ref().is_some_and(|a| a.0 == s.desc.id) && far(best) > 60. { return Ok(()); }
            (s.desc.id.clone(), best, desc::by_id(&s.desc.id).expect("a known station"), {
                let e = &s.exits[best];
                match s.desc.nodes[e.node].out { Some(out) => (Vec2::from(out), Vec2::ZERO, best), None => (e.at.truncate(), e.dir, best) }
            })
        };
        if !self.metro_trip_ready() {
            return Ok(());
        }
        let p = node.0 + node.1 * 1.3;
        let target = [d.origin[0] + p.x as f64, d.origin[1] + p.y as f64];
        let same = l.at.as_ref().is_some_and(|a| a.0 == id);
        if same && self.place_metro_walker(target)? {
            self.metro_walk.live.as_mut().expect("underground").at = Some((id, exit));
            return Ok(());
        }
        let l = self.metro_walk.live.as_mut().expect("underground");
        l.arrival = Some(Arrival::new(target));
        l.at = Some((id, exit));
        Ok(())
    }
    /// Puts the surface walker on free pavement by `target`, when that street is loaded.
    fn place_metro_walker(&mut self, target: [f64; 2]) -> Result<bool> {
        let Some(mvp) = &self.mvp else { return Ok(false) };
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        // The door of a house can be some way from the stairs inside it. A spot shut in on
        // all sides, such as a hollow between walls, serves only when there is no other.
        for shut in [false, true] { for r in [0., 0.5, 1., 1.6, 2.4, 3.4, 5., 7., 9., 12., 15., 19., 24., 30.] {
            for j in 0..if r > 0. { 12 } else { 1 } {
                let (dy, dx) = (j as f64 * std::f64::consts::FRAC_PI_6).sin_cos();
                let (x, y) = (target[0] + dx * r, target[1] + dy * r);
                if !world.ready(x, y) { continue; }
                let mut support = sop_core::support::Support::default();
                support.track(&world, x, y);
                if support.level.unwrap_or(0) != 0 || sop_core::play::foot_blocked(&support.view(&world), x, y) { continue; }
                if !shut && !(0..8).any(|k| open_ahead(&world, &support, x, y, f64::from(k) * std::f64::consts::FRAC_PI_4) > 4.) { continue; }
                self.game.walker.x = x;
                self.game.walker.y = y;
                self.game.walker.vx = 0.;
                self.game.walker.vy = 0.;
                self.game.walker_support = support;
                self.game.camera.fresh = true;
                self.eye_camera = Default::default();
                self.native_follow.reset().map_err(|e| anyhow::anyhow!("metro follow: {e:?}"))?;
                return Ok(true);
            }
        } }
        Ok(false)
    }
    /// The way somebody looks when they come out: ahead, unless a wall stands right there.
    fn open_view(&self, ahead: f64) -> f64 {
        const FAR: f64 = 18.;
        let Some(mvp) = &self.mvp else { return ahead };
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        let w = &self.game.walker;
        let room = |h: f64| open_ahead(&world, &self.game.walker_support, w.x, w.y, h).min(FAR);
        if room(ahead) > 8. { return ahead; }
        (0..24).map(|k| ahead + f64::from(k) * std::f64::consts::PI / 12.)
            .map(|h| (h, room(h).min(room(h + 0.12)).min(room(h - 0.12)) + 5. * (h - ahead).cos()))
            .max_by(|a, b| a.1.total_cmp(&b.1)).map_or(ahead, |b| b.0)
    }
    /// Loads the street over the station the player is going to.
    pub(super) fn tick_metro_walk_arrival(&mut self, dt: f64) -> Result<()> {
        let Some(l) = &mut self.metro_walk.live else { return Ok(()) };
        let Some(mut at) = l.arrival.take() else { return Ok(()) };
        let mut hold = l.hold.take();
        self.progress.clock.advance(dt);
        let result = (|| -> Result<bool> {
            if let Some(i) = &mut self.police.inspector { i.reset_for_teleport(); }
            let mvp = self.mvp.as_ref().context("metro street absent")?;
            let stream = self.streaming.as_ref().context("metro streets absent")?;
            let world = GroundView::new(&mvp.world, self.streaming.as_ref());
            let p = self.metro_trip.prepared.clone().context("metro network absent")?;
            at.station_arrival = true;
            let ready = native_onfoot_arrival::step_with_density(
                &mut at, &mut hold, &p.footfall, Some(stream), p.catalogue.index(), &mut self.game, &stream.navigation, &stream.coverage, &world,
                self.city_crowd.as_mut().context("metro crowd absent")?,
                self.city_traffic.as_mut().context("metro traffic absent")?,
                &mut || self.random.draw(),
                &mut |traffic, game| {
                    let (motion, _) = self.city_motion.as_mut().context("metro arrival motion")?;
                    let mut base = self.player_vehicle.bodies(game);
                    crate::native_loose_life::release_arrival(traffic, &mut self.fire, self.police.owner.as_mut(), &mut self.medical, &mut self.refuse, self.missions.as_ref(), motion, &mut base)
                },
            )?;
            if !ready { return Ok(false); }
            if self.overhead_zoom.viewpoint(self.scene_epoch).is_some() {
                let w = &self.game.walker;
                let z = self.game.walker_support.view(&world).height(w.x, w.y);
                self.overhead_zoom.cut_centre(self.scene_epoch, [w.x, w.y], Some(z))?;
            }
            self.street.clear();
            if let Some(police) = &mut self.police.owner { police.wanted.metro_arrival(); }
            self.native_follow.reset().map_err(|e| anyhow::anyhow!("metro follow: {e:?}"))?;
            self.eye_camera = Default::default();
            if let Some((motion, bridge)) = &mut self.city_motion {
                let mut bodies = self.player_vehicle.bodies(&mut self.game);
                let traffic = self.city_traffic.as_mut().expect("traffic above");
                match &mut self.cycle_contacts {
                    Some(contacts) => bridge.refresh_poses_owned_with_cycles(motion, traffic, &mut bodies, &world, contacts),
                    None => bridge.refresh_poses_owned(motion, traffic, &mut bodies, &world),
                }.map_err(|e| anyhow::anyhow!("metro bodies: {e:?}"))?;
            }
            let camera = self.game.camera(&world, 0.);
            if let Some((view, crowd)) = self.crowd_visuals.as_mut().zip(self.city_crowd.as_ref()) {
                view.update(crowd, camera, 0.)?;
            }
            Ok(true)
        })();
        let l = self.metro_walk.live.as_mut().expect("underground");
        l.hold = hold;
        if !result? { l.arrival = Some(at); }
        Ok(())
    }
    /// Out through the top of the stairs, once the street there is loaded.
    fn surface_from_metro(&mut self, dt: f32) -> Result<()> {
        let cs = self.pause_menu.status().language == Lang::Cs;
        let reference = self.metro_reference();
        let Some(l) = &mut self.metro_walk.live else { return Ok(()) };
        let Some(exit) = l.world.exit() else { l.waiting = 0.; return Ok(()) };
        l.waiting += dt;
        if l.world.walked > 0.6 && l.world.place.s.exits[exit].leads == desc::Leads::Shop {
            l.say(if cs { "Tudy se jde jen do budovy. Na ulici vede jiný výstup." } else { "This way only leads into a building. Take another exit to the street." }, 1.);
            return Ok(());
        }
        let s = &l.world.place.s;
        let e = &s.exits[exit];
        // Somebody who has just come down still faces the station.
        if l.world.walked < 0.6 { return Ok(()); }
        let here = l.at.as_ref().is_some_and(|a| a.0 == s.desc.id);
        let site = Site::of(&s.desc, reference);
        let door = e.leads == desc::Leads::Door;
        let across = (l.world.p - e.at).truncate().dot(e.dir.perp()).clamp(-1.2, 1.2);
        let c = match s.desc.nodes[e.node].out {
            Some(out) => site.city(Vec2::from(out).extend(e.at.z)),
            None => site.city(e.at + (e.dir * 1.1 + e.dir.perp() * across).extend(0.)),
        };
        let threshold = site.city(e.at);
        let (look, pitch, dodging, travelled) = (l.look, l.pitch, l.dodging, l.travelled);
        if !here || l.arrival.is_some() || self.profile_frame_pending() || !self.place_metro_walker([c[0], -c[2]])? {
            if let Some(l) = self.metro_walk.live.as_mut().filter(|l| l.waiting > 0.5) { l.say(if cs { "Ulice nad schody se ještě načítá…" } else { "The street above is still loading…" }, 1.); }
            return Ok(());
        }
        let near = l_place(&self.metro_walk);
        // Out of a house its wall lies behind, whichever way the stairs inside turned.
        let (x, y) = (self.game.walker.x - threshold[0], self.game.walker.y + threshold[2]);
        let (look, pitch) = if door && x.hypot(y) > 1. { (y.atan2(x), 0.) } else { (f64::from(look), f64::from(pitch)) };
        self.game.walker.h = self.open_view(look);
        self.game.orbit_yaw = 0.;
        self.game.orbit_pitch = pitch;
        self.metro_walk.live = None;
        self.metro_walk.near = near;
        self.metro_walk.armed = false;
        self.metro_walk.surfaced += 1;
        if travelled { self.statistics.did(crate::native_statistics::Event::MetroArrival); }
        if dodging && travelled && self.reserve_inspector_trip()?.is_some() && let Some(i) = &mut self.police.inspector {
            i.arrived(true, Some(self.transit_random.check()), [self.game.walker.x, self.game.walker.y])?;
        }
        self.native_follow.reset().map_err(|e| anyhow::anyhow!("camera after the stairs: {e:?}"))?;
        self.game.camera.fresh = true;
        self.street_camera();
        Ok(())
    }
    /// An eye over the player's place in the street. The city may take a step before the next
    /// picture sets the real one, and it needs some camera for that.
    fn street_camera(&mut self) {
        let w = &self.game.walker;
        let h = self.game.walker_support.height.unwrap_or(0.) + 1.7;
        self.camera = Some(Camera { eye: [w.x, h, -w.y], target: [w.x + 1., h, -w.y], up: [0., 1., 0.], fov: 55., near: 0.1 });
    }
    pub(super) fn metro_camera(&self) -> Option<Camera> {
        let l = self.metro_walk.live.as_ref()?;
        let w = &l.world;
        let riding = w.ride.is_some();
        let site = if riding { Site { origin: [0.; 2], height: 0. } } else { Site::of(&w.place.s.desc, self.metro_reference()) };
        let feet = Vec3::new(w.p.x, w.p.y, l.height) + l.glide;
        let ahead = vec3(l.look.cos() * l.pitch.cos(), l.look.sin() * l.pitch.cos(), l.pitch.sin());
        let make = |eye: Vec3, look: Vec3, up: Vec3, fov: f64| Camera {
            eye: site.city(eye), target: site.city(eye + look), up: [f64::from(up.x), f64::from(up.z), -f64::from(up.y)], fov, near: 0.05,
        };
        Some(match self.game.view {
            View::Overhead => {
                let near = (46. * self.overhead_zoom.factor() as f32).clamp(14., 120.);
                if let Some(c) = l.above {
                    // From the street's own distance down to a station's, as the stairs go.
                    let deep = w.exit_near(60.).map_or(1., |e| ((w.place.s.exits[e].at.z - w.p.z) / 7.).clamp(0., 1.));
                    let deep = deep * deep * (3. - 2. * deep);
                    let far = DVec3::from(c.eye).length();
                    let k = f64::from(near + (far as f32 - near) * (1. - deep)) / far.max(1.);
                    let base = site.city(feet);
                    let at = |p: [f64; 3], k: f64| [base[0] + p[0] * k, base[1] + p[1] * k, base[2] + p[2] * k];
                    return Some(Camera { eye: at(c.eye, k), target: at(c.target, k), near: 0.5, ..c });
                }
                let look = vec3(0., 0.54, -0.84).normalize();
                make(feet - look * near, look, Vec3::Y, 38.)
            }
            View::Eye => {
                let sway = if self.walking_motion() { l.moving } else { 0. };
                let t = w.walked * std::f32::consts::PI / 0.74;
                let side = Vec2::from_angle(l.look).perp() * (t.sin() * 0.012 * sway);
                // The car sways a little over the joints.
                let ride = if riding && self.walking_motion() { vec3(0., (w.time as f32 * 2.1).sin() * 0.006, (w.time as f32 * 3.7).sin() * 0.004) } else { Vec3::ZERO };
                make(feet + Vec3::Z * (EYE - (t.cos().abs() - 0.6) * 0.022 * sway) + side.extend(0.) + ride, ahead, Vec3::Z, self.audio_preferences.first_person().fov)
            }
            View::Third => {
                let head = feet + Vec3::Z * 1.62;
                let back = -(ahead * 1f32.min(1.)).normalize_or(Vec3::NEG_X) + Vec3::Z * 0.06;
                let back = back.normalize();
                let far = w.room_behind(head, back, 3.1);
                make(head + back * far, ahead, Vec3::Z, 55.)
            }
        })
    }
    /// After the ordinary extraction: the player's real eye, and whether the street shows.
    pub(super) fn refresh_metro_camera(&mut self, dt: f32) {
        let Some(camera) = self.metro_camera() else { return };
        let reference = self.metro_reference();
        let view = self.game.view;
        let Some(l) = &mut self.metro_walk.live else { return };
        let w = &l.world;
        let s = &w.place.s;
        let sees = w.ride.is_none() && l.arrival.is_none() && l.at.as_ref().is_some_and(|a| a.0 == s.desc.id) && w.exit_near(26.).is_some_and(|e| {
            let e = &s.exits[e];
            let eye = Site::of(&s.desc, reference).local(camera.eye).as_vec3();
            if view == View::Overhead {
                // The eye hangs over the ground here; what counts is where the player stands.
                return !e.opening.is_empty() && w.p.z > e.at.z - 3.5;
            }
            !e.opening.is_empty() && (eye.z > e.at.z - 0.3 || {
                let mid = e.opening.iter().copied().sum::<Vec3>() / e.opening.len() as f32;
                e.opening.iter().map(|p| mid + (*p - mid) * 0.8).chain([mid]).any(|p| s.sight(eye, (p - eye).normalize_or_zero(), p.distance(eye) + 1.) > p.distance(eye) - 0.4)
            })
        });
        l.open = if sees { 0.5 } else { (l.open - dt).max(0.) };
        if l.open > 0. {
            self.camera = Some(camera);
        } else {
            // Streets load around the camera: keep it where the player will come up.
            self.street_camera();
        }
    }
    /// While a trip is only being picked on the map, the player still stands in the station.
    pub(super) fn metro_station_shown(&self) -> bool {
        !self.metro_trip.active() || self.metro_walk.below() && self.metro_trip.trip.is_none() && self.metro_trip.phase() != Some(native_metro_trip::Phase::Arriving)
    }
    /// Before the city's own extraction: whether this frame needs any of it.
    pub(super) fn metro_walk_alone(&mut self, dt: f32) -> bool {
        if !self.metro_walk.below() || !self.metro_station_shown() || self.gpu.is_none() {
            return false;
        }
        self.write_metro_rows();
        self.refresh_metro_camera(dt);
        self.metro_walk.hides_city()
    }
    /// Whether the station has to be drawn into the city's picture.
    pub(super) fn metro_joins(&self) -> bool {
        let s = &self.metro_walk;
        s.painter.is_some() && self.metro_station_shown() && !self.navigation_map.active() && !self.menu_loading
            && (s.live.is_some() || s.near.as_ref().is_some_and(|p| s.drawn.contains_key(&p.s.desc.id)) && self.metro_mouth().is_some_and(|m| m.1 < 90.))
    }
    /// The city's own sky, sun and grade; the stations keep no weather of their own.
    pub(super) fn metro_day(&self) -> Day {
        let Some(l) = self.lighting_state else { return Day::default() };
        let v = |a: [f64; 3]| glam::DVec3::from(a).as_vec3();
        let mut c = City {
            sky: v(l.hemi_sky), ground: v(l.hemi_ground), sun: v(l.sun_radiance),
            // The street has its height along y and south along z.
            to_sun: vec3(l.sun_direction[0] as f32, -l.sun_direction[2] as f32, l.sun_direction[1] as f32),
            exposure: l.exposure as f32, dark: l.dark as f32,
            shadow: v(l.look.shadow), light: v(l.look.light), sat: l.look.sat as f32, contrast: l.look.contrast as f32,
            glow: self.post.settings().glow, wet: self.progress.weather.conditions().wet as f32, snow: self.progress.weather.conditions().cover as f32, ..City::default()
        };
        if let Some(sky) = &self.sky_state {
            let a = &sky.atmosphere;
            (c.zenith, c.horizon) = (v(a.dome.zenith), v(a.dome.horizon));
            if a.fog.enabled { c.haze = ((150. - a.fog.near) / (a.fog.far - a.fog.near).max(1.)).clamp(0., 1.) as f32; }
        } else {
            (c.zenith, c.horizon) = (c.sky * 0.3, c.sky * 0.6);
        }
        Day::new(c)
    }
    /// The whole frame underground, without the city.
    pub(super) fn present_metro_walk(&mut self) -> Result<bool> {
        let camera = self.metro_camera().context("metro camera")?;
        let (reference, day, view) = (self.metro_reference(), self.metro_day(), self.game.view);
        let gpu = self.gpu.as_mut().context("GPU absent")?;
        let _ = gpu.renderer.device.poll(wgpu::PollType::Poll);
        let (texture, _) = gpu.surface.acquire()?;
        let (wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame)) = texture else { return Ok(false) };
        let out = gpu.output_view(&frame.texture)?;
        let format = gpu.output_format()?;
        let size = [gpu.config.width, gpu.config.height];
        self.metro_walk.paint(&gpu.renderer.device, &gpu.renderer.queue, (&out, format.format()), size, camera, view, reference, &day, None, None);
        gpu.renderer.draw_hud_over(OutputAttachment { view: &out, extent: SourceExtent::new(size[0], size[1])?, format }, false)?;
        gpu.renderer.queue.present(frame);
        gpu.surface.presented()?;
        Ok(true)
    }
    fn write_metro_rows(&mut self) {
        let cs = self.pause_menu.status().language == Lang::Cs;
        let deed = self.metro_deed();
        let left = self.progress.wallet.ticket_left(self.progress.clock.t);
        let money = self.progress.wallet.balance;
        let clock = (self.progress.clock.hour() as u8, self.progress.clock.minute() as u8);
        let folded = self.audio_preferences.help_folded();
        let pad = self.pad.using_pad();
        let Some(l) = &mut self.metro_walk.live else { return };
        let w = &l.world;
        let rows = &mut l.rows;
        rows.clear();
        let letters: Vec<&str> = w.place.s.halls.iter().map(|h| h.desc.line.as_str()).collect();
        match &w.ride {
            Some(r) => rows.push(format!("METRO {}   {}", w.lines[r.way.line].letter, w.lines[r.way.line].stops[r.to].0)),
            None => rows.push(format!("METRO {}   {}", letters.join(" "), w.place.s.desc.name)),
        }
        rows.push(format!("{:02}:{:02}   {}", clock.0, clock.1, sop_core::money::kc(money, cs)));
        rows.push(if left > 0. {
            if cs { format!("Jízdenka platí ještě {} min", (left / 60.).ceil()) } else { format!("Ticket valid for {} min", (left / 60.).ceil()) }
        } else if cs { "Bez jízdenky".into() } else { "No ticket".into() });
        if w.ride.is_none() && w.aboard.is_none() {
            for i in 0..w.trains.len() {
                if let (Some(way), Some(s)) = (w.trains[i].way, w.due(i)) && (letters.len() < 2 || w.at_hall() == Some(w.trains[i].hall)) {
                    rows.push(format!("{}  {}  {}", w.lines[way.line].letter, w.towards(way), minutes(s, cs)));
                }
            }
        } else if let Some(i) = w.aboard && let Some(way) = w.trains.get(i).and_then(|t| t.way) {
            rows.push(format!("{}  {}", w.lines[way.line].letter, w.towards(way)));
            if let Phase::Standing(s) = w.trains[i].phase && s > 3. {
                rows.push(if cs { format!("Odjezd za {} s", s as i32) } else { format!("Leaves in {} s", s as i32) });
            }
        }
        if let Some((n, _)) = &l.note { rows.push(String::new()); rows.push(n.clone()); }
        let key = if pad { "Y" } else { "E" };
        match deed {
            Some(Deed::Skip) => rows.push(if cs { format!("{key}   Přeskočit jízdu") } else { format!("{key}   Skip the ride") }),
            Some(Deed::Ticket) => {
                rows.push(if cs { format!("{key}   Jízdenka {} za {}", valid(TICKETS[0].minutes), sop_core::money::kc(TICKETS[0].price, cs)) } else { format!("{key}   Ticket {}, {}", valid(TICKETS[0].minutes), sop_core::money::kc(TICKETS[0].price, cs)) });
                if !pad { for (i, t) in TICKETS.iter().enumerate().skip(1) { rows.push(format!("{}   {}   {}", i + 1, valid(t.minutes), sop_core::money::kc(t.price, cs))); } }
            }
            Some(Deed::Menu) => rows.push(if cs { format!("{key}   Vybrat spoj na mapě") } else { format!("{key}   Pick a trip on the map") }),
            None => {}
        }
        if !folded && !pad && l.world.walked < 25. && deed != Some(Deed::Ticket) {
            rows.push(if cs { "V pohled  ·  Shift běh  ·  M mapa metra" } else { "V view  ·  Shift run  ·  M metro map" }.into());
        }
    }
    /// Sound from what the station and its trains do; the room is measured, not described.
    pub(super) fn hear_metro(&mut self, dt: f32) {
        use crate::audio::metro::{Cue, Frame, TRAINS, Train};
        let view = self.game.view;
        let Some(sound) = &self.sound else { return };
        let Some(l) = self.metro_walk.live.as_mut().filter(|_| !self.metro_trip.active() || self.metro_trip.trip.is_none()) else {
            // A trace of the station reaches the pavement by its stairs.
            sound.metro.frame(Frame::default());
            return;
        };
        let w = &l.world;
        let s = &w.place.s;
        let ear = w.p + Vec3::Z * 1.6;
        let right = if view == View::Overhead { Vec2::X } else { -Vec2::from_angle(l.look).perp() };
        let pan = |at: Vec3| { let d = at - ear; d.truncate().dot(right) / d.length().max(1.5) };
        let within = w.ride.is_some() || w.aboard.is_some();
        l.measured += dt;
        if l.measured > 0.3 {
            l.measured = 0.;
            // The mean way to a wall says how large the room is, and that how long it rings.
            let (mut sum, mut n) = (0., 0.);
            for i in 0..18 {
                let a = i as f32 * 2.4;
                let up = (i % 3) as f32 * 0.45 - 0.2;
                let d = Vec2::from_angle(a).extend(up).normalize();
                sum += s.sight(ear, d, 60.);
                n += 1.;
            }
            let mean: f32 = sum / n;
            l.room = if within { [0.18, 0.25, 0.1] } else { [(0.3 + mean * 0.19).clamp(0.4, 3.4), (0.3 + mean * 0.02).min(0.62), 0.75] };
        }
        let mut f = Frame { ring: l.room[0], wet: l.room[1], hard: l.room[2], inside: within as u8 as f32, air: 1., ..Default::default() };
        // The street fades with the way down from it.
        f.cover = if w.ride.is_some() { 1. } else { w.exit_near(26.).map_or(1., |e| {
            let e = &s.exits[e];
            ((e.at.distance(w.p) - 1.) / 22.).clamp(0., 1.)
        }) };
        if let Some(r) = &w.ride {
            let left = r.total - r.t;
            f.own_speed = 19.4f32.min(4. + r.t * 2.).min(15. + left * 0.6);
            f.own_pull = if r.t < 9. { 1. } else if left < 7. { -0.8 } else { 0.1 };
        }
        let mut heard: Vec<Train> = Vec::with_capacity(8);
        for (i, t) in w.trains.iter().enumerate() {
            let pull = match t.phase { Phase::Coming(_) if t.speed < 14.9 => -0.8, Phase::Leaving(_) if t.speed < 14.9 => 1., _ => 0. };
            if w.aboard == Some(i) {
                (f.own_speed, f.own_pull) = (t.speed, pull);
                continue;
            }
            if let Some(at) = w.frame(i) {
                let own = at.own(w.p);
                let along = (own.x.abs() - things::TRAIN * 0.5).max(0.);
                let far = Vec2::new(along, own.y).length() + (own.z.abs() - 1.).max(0.) * 2.;
                let near = at.out(vec3(own.x.clamp(-things::TRAIN * 0.5, things::TRAIN * 0.5), 0., 0.));
                heard.push(Train { far, pan: pan(near), speed: t.speed.max(0.01), pull, gain: 1. });
            } else if let (Phase::Away(left), Some(_)) = (t.phase, w.due(i)) && left < 14. {
                let h = &s.halls[t.hall];
                let ahead = h.desc.tracks[h.track(t.side)].ahead as f32;
                let mouth = h.point(-ahead * h.length * 0.5, t.side as f32 * h.gap * 0.5, h.floor(t.side));
                heard.push(Train { far: 300. + left * 15. + mouth.distance(w.p) * 0.5, pan: pan(mouth), speed: 15., pull: 0., gain: 1. - left / 14. });
            }
        }
        heard.sort_by(|a, b| a.far.total_cmp(&b.far));
        for (o, t) in f.trains.iter_mut().zip(heard.iter().take(TRAINS)) { *o = *t; }
        if !within {
            for i in &s.inclines {
                if !i.lanes.iter().any(|l| matches!(l.kind, sop_metro::layout::LaneKind::Moving(_))) { continue; }
                let p = i.point(i.local(w.p.truncate()).x.clamp(0., i.run()), 0.);
                let g = 1. / (1. + (p.distance(w.p) / 4.).powi(2));
                if g > f.escalator { (f.escalator, f.escalator_pan) = (g, pan(p) * 0.6); }
            }
            f.feet = w.steps_near() as f32 * 1.7;
        }
        sound.metro.frame(f);
        if (w.walked - l.trod).abs() > 0.76 {
            l.trod = w.walked;
            sound.metro.cue(Cue::Step, 0.55, 0.);
        }
        if std::mem::take(&mut l.bought) { sound.metro.cue(Cue::Ticket, 0.8, 0.); }
        let near = w.near_train().map_or(0., |t| 1. / (1. + t.1 / 9.));
        for e in l.heard.drain(..) {
            let (cue, gain) = match e {
                Event::DoorsOpen => (Cue::Open, near),
                Event::DoorsShut => (Cue::Shut, near),
                Event::Closing => (Cue::Warn, near * 0.8),
                Event::Coming(_) if !within => (Cue::Gong, 0.45),
                Event::Next { .. } | Event::Arrived { .. } => (Cue::Gong, 0.6),
                Event::Lift | Event::LiftDoor => (Cue::Shut, 0.35),
                _ => continue,
            };
            sound.metro.cue(cue, gain, 0.);
        }
    }
    /// A picture of a frame that holds nothing of the city.
    pub(super) fn capture_metro_walk(&mut self, path: &std::path::Path, clean: bool, feedback: Option<&mut Vec<u8>>) -> Result<()> {
        let camera = self.metro_camera().context("metro camera")?;
        let (reference, day, view) = (self.metro_reference(), self.metro_day(), self.game.view);
        let gpu = self.gpu.as_ref().context("GPU absent")?;
        let (r, w, h) = (&gpu.renderer, gpu.config.width, gpu.config.height);
        let extent = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let texture = r.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("metro capture"), size: extent, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[],
        });
        let out = texture.create_view(&Default::default());
        self.metro_walk.paint(&r.device, &r.queue, (&out, wgpu::TextureFormat::Rgba8Unorm), [w, h], camera, view, reference, &day, None, None);
        if !clean {
            r.draw_hud_over(OutputAttachment { view: &out, extent: SourceExtent::new(w, h)?, format: OutputFormat::Rgba8Unorm }, false)?;
        }
        let stride = (w * 4).div_ceil(256) * 256;
        let buffer = r.device.create_buffer(&wgpu::BufferDescriptor { label: Some("metro capture"), size: u64::from(stride) * u64::from(h), usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut encoder = r.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(texture.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: Some(h) } }, extent);
        r.queue.submit([encoder.finish()]);
        let (send, recv) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| { let _ = send.send(r); });
        r.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(std::time::Duration::from_secs(10)) })?;
        recv.recv()??;
        let pixels: Vec<u8> = buffer.slice(..).get_mapped_range()?.chunks_exact(stride as usize).flat_map(|row| row[..w as usize * 4].iter().copied()).collect();
        if let Some(output) = feedback { return crate::native_feedback::picture(&pixels, w, h, output); }
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) { std::fs::create_dir_all(parent)?; }
        let mut png = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path)?), w, h);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.write_header()?.write_image_data(&pixels)?;
        Ok(())
    }
    pub(super) fn metro_walk_status(&self) -> serde_json::Value {
        let s = &self.metro_walk;
        let mut v = serde_json::json!({
            "near": s.near.as_ref().map(|p| p.s.desc.name.clone()), "loading": s.loading.as_ref().map(|l| l.0.clone()), "painter": s.painter.is_some(),
            "ready": s.near.is_some() && s.painter.is_some() && self.metro_trip.prepared.is_some(),
            "exits": s.near.as_ref().map(|p| p.s.exits.iter().map(|e| e.name.clone()).collect::<Vec<_>>()),
            "leads": s.near.as_ref().map(|p| p.s.exits.iter().map(|e| if e.lift.is_some() { "lift".into() } else { format!("{:?}", e.leads).to_lowercase() }).collect::<Vec<_>>()), "error": s.error, "entered": s.entered, "surfaced": s.surfaced, "drawn_bytes": s.drawn.values().map(|d| d.0.bytes).sum::<u64>() + s.models.values().map(|d| d.bytes).sum::<u64>(),
            "echo": s.near.as_ref().and_then(|p| s.drawn.get(&p.s.desc.id)).map(|d| d.1.ready()),
        });
        // What of the street above is unfinished; only a whole step of it can be left for another street.
        v["city_waits"] = [self.city_continuation.map(|c| format!("{:?}", c.phase)), self.contact_prefix.as_ref().map(|_| "contacts".into()),
            self.tram_service.frame_pending().then(|| "transit".into()), (self.retained_r2_frame() && self.city_continuation.is_none()).then(|| "solve".into())].into_iter().flatten().collect::<Vec<String>>().into();
        if let Some(l) = &s.live {
            let w = &l.world;
            v["live"] = serde_json::json!({
                "station": w.place.s.desc.name, "position": w.p.to_array(), "look": l.look, "aboard": w.aboard, "platform": w.on_platform(), "guests": w.guests(),
                "ride": w.ride.as_ref().map(|r| serde_json::json!({"to": w.lines[r.way.line].stops[r.to].0, "t": r.t, "total": r.total})),
                "street": l.at.as_ref().map(|a| a.0.clone()), "exit": l.at.as_ref().map(|a| a.1), "arriving": l.arrival.is_some(), "hold": l.hold, "city": l.open > 0., "dodging": l.dodging, "exposure": l.exposure, "note": l.note.as_ref().map(|n| n.0.clone()),
                "trains": (0..w.trains.len()).map(|i| format!("{:?} doors {:.1}", w.trains[i].phase, w.trains[i].doors)).collect::<Vec<_>>(),
            });
        }
        v
    }
}
/// Where a saved game left the player underground.
pub(super) fn saved(data: &sop_app::persistence::SaveData) -> Option<Saved> {
    let v = data.field_value(&["metro"]).ok()??;
    serde_json::from_value::<Saved>(v).ok().filter(|s| desc::by_id(&s.station).is_some())
}
fn l_place(s: &State) -> Option<Arc<Place>> {
    s.live.as_ref().map(|l| l.world.place.clone())
}
impl App {
    /// For checks and pictures.
    pub(super) fn metro_walk_command(&mut self, enter: Option<usize>, stand: Option<[f32; 3]>, look: Option<f32>, pitch: Option<f32>, act: bool, spot: Option<&str>) -> Result<()> {
        if let Some(e) = enter {
            if let Some(place) = l_place(&self.metro_walk) {
                self.metro_walk.near = Some(place);
                self.metro_walk.live = None;
                self.street_camera();
            }
            ensure!(self.metro_walk.near.as_ref().is_some_and(|p| e < p.s.exits.len()), "no such exit here");
            self.enter_metro_walk(Some((e, false)), None)?;
        }
        if act { ensure!(self.metro_walk_action()?, "nothing to do here"); }
        if stand.is_none() && look.is_none() && pitch.is_none() && spot.is_none() { return Ok(()); }
        let l = self.metro_walk.live.as_mut().context("not in the metro")?;
        if let Some(spot) = spot {
            let w = &l.world;
            let s = &w.place.s;
            let (p, a) = match spot {
                "platform" => {
                    let i = w.trains.iter().position(|t| t.way.is_some()).context("no trains here")?;
                    let (h, side) = (&s.halls[w.trains[i].hall], w.trains[i].side);
                    (h.point(-h.length * 0.22, h.lane(side), h.floor(side)), h.dir.y.atan2(h.dir.x) + 0.2 * h.out(side))
                }
                "stairs" => {
                    let i = s.inclines.iter().filter(|i| i.exit.is_none()).max_by(|a, b| (a.b.z - a.a.z).total_cmp(&(b.b.z - b.a.z))).or(s.inclines.first()).context("no stairs here")?;
                    (i.a - (i.dir() * 4.).extend(0.), i.dir().y.atan2(i.dir().x))
                }
                "exit" => {
                    let e = (0..s.exits.len()).filter(|&e| s.exits[e].leads != desc::Leads::Shop).min_by(|&a, &b| s.exits[a].at.distance(w.p).total_cmp(&s.exits[b].at.distance(w.p))).context("no way to the street")?;
                    match s.inclines.iter().find(|i| i.exit == Some(e)) {
                        Some(i) => (i.point(i.run() * 0.45, 0.), i.dir().y.atan2(i.dir().x)),
                        None => { let e = &s.exits[e]; (s.settle(e.at - (e.dir * 2.5).extend(0.)), e.dir.y.atan2(e.dir.x)) }
                    }
                }
                "lift" => {
                    let i = s.lifts.iter().min_by(|a, b| a.at.distance(w.p.truncate()).total_cmp(&b.at.distance(w.p.truncate()))).context("no lift here")?;
                    let (f, z) = (i.face[0], i.z[0]);
                    ((i.at + f * 2.6).extend(z), (-f).y.atan2(-f.x))
                }
                "machine" => {
                    let (p, n) = *s.machines.first().context("no ticket machine")?;
                    (p + (n * 1.1).extend(0.), (-n).y.atan2(-n.x))
                }
                "door" | "car" => {
                    let i = w.trains.iter().position(|t| t.doors > 0.9).context("no open train")?;
                    let f = w.frame(i).context("no train")?;
                    let h = &s.halls[w.trains[i].hall];
                    let own = h.at + h.dir * h.local(f.at.truncate()).x;
                    let side = f.own(own.extend(f.at.z)).y.signum();
                    let door = things::Type::of(&w.lines[w.trains[i].way.context("a train without a line")?.line].letter).doors()[1];
                    let (from, to) = (f.out(vec3(door, side * 2.6, 0.)), f.out(vec3(door, 0., 0.)));
                    let d = to - from;
                    (if spot == "door" { from } else { to }, d.y.atan2(d.x))
                }
                _ => anyhow::bail!("no such spot"),
            };
            l.world.p = if spot == "car" { p } else { s.settle(p) };
            l.world.walked += 1.;
            l.height = l.world.p.z;
            l.glide = Vec3::ZERO;
            (l.look, l.world.yaw, l.pitch) = (a, a, 0.);
        }
        if let Some(p) = stand {
            l.world.p = l.world.place.s.settle(p.into());
            l.world.walked += 1.;
            l.height = l.world.p.z;
            l.glide = Vec3::ZERO;
        }
        if let Some(a) = look { l.look = a; l.world.yaw = a; }
        if let Some(a) = pitch { l.pitch = a; }
        Ok(())
    }
}
