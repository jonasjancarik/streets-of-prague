//! Actual N/pointer map choice; no actor, route query side effects or clock.
#[path = "native_navigation_map/hits.rs"]
mod hits;
#[path = "native_navigation_map/tiles.rs"]
mod tiles;
#[path = "native_navigation_map/touch.rs"]
mod touch;
#[path = "native_navigation_map/roads.rs"]
mod roads;
use crate::navigation::Navigation;
use anyhow::{Context, Result, ensure};
use sop_app::persistence::preferences::Lang;
use sop_core::{network::GraphMemory, satnav::Goal};
use sop_render::{
    minimap::Segment,
    navigation_map::{Frame, Picture},
};
use sop_world::{
    MapIndex,
    geo::LocalProjection,
    streaming::{Coverage, NearbyTiles},
};
use std::{mem::size_of, sync::Arc};
const BYTES: usize = 4 * 1024 * 1024;
pub use sop_app::mvp::MapAction as Action;
#[derive(serde::Deserialize)]
struct Outline {
    rings: Vec<Vec<f64>>,
}
impl Outline {
    fn contains(&self, [lon, lat]: [f64; 2]) -> bool {
        let mut odd = false;
        for r in &self.rings {
            let mut j = r.len() - 2;
            for i in (0..r.len()).step_by(2) {
                if (r[i + 1] > lat) != (r[j + 1] > lat)
                    && lon < r[i] + (r[j] - r[i]) * (lat - r[i + 1]) / (r[j + 1] - r[i + 1])
                {
                    odd = !odd;
                }
                j = i;
            }
        }
        odd
    }
}

// Use a three CSS pixel tolerance for shaky clicks. Keep the world point
// beneath the initial press fixed regardless of redraw or event cadence.
#[derive(Clone,Copy,Debug)]
pub(super) struct Drag {
    pixel:[f64;2],
    anchor:[f64;2],
    moved:bool,
}
impl Drag {
    pub fn begin(frame:Frame,pixel:[f64;2])->Option<Self>{
        Some(Self {pixel,anchor:frame.point(pixel).ok()??,moved:false})
    }
    fn centre(&mut self,frame:Frame,pixel:[f64;2])->Option<[f64;2]>{
        let d=(pixel[0]-self.pixel[0]).hypot(pixel[1]-self.pixel[1]);
        if !self.moved && d < 3.*f64::from(frame.dpr){return None;}
        self.moved=true;
        let here=frame.point(pixel).ok()??;
        Some(std::array::from_fn(|i|frame.centre[i]+(self.anchor[i]-here[i])))
    }
    pub fn moved(&self)->bool{self.moved}
}

