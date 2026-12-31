//! Bounded foreground text, navigation and interactive panels.
#[path="hud_type.rs"]
pub(crate) mod typeface;
#[path="hud_board.rs"]
mod board;
#[path="hud_taxi.rs"]
mod taxi;
#[path="hud_line9.rs"]
mod line9;
pub use line9::Line9Sheet;
#[path="hud_slant.rs"]
pub(crate) mod slant;
#[path="hud_dialogue.rs"]
mod dialogue;
#[path="hud_map.rs"]
pub(crate) mod map;
#[path="hud_pause.rs"]
mod pause;
pub use pause::{Mark,split_mark};
#[path="hud_destinations.rs"]
mod destinations;
#[path="hud_notice.rs"]
mod notice;
#[path="hud_district.rs"]
mod district;
#[path="hud_start.rs"]
mod start;
#[path="hud_poster_menu.rs"]
mod poster_menu;
#[path="hud_poster_trip.rs"]
mod poster_trip;
#[path="hud_beta.rs"]
mod beta;
#[path="hud_feedback.rs"]
mod feedback;
#[path="hud_street.rs"]
mod street;
#[path="hud_dock.rs"]
mod dock;
pub use dock::OfferDock;
#[cfg(not(target_arch="wasm32"))]
#[path="hud_touch.rs"]
pub mod touch;
#[path="hud_offer.rs"]
mod offer;
#[path="hud_departures.rs"] mod departures;
pub use departures::DepartureBadges;
pub use offer::JobTone;

/// The occupied seat and available exit for this HUD publication only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RideGuide {
    TramPassenger { takeover: bool },
    TramDriver,
    Ferry,
    Funicular,
    FlightLanded,
    FlightNoExit,
    FlightBailOut,
}