struct Prepared {
    index: Arc<MapIndex>,
    projection: LocalProjection,
    bounds: hits::Bounds,
    city: Outline,
    outline: Vec<Segment>,
    outside: Vec<[f32; 2]>,
    roads: roads::Roads,
    nearby: NearbyTiles,
    overview: Vec<sop_world::streaming::TileId>,
    _memory: GraphMemory,
    search: crate::native_map_search::State,
}
impl Prepared {
    fn new(index: &Arc<MapIndex>, nav: &Navigation) -> Result<Self> {
        let memory = nav.drive.budget().reserve_memory(BYTES)?;
        let projection =
            LocalProjection::new(index.bbox_wgs84.context("map projection unavailable")?)?;
        let raw = include_bytes!("../../../../src/prague.json");
        ensure!(raw.len() <= 64 * 1024, "city outline encoded limit");
        let city: Outline = serde_json::from_slice(raw)?;
        let count: usize = city.rings.iter().map(Vec::len).sum();
        ensure!(
            (1..=32).contains(&city.rings.len())
                && count <= 8192
                && city
                    .rings
                    .iter()
                    .all(|r| r.len() >= 6 && r.len() % 2 == 0 && r.iter().all(|n| n.is_finite())),
            "city outline limit"
        );
        let mut outline = Vec::new();
        outline.try_reserve_exact(count / 2)?;
        for r in &city.rings {
            for i in (0..r.len()).step_by(2) {
                let j = (i + 2) % r.len();
                let a = projection.to_local(r[i], r[i + 1])?;
                let b = projection.to_local(r[j], r[j + 1])?;
                outline.push(Segment {
                    a: a.map(|v| v as f32),
                    b: b.map(|v| v as f32),
                });
            }
        }
        let mut overview=Vec::new();
        overview.try_reserve_exact(nav.built_up_capacity())?;
        let p = Self {
            overview,
            index: index.clone(),
            outside: sop_world::geo::poster::exterior(&projection, &city.rings)?,
            projection,
            bounds: hits::Bounds::new(&city.rings[0]),
            city,
            outline,
            roads: roads::Roads::default(),
            nearby: NearbyTiles::new(4096)?,
            _memory: memory,
            search: Default::default(),
        };
        ensure!(
            p.retained_bytes() + 4096 <= BYTES,
            "map retained byte allowance"
        );
        Ok(p)
    }
    fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.roads.bytes()
            + self.nearby.retained_bytes()
            + self.overview.capacity()*size_of::<sop_world::streaming::TileId>()
            + self.outside.capacity() * size_of::<[f32; 2]>()
            + self.outline.capacity() * size_of::<Segment>()
            + self.city.rings.capacity() * size_of::<Vec<f64>>()
            + self
                .city
                .rings
                .iter()
                .map(|r| r.capacity() * 8)
                .sum::<usize>()
    }
}
#[derive(Default)]
pub struct State {
    prepared: Option<Prepared>,
    maps:tiles::Maps,
    contacts:touch::Contacts,
    active: bool,
    was_paused: bool,
    centre: [f64; 2],
    half_height: f64,
    selected: Option<Goal>,
    pending_point: Option<[f64; 2]>,
    pending_name: Option<Box<str>>,
    frame: Option<Frame>,
    latitude: f64,
    pick_radius: f64,
    fit_on_open: bool,
    // Source reuses MapLibre between openings. Remember only the camera,
    // never the tile cache, selected destination or prepared sheet.
    previous_view: Option<([f64;2],f64)>,
    start:bool,
    fit_city:bool,
    zoom_range:[f64;2],
    revision: Option<u64>,
    dirty: bool,
    note: Option<&'static str>,
    rows: [String; 8],
}
pub struct Outcome {
    pub goal: Option<Goal>,
    pub clear: bool,
    pub closed: bool,
}
impl State {
    pub fn active(&self) -> bool {
        self.active
    }
    pub fn interest(&self) -> Option<[f64; 2]> {
        self.active
            .then_some(self.pending_point.unwrap_or(self.centre))
    }
    pub fn was_paused(&self) -> bool {
        self.was_paused
    }
    pub fn reset(&mut self) {
        *self = Default::default();
    }
    pub fn open(
        &mut self,
        index: &Arc<MapIndex>,
        nav: &Navigation,
        me: [f64; 2],
        current: Option<&Goal>,
        paused: bool,
    ) -> Result<()> {
        ensure!(!self.active, "map already open");
        ensure!(me.into_iter().all(f64::is_finite), "map actor point");
        if !self
            .prepared
            .as_ref()
            .is_some_and(|p| Arc::ptr_eq(&p.index, index))
        {
            self.prepared = Some(Prepared::new(index, nav)?);
            self.previous_view=None;
        }
        for row in &mut self.rows {
            if row.capacity() < 256 {
                row.try_reserve_exact(256 - row.len())?;
            }
        }
        self.centre = me;
        self.half_height = 560.;
        self.fit_on_open = true;
        self.start=false;
        self.fit_city=false;
        self.zoom_range=hits::range(470.,1.,50.);
        self.selected = current.cloned();
        self.pending_point = None;
        self.pending_name = None;
        self.was_paused = paused;
        self.active = true;
        self.frame = None;
        self.revision = None;
        self.dirty = true;
        self.note = None;
        Ok(())
    }
    pub(super) fn for_start(&mut self,fit_city:bool){
        self.start=true;
        self.fit_city=fit_city;
    }
    pub fn action(&mut self, action: Action) -> Result<Outcome> {
        self.action_at(action,None)
    }
    pub(super) fn wheel(&mut self,zoom_in:bool,pixel:Option<[f64;2]>)->Result<()> {
        ensure!(!self.search_active(),"close place search first");
        self.action_at(if zoom_in {Action::ZoomIn}else{Action::ZoomOut},pixel)?;
        Ok(())
    }
    fn action_at(&mut self, action:Action,pixel:Option<[f64;2]>)->Result<Outcome>{
        ensure!(self.active, "map is closed");
        let mut out = Outcome {
            goal: None,
            clear: false,
            closed: false,
        };
        if matches!(action, Action::ZoomIn | Action::ZoomOut) {
            self.fit_on_open = false;
        }
        match action {
            Action::Open => {}
            Action::Close => out.closed = true,
            Action::Confirm => {
                if self.selected.is_some() {
                    out.goal = self.selected.take();
                    out.closed = true;
                } else {
                    self.note = Some(if self.pending_point.is_some() {
                        "loading"
                    } else {
                        "pick"
                    });
                }
            }
            Action::Stop => {
                out.clear = true;
                out.closed = true;
            }
            Action::Left => self.centre[0] -= self.half_height * 0.2,
            Action::Right => self.centre[0] += self.half_height * 0.2,
            Action::Up => self.centre[1] += self.half_height * 0.2,
            Action::Down => self.centre[1] -= self.half_height * 0.2,
            Action::ZoomIn | Action::ZoomOut => {
                let next=if matches!(action,Action::ZoomIn) {
                    (self.half_height/1.5).max(self.zoom_range[0])
                }else{(self.half_height*1.5).min(self.zoom_range[1])};
                if let (Some(frame),Some(pixel))=(self.frame,pixel){
                    self.centre=hits::zoom_centre(Frame{centre:self.centre,half_height:self.half_height,..frame},pixel,next)?;
                }
                self.half_height=next;
            }
        }
        if let Some(frame)=self.frame && !out.closed {
            self.constrain_view(frame,self.centre,self.half_height)?;
        }
        if out.closed {
            if let Some(p) = &mut self.prepared {
                p.search.close();
                p.roads.clear();
            }
            self.active = false;
            // Only the confirmed outcome may escape this map session.
            self.selected = None;
            self.pending_point = None;
            self.pending_name = None;
            self.note = None;
            self.cancel_touch();
            self.maps=tiles::Maps::default();
            self.frame = None;
        } else {
            self.dirty = true;
        }
        Ok(out)
    }
    fn constrain_view(&mut self, frame: Frame, centre:[f64;2], extent:f64)->Result<()> {
        let p=self.prepared.as_ref().context("map owner absent")?;
        let rect=sop_render::navigation_map::rect(frame.width,frame.height,frame.dpr)?;
        (self.centre,self.half_height,self.latitude)=p.bounds.constrain(&p.projection,rect,centre,extent,self.latitude)?;
        self.zoom_range=hits::range(rect.height,frame.dpr,self.latitude);
        Ok(())
    }
    pub(super) fn pan(&mut self, drag:&mut Drag,pixel:[f64;2])->bool{
        if !self.active || self.search_active(){return false;}
        let Some(frame)=self.frame else{return false;};
        let Some(centre)=drag.centre(frame,pixel) else{return false;};
        if self.constrain_view(frame,centre,self.half_height).is_err(){return false;}
        self.dirty=true;
        true
    }
    pub(super) fn footer(&self,row:usize)->Option<&str>{
        (4..=5).contains(&row).then(|| self.rows[row].as_str())
    }
    pub fn pointer(
        &mut self,
        pixel: [f64; 2],
        coverage: &Coverage,
        nav: &Navigation,
        lang: Lang,
    ) -> Result<bool> {
        ensure!(self.active, "map is closed");
        let Some(frame) = self.frame else {
            return Ok(false);
        };
        let Some(point) = frame.point(pixel)? else {
            return Ok(false);
        };
        self.pick(point, None, coverage, nav, lang)
    }
    /// The same pick at the middle of the map: keyboard and controller users
    /// move the map under it (the start screen's map, Source pickStart).
    pub fn pick_centre(
        &mut self,
        coverage: &Coverage,
        nav: &Navigation,
        lang: Lang,
    ) -> Result<bool> {
        ensure!(self.active, "map is closed");
        self.pick(self.centre, None, coverage, nav, lang)
    }
    /// The named spot a Confirm would return.
    pub fn selected(&self) -> Option<&Goal> {
        self.selected.as_ref()
    }
    /// A picked point whose street name is still loading.
    pub fn pending(&self) -> bool {
        self.pending_point.is_some()
    }
    /// "pick", "loading" or "outside" (Prague's limits or no indexed ground).
    pub fn note(&self) -> Option<&'static str> {
        self.note
    }
    pub(super) fn spoken_view(&self, status:sop_render::navigation_map::Status,start:bool)
        ->Option<(Frame,bool)>{
        if !self.active || self.search_active() || self.dirty || self.start!=start{return None}
        let f=self.frame?;
        let sent=status.frame?;
        if sent.owner!=f.owner || sent.width!=f.width || sent.height!=f.height || sent.dpr!=f.dpr
            || sent.centre!=f.centre || sent.half_height!=f.half_height || sent.selected!=f.selected
            || sent.me!=f.me{return None}
        Some((f,status.vector_ready && self.ready_poster()))
    }
    pub(super) fn spoken_name(&self,f:Frame,lang:Lang,ready:bool)->Option<Box<str>>{
        let p=self.prepared.as_ref()?;
        let geo=p.projection.to_lon_lat(f.centre[0],f.centre[1]).ok()?;
        if !p.city.contains(geo){
            return Some(if lang==Lang::Cs{"Mimo Prahu"}else{"Outside Prague"}.into())
        }
        if ready && let Ok(Some(label))=self.poster_name(f.centre,lang){return Some(label)}
        Some(format!("{:.5}, {:.5}",geo[1],geo[0]).into_boxed_str())
    }
    fn poster_name(&self,point:[f64;2],lang:Lang)->Result<Option<Box<str>>>{
        let Some(p)=self.prepared.as_ref()else{return Ok(None);};
        let Some(view)=self.frame.map(Frame::poster_view).transpose()?else{return Ok(None);};
        let Some(sheet)=self.maps.ready(view)else{return Ok(None);};
        let half=view.size.map(|v|f64::from(v)*0.5);
        let at=[half[0]+(point[0]-view.centre[0])*view.pixels_per_metre,
            half[1]-(point[1]-view.centre[1])*view.pixels_per_metre];
        let street=sheet.names.streets().filter_map(|(name,line)|
            hits::distance(line,at,24.*view.dpr).map(|d|(name,d)))
            .min_by(|a,b|a.1.total_cmp(&b.1)).map(|(name,_)|name);
        let mut area=None;
        let mut best=f64::INFINITY;
        for (name,[x,y]) in sheet.names.places(){
            let d=(at[0]-x).hypot(at[1]-y);
            if d<best && p.city.contains(p.projection.to_lon_lat(
                view.centre[0]+(x-half[0])/view.pixels_per_metre,
                view.centre[1]-(y-half[1])/view.pixels_per_metre)?){
                best=d;area=Some(name);
            }
        }
        let label=match(street,area){
            (Some(s),Some(a))=>format!("{s} · {a}"),
            (Some(n),None)|(None,Some(n))=>n.to_owned(),
            (None,None)=>if lang==Lang::Cs{"Místo v Praze"}else{"A spot in Prague"}.to_owned(),
        };
        Ok(Some(label.into_boxed_str()))
    }
    fn pick(
        &mut self,
        point: [f64; 2],
        label: Option<Box<str>>,
        coverage: &Coverage,
        nav: &Navigation,
        lang: Lang,
    ) -> Result<bool> {
        let p = self.prepared.as_ref().unwrap();
        let geo = p.projection.to_lon_lat(point[0], point[1])?;
        if !p.city.contains(geo) || coverage.at(point).is_none() {
            self.note = Some("outside");
            return Ok(false);
        }
        // Keep the tap's original CSS scale during async street learning.
        self.pick_radius = self.frame.map(hits::radius).transpose()?.unwrap_or(24. * 40_075_016.685_578_49 * geo[1].to_radians().cos() / (512. * 32768.));
        self.pending_name = match label {
            Some(name) => Some(name),
            None => self.poster_name(point, lang)?,
        };
        self.pending_point = Some(point);
        self.selected = None;
        let selected = self.resolve_pick(nav, coverage, lang)?;
        self.dirty = true;
        Ok(selected)
    }
    fn resolve_pick(&mut self, nav: &Navigation, coverage: &Coverage, lang: Lang) -> Result<bool> {
        let Some(point) = self.pending_point else {
            return Ok(false);
        };
        let p = self.prepared.as_mut().unwrap();
        let (mut edges, mut work) = (0usize, 0usize);
        let mut best = f64::INFINITY;
        let mut name = [0u8; 256];
        let mut len = 0;
        // The route host guarantees only a bounded neighbourhood. At very
        // low zoom use the additional streets already known beyond it.
        let radius = self.pick_radius;
        let extent = radius * (std::f64::consts::SQRT_2 + 0.5);
        let required = extent.clamp(35., crate::native_route_interest::RADIUS);
        if !nav.streets_ready(coverage, point, required, &mut p.nearby)? {
            self.note = Some("loading");
            return Ok(false);
        }
        if self.pending_name.is_none() {
            nav.minimap_edges(coverage, point, extent, &mut p.nearby, |edge| {
                edges += 1;
                work += edge.raw().pts.len();
                ensure!(edges <= 16384 && work <= 131072, "map name query limit");
                if let Some(label) = edge.raw().name.as_deref().filter(|n| !n.is_empty()) {
                    ensure!(label.len() <= 256, "map street-name length");
                    if let Some(d) = hits::distance(&edge.raw().pts, point, radius)
                        && d < best
                    {
                        best = d;
                        len = label.len();
                        name[..len].copy_from_slice(label.as_bytes());
                    }
                }
                Ok(())
            })?;
        }
        let label = if let Some(label) = self.pending_name.as_deref() {
            label
        } else if len == 0 {
            if lang == Lang::Cs {
                "Místo v Praze"
            } else {
                "A spot in Prague"
            }
        } else {
            std::str::from_utf8(&name[..len])?
        };
        self.selected = Some(Goal::new(point, label.to_owned())?);
        self.pending_point = None;
        self.pending_name = None;
        self.note = None;
        Ok(true)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        owner: u64,
        nav: &Navigation,
        coverage: &Coverage,
        me: [f64; 2],
        heading: f64,
        width: u32,
        height: u32,
        dpr: f32,
        lang: Lang,
    ) -> Result<()> {
        if !self.active {
            return Ok(());
        }
        if self.pending_point.is_some() && self.revision != Some(nav.revision()) {
            self.resolve_pick(nav, coverage, lang)?;
        }
        let p = self.prepared.as_mut().context("map owner absent")?;
        if self.dirty || p.roads.retry() || self.revision != Some(nav.revision()) || self.frame.is_some_and(|f|(f.width,f.height,f.dpr)!=(width,height,dpr.clamp(0.5,2.))) {
            let scale = dpr.clamp(0.5, 2.);
            let rect = sop_render::navigation_map::rect(width, height, scale)?;
            if self.fit_on_open && self.fit_city && let Some((centre,_))=self.previous_view {
                self.centre=centre;
            }else if self.fit_on_open && self.fit_city{
                (self.centre,self.half_height)=hits::fit(rect,scale,&p.outline[..p.city.rings[0].len()/2]);
            }
            self.latitude = p.projection.to_lon_lat(self.centre[0], self.centre[1])?[1];
            self.zoom_range=hits::range(rect.height,scale,self.latitude);
            let base=hits::initial_extent(rect.height, scale, self.latitude);
            if self.fit_on_open {
                if let Some((_,ratio))=self.previous_view{
                    self.half_height=base*if self.fit_city{ratio}else{ratio.min(1.)};
                }else if !self.fit_city{self.half_height=base;}
            }else if let Some(f)=self.frame && (f.width,f.height,f.dpr)!=(width,height,scale)
                && let Some((_,ratio))=self.previous_view {
                // Preserve pending wheel input even on a resize before redraw.
                self.half_height*=ratio*base/f.half_height;
            }
            self.fit_on_open=false;
            self.half_height=self.half_height.clamp(self.zoom_range[0],self.zoom_range[1]);
            (self.centre,self.half_height,self.latitude)=p.bounds.constrain(&p.projection,rect,self.centre,self.half_height,self.latitude)?;
            self.zoom_range=hits::range(rect.height,scale,self.latitude);
            let adjusted=hits::initial_extent(rect.height,scale,self.latitude);
            self.previous_view=Some((self.centre,self.half_height/adjusted));

            // The fallback picture must cover the whole viewport, including
            // wide windows and the far end of an already learned route.
            let metres = 2.*self.half_height/f64::from(rect.height);
            let margin = 16.*f64::from(scale)*metres;
            let half = [0.5*f64::from(rect.width)*metres+margin,self.half_height+margin];
            let radius = half[0].hypot(half[1]);
            let known = if radius > 5000. {
                nav.overview_tiles(&p.index,self.centre,half,&mut p.overview)
            } else {
                nav.local_map_tiles(coverage,self.centre,radius,&mut p.nearby,&mut p.overview)
            };
            if let Err(e) = known.and_then(|k| p.roads.start(nav, &p.overview, k)) {
                p.roads.defer(e);
            }
            self.revision = Some(nav.revision());
            self.dirty = false;
        }
        // Keep the vector poster and selection live under graph pressure.
        if let Err(e) = p.roads.step(nav, &p.overview, self.centre) {
            p.roads.defer(e);
        }
        self.frame = Some(
            Frame {
                owner,
                width,
                height,
                dpr: dpr.clamp(0.5, 2.),
                centre: self.centre,
                half_height: self.half_height,
                road_centre: self.centre,
                me,
                heading,
                selected: self
                    .selected
                    .as_ref()
                    .map(Goal::point)
                    .or(self.pending_point),
            }
            .validate()?,
        );
        Ok(())
    }
    pub(super) fn refresh_poster(&mut self,rt:&tokio::runtime::Runtime,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>)->Result<()>{
        if let (Some(p),Some(frame))=(&self.prepared,self.frame){
            self.maps.refresh(frame.poster_view()?,&p.projection,rt,cache);
        }
        Ok(())
    }
    pub fn picture(&self) -> Option<Picture<'_>> {
        let p = self.prepared.as_ref()?;
        Some(Picture {
            frame: self.frame?,
            show_actor:!self.start,
            sheet:self.frame.and_then(|f|f.poster_view().ok()).and_then(|v|self.maps.ready(v)),
            roads: p.roads.layer(),
            outline: &p.outline,
            outside: &p.outside,
            latitude: self.latitude,
        })
    }

    pub fn search(&self) -> Option<&crate::native_map_search::State> {
        self.prepared.as_ref().map(|p| &p.search)
    }
    pub fn search_mut(&mut self) -> Option<&mut crate::native_map_search::State> {
        self.prepared.as_mut().map(|p| &mut p.search)
    }
    pub fn search_active(&self) -> bool {
        self.search().is_some_and(|s| s.active())
    }
    pub fn search_pick(
        &mut self,
        hit: crate::native_map_search::Hit,
        coverage: &Coverage,
        nav: &Navigation,
        lang: Lang,
    ) -> Result<bool> {
        ensure!(self.active, "map is closed");
        let point = if hit.geographic {
            let p = self.prepared.as_ref().context("map projection absent")?;
            // A valid geographic paste can be outside the projection domain.
            // Treat it like any other outside click and keep the previous pin.
            if !p.city.contains(hit.point) {
                self.note = Some("outside");
                return Ok(false);
            }
            p.projection.to_local(hit.point[0], hit.point[1])?
        } else {
            hit.point
        };
        let accepted = self.pick(point, Some(hit.label), coverage, nav, lang)?;
        if self.note == Some("outside") {
            return Ok(false);
        }
        self.centre = point;
        self.prepared.as_mut().unwrap().search.close();
        self.dirty = true;
        Ok(accepted)
    }
    pub fn rows(&mut self, lang: Lang, walking: bool, pad: bool, navigating: bool) -> &[String] {
        if self.search_active() {
            return self.prepared.as_mut().unwrap().search.rows(lang, pad);
        }
        let cs = lang == Lang::Cs;
        for r in &mut self.rows {
            r.clear();
        }
        let write = |r: &mut String, s: &str| {
            for c in s.chars().take(64) {
                r.push(c);
            }
        };
        write(
            &mut self.rows[0],
            if cs {
                "MAPA A NAVIGACE"
            } else {
                "MAP AND DIRECTIONS"
            },
        );
        write(
            &mut self.rows[1],
            if walking {
                if cs {
                    "Kam chceš dojít?"
                } else {
                    "Where do you want to walk?"
                }
            } else if cs {
                "Kam chceš jet?"
            } else {
                "Where do you want to drive?"
            },
        );
        if let Some(g) = &self.selected {
            crate::native_satnav::write_map_label(&mut self.rows[2], g.name());
        }
        write(
            &mut self.rows[3],
            match self.note {
                Some("loading") => {
                    if cs {
                        "Načítání ulic…"
                    } else {
                        "Loading streets…"
                    }
                }
                Some("outside") => {
                    if cs {
                        "Vyberte místo uvnitř Prahy."
                    } else {
                        "Pick a spot inside Prague."
                    }
                }
                _ if pad && cs => "X VYBRAT STŘED MAPY",
                _ if pad => "X PICK MAP CENTRE",
                _ if cs && walking => "Klikni nebo ťukni na místo, kam chceš dojít.",
                _ if walking => "Click or tap where you want to walk.",
                _ if cs => "Klikni nebo ťukni na ulici, kam chceš jet.",
                _ => "Click or tap a street where you want to go.",
            },
        );
        write(
            &mut self.rows[4],
            if pad && cs {
                "A POTVRDIT  Y UKONČIT NAVIGACI  B ZPĚT"
            } else if pad {
                "A CONFIRM  Y STOP NAVIGATING  B BACK"
            } else if cs {
                "ENTER POTVRDIT  K UKONČIT NAVIGACI  ESC ZPĚT"
            } else {
                "ENTER CONFIRM  K STOP NAVIGATING  ESC BACK"
            },
        );
        write(
            &mut self.rows[5],
            if pad && cs {
                "DPAD/LS POSUN  LB/RB ZOOM  VIEW HLEDÁNÍ"
            } else if pad {
                "DPAD/LS PAN  LB/RB ZOOM  VIEW SEARCH"
            } else if cs {
                "ŠIPKY POSUN  +/- PŘIBLÍŽIT    F HLEDAT MÍSTO"
            } else {
                "ARROWS PAN  +/- ZOOM    F FIND A PLACE"
            },
        );
        write(&mut self.rows[6], match (cs, walking) {
            (true, true) => "Dojít sem",
            (true, false) => "Jet sem",
            (false, true) => "Walk here",
            (false, false) => "Drive here",
        });
        if navigating {
            write(&mut self.rows[7], if cs { "Ukončit navigaci" } else { "Stop navigating" });
        }
        &self.rows
    }
    fn ready_poster(&self)->bool{self.picture().is_some_and(|p|p.sheet.is_some())}
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"native_known_local_street_map","active":self.active,"frame":self.frame,"selected":self.selected,"pending_point":self.pending_point,"note":self.note,"revision":self.revision,"roads":self.prepared.as_ref().map(|p|p.roads.status),"road_error":self.prepared.as_ref().and_then(|p|p.roads.error.as_deref()),"reserved_bytes":self.prepared.as_ref().map_or(0,|p|BYTES+p.roads.bytes()),"retained_bytes":self.prepared.as_ref().map_or(0,Prepared::retained_bytes),"source_poster_map":self.ready_poster(),"vector_poster":self.maps.status(),"search":self.search().map(|s|s.status())})
    }
}