impl RideGuide {
    fn append(self, out: &mut Vec<Vertex>, extent: (u32, u32), cs: bool, look: bool) {
        use street::guide::{FlightGuide, PassengerGuide, TramGuide};
        // Ride prompts, fares, mission cards and feedback are already painted.
        // Reserve their complete horizontal extent, including any centred action.
        // No ride rows are replaced, so their published hit spans remain valid.
        let right = out.iter().map(|v| (v.position[0] + 1.) * (extent.0 as f32 * 0.5))
            .fold(0_f32, f32::max);
        let p = &mut board::Painter { out, extent };
        match self {
            Self::TramPassenger { takeover } => TramGuide::Passenger { takeover }.paint(p, cs, look, right, 0., 0.),
            Self::TramDriver => TramGuide::Driver.paint(p, cs, look, right, 0., 0.),
            Self::Ferry => PassengerGuide::Ferry.paint(p, cs, look, right, 0., 0.),
            Self::Funicular => PassengerGuide::Funicular.paint(p, cs, look, right, 0., 0.),
            Self::FlightLanded => FlightGuide::Landed.paint(p, cs, look, right, 0., 0.),
            Self::FlightNoExit => FlightGuide::NoExit.paint(p, cs, look, right, 0., 0.),
            Self::FlightBailOut => FlightGuide::BailOut.paint(p, cs, look, right, 0., 0.),
        };
    }
}
pub use feedback::Feedback;
use crate::car_environment::frame::titles::Title;
use crate::navigation_indicators::destinations::Edge;
use sop_world::Vertex;
use std::mem::size_of;
pub(crate) const GPU_BYTES: u64 = 4 * 1024 * 1024;
pub(crate) const MAX_ROWS: usize = 32;
pub(crate) const MAX_COLUMNS: usize = 128;
const MAX_VERTICES: usize = GPU_BYTES as usize / size_of::<Vertex>();
const ORIGIN: f32 = 10.;
const SCALE: f32 = 2.;
/// How long a menu takes to come in.
const SLIDE_SECONDS: f32 = 0.38;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HudRejection {
    Extent,
    Rows,
    Columns,
    VertexBudget,
}
/// Explicit physical text placement; ordinary HUD defaults remain unchanged.
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct HudPlacement {
    pub origin:[f32;2],
    pub scale:f32,
    /// Inner right and bottom edges in physical pixels, and compact CSS breakpoint.
    pub dialogue:Option<(f32,f32,bool)>,
}
/// Added metadata only, rounded for the existing nested state/status alignment.
pub const PLACEMENT_CPU_BYTES:usize=size_of::<[Option<Edge>;2]>().next_multiple_of(std::mem::align_of::<State>())+std::mem::size_of::<Option<HudPlacement>>().div_ceil(std::mem::align_of::<State>())*std::mem::align_of::<State>()+std::mem::size_of::<Option<[f32;4]>>().div_ceil(std::mem::align_of::<HudStatus>())*std::mem::align_of::<HudStatus>();
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct HudStatus {
    pub panel: Option<[f32;4]>,
    pub vertices: usize,
    pub rows: usize,
    pub columns: usize,
    pub rebuilds: u64,
    pub rejections: u64,
    pub last_rejection: Option<HudRejection>,
}
/// Text cells actually accepted for this physical viewport. No hit surface is
/// published for rejected text, a missing HUD or a different window extent.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct HudLayout {
    pub width: u32,
    pub height: u32,
    pub revision: u64,
    pub rows: u8,
    pub columns: [u8; MAX_ROWS],
    pub start_card: bool,
    pub offer_dock: Option<OfferDock>,
    #[serde(skip)]
    pub board: Option<board::Board>,
    #[serde(skip)]
    pub pause: Option<pause::Panel>,
    #[serde(skip)]
    pub advances: [[u8; MAX_COLUMNS]; MAX_ROWS],
}
impl HudLayout {
    fn grid(&self)->[f64;3]{
        let p=if self.start_card {
            start::placement(self.width,self.height,usize::from(self.rows),usize::from(self.columns.iter().copied().max().unwrap_or(0)))
        }else{HudPlacement{dialogue:None,origin:[ORIGIN;2],scale:SCALE}};
        let scale=f64::from(p.scale);
        [f64::from(p.origin[0])+3.*scale,f64::from(p.origin[1])+scale,scale]
    }
    fn advance(&self, row: usize, n: usize) -> f64 {
        let scale=if matches!(self.board,Some(board::Board::Start(_)|board::Board::Beta(_))) {2.}else{self.grid()[2]};
        if self.advances[row].iter().all(|&w|w==0) {return n as f64 * 6. * scale;}
        let scale=self.pause.map_or(scale/2.,pause::Panel::scale);
        self.advances[row][..n.min(MAX_COLUMNS)].iter().map(|&x|f64::from(x)).sum::<f64>()*scale
    }
    pub fn row_rect(&self, row: usize) -> Option<[f64;4]> {
        if row >= usize::from(self.rows) || self.columns[row] == 0 {return None;}
        if let Some(p)=self.pause {return Some(p.row(row));}
        if let Some(b)=self.board {
            if let Some(d)=self.offer_dock {
                if d.contains(row) {return d.row_bounds((self.width,self.height),row);}
                return b.rect(if row==0 {0}else{row+1-d.count()});
            }
            return b.rect(row);
        }
        let [x,y,s]=self.grid();
        let [x,top]=self.offer_dock.map_or([x,y+row as f64*10.*s],|d|d.origin((self.width,self.height),row).map(f64::from));
        let rect=[x,top,(x+self.advance(row,self.columns[row] as usize)).min(f64::from(self.width)),(top+10.*s).min(f64::from(self.height))];
        (rect[2]>rect[0]&&rect[3]>rect[1]).then_some(rect)
    }
    pub fn span_rect(&self,row:usize,start:usize,end:usize)->Option<[f64;4]>{
        if let Some(board::Board::Taxi(panel)) = self.board {
            return panel.span(row, start, end);
        }
        if let Some(board::Board::Start(menu)) = self.board
            && end <= usize::from(*self.columns.get(row)?)
            && let Some(rect) = menu.choice_span(row,start,end) { return Some(rect); }
        let [left,top,right,bottom]=self.row_rect(row)?;
        let a=left+self.advance(row,start);let b=(left+self.advance(row,end)).min(right);
        (end>start&&b>a).then_some([a,top,b,bottom])
    }
    pub fn settings_close_hit(&self, x:f64, y:f64) -> bool {
        self.pause.is_some_and(|p| p.close_hit(x,y))
    }
    pub fn cell_at(&self, x:f64,y:f64)->Option<(usize,usize)> {
        let [_,top,s]=self.grid();
        if !x.is_finite()||!y.is_finite(){return None;}
        if let Some(board::Board::Line9(panel))=self.board {return panel.hit(x,y);}
        if let Some(board::Board::Taxi(panel))=self.board {return panel.hit(x,y);}
        if let Some(board::Board::Start(m))=self.board {
            if let Some(hit) = m.hit(x,y,&self.columns) { return Some(hit); }
            // Only shortcut rows use glyph advances. Leave gaps between chips inert.
            if y < m.rect(20)?[1] { return None; }
        }else if let Some(board::Board::Beta(note))=self.board {
            if note.close_hit(x,y){return Some((16,3));}
            for i in [16,17]{let [l,t,r,b]=note.rect(i)?;if (l..r).contains(&x)&&(t..b).contains(&y){return Some((i,3));}}
        }else if y<top{return None;}
        let row=if self.offer_dock.is_some() || self.board.is_some() || self.pause.is_some(){
            (0..usize::from(self.rows)).find(|&r|self.row_rect(r).is_some_and(|[l,a,right,b]|
                y>=a && y<b && x>=l && x<right))?
        }else{((y-top)/(10.*s)).floor() as usize};
        let [left,top,right,bottom]=self.row_rect(row)?;
        if x<left || x>=right || y<top || y>=bottom {return None;}
        if self.advances[row].iter().all(|&w|w==0) {return Some((row,((x-left)/(6.*s)).floor() as usize));}
        let mut edge=left;
        for (i,&w) in self.advances[row].iter().take(self.columns[row] as usize).enumerate() {
            edge+=f64::from(w)*if matches!(self.board,Some(board::Board::Start(_)|board::Board::Beta(_))) {1.}else{self.pause.map_or(s/2.,pause::Panel::scale)};
            if x<edge{return Some((row,i));}
        }
        self.pause.filter(|p|p.button(row)).map(|_|(row,3))
    }
}
impl HudStatus {
    /// Hit the actually published panel in the same physical pixel coordinates
    /// as native pointer events. Empty/unpublished HUDs have no input surface.
    pub fn contains_pixel(&self, x: f64, y: f64) -> bool {
        if let Some([l,t,r,b])=self.panel{return self.vertices>0&&x.is_finite()&&y.is_finite()&&x>=f64::from(l)&&x<f64::from(r)&&y>=f64::from(t)&&y<f64::from(b);}
        self.vertices > 0
            && self.rows > 0
            && x.is_finite()
            && y.is_finite()
            && x >= f64::from(ORIGIN)
            && y >= f64::from(ORIGIN)
            && x < f64::from(ORIGIN) + (self.columns as f64 * 6. + 4.) * f64::from(SCALE)
            && y < f64::from(ORIGIN) + (self.rows as f64 * 10. + 3.) * f64::from(SCALE)
    }
}
struct Plan {
    dock: Option<OfferDock>,
    columns: usize,
    vertices: usize,
    start_card: bool,
}
fn plan(lines: &[impl AsRef<str>], width: u32, height: u32) -> Result<Plan, HudRejection> {
    if width == 0 || height == 0 {
        return Err(HudRejection::Extent);
    }
    if lines.len() > MAX_ROWS {
        return Err(HudRejection::Rows);
    }
    let mut columns = 0;
    let mut vertices = 6;
    for line in lines {
        let mut cells = 0;
        for ch in typeface::cells(line.as_ref()).take(MAX_COLUMNS + 1) {
            cells += 1;
            if cells > MAX_COLUMNS {
                return Err(HudRejection::Columns);
            }
            let Some(ch) = ch else { continue };
            vertices += if typeface::supported(ch) { usize::from(!ch.is_whitespace())*6 } else { glyph(ch)
                .rows()
                .iter()
                .map(|b| b.count_ones() as usize * 6)
                .sum::<usize>() };
            if vertices > MAX_VERTICES {
                return Err(HudRejection::VertexBudget);
            }
        }
        columns = columns.max(cells);
    }
    Ok(Plan { columns, vertices, start_card:false, dock:None })
}
/// Mission rows keep fixed semantic slots for controls. Skip empty slots
/// only for display. Navigation and radio keep their exact street offsets.
pub(crate) fn compact_cards<'a>(
    out: &mut [&'a str; MAX_ROWS], card: &'a [impl AsRef<str>], street: &'a [impl AsRef<str>],
) -> Option<usize> {
    let mut count = 0;
    for line in card.iter().map(AsRef::as_ref).filter(|s| !s.is_empty())
        .chain(street.iter().map(AsRef::as_ref))
    {
        *out.get_mut(count)? = line;
        count += 1;
    }
    Some(count)
}
/// Fixed-capacity geometry/cache prepared with the existing GPU vertex buffer.
/// Retain semantic columns for input and measured advances for visible text.
pub(crate) struct State {
    vertices: Vec<Vertex>,
    lines: [String; MAX_ROWS],
    count: usize,
    extent: (u32, u32),
    valid: bool,
    cinema:f32,
    title:Option<Title>,
    feedback:Feedback,
    edges:[Option<Edge>;2],
    transit: bool,
    placement:Option<HudPlacement>,
    start:Option<bool>,
    start_duty:Option<sop_core::trams::line9::Departure>,
    entrance:[f32;3],
    status: HudStatus,
    offer: Option<(usize, u32, u32)>,
    #[cfg(not(target_arch = "wasm32"))]
    corners: Option<touch::corners::Published>,
    dock: Option<OfferDock>,
    marks: offer::Marks,
    next_marks: offer::Marks,
    board: Option<board::Board>,
    pause: Option<pause::Panel>,
    /// How far the open menu has come in, 0 to 1. `None` shows it at once.
    slide: Option<f32>,
    slide_from: Option<web_time::Instant>,
    advances: [[u8; MAX_COLUMNS]; MAX_ROWS],
    pub(crate) fare: [String;2],
}
impl State {
    pub fn new() -> Self {
        Self {
            vertices: Vec::with_capacity(MAX_VERTICES),
            lines: std::array::from_fn(|_| String::with_capacity(MAX_COLUMNS * 4)),
            count: 0,
            extent: (0, 0),
            valid: false,
            cinema:0.,
            title:None,
            feedback:Feedback::default(),
            edges:[None;2],
            transit: false,
            placement:None,
            start:None,
            start_duty:None,
            entrance:[1.;3],
            status: HudStatus::default(),
            offer: None,
            #[cfg(not(target_arch = "wasm32"))]
            corners: None,
            dock: None,
            marks: Default::default(),
            next_marks: Default::default(),
            board: None, pause: None, slide: None, slide_from: None,
            advances: [[0; MAX_COLUMNS]; MAX_ROWS],
            fare: Default::default(),
        }
    }
    // Diagnostic only. Do not retain frame history, coordinates or HUD strings.
    fn tracing_startup(&self) -> bool {
        static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        self.status.rebuilds < 32 && *ENABLED.get_or_init(||
            std::env::var("SOP_TRACE_START_HUD").as_deref() == Ok("1"))
    }
    fn trace_invalidation(&self, cause: &'static str) {
        if self.tracing_startup() {
            tracing::info!(target: "sop_render::start_hud", prior = self.status.rebuilds,
                valid = self.valid, cause, "HUD invalidation");
        }
    }
    pub fn edges(&mut self,edges:[Option<Edge>;2]){
        if self.edges!=edges {self.trace_invalidation("edges");self.edges=edges;self.valid=false;}
    }
    pub fn feedback(&mut self,value:Feedback){
        if self.feedback!=value {self.trace_invalidation("feedback");self.feedback=value;self.valid=false;}
    }
    pub fn title(&mut self,title:Option<Title>){
        if self.title!=title {self.trace_invalidation("title");self.title=title;self.valid=false;}
    }
    pub fn cinema(&mut self,fraction:f32){
        if fraction!=self.cinema && (0. ..=0.07).contains(&fraction){
            self.trace_invalidation("cinema");self.cinema=fraction;
            self.valid=false;
        }
    }
    fn clear_touch_corners(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.corners = None;
        }
    }
    pub fn invalidate(&mut self) {
        self.trace_invalidation("explicit");
        self.valid = false;
        self.vertices.clear();
        self.clear_touch_corners();
        self.offer = None;
        self.status.vertices = 0;
        self.status.rows = 0;
        self.status.columns = 0;
    }
    #[cfg(test)]
    pub fn update(
        &mut self,
        lines: &[String],
        width: u32,
        height: u32,
    ) -> Result<bool, HudRejection> {
        self.update_at(lines,width,height,None)
    }
    pub fn update_at(&mut self,lines:&[String],width:u32,height:u32,placement:Option<HudPlacement>)->Result<bool,HudRejection>{
        self.start_mode(None);
        self.next_marks = Default::default();
        self.take_marks();
        self.title(None);
        self.feedback(Feedback::default());
        self.update_text(lines, width, height, placement, false)
    }

    /// Live gameplay only. Keep the underlying controls intact if the extra
    /// row would overflow the viewport or the prepaid text geometry.
    pub fn update_gameplay(&mut self, heading: &str, lines: &[impl AsRef<str>], width: u32, height: u32, transit: bool) -> Result<bool, HudRejection> {
        self.start_mode(None);
        self.take_marks();
        // Keep street and platform actions indexed from the bottom. The
        // machine prompts precede those panels and never displace a fare.
        let extra=usize::from(!self.fare[0].is_empty())+usize::from(!self.fare[1].is_empty());
        if extra>0 && !heading.is_empty() && lines.len()+extra<=MAX_ROWS
            && height>=16+20*(lines.len()+extra) as u32 {
            let fare=std::mem::take(&mut self.fare);
            let mut rows=["";MAX_ROWS];
            let title=usize::from(lines.len()+extra<MAX_ROWS && height>=16+20*(lines.len()+extra+1) as u32);
            rows[0]=heading;
            for i in 0..extra {rows[title+i]=&fare[i];}
            for (row,line) in rows[title+extra..].iter_mut().zip(lines) {*row=line.as_ref();}
            let result=self.update_text(&rows[..title+extra+lines.len()],width,height,None,transit);
            self.fare=fare;
            if result.is_ok() {return result;}
        }
        if heading.is_empty() || lines.len() >= MAX_ROWS
            || height < 16 + 20 * (lines.len() as u32 + 1)
        {
            return self.update_text(lines, width, height, None, transit);
        }
        let mut rows = [""; MAX_ROWS];
        let fallback=self.title.filter(|t|t.banner.is_some() && !notice::fits(t,width,height,lines.len()+1+self.feedback.rows(width)));
        rows[0] = fallback.as_ref().map_or(heading,Title::text);
        // A street without a job still has a semantic task slot. Keep it
        // empty and preserve the original suffix used by pointer and speech.
        let keyboard_street = lines.get(1).is_some_and(|s|s.as_ref().starts_with("E "))
            && lines.first().is_some_and(|s|s.as_ref().contains(':'));
        if (self.marks.pad_guide.is_some() || keyboard_street) && extra == 0
            && lines.len() == usize::from(self.marks.street_rows)
            && (3..=12).contains(&lines.len()) && width > 640 && height >= 420
        {
            for (row, line) in rows[2..].iter_mut().zip(lines) {
                *row = line.as_ref();
            }
            match self.update_text(&rows[..lines.len()+2], width, height, None, transit) {
                Err(HudRejection::VertexBudget | HudRejection::Columns) =>
                    return self.update_text(lines, width, height, None, transit),
                result => return result,
            }
        }
        for (row, line) in rows[1..].iter_mut().zip(lines) {
            *row = line.as_ref();
        }
        match self.update_text(&rows[..=lines.len()], width, height, None, transit) {
            Err(HudRejection::VertexBudget | HudRejection::Columns) => self.update_text(lines, width, height, None, transit),
            result => result,
        }
    }

    fn update_text(&mut self, lines: &[impl AsRef<str>], width: u32, height: u32, placement: Option<HudPlacement>, transit: bool) -> Result<bool, HudRejection> {
        self.update_panel(lines,width,height,placement,transit,None)
    }

    pub(crate) fn update_line9(&mut self,lines:&[String],width:u32,height:u32,sheet:Line9Sheet)->Result<bool,HudRejection>{
        self.edges([None;2]);
        self.start_mode(None);
        self.next_marks=Default::default();
        self.take_marks();
        self.title(None);
        self.feedback(Feedback::default());
        self.update_panel(lines,width,height,None,false,Some(sheet))
    }

    fn update_panel(&mut self,lines:&[impl AsRef<str>],width:u32,height:u32,placement:Option<HudPlacement>,transit:bool,sheet:Option<Line9Sheet>)->Result<bool,HudRejection>{
        let old_sheet = if let Some(board::Board::Line9(p))=self.board {Some(p.sheet)} else {None};
        if placement.is_some_and(|p|!p.origin.iter().all(|v|v.is_finite()&&*v>=0.)||!p.scale.is_finite()||p.scale<=0.){return Err(HudRejection::Extent);}
        if self.valid && old_sheet==sheet && !self.sliding()
            && self.transit == transit
            &&self.placement==placement
            && self.count == lines.len()
            && self.extent == (width, height)
            && self.lines[..self.count].iter().map(String::as_str).eq(lines.iter().map(AsRef::as_ref))
        {
            return Ok(false);
        }
        let mut plan = match plan(lines, width, height) {
            Ok(p) => p,
            Err(e) => {
                self.status.rejections = self.status.rejections.saturating_add(1);
                self.status.last_rejection = Some(e);
                return Err(e);
            }
        };
        if let Some(p) = placement && let Some((right,bottom,_)) = p.dialogue {
            if !(p.origin[0]..=width as f32).contains(&right)
                || !(p.origin[1]..=height as f32).contains(&bottom) || lines.len()<5 {
                return Err(HudRejection::Extent);
            }
            if plan.vertices+42>MAX_VERTICES {return Err(HudRejection::VertexBudget);}
        }
        let bars=if placement.is_none()&&plan.vertices+12<=MAX_VERTICES{self.cinema}else{0.};
        self.offer = None;
        self.clear_touch_corners();
        let mut marks = self.marks;
        // Keep the inline presentation while another overlay needs the
        // lower screen. The same row positions still drive pointer controls.
        if placement.is_some() || self.title.is_some() || self.edges.iter().any(Option::is_some)
            || height < 110 + 20 * (lines.len() + self.feedback.rows(width)) as u32 {
            marks.action = None;
        }
        // District names enter above the desktop offer. A single side
        // marker also stays outside its centred 460 px strip. Keep the
        // inline fallback for banners, lower markers and short screens.
        let desktop = width >= 720 && height >= 540;
        let clear_title = self.title.is_none_or(|t| desktop && t.banner.is_none());
        let mut edges = self.edges.iter().flatten();
        let clear_edges = edges.next().is_none_or(|e| {
            let w = i64::from(e.viewport[0]);
            desktop && edges.next().is_none() && w >= 720
                && (e.pixel[0] <= 54 || i64::from(e.pixel[0]) >= w - 54)
        });
        if marks.offer_rows != 0 && placement.is_none() && self.start.is_none() && bars==0.
            && clear_title && clear_edges && self.marks.action.is_none()
        {
            plan.dock=OfferDock::fit(lines,marks.street_rows,marks.offer_rows,width,
                height.saturating_sub(20*self.feedback.rows(width) as u32),plan.vertices);
        }
        self.dock=plan.dock;
        let page=match self.board {Some(board::Board::Start(menu)) => Some(menu.page()),_=>None};
        self.board=None;
        let opened=self.pause.is_none();
        self.pause=if placement.is_none() && self.start.is_none() && bars==0. && plan.vertices+6000<=MAX_VERTICES {pause::Panel::fit(lines,width,height)} else {None};
        if let Some(sheet)=sheet.filter(|s|usize::from(s.page)<=Line9Sheet::TOTALS&&lines.len()==17&&plan.vertices+3000<=MAX_VERTICES) {
            let panel=line9::Panel::fit(sheet,(width,height));
            self.pause=None;
            self.advances.fill([0;MAX_COLUMNS]);
            line9::paint(&mut self.vertices,(width,height),panel,lines);
            self.board=Some(board::Board::Line9(panel));
        }else if let Some(cs)=self.start && let Some(note)=beta::Note::fit(lines,width,height) {
            self.vertices.clear();
            start::wordmark(&mut self.vertices,width,height,cs,self.entrance);
            note.paint(&mut self.vertices,(width,height),lines,&mut self.advances);
            self.board=Some(board::Board::Beta(note));
        }else if self.start.is_some() && let Some(menu)=poster_menu::Menu::fit(lines,width,height) {
            let shown=self.slide_in(page!=Some(menu.page()));
            menu.paint(&mut self.vertices,(width,height),lines,&mut self.advances,shown);
            self.board=Some(board::Board::Start(menu));
        }else if self.start.is_some() {
            let mut rows=["";MAX_ROWS];
            for (dest,line) in rows.iter_mut().zip(lines).skip(1){*dest=line.as_ref();}
            let rows=&rows[..lines.len()];
            let mut text=self::plan(rows,width,height)?;
            text.start_card=true;
            build((&mut self.vertices, &mut self.advances),rows,(width,height),&text,true,bars,marks);
        }else if bars==0. && placement.is_none() && map::paint(&mut self.vertices,(width,height),lines) {
            self.advances.fill([0;MAX_COLUMNS]);
        }else if let Some(p)=placement && let Some(bounds)=p.dialogue {
            dialogue::paint(&mut self.vertices,(width,height),lines,p,bounds);
        }else if let Some(panel)=self.pause {
            let shown=self.slide_in(opened);
            panel.paint(&mut self.vertices,(width,height),lines,&mut self.advances,shown);
        }else if bars==0. && self.dock.is_none() && placement.is_none()
            && let Some(panel)=taxi::paint(&mut self.vertices,(width,height),lines,marks.departures) {
            self.advances.fill([0;MAX_COLUMNS]);
            self.board=Some(board::Board::Taxi(panel));
        }else if bars==0. && self.dock.is_none()
            && let Some(board)=board::paint(&mut self.vertices,(width,height),lines,marks.departures,marks.action,&mut self.advances[1]) {
            self.board=Some(board);
        }else if let Some(dock)=self.dock
            && let Some(card)=dock.combined(&mut self.vertices,(width,height),lines,self.feedback,&mut self.advances) {
            self.board=Some(board::Board::Street(card));
            self.dock=Some(dock.styled());
        }else if bars==0. && self.dock.is_none() && placement.is_none()
            && let Some(card)=street::card(&mut self.vertices,(width,height),lines,marks.street_rows,self.feedback,&mut self.advances,marks.pad_guide) {
            self.board=Some(board::Board::Street(card));
        }else{
            build((&mut self.vertices, &mut self.advances), lines, (width, height), &plan, transit, bars, marks);
        }
        let painted_rows = self.board.map_or(lines.len(), board::Board::occupied_rows);
        // Street already owns the gauges. Only the full-screen damage flash
        // belongs above that panel. Other layouts keep the standalone rows.
        let overlay = if matches!(self.board, Some(board::Board::Street(_))) {
            Feedback { hurt: self.feedback.hurt, ..Default::default() }
        } else { self.feedback };
        if placement.is_none(){feedback::append(&mut self.vertices,overlay,width,height,painted_rows.saturating_sub(self.dock.map_or(0,OfferDock::count)));}
        if placement.is_none() {
            let street = match self.board {
                Some(board::Board::Street(c)) => Some([(c.right+14.)/width as f32, c.bottom/height as f32]),
                None if marks.street_rows != 0 && self.edges.iter().any(Option::is_some) => {
                    // Inline jobs and route confirmations use the compact grid.
                    // Reserve the entire stack, including the feedback below it.
                    let widest = self.advances[..lines.len()].iter()
                        .map(|row| row.iter().map(|&px| u32::from(px)).sum::<u32>())
                        .max().unwrap_or(0);
                    let rows = painted_rows + overlay.rows(width);
                    Some([(24. + widest as f32) / width as f32,
                          (18. + 20. * rows as f32) / height as f32])
                }
                _ => None,
            };
            destinations::append(&mut self.vertices,self.edges,street);
        }
        if placement.is_none()&&let Some(title)=self.title{
            let rows = painted_rows + overlay.rows(width);
            if title.banner.is_some(){notice::append(&mut self.vertices,title,width,height,rows);}
            else{district::append(&mut self.vertices,title,width,height,rows);}
        }
        if transit && placement.is_none() && bars == 0. && self.start.is_none()
            && self.pause.is_none() && self.dock.is_none() && self.board.is_none()
            && let Some((mode, cs, look)) = marks.ride_guide
        {
            mode.append(&mut self.vertices, (width, height), cs, look);
        }
        if self.tracing_startup() {
            let changed = (0..lines.len().max(self.count)).fold(0u32, |bits, i| {
                let different = i >= lines.len() || i >= self.count
                    || self.lines[i].as_str() != lines[i].as_ref();
                bits | (u32::from(different) << i)
            });
            tracing::info!(target: "sop_render::start_hud",
                revision = self.status.rebuilds + 1, cached = self.valid,
                old_rows = self.count, rows = lines.len(), changed_rows = changed,
                extent_changed = self.extent != (width, height),
                placement_changed = self.placement != placement, placed = placement.is_some(),
                transit_changed = self.transit != transit, transit, start = ?self.start,
                entrance = ?self.entrance, board = self.board.is_some(),
                "HUD rebuild");
        }
        self.transit = transit;
        self.status.panel=placement.map(|p|{
            if let Some(board::Board::Beta(note))=self.board {return note.bounds();}
            if let Some(board::Board::Start(menu))=self.board {return menu.bounds();}
            if let Some((right,bottom,_))=p.dialogue {return [p.origin[0],p.origin[1],right,bottom];}
            let ratio=p.scale/SCALE;
            for v in &mut self.vertices{
                let x=(v.position[0]+1.)*width as f32/2.;let y=(1.-v.position[1])*height as f32/2.;
                v.position[0]=2.*(p.origin[0]+(x-ORIGIN)*ratio)/width as f32-1.;
                v.position[1]=1.-2.*(p.origin[1]+(y-ORIGIN)*ratio)/height as f32;
            }
            [p.origin[0],p.origin[1],p.origin[0]+(plan.columns as f32*6.+4.)*p.scale,p.origin[1]+(lines.len() as f32*10.+3.)*p.scale]
        });
        if let Some(board::Board::Line9(panel))=self.board {self.status.panel=Some(panel.bounds());}
        if let Some(panel)=self.pause {self.status.panel=Some(panel.bounds());}
        self.placement=placement;
        if self.start.is_some() && lines.len()==22 && !matches!(self.board,Some(board::Board::Beta(_))) {
            for vertex in &mut self.vertices { vertex.normal[1]*=self.entrance[2]; }
        }
        if let Some(cs)=self.start && !matches!(self.board,Some(board::Board::Beta(_))) {start::wordmark(&mut self.vertices,width,height,cs,self.entrance);}
        for (cached, line) in self.lines.iter_mut().zip(lines) {
            cached.clear();
            cached.push_str(line.as_ref());
        }
        self.count = lines.len();
        self.extent = (width, height);
        self.valid = true;
        self.status.vertices = self.vertices.len();
        self.status.rows = lines.len();
        self.status.columns = plan.columns;
        self.status.rebuilds = self.status.rebuilds.saturating_add(1);
        Ok(true)
    }
    // portraits.ts places dialogue above the controls. The GPU buffer
    // retains the touch suffix after the CPU scratch vertices are truncated.
    // Split only that picture. Other street HUDs still take one draw.
    pub(crate) fn foreground_end(&self, count: u32) -> u32 {
        if self.placement.is_some() {
            count.min(self.vertices.len() as u32)
        } else {
            count
        }
    }
    /// Whether the pause menu and the start pages slide in. A device that asks for less motion,
    /// and every test picture, shows it in place.
    pub(crate) fn slide_menus(&mut self, on: bool) {
        self.slide = on.then_some(self.slide.unwrap_or(1.));
    }
    /// The next frame draws the menu a little further in.
    pub(crate) fn sliding(&self) -> bool {
        (self.pause.is_some() || matches!(self.board, Some(board::Board::Start(_))))
            && self.slide.is_some_and(|t| t < 1.)
    }
    fn slide_in(&mut self, opened: bool) -> f32 {
        let Some(shown) = &mut self.slide else { return 1. };
        if opened {
            *shown = 0.;
            self.slide_from = None;
        }
        if *shown < 1. {
            // The clock starts with the first picture, however long it took.
            let from = self.slide_from.get_or_insert_with(web_time::Instant::now);
            *shown = (from.elapsed().as_secs_f32() / SLIDE_SECONDS + 0.02).min(1.);
        }
        *shown
    }
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }
    pub fn status(&self) -> HudStatus {
        self.status
    }
    pub fn lines(&self)->Option<&[String]>{self.valid.then_some(&self.lines[..self.count])}
    pub fn layout(&self) -> Option<HudLayout> {
        (self.valid&&(self.placement.is_none()||self.start.is_some())).then(||HudLayout{
            width:self.extent.0,height:self.extent.1,revision:self.status.rebuilds,rows:self.count as u8,
            columns:std::array::from_fn(|i|if i<self.count&&(i!=0||self.start.is_none()){self.lines[i].chars().count() as u8}else{0}),
            start_card:self.start.is_some(),
            offer_dock:self.dock, board:self.board, pause:self.pause, advances:self.advances,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.vertices.capacity() * size_of::<Vertex>()
            + self.lines.iter().map(String::capacity).sum::<usize>()
    }
}
fn solid(out: &mut Vec<Vertex>, (width,height): (u32,u32), [x,y,w,h]: [f32;4], color: [f32;3]) {
        let p = |x: f32, y: f32| [2. * x / width as f32 - 1., 1. - 2. * y / height as f32, 0.];
        for pos in [
            p(x, y),
            p(x, y + h),
            p(x + w, y),
            p(x + w, y),
            p(x, y + h),
            p(x + w, y + h),
        ] {
            out.push(Vertex {
                uv: [0.; 2],
                position: pos,
                normal: [0., 1., 0.],
                color,
            });
        }
}
fn build(
    (out, advances): (&mut Vec<Vertex>, &mut [[u8;MAX_COLUMNS];MAX_ROWS]), lines: &[impl AsRef<str>], (width, height): (u32, u32),
    plan: &Plan, transit: bool, cinema: f32, marks: offer::Marks,
) {
    debug_assert!(plan.vertices <= out.capacity());
    out.clear();
    let scale = SCALE;
    let mut quad = |x, y, w, h, color| solid(out, (width,height), [x,y,w,h], color);
    // The tram card reserves empty rows for doors and mission updates.
    // Keep every cell in place, but leave the road visible through gaps.
    // One background per nonempty line fits the same prepaid vertex bank.
    // Near the cap retain the original one-quad backing for the entire card.
    let colour = [0.007, 0.004, 0.00368];
    let mut expected = plan.vertices;
    if cinema>0.{
        let bar=cinema*height as f32;
        quad(0.,0.,width as f32,bar,[0.;3]);
        quad(0.,height as f32-bar,width as f32,bar,[0.;3]);
        expected+=12;
    }
    // Source #act. Reuse the original glyphs once. Three quads cover the
    // shadow, paper and key. A tight budget keeps the full inline fallback.
    let action = marks.action.and_then(|[below, len]| {
        let row = lines.len().checked_sub(1 + below as usize)?;
        let text = lines[row].as_ref();
        let n = len as usize;
        let label=typeface::Font::body(16.,false);
        let w = 60. + typeface::cells(text).take(n).skip(2).flatten().map(|c|label.advance(c)).sum::<f32>();
        if expected + 18 > MAX_VERTICES || w + 24. > width as f32
            || !(text.starts_with("E ") || text.starts_with("X "))
            || (text.chars().count() != n && !text.chars().skip(n).take(3).eq("   ".chars())) {
            return None;
        }
        let x = ((width as f32 - w) * 0.5).floor();
        let y = (height as f32 * (1. - cinema)).floor() - (height as f32 * 0.11).max(84.).min(height as f32 * 0.18) - 44.;
        quad(x + 4., y + 4., w, 44., [0.002, 0.002, 0.002]);
        quad(x, y, w, 44., colour);
        quad(x + 8., y + 7., 30., 30., [0.94, 0.91, 0.78]);
        expected += 18;
        Some((row, n, x, y))
    });
    let mut prompt_pen=action.map_or(0.,|a|a.2+44.);
    // A boarding or station prompt now lives at the bottom. Measure only
    // the glyphs still drawn at the top, leaving the view behind the old
    // label clear. Row origins and the navigation/radio hit grid stay fixed.
    let street = street::Panel::fit(lines, marks.street_rows, expected);
    if let Some(panel) = &street {
        let before = out.len();
        panel.paint(out, (width, height), lines, action.map(|(i, n, _, _)| (i, n)),plan.dock);
        if let Some(dock)=plan.dock {dock.paint(out,(width,height));}
        expected = expected - 6 + out.len() - before;
    } else if (transit || action.is_some()) && !lines.is_empty()
        && expected + 6 * (lines.len() - 1) <= MAX_VERTICES
    {
        expected -= 6;
        // Keep a single measured width across each contiguous transit
        // card. Empty reserved rows still expose the windscreen. Using
        // twelve pixels per proportional glyph left long dark strips
        // over the cabin even after the lettering ended.
        let mut spans = [0usize; MAX_ROWS];
        for (row, line) in lines.iter().enumerate() {
            let text = line.as_ref();
            let end = text.trim_end().chars().count();
            let first = action.filter(|a| a.0 == row).map_or(0, |a| a.1 + 3);
            if first >= end { continue; }
            let below = lines.len() - 1 - row;
            let choice = marks.departures.choice(below, text.chars().count());
            let fixed = plan.dock.is_some() || text.contains('[')
                || marks.departures.row(below).is_some()
                || choice.fill.is_some() || choice.cursor.is_some();
            let widths = typeface::Row::measure(text, row == 0 && !fixed, plan.start_card, fixed).widths;
            spans[row] = (widths[first..end].iter().map(|&w| usize::from(w)).sum::<usize>() + 6).div_ceil(12);
        }
        if transit && !plan.start_card && plan.dock.is_none() && action.is_none() {
            for group in spans[..lines.len()].split_mut(|&w| w == 0) {
                if let Some(&width) = group.iter().max() { group.fill(width); }
            }
        }
        for (row, line) in lines.iter().enumerate() {
            let columns = spans[row];
            if columns == 0 { continue; }
            let (top,height,backing) = if plan.start_card {
                let selected=line.as_ref().starts_with(" - ");
                (1.,10.,if selected {[0.57758,0.01764,0.01229]}else{[0.007,0.004,0.00368]})
            } else {(0.,13.,colour)};
            quad(ORIGIN, ORIGIN + (row as f32 * 10. + top) * scale,
                (columns as f32 * 6. + 4.) * scale, height * scale, backing);
            expected += 6;
        }
    } else {
        quad(ORIGIN, ORIGIN, (plan.columns as f32 * 6. + 4.) * scale,
            (lines.len() as f32 * 10. + 3.) * scale, colour);
    }
    for (row, line) in lines.iter().enumerate() {
        let mut quad = |x, y, w, h, color| solid(out, (width,height), [x,y,w,h], color);
        let [ox,oy]=plan.dock.map_or([16,12+20*row as u32],|d|d.origin((width,height),row));
        let cells=line.as_ref().chars().count();
        let mut choice=marks.departures.choice(lines.len()-1-row,cells);
        if let Some((x,w))=choice.fill {
            if w>0 && x.saturating_add(w)<=cells && expected+6<=MAX_VERTICES {
                quad(ox as f32+12.*x as f32-2.,oy as f32-1.,12.*w as f32,20.,[0.8388,0.7758,0.6724]);
                expected+=6;
            }else{choice.fill=None;}
        }
        if let Some((x,w))=choice.cursor && w>0 && x.saturating_add(w)<=cells && expected+24<=MAX_VERTICES {
            let (left,top,width)=(ox as f32+12.*x as f32-2.,oy as f32-1.,12.*w as f32);
            for y in [top,top+18.]{quad(left,y,width,2.,departures::ACCENT);}
            for x in [left,left+width-2.]{quad(x,top+2.,2.,16.,departures::ACCENT);}
            expected+=24;
        }
        let badge=marks.departures.row(lines.len()-1-row).filter(|b| expected+6<=MAX_VERTICES
            && usize::from(b.start)+usize::from(b.count)<=cells);
        if let Some(b)=badge {
            quad(ox as f32 + 12.*f32::from(b.start)-3., oy as f32-1., 12.*f32::from(b.count)+4.,20., b.backing());
            expected+=6;
        }
        let text=line.as_ref();
        let fixed = choice.fill.is_some() || choice.cursor.is_some() || badge.is_some()
            || plan.dock.is_some()
            || text.contains('[');
        let measured=typeface::Row::measure(text,row==0 && !fixed,plan.start_card || street.as_ref().is_some_and(|p|p.status==row),fixed);
        advances[row]=measured.widths;
        if let Some((_,n,_,_))=action.filter(|a|a.0==row) {
            advances[row][..(n+3).min(cells)].fill(0);
        }
        let mut pen=ox as f32;
        for (col, ch) in typeface::cells(text).enumerate() {
            let Some(ch) = ch else { continue };
            let mut ink = if col == 0 && matches!(ch, '↰'|'↱'|'↖'|'↗'|'↶'|'↥'|'↑'|'◎') {
                [108. / 255., 196. / 255., 1.]
            } else if plan.dock.is_some_and(|d|d.sender(row)) {
                [0.807,0.051,0.042]
            } else if let Some(panel) = &street && row == panel.status {
                panel.ink(col)
            } else {
                marks.colour(lines.len()-1-row, col)
            };
            ink=choice.ink(col,ink);
            if let Some(b)=badge {ink=b.ink(col,ink);}
            let mut left = pen;
            pen+=f32::from(advances[row][col]);
            let mut top = oy as f32 + 4.;
            if let Some((_, _, x, y)) = action.filter(|a| a.0 == row && col < a.1) {
                    top = y + 15.;
                    left = if col == 0 {
                        ink = colour;
                        x + 18.
                    } else {
                        let origin=prompt_pen;
                        prompt_pen+=typeface::Font::body(16.,false).advance(ch);
                        origin
                    };
            }
            if typeface::supported(ch) {
                if !ch.is_whitespace() {
                    let font=if action.is_some_and(|a|a.0==row&&col<a.1) {
                        if col==0{typeface::Font::display(22.)}else{typeface::Font::body(16.,false)}
                    } else {measured.font};
                    let offset=if fixed {(12.-font.advance(ch))*0.5} else {0.};
                    font.draw(out,(width,height),ch,[left+offset,top+11.],ink);
                }
                continue;
            }
            for (y, bits) in glyph(ch).rows().iter().enumerate() {
                for x in 0..5 {
                    if bits & (1 << (4 - x)) != 0 {
                        solid(out, (width,height), [left + x as f32 * scale, top + (y as f32 - 2.) * scale, scale, scale], ink);
                    }
                }
            }
        }
    }
    debug_assert_eq!(out.len(), expected);
}
#[derive(Clone, Copy)]
struct Glyph {
    above: [u8; 2],
    body: [u8; 7],
}
impl Glyph {
    fn rows(self) -> [u8; 9] {
        [
            self.above[0],
            self.above[1],
            self.body[0],
            self.body[1],
            self.body[2],
            self.body[3],
            self.body[4],
            self.body[5],
            self.body[6],
        ]
    }
}
fn glyph(c: char) -> Glyph {
    const ACUTE: [u8; 2] = [2, 4];
    const GRAVE: [u8; 2] = [8, 4];
    const CARON: [u8; 2] = [10, 4];
    let (base, above) = match c {
        'Á' | 'á' => ('A', ACUTE),
        'É' | 'é' => ('E', ACUTE),
        'È' | 'è' => ('E', GRAVE),
        'Í' | 'í' => ('I', ACUTE),
        'Ó' | 'ó' => ('O', ACUTE),
        'Ú' | 'ú' => ('U', ACUTE),
        'Ý' | 'ý' => ('Y', ACUTE),
        'Č' | 'č' => ('C', CARON),
        'Ď' | 'ď' => ('D', CARON),
        'Ě' | 'ě' => ('E', CARON),
        'Ň' | 'ň' => ('N', CARON),
        'Ř' | 'ř' => ('R', CARON),
        'Š' | 'š' => ('S', CARON),
        'Ť' | 'ť' => ('T', CARON),
        'Ž' | 'ž' => ('Z', CARON),
        // The ring closes in the unused centre of U's top row, not a dot/acute.
        'Ů' | 'ů' => {
            return Glyph {
                above: [4, 10],
                body: [21, 17, 17, 17, 17, 17, 14],
            };
        }
        _ => (c.to_ascii_uppercase(), [0; 2]),
    };
    Glyph {
        above,
        body: ascii_glyph(base),
    }
}
fn ascii_glyph(c: char) -> [u8; 7] {
    match c {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 18, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 16, 30, 1, 1, 30],
        '6' => [14, 16, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        '*' => [0, 21, 14, 31, 14, 21, 0],
        '%' => [25, 25, 2, 4, 8, 19, 19],
        '/' => [1, 1, 2, 4, 8, 16, 16],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        '.' => [0, 0, 0, 0, 0, 6, 6],
        ':' => [0, 6, 6, 0, 6, 6, 0],
        // Settings and dialog controls each occupy one physical HUD cell.
        '[' => [14, 8, 8, 8, 8, 8, 14],
        ']' => [14, 2, 2, 2, 2, 2, 14],
        '<' => [1, 2, 4, 8, 4, 2, 1],
        '>' => [16, 8, 4, 2, 4, 8, 16],
        '|' => [4; 7],
        '?' => [14, 17, 1, 2, 4, 0, 4],
        '!' => [4, 4, 4, 4, 4, 0, 4],
        '\'' | '’' => [6, 6, 4, 0, 0, 0, 0],
        '+' => [0, 4, 4, 31, 4, 4, 0],
        '×' => [0, 17, 10, 4, 10, 17, 0],
        '©' => [14, 17, 23, 21, 23, 17, 14],
        '@' => [14, 17, 23, 21, 23, 16, 14],
        '_' => [0, 0, 0, 0, 0, 0, 31],
        '#' => [10, 10, 31, 10, 31, 10, 10],
        '=' => [0, 0, 31, 0, 31, 0, 0],
        '&' => [12, 18, 20, 8, 21, 18, 13],
        '·' => [0, 0, 0, 4, 0, 0, 0],
        '…' => [0, 0, 0, 0, 0, 0, 21],
        '°' => [14, 10, 14, 0, 0, 0, 0],
        // satnav.ts ARROWS. Each instruction keeps its own one-cell icon.
        '↰' => [4, 8, 30, 9, 5, 1, 1],
        '↱' => [4, 2, 15, 18, 20, 16, 16],
        '↖' => [31, 24, 20, 18, 17, 0, 0],
        '↗' => [31, 3, 5, 9, 17, 0, 0],
        '↶' => [0, 14, 17, 17, 21, 9, 1],
        '↥' => [31, 0, 4, 14, 21, 4, 4],
        '↑' => [4, 14, 21, 4, 4, 4, 4],
        '◎' => [14, 17, 21, 21, 21, 17, 14],
        // Source Settings labels: "Full mirror (demanding)", "Auto (high)".
        '(' => [2, 4, 8, 8, 8, 4, 2],
        ')' => [8, 4, 2, 2, 2, 4, 8],
        ',' => [0, 0, 0, 0, 6, 6, 4],
        _ => [0; 7],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::asset_hash::sha256;

    #[test]
    fn idle_keyboard_street_uses_the_same_card_without_a_job() {
        let mut s=State::new();
        let rows=["TUE 14:00   10,000 Kč","E INTERACT   P PAUSE   F1 HELP   H HIDE",
                  "SAVED   F5 SAVE AGAIN   N MAP","M SOUND MUTED"];
        s.stage_street(rows.len(),0);
        s.update_gameplay("BOŘIVOJOVA",&rows,1600,900,false).unwrap();
        let l=s.layout().unwrap();
        assert_eq!(l.rows,6);
        assert!(l.row_rect(1).is_none());
        for i in [3,4] {
            let [x,y,_,_]=l.row_rect(i).unwrap();
            assert!(y>800.);
            assert_eq!(l.cell_at(x+3.,y+8.).unwrap().0,i);
        }
        s.stage_street(rows.len(),0);
        s.update_gameplay("BOŘIVOJOVA",&rows,580,360,false).unwrap();
        assert_eq!(s.layout().unwrap().rows,5);
    }

    #[test]
    fn plain_pad_street_reserves_only_the_missing_task_slot() {
        let mut s = State::new();
        let rows = ["SAT 07:56   10,000 Kč", "X GET IN   MENU PAUSE   THEN X HELP",
                    "SAVE FAILED   MENU RETRY MENU>L3 MAP"];
        s.stage_street(rows.len(), 0);
        s.stage_pad_guide(false, true, false, false);
        s.update_gameplay("PRAHA", &rows, 1280, 900, false).unwrap();
        let layout = s.layout().unwrap();
        assert_eq!(layout.rows, 5);
        assert!(layout.row_rect(1).is_none() && layout.row_rect(3).is_none());
        assert_eq!(layout.row_rect(4).unwrap()[1], 856.);
        s.stage_street(rows.len(), 0);
        s.update_gameplay("PRAHA", &rows, 1280, 900, false).unwrap();
        assert_eq!(s.layout().unwrap().rows, 4);
    }

    #[test]
    fn ride_guide_survives_job_tone_and_expires_without_changing_fare_hits() {
        let mut s = State::new();
        let rows = ["JOB", "FERRY", "X GET OFF", "PID TICKET"];
        let job = [String::from("JOB")];
        let draw = |s: &mut State| {
            s.stage_job(JobTone::Note { success: true }, &job, true, 3);
            s.update_gameplay("PRAHA", &rows, 1280, 900, true).unwrap()
        };
        assert!(draw(&mut s));
        let compact = s.vertices().len();
        let ticket = s.layout().unwrap().row_rect(4).unwrap();
        s.stage_ride_guide(RideGuide::Ferry, true, false);
        assert!(draw(&mut s));
        assert!(s.vertices().len() > compact);
        assert_eq!(s.layout().unwrap().row_rect(4), Some(ticket));
        assert!(draw(&mut s));
        assert_eq!(s.vertices().len(), compact);
    }

    #[test]
    fn street_action_moves_once_and_reverts_without_changing_click_rows() {
        for label in ["E GET ON", "X METRO STAROMĚSTSKÁ", "E METRO ŽELIVSKÉHO   E  F1"] {
            let mut s = State::new();
            let lines = ["JOB".to_string(), "PRAHA".into(), format!("{label}   H HELP"), "N MAP".into()];
            let draw = |s: &mut State, width| s.update_gameplay("CITY", &lines, width, 480, true).unwrap();
            assert!(draw(&mut s, 800));
            let original = s.vertices().to_vec();
            let nav = s.layout().unwrap().row_rect(4);
            let mark = |s: &mut State| s.stage_action(3, Some(label.chars().count()));
            mark(&mut s);
            assert!(draw(&mut s, 800));
            assert_eq!(s.vertices().len(), original.len()+18);
            assert_eq!(s.layout().unwrap().row_rect(4), nav);
            let below = s.vertices().iter().filter(|v| v.position[1] < -0.4).count();
            assert_eq!(below, plan(&[label],800,480).unwrap().vertices - 6 + 18);
            mark(&mut s);
            assert!(!draw(&mut s, 800));
            assert!(draw(&mut s, 800));
            assert_eq!(bytemuck::cast_slice::<_,u8>(s.vertices()), bytemuck::cast_slice::<_,u8>(&original));
            mark(&mut s);
            assert!(draw(&mut s, 120));
            assert_eq!(s.vertices().len(), original.len());
            assert!(s.vertices().iter().all(|v|v.position[1] > 0.));
        }
    }

    #[test]
    fn metro_prompt_releases_the_old_backing_and_keeps_real_shortcuts() {
        for (station, keys) in [
            ("E METRO STAROMĚSTSKÁ", "P PAUSE   F1 HELP   H HIDE"),
            ("X METRO MALOSTRANSKÁ", "MENU PAUZA   PAK X NÁPOVĚDA"),
            ("E METRO MALOSTRANSKÁ", "H OVLÁDÁNÍ"),
        ] {
            for transit in [false, true] {
                let mut state = State::new();
                let rows = ["PRAHA".into(), format!("{station}   {keys}"), "N MAP".into()];
                let right = |s: &State| s.vertices().iter()
                    .filter(|v| v.position[1] > 0.)
                    .map(|v| ((v.position[0] + 1.) * 480.).round() as u32)
                    .max().unwrap();
                state.update_gameplay("", &rows, 960, 640, transit).unwrap();
                let original = right(&state);
                let nav = state.layout().unwrap().row_rect(2);
                state.stage_action(rows.len(), Some(station.chars().count()));
                state.update_gameplay("", &rows, 960, 640, transit).unwrap();
                let label=typeface::Font::body(13.,true);
                let key_width=label.width(&rows[1]).round() as u32-label.width(&format!("{station}   ")).round() as u32;
                let station_width=label.width(station).floor() as u32;
                let card=18+12*(key_width+6).div_ceil(12);
                assert_eq!(right(&state),card);
                assert!(original+12>=right(&state)+station_width);
                assert_eq!(state.layout().unwrap().row_rect(2), nav);
                let upper = state.vertices().iter().filter(|v| v.position[1] > 0.).count();
                assert_eq!(upper, plan(&["PRAHA", keys, "N MAP"],960,640).unwrap().vertices + 12);
                state.update_gameplay("", &rows, 960, 640, transit).unwrap();
                assert_eq!(right(&state), original);
            }
        }
    }

    #[test]
    fn boarding_line_retains_whole_destination_including_whitespace() {
        let mut state = State::new();
        let lines = ["TRAM 9", "ÚJEZD", "X GET ON THE 9 TO A   B", "NEXT"].map(str::to_string);
        state.stage_row_action(1, &lines[2]);
        assert!(state.update_gameplay("PRAHA", &lines, 960, 640, true).unwrap());
        let bottom = state.vertices().iter().filter(|v| v.position[1] < -0.4).count();
        assert_eq!(bottom, plan(&lines[2..3],960,640).unwrap().vertices - 6 + 18);
        assert!(state.lines().unwrap().ends_with(&lines));
        assert!(state.update_gameplay("PRAHA", &lines, 960, 640, true).unwrap());
        assert!(!state.vertices().iter().any(|v|v.position[1] < -0.4));
    }

    #[test]
    fn parcel_action_survives_job_compaction_and_card_only_fallback() {
        let mut state = State::new();
        for line in ["E  Take parcel", "X  Předat zásilku"] {
            let card = ["COURIER", "", "", "", "12 s", "", line, "J  give up"].map(String::from);
            let street = ["WALLET", "E INTERACT", "ROUTE"].map(String::from);
            let mut rows = [""; MAX_ROWS];
            let n = compact_cards(&mut rows, &card, &street).unwrap();
            let tone = JobTone::Running {late:true, away:false};
            for compact in [true, false] {
                let trailing = if compact {street.len()} else {0};
                state.stage_job(tone, &card, compact, trailing);
                state.stage_row_action(trailing + 1, line);
                if compact {
                    assert!(state.update_gameplay("PRAHA", &rows[..n], 960, 640, true).unwrap());
                } else {
                    assert!(state.update_gameplay("", &card, 960, 640, false).unwrap());
                }
                let bottom = state.vertices().iter().filter(|v| v.position[1] < -0.4).count();
                assert_eq!(bottom, plan(&card[6..7],960,640).unwrap().vertices - 6 + 18);
            }
        }
    }

    #[test]
    fn navigation_icons_are_distinct_and_direction_pairs_mirror() {
        let icons = ['↰','↱','↖','↗','↶','↥','↑','◎'].map(|c| glyph(c).body);
        for (i, icon) in icons.iter().enumerate() {
            assert_ne!(*icon, [0; 7]);
            assert!(!icons[..i].contains(icon));
        }
        for left in [0, 2] {
            assert_eq!(icons[left].map(|n| n.reverse_bits() >> 3), icons[left + 1]);
        }
        let mut state = State::new();
        state.update(&["↰ Odbočte vlevo  30 m".into()], 800, 600).unwrap();
        let blue = state.vertices().iter().filter(|v|v.color == [108. / 255.,196. / 255.,1.]).count();
        assert_eq!(blue, plan(&["↰"],800,600).unwrap().vertices - 6);
    }

    #[test]
    fn cinema_transition_retains_legible_hud_and_cached_geometry(){
        let mut state=State::new();let lines=[String::from("PRAHA")];
        state.update(&lines,800,600).unwrap();
        let original=state.vertices().to_vec();
        state.cinema(0.07);
        assert_eq!(state.update(&lines,800,600),Ok(true));
        assert_eq!(state.vertices().len(),original.len()+12);
        assert!(state.vertices()[..12].iter().all(|v|v.color==[0.;3]&&v.position[1].abs()>=0.8599));
        assert_eq!(bytemuck::cast_slice::<_,u8>(&state.vertices()[12..]),bytemuck::cast_slice::<_,u8>(&original));
        assert_eq!(state.update(&lines,800,600),Ok(false));
        state.cinema(0.);
        assert_eq!(state.update(&lines,800,600),Ok(true));
        assert_eq!(state.vertices().len(),original.len());
    }
    #[test]
    fn atlas_glyphs_preserve_both_text_snapshots() {
        // Atlas geometry for the two original strings from before accents, the
        // star and the Settings/dialog punctuation. Keep their old blank cells
        // in this frozen compatibility fixture.
        assert_ne!(glyph('%').body, [0; 7]);
        let cases = [
            (
                vec![
                    (0u8..=127)
                        .map(|c| {
                            if b"%>*(),[]<|?!+'".contains(&c) {
                                ' '
                            } else {
                                char::from(c)
                            }
                        })
                        .collect::<String>(),
                ],
                486,
                [90, 177, 3, 83, 136, 181, 52, 118, 74, 126, 216, 36, 132, 188, 195, 225,
                 204, 3, 67, 85, 46, 99, 28, 244, 186, 44, 197, 190, 56, 30, 237, 151],
            ),
            (
                vec![
                    "BUSES FROM MALOSTRANSKE NAMESTI".into(),
                    "194 FLORENC 12:08 SCHEDULED".into(),
                ],
                318,
                [35, 74, 147, 59, 58, 226, 121, 230, 75, 196, 14, 125, 250, 197, 82, 8,
                 25, 175, 241, 142, 16, 198, 21, 143, 245, 147, 171, 113, 205, 12, 232, 141],
            ),
        ];
        let mut state = State::new();
        for (lines, count, hash) in cases {
            assert_eq!(state.update(&lines, 960, 640), Ok(true));
            assert_eq!(state.vertices().len(), count);
            assert_eq!(sha256(bytemuck::cast_slice(state.vertices())), hash);
        }
    }

    #[test]
    fn settings_punctuation_is_drawn_in_its_cell() {
        for c in "©@_#=&(),[]<>|?!+×·…°'’".chars() {
            let g = glyph(c);
            assert_ne!(g.body, [0; 7], "{c} is blank");
            assert_eq!(g.above, [0; 2]);
            assert!(g.body.iter().all(|b| *b < 32));
        }
        assert_eq!(
            glyph('(').body.map(|b| b.reverse_bits() >> 3),
            glyph(')').body,
            "mirrored"
        );
        assert_ne!(glyph(',').body, glyph('.').body);
        assert_eq!(glyph('’').body, glyph('\'').body);
    }
    #[test]
    fn both_adjustment_buttons_draw_inside_their_hit_columns() {
        for (left, right) in [('[', ']'), ('<', '>')] {
            assert_eq!(glyph(left).body.map(|b| b.reverse_bits() >> 3), glyph(right).body);
        }
        let mut state = State::new();
        let line = " - CITLIVOST ROZHLÍŽENÍ 105 % [<] [>]";
        state.update(&[line.to_owned()], 960, 640).unwrap();
        let layout = state.layout().unwrap();
        let n = line.chars().count();
        assert_eq!(usize::from(layout.columns[0]), n);
        for col in (n-7..n-4).chain(n-3..n) {
            let x = 16. + 12. * col as f64;
            assert_eq!(layout.cell_at(x + 6., 22.), Some((0, col)));
            // Each six-vertex quad is a lit pixel. Its center must be in
            // the same column the pointer uses, including both brackets.
            assert!(state.vertices()[6..].chunks_exact(6).any(|quad| {
                let center = quad.iter().map(|v| f64::from(v.position[0])).sum::<f64>() / 6.;
                layout.cell_at((center + 1.) * 480., 22.) == Some((0, col))
            }), "blank button column {col}");
        }
    }

    #[test]
    fn riviere_heading_renders_the_grave_in_its_own_cell() {
        let line = "JANÁČKOVO NÁBŘEŽÍ - RIVIÈRE SORA 1.5 D";
        let col = line.chars().position(|c| c == 'È').unwrap();
        let mut state = State::new();
        state.update(&[line.into()], 960, 640).unwrap();
        assert_eq!(usize::from(state.status().columns), line.chars().count());
        // The heading uses one atlas quad per visible character. Verify
        // both the actual grave glyph and the published pointer span.
        let index=line.chars().take(col).filter(|c|!c.is_whitespace()).count();
        let quad=&state.vertices()[6+index*6..12+index*6];
        let uv=|c| {
            let mut v=Vec::new();
            typeface::Font::display(22.).draw(&mut v,(960,640),c,[0.;2],[1.;3]);
            v[0].normal
        };
        assert_eq!(quad[0].normal,uv('È'));
        assert_ne!(quad[0].normal,uv('É'));
        let l=state.layout().unwrap();
        let [x,y,r,b]=l.span_rect(0,col,col+1).unwrap();
        assert_eq!(l.cell_at((x+r)/2.,(y+b)/2.),Some((0,col)));
    }

    #[test]
    fn czech_accents_fit_existing_cells_and_match_lowercase() {
        for (upper, lower) in "ÁČĎÉĚÍŇÓŘŠŤÚŮÝŽ".chars().zip("áčďéěíňóřšťúůýž".chars())
        {
            let g = glyph(upper);
            assert_eq!(g.rows(), glyph(lower).rows());
            assert!(g.above.iter().any(|b| *b != 0));
            assert!(g.rows().iter().all(|b| *b < 32));
        }
        assert_ne!(glyph('Ú').rows(), glyph('Ů').rows());
        assert_ne!(glyph('É').rows(), glyph('Ě').rows());
        let mut state = State::new();
        state
            .update(&["Malostranské náměstí".into()], 960, 640)
            .unwrap();
        assert_eq!(state.status().columns, 20);
        let min_y = state.vertices()[6..]
            .iter()
            .map(|v| v.position[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(min_y <= 1. && min_y > 1. - 2. * 24. / 640.);
        // Unsupported scalars consume one blank cell, without uppercase expansion.
        assert_eq!(glyph('ß').rows(), [0; 9]);
        state.update(&["🚌ß".into()], 960, 640).unwrap();
        assert_eq!(state.status().columns, 2);
        assert_eq!(state.vertices().len(), 12);
    }

    #[test]
    fn packet_limits_reject_atomically_and_report_reason() {
        let mut state = State::new();
        let valid = vec!["READY ČESKY".into()];
        state.update(&valid, 960, 640).unwrap();
        let before = sha256(bytemuck::cast_slice(state.vertices()));
        let count = state.vertices().len();
        let cases = [
            (
                vec![String::new(); MAX_ROWS + 1],
                960,
                640,
                HudRejection::Rows,
            ),
            (
                vec![" ".repeat(MAX_COLUMNS + 1)],
                960,
                640,
                HudRejection::Columns,
            ),
            (
                vec!["◎".repeat(MAX_COLUMNS); MAX_ROWS],
                960,
                640,
                HudRejection::VertexBudget,
            ),
            (valid.clone(), 0, 640, HudRejection::Extent),
            (valid.clone(), 960, 0, HudRejection::Extent),
        ];
        for (index, (lines, w, h, why)) in cases.into_iter().enumerate() {
            assert_eq!(state.update(&lines, w, h), Err(why));
            assert_eq!(state.status().last_rejection, Some(why));
            assert_eq!(state.status().rejections, index as u64 + 1);
            assert_eq!(state.vertices().len(), count);
            assert_eq!(sha256(bytemuck::cast_slice(state.vertices())), before);
            assert_eq!(state.update(&valid, 960, 640), Ok(false));
        }
        state
            .update(&vec![" ".repeat(MAX_COLUMNS); MAX_ROWS], 960, 640)
            .unwrap();
        assert_eq!((state.status().rows, state.status().columns), (32, 128));
        assert_eq!(state.vertices().len(), 6);
    }

    #[test]
    fn dirty_and_unchanged_updates_allocate_nothing_after_preparation() {
        let mut state = State::new();
        let ascii = vec!["BUSES FROM MALOSTRANSKE NAMESTI".into()];
        let czech = vec!["AUTOBUSY MALOSTRANSKÉ NÁMĚSTÍ".into(), "194 FLORENC".into()];
        let cpu = state.retained_bytes();
        assert!(cpu <= GPU_BYTES as usize + 16 * 1024 + size_of::<State>());
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for i in 0..64 {
            let lines = if i % 2 == 0 { &ascii } else { &czech };
            let width = 960 + i;
            assert_eq!(state.update(lines, width, 640), Ok(true));
            assert_eq!(state.update(lines, width, 640), Ok(false));
        }
        let allocations = crate::city_cars::tests::ALLOCS.replace(None).unwrap();
        assert_eq!(allocations, 0);
        assert_eq!(state.retained_bytes(), cpu);
        assert_eq!(state.status().rebuilds, 64);
    }
    #[test]
    fn concurrent_card_and_driving_rows_keep_controls_and_free_space() {
        let mut state = State::new();
        let card = ["Fofr", "", "Převzít zásilku", "", "", "", "X PŘEVZÍT", "J END"];
        let street = ["43 KM/H", "X EXIT", "[<][>][RADIO]", "Right 50 m"];
        let mut joined = [""; MAX_ROWS];
        let count = compact_cards(&mut joined, &card, &street).unwrap();
        assert_eq!(count, 8);
        let before = state.retained_bytes();
        assert_eq!(state.update_gameplay("ÚJEZD", &joined[..count], 960, 640, true), Ok(true));
        assert_eq!(state.lines().unwrap(), ["ÚJEZD","Fofr","Převzít zásilku","X PŘEVZÍT","J END","43 KM/H","X EXIT","[<][>][RADIO]","Right 50 m"]);
        assert_eq!(state.update_gameplay("ÚJEZD", &joined[..count], 960, 640, true), Ok(false));
        assert_eq!(state.retained_bytes(), before);
        assert!(compact_cards(&mut joined, &card, &[""; MAX_ROWS]).is_none());
    }
    #[test]
    fn gameplay_heading_reuses_storage_and_does_not_shift_menu_hits() {
        let mut state = State::new();
        let lines = ["E VYSTOUPIT".to_owned(), "F5 ULOŽIT".to_owned()];
        let cpu = state.retained_bytes();
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for (n, name) in ["ÚJEZD", "JIRÁSKŮV MOST"].into_iter().enumerate() {
            assert_eq!(state.update_gameplay(name, &lines, 960, 640, false), Ok(true));
            assert_eq!(state.update_gameplay(name, &lines, 960, 640, false), Ok(false));
            assert_eq!(state.status().rebuilds, n as u64 + 1);
            let rows = state.lines().unwrap();
            assert_eq!(rows[0], name);
            assert_eq!(rows[1..], lines);
        }
        assert_eq!(state.update_gameplay("ÚJEZD", &lines, 960, 60, false), Ok(true));
        assert_eq!(state.lines().unwrap(), lines);
        assert_eq!(state.update(&lines, 960, 640), Ok(true));
        assert_eq!(state.layout().unwrap().cell_at(16., 12.), Some((0,0)));
        assert_eq!(crate::city_cars::tests::ALLOCS.replace(None), Some(0));
        assert_eq!(state.retained_bytes(), cpu);
    }
    #[test]
    fn passenger_panel_tracks_proportional_text_and_leaves_reserved_space_clear() {
        let mut state = State::new();
        let lines = ["Lanovka", "6× speed   Hold Shift to speed up", "Valid PID ticket", "", ""];
        state.update_gameplay("", &lines, 960, 640, true).unwrap();
        let right = |row: usize| (state.vertices()[6 * row + 2].position[0] + 1.) * 480.;
        let text_end = state.layout().unwrap().row_rect(1).unwrap()[2];
        assert!(right(0) >= text_end as f32 && right(0) < 300.);
        assert_eq!(right(0), right(1));
        assert_eq!(right(1), right(2));
        assert_eq!(state.vertices().len(), plan(&lines,960,640).unwrap().vertices + 12);
    }
    #[test]
    fn transit_preserves_every_glyph_and_unmasks_the_windscreen() {
        let mut state = State::new();
        let mut lines = vec![String::new(); 17];
        lines[0] = "TRAM 9".into();
        lines[2] = "ŘÍZENÍ   W ZRYCHLIT / S BRZDIT / MEZERNÍK NAPLNO".into();
        lines[11] = "JEĎ NA DALŠÍ ZASTÁVKU (1 Z 5)".into();
        lines[16] = "J  VZDÁT TO".into();
        let cpu = state.retained_bytes();
        assert_eq!(state.update(&lines, 960, 640), Ok(true));
        let glyphs: Vec<_> = state.vertices()[6..].iter().map(|v| v.position).collect();
        crate::city_cars::tests::ALLOCS.set(Some(0));
        assert_eq!(state.update_gameplay("", &lines, 960, 640, true), Ok(true));
        assert_eq!(state.update_gameplay("", &lines, 960, 640, true), Ok(false));
        assert_eq!(crate::city_cars::tests::ALLOCS.replace(None), Some(0));
        assert_eq!(state.retained_bytes(), cpu);
        assert_eq!(state.lines(), Some(lines.as_slice()));
        assert!(state.vertices()[24..].iter().map(|v| v.position).eq(glyphs));
        for v in state.vertices()[..24].chunks_exact(6) {
            assert!(v[2].position[0] < 0. || v[1].position[1] > 0.);
        }
        assert_eq!(state.update(&lines, 960, 640), Ok(true));
        assert!(state.vertices()[2].position[0] > 0. && state.vertices()[1].position[1] < 0.);
    }
    #[test]
    fn published_cells_match_glyphs_clipping_and_rejected_updates(){
        let mut state=State::new();let lines=vec!["ČEŠTINA".into(),"".into(),"ENTER".into()];
        state.update(&lines,100,60).unwrap();let layout=state.layout().unwrap();
        assert_eq!(layout.cell_at(16.,12.),Some((0,0)));
        let [l,_,r,_]=layout.span_rect(0,6,7).unwrap();
        assert_eq!(layout.cell_at((l+r)*0.5,12.),Some((0,6)));
        assert_eq!(layout.cell_at(100.,12.),None);
        assert_eq!(layout.cell_at(16.,32.),None);
        assert_eq!(layout.cell_at(16.,52.),Some((2,0)));
        assert_eq!(layout.cell_at(16.,60.),None);
        assert_eq!(layout.cell_at(f64::NAN,12.),None);
        assert!(state.update(&["x".repeat(129)],100,60).is_err());
        assert_eq!(state.layout().unwrap().revision,layout.revision);
        state.invalidate();assert!(state.layout().is_none());
    }

    #[test]
    fn explicit_dialog_placement_keeps_default_geometry_and_actual_hit_surface(){
        let mut state=State::new();let lines=vec!["ČESKÝ DIALOG".to_owned(),"E  Dál".to_owned()];
        state.update(&lines,960,640).unwrap();let normal=state.vertices().to_vec();
        let p=HudPlacement{dialogue:None,origin:[260.,400.],scale:1.8};
        assert_eq!(state.update_at(&lines,960,640,Some(p)),Ok(true));
        assert!(state.layout().is_none());assert!(state.status().contains_pixel(265.,405.));assert!(!state.status().contains_pixel(16.,12.));
        assert_eq!(state.update_at(&lines,960,640,Some(p)),Ok(false));
        let accepted=state.vertices().to_vec();
        assert_eq!(state.update_at(&lines,960,640,Some(HudPlacement{dialogue:None,origin:[f32::NAN,0.],scale:2.})),Err(HudRejection::Extent));
        assert_eq!(bytemuck::cast_slice::<_,u8>(state.vertices()),bytemuck::cast_slice::<_,u8>(&accepted));
        state.update(&lines,960,640).unwrap();assert!(state.layout().is_some());assert!(state.status().panel.is_none());
        assert_eq!(bytemuck::cast_slice::<_,u8>(state.vertices()),bytemuck::cast_slice::<_,u8>(&normal));
    }

}

pub(super) fn sign_glyph(c: char) -> [u8; 9] { glyph(c).rows() }