#[cfg(test)]
mod drag_tests {
    use super::*;
    #[test]
    fn search_cancel_and_confirm_keep_the_committed_pin_separate() {
        use crate::native_map_search::Hit;
        let root = std::env::var_os("SOP_TEST_DATA").map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index = Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
        let mut nav = Navigation::default();
        let coverage = Coverage::new(&index);
        let me = [-4191.7086831193865, 2248.0276864637276];
        let saved = Goal::new(me, "Saved".into()).unwrap();
        let mut map = State::default();
        map.open(&index, &nav, me, Some(&saved), false).unwrap();
        let outside = Hit { label: "Far".into(), point: [104.4, 0.], geographic: true };
        assert!(!map.search_pick(outside, &coverage, &nav, Lang::En).unwrap());
        assert_eq!(map.note(), Some("outside"));
        assert_eq!(map.selected().unwrap().point(), me);

        let point = [-4119.27, 2219.78];
        let hit = Hit { label: "Petřínská".into(), point, geographic: false };
        assert!(!map.search_pick(hit, &coverage, &nav, Lang::Cs).unwrap());
        assert_eq!(map.pending_point, Some(point));
        assert_eq!(map.pending_name.as_deref(), Some("Petřínská"));
        let waiting = map.action(Action::Confirm).unwrap();
        assert!(!waiting.closed && waiting.goal.is_none() && !waiting.clear);
        let cancel = map.action(Action::Close).unwrap();
        assert!(cancel.closed && cancel.goal.is_none() && !cancel.clear);
        assert!(!map.pending() && map.pending_name.is_none() && map.selected().is_none());

        map.open(&index, &nav, point, Some(&saved), false).unwrap();
        let confirmed = map.action(Action::Confirm).unwrap();
        assert!(confirmed.closed && !confirmed.clear);
        let goal = confirmed.goal.unwrap();
        assert_eq!(goal.point(), me);
        assert_eq!(goal.name(), "Saved");
        map.open(&index, &nav, point, Some(&saved), false).unwrap();
        let stopped = map.action(Action::Stop).unwrap();
        assert!(stopped.closed && stopped.clear && stopped.goal.is_none());
        assert!(map.selected().is_none());

        // A named search must keep its own label through metadata loading,
        // even when the nearest street has a different name.
        use crate::native_route_interest::{Interest, Planner};
        map.open(&index, &nav, me, None, false).unwrap();
        let geographic = map.prepared.as_ref().unwrap().projection.to_lon_lat(point[0], point[1]).unwrap();
        let candidate = Hit { label: "Petřínská 1, Praha".into(), point: geographic, geographic: true };
        assert!(!map.search_pick(candidate.clone(), &coverage, &nav, Lang::Cs).unwrap());
        let target = map.interest().unwrap();
        assert!((target[0] - point[0]).hypot(target[1] - point[1]) < 1e-6);
        let mut planner = Planner::new().unwrap();
        planner.reconcile_goal(&coverage, Some(Interest { epoch: 1, from: me, goal: target }), true).unwrap();
        nav.reconcile_metadata(index.clone(), 1, planner.tiles()).unwrap();
        while let Some(work) = nav.next_metadata_work().unwrap() {
            let raw = std::fs::read(root.join(work.path())).unwrap();
            nav.complete_metadata(work.prepare(raw)).unwrap();
        }
        map.update(1, &nav, &coverage, me, 0., 960, 640, 1., Lang::Cs).unwrap();
        let chosen = map.action(Action::Confirm).unwrap().goal.unwrap();
        assert_eq!(chosen.point(), target);
        assert_eq!(chosen.name(), candidate.label.as_ref());
        map.open(&index, &nav, me, Some(&chosen), false).unwrap();
        assert_eq!(map.selected().unwrap().point(), target);
        assert!(map.search_pick(candidate, &coverage, &nav, Lang::Cs).unwrap());
        assert!(map.pending_name.is_none());
        assert_eq!(map.selected().unwrap().name(), chosen.name());
    }

    #[test]
    fn drag_preserves_the_world_point_across_redraws_without_selecting_it() {
        let f=Frame{owner:1,width:960,height:640,dpr:1.,half_height:320.,
            centre:[12.,34.],road_centre:[12.,34.],me:[0.;2],heading:0.,selected:None};
        let mut drag=Drag::begin(f,[480.,385.]).unwrap();
        assert_eq!(drag.centre(f,[482.,385.]),None);
        assert!(!drag.moved());
        let next=drag.centre(f,[520.,410.]).unwrap();
        assert_eq!(next,[-28.,59.]);
        let moved=Frame{centre:next,..f};
        assert_eq!(drag.centre(moved,[520.,410.]),Some(next));
        assert_eq!(drag.centre(moved,[480.,385.]),Some(f.centre));
        assert!(drag.moved());
        assert!(Drag::begin(f,[-1.,0.]).is_none());
    }
}
