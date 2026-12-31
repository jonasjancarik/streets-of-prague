//! The pause menu and every page under it share one frame, one row grid and
//! one set of controls. Panels publish semantic text rows. This file decides
//! how they look, and the same rectangles answer pointer hits.
//!
//! The frame is the dark wedge of the title poster: it comes in from the left
//! edge of the window and leaves the street in view on the right. Rows end
//! along the wedge's slanted edge, so each one is a little shorter than the
//! row above it.
//!
//! All sizes below are design units at 720p. `Panel::s` scales the complete
//! frame, so the menu keeps its proportions from a small window to 4K.
use super::{MAX_COLUMNS, MAX_ROWS, Vertex, board::{Painter, INK, PAPER}, slant::{self, Ends}, typeface::Font};

const ACCENT: [f32;3] = [0.57758,0.01764,0.01229];
const BRIGHT: [f32;3] = [0.85,0.047,0.03];
const TEXT: [f32;3] = [0.56,0.505,0.435];
const DIM: [f32;3] = [0.40,0.36,0.31];
const FAINT: [f32;3] = [0.20,0.18,0.155];
/// The red strip and the thin line along the wedge.
const TRIM: f32 = 15.;

/// What the last characters of a menu row say about its control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Plain text, or a command that Enter runs at once.
    None,
    /// Left and Right change the value.
    Adjust,
    /// Enter opens another page.
    Open,
    /// Shown, but it can't be used now.
    Disabled,
    /// One choice of a list.
    Radio(bool),
    /// The button that commits the choice above it.
    Action,
}
const MARKS: [(&str, Mark); 6] = [
    (" [<] [>]", Mark::Adjust),
    (" [>]", Mark::Open),
    (" [-]", Mark::Disabled),
    (" [o]", Mark::Radio(true)),
    (" [ ]", Mark::Radio(false)),
    (" [!]", Mark::Action),
];
impl Mark {
    /// The ending a panel writes after the row's value.
    pub fn suffix(self) -> &'static str {
        MARKS.iter().find(|(_, mark)| *mark == self).map_or("", |(text, _)| text)
    }
}
/// A row without its control ending, and what that ending means.
pub fn split_mark(line: &str) -> (&str, Mark) {
    MARKS.iter().find_map(|(end, mark)| Some((line.strip_suffix(end)?, *mark)))
        .unwrap_or((line, Mark::None))
}
/// On and Off in the two languages, as any panel spells them.
fn switch(value: &str) -> Option<bool> {
    match value {
        "On" | "ON" | "Zapnuto" | "Zapnutý" | "ZAP" => Some(true),
        "Off" | "OFF" | "Vypnuto" | "Vypnutý" | "VYP" => Some(false),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind { Game, Display, Controls, Audio, More, Saves, Camera, Weather }

const TABS: [Kind;5] = [Kind::Game, Kind::Display, Kind::Controls, Kind::Audio, Kind::More];

#[derive(Clone, Copy, Debug)]
pub struct Panel {
    /// Physical position of the design origin. The wedge itself always
    /// covers the full height of the window.
    left: f32,
    top: f32,
    /// Design units. The width is that of the wedge at the design origin.
    width: f32,
    height: f32,
    lean: f32,
    /// Physical window height.
    window: f32,
    s: f32,
    kind: Kind,
    cs: bool,
    /// A page below a tab. It has a title line with a way back.
    sub: bool,
    compact: bool,
    /// Rows of a More page that can be chosen, one bit each, and how many
    /// rows of text stand above them.
    list: u32,
    text: u8,
}

/// Where one semantic row is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Region { Title, Status, Item(usize), Text(usize), About, Extra, Footer, Hidden }

/// Vertical design positions. A small window drops to the second column.
struct Metrics {
    /// Text starts at the margin. Rows end `edge` short of the wedge, and
    /// their text another `pad` before that.
    margin: f32, edge: f32, pad: f32, heading: f32, baseline: f32, tabs: f32, tab_size: f32, rule: f32,
    section: f32, about: f32, footer: f32, label: f32, note: f32,
}
const ROOMY: Metrics = Metrics {
    margin: 48., edge: 34., pad: 16., heading: 46., baseline: 66., tabs: 86., tab_size: 21., rule: 120.,
    section: 46., about: 130., footer: 62., label: 16., note: 14.,
};
const TIGHT: Metrics = Metrics {
    margin: 16., edge: 12., pad: 10., heading: 25., baseline: 30., tabs: 36., tab_size: 16., rule: 60.,
    section: 25., about: 72., footer: 30., label: 13., note: 11.5,
};

impl Panel {
    pub(super) fn scale(self) -> f64 { f64::from(self.s) }
    fn m(self) -> &'static Metrics { if self.compact { &TIGHT } else { &ROOMY } }
    fn region(self, row: usize) -> Region {
        use Region::*;
        match (self.kind, row) {
            (_, 0) => Title,
            (Kind::Game, 1) => Status,
            (Kind::Game, 2) => About,
            (Kind::Game, 4..=13) => Item(row-4),
            (Kind::Game, 15) => Footer,
            (Kind::Display, 1) => Status,
            (Kind::Display, 3..=11) => Item(row-3),
            (Kind::Display, 12) => About,
            (Kind::Display, 14) => Footer,
            (Kind::Audio, 1 | 11) => Status,
            (Kind::Audio, 2) => About,
            (Kind::Audio, 3..=10) => Item(row-3),
            (Kind::Audio, 13) => Footer,
            (Kind::Audio, 14..) => About,
            (Kind::Camera, 1 | 6) => About,
            (Kind::Camera, 2) => Extra,
            (Kind::Camera, 3..=5) => Item(row-3),
            (Kind::Camera, 7) => Status,
            (Kind::Camera, 9) => Footer,
            (Kind::Weather, 1) => Status,
            (Kind::Weather, 2..=9) => Item(row-2),
            (Kind::Weather, 10) => About,
            (Kind::Weather, 11) => Footer,
            (Kind::Saves, 1) => Status,
            (Kind::Saves, 2..=11) => Item(row-2),
            (Kind::Saves, 12) => Extra,
            (Kind::Saves, 13) => Footer,
            (Kind::Controls, 15) => Footer,
            (Kind::More, 15) => Footer,
            (Kind::More, 14) => Status,
            (Kind::More, _) if self.list>>row & 1==1 => Item((self.list & ((1<<row)-1)).count_ones() as usize),
            (Kind::More, 13) if !self.sub => About,
            (Kind::More, _) if self.sub => Text(row-1),
            _ => Hidden,
        }
    }
    fn items(self) -> usize {
        match self.kind {
            Kind::Game => 10,
            Kind::Display => 9,
            Kind::Audio | Kind::Weather => 8,
            Kind::Camera => 3,
            Kind::Saves => 5,
            Kind::Controls => 0,
            Kind::More => self.list.count_ones() as usize,
        }
    }
    pub(super) fn button(self, row: usize) -> bool { matches!(self.region(row), Region::Item(_)) }
    pub(super) fn fit(lines: &[impl AsRef<str>], w:u32, h:u32) -> Option<Self> {
        if w < 360 || h < 450 { return None; }
        let title = lines.first()?.as_ref();
        let kind = match (lines.len(), title) {
            (14, s) if s.starts_with("SAVED GAMES") || s.starts_with("Uložené hry") => Kind::Saves,
            (16, "GAME PAUSED" | "Hra pozastavena") => Kind::Game,
            (14 | 19, "SOUND SETTINGS - GAME PAUSED" | "Nastavení zvuku - hra pozastavena") => Kind::Audio,
            (16, s) if ["KEYBOARD CONTROLS - ","OVLÁDÁNÍ KLÁVESNICÍ - ","CONTROLLER - ","OVLÁDÁNÍ OVLADAČEM - "].iter()
                .any(|start|s.starts_with(start)) => Kind::Controls,
            (16, s) if matches!(s.split(" | ").next(), Some("MORE - GAME PAUSED" | "Více - hra pozastavena")) => Kind::More,
            (15, s) if matches!(s.split(" | ").next(), Some("SETTINGS - GAME PAUSED" | "Nastavení - hra pozastavena")) => Kind::Display,
            (10, "FIRST PERSON CAMERA - GAME PAUSED" | "KAMERA Z PRVNÍ OSOBY - HRA POZASTAVENA") => Kind::Camera,
            (12, "WEATHER" | "POČASÍ") => Kind::Weather,
            _ => return None,
        };
        let s = (h as f32/720.).min(w as f32/900.).clamp(1.,4.);
        let height = 720_f32.min(h as f32/s).floor();
        let top = ((h as f32-height*s)*0.5).floor();
        let cs = ["Hra ","Nastavení","OVLÁDÁNÍ","Více","Uložené","KAMERA","POČASÍ"].iter()
            .any(|prefix| title.starts_with(prefix));
        let sub = match kind {
            Kind::Display | Kind::Controls | Kind::More => title.contains(" | "),
            Kind::Saves | Kind::Camera | Kind::Weather => true,
            Kind::Game | Kind::Audio => false,
        };
        let (mut list,mut text)=(0,0);
        if kind==Kind::More {
            for (i,line) in lines.iter().enumerate().take(14).skip(1) {
                let line=line.as_ref();
                if split_mark(line).1!=Mark::None {list|=1<<i;} else if list==0 && !line.is_empty() {text=i as u8;}
            }
        }
        // Lists of keys and sources need the room. Everything else leaves
        // about half of the picture free.
        let wanted: f32=if kind==Kind::Controls || kind==Kind::More && sub {850.} else {680.};
        let lean=if w<700 {0.03} else {slant::LEAN};
        // The wedge is widest at the top of the window, and its trim is part of it.
        let width=wanted.min(w as f32/s-TRIM-lean*top/s).floor();
        Some(Self {list,text,left:0.,top,width,height,lean,window:h as f32,s,kind,cs,sub,
            compact:width<560. || height<540.})
    }
    pub(super) fn bounds(self)->[f32;4] {
        [0.,0.,(self.edge(-self.top/self.s)+TRIM)*self.s,self.window]
    }
    /// Where the wedge ends at this height.
    fn edge(self,y:f32)->f32 {self.width-self.lean*y}
    /// Where rows at this height end.
    fn right(self,y:f32)->f32 {self.edge(y)-self.m().edge}
    /// A design rectangle [left, top, right, bottom] in physical pixels.
    fn physical(self, [l,t,r,b]:[f32;4]) -> [f64;4] {
        [self.left+(l*self.s).round(),self.top+(t*self.s).round(),
         self.left+(r*self.s).round(),self.top+(b*self.s).round()].map(f64::from)
    }
    fn hit(self, rect:[f32;4], x:f64, y:f64) -> bool {
        let [l,t,r,b]=self.physical(rect);
        (l..r).contains(&x) && (t..b).contains(&y)
    }
    fn close(self) -> [f32;4] {
        let size=if self.compact {28.} else {36.};
        let top=if self.compact {5.} else {32.};
        let right=self.right(top+size)+if self.compact {4.} else {0.};
        [right-size,top,right,top+size]
    }
    pub(super) fn close_hit(self, x:f64, y:f64) -> bool { self.hit(self.close(),x,y) }
    fn back(self) -> [f32;4] {
        let m=self.m();
        [0.,m.rule+4.,self.width*0.6,m.rule+m.section]
    }
    /// The first item line and the bottom edge of the list.
    fn list(self) -> (f32,f32) {
        let m=self.m();
        let top=m.rule+if self.sub {m.section+4.} else if self.compact {8.} else {18.};
        (top,self.height-m.about)
    }
    /// The height of one line of text on a page below More.
    fn line(self) -> f32 {
        let room=self.height-self.m().footer-self.list().0;
        (room/(f32::from(self.text)+0.8+1.7*self.items() as f32)).min(27.)
    }
    fn step(self) -> f32 {
        let (top,bottom)=self.list();
        let count=self.items().max(if matches!(self.kind,Kind::Camera|Kind::More) {8} else {1});
        ((bottom-top-2.*self.group())/count as f32).min(if self.kind==Kind::Saves {100.} else {46.})
    }
    /// Extra space between the three groups of the front page: play, options, leave.
    fn group(self) -> f32 {
        match (self.kind,self.compact) {(Kind::Game,false)=>14.,(Kind::Game,true)=>5.,_=>0.}
    }
    /// One row in design units: left, top, right, bottom. A row that can be
    /// chosen reaches the left edge of the window, like its plate.
    fn area(self, row:usize) -> [f32;4] {
        let m=self.m();
        let left=m.margin;
        let (top,bottom)=self.list();
        let step=self.step();
        let gap=if self.compact {2.} else {4.};
        let item=|y:f32,b:f32| [0.,y,self.right((y+b)*0.5),b];
        let text=|y:f32,b:f32| [left,y,self.right(b)-m.pad,b];
        match self.region(row) {
            Region::Title => [left,m.baseline-m.heading*0.9,self.width*0.45,m.baseline+4.],
            Region::Status => [self.width*0.4,m.baseline-m.heading*0.9,self.close()[0]-6.,m.baseline+4.],
            Region::Text(_) | Region::Item(_) if self.kind==Kind::More && self.sub => {
                // A short text, then the list, then air.
                let line=self.line();
                let rows=f32::from(self.text)*line+line*0.7;
                match self.region(row) {
                    Region::Item(i) => {
                        let step=(line*1.7).min(46.);
                        let y=top+rows+i as f32*step;
                        item(y,y+step-gap)
                    }
                    Region::Text(i) => {
                        let y=(top+i as f32*line).min(self.height-m.footer-line);
                        text(y,y+line)
                    }
                    _ => unreachable!(),
                }
            }
            Region::Item(i) if self.kind==Kind::Saves => {
                // Two semantic rows share one card.
                let y=top+(i/2) as f32*step;
                let half=(step-gap)*0.5;
                let [l,_,r,_]=item(y,y+step-gap);
                let y=y+(i%2) as f32*half;
                [l,y,r,y+half]
            }
            Region::Item(i) => {
                let y=top+i as f32*step+self.group()*f32::from(u8::from(i>2)+u8::from(i>6));
                item(y,y+step-gap)
            }
            Region::Text(_) => [left,bottom,left,bottom],
            Region::Extra if self.kind==Kind::Camera => {
                let y=top+4.*step;
                text(y,y+step-gap)
            }
            Region::About | Region::Extra => text(bottom+10.,self.height-m.footer),
            Region::Footer => text(self.height-m.footer,self.height-if self.compact {4.} else {14.}),
            Region::Hidden => [left,bottom,left,bottom],
        }
    }
    pub(super) fn row(self, i:usize)->[f64;4] { self.physical(self.area(i)) }
    /// The value side of an item row: both arrow buttons and the space between.
    fn control(self, [_,y,r,b]:[f32;4]) -> [f32;4] {
        let wide=if self.compact {0.56} else {0.47};
        [r-((r-self.m().margin)*wide).min(280.),y,r-6.,b]
    }
    fn arrows(self, rect:[f32;4]) -> [[f32;4];2] {
        let [l,y,r,b]=self.control(rect);
        let size=if self.compact {24.} else {32.};
        [[l,y,l+size,b],[r-size,y,r,b]]
    }
    fn track(self, rect:[f32;4]) -> [f32;4] {
        let [left,right]=self.arrows(rect);
        let value=if self.compact {60.} else {70.};
        [left[2]+10.,rect[1],right[0]-value,rect[3]]
    }
    fn tabs(self) -> [(&'static str,Font,[f32;4]);5] {
        let labels=if self.cs {["Hra","Obraz","Ovládání","Zvuk","Další"]}
            else {["Game","Display","Controls","Sound","More"]};
        let m=self.m();
        // The first label starts at the margin, like every other text.
        let room=self.right(m.rule)-m.margin;
        let measure=|size:f32| labels.iter().map(|s|Font::chip(size).width(s)).sum::<f32>();
        let mut pad=if self.compact {14_f32} else {36.};
        let size=m.tab_size.min(m.tab_size*(room-5.*8.)/measure(m.tab_size));
        pad=pad.min((room-measure(size))/4.);
        let font=Font::chip(size);
        let mut x=m.margin-pad*0.5;
        labels.map(|label|{
            let w=font.width(label)+pad;
            let rect=[x,m.tabs,x+w,m.rule];
            x+=w;
            (label,font,rect)
        })
    }
    fn active(self) -> Kind {
        match self.kind {
            Kind::Saves | Kind::Weather => Kind::Game,
            Kind::Camera => Kind::Display,
            kind => kind,
        }
    }

    pub(super) fn paint(self,out:&mut Vec<Vertex>,extent:(u32,u32),lines:&[impl AsRef<str>],
        advances:&mut [[u8;MAX_COLUMNS];MAX_ROWS], entrance:f32) {
        out.clear();
        advances.fill([0;MAX_COLUMNS]);
        let m=self.m();
        // The wedge comes in first, then the header and the rows one after
        // another. Pointer hits always use the final places.
        let late=|order:f32|{
            let t=slant::settle((entrance*1.9-0.12*order.min(7.5)).clamp(0.,1.));
            -(1.-t)*self.width*self.s
        };
        let wedge=late(0.);
        let mut c=Canvas{p:Painter{out,extent},panel:self};
        c.p.rect([0.,0.,extent.0 as f32,extent.1 as f32],[0.;3],0.3*slant::settle(entrance*2.));
        c.panel.left=wedge;
        let whole=[-self.top/self.s,(self.window-self.top)/self.s];
        let middle=self.edge((whole[0]+whole[1])*0.5);
        c.slant([0.,whole[0],middle,whole[1]],Ends::Right,PAPER,0.94);
        c.slant([middle,whole[0],middle+7.,whole[1]],Ends::Both,ACCENT,1.);
        c.slant([middle+11.,whole[0],middle+12.5,whole[1]],Ends::Both,INK,0.8);

        // Frame: the same title, tabs and way out on every page. The title
        // has the red print offset of the wordmark.
        c.panel.left=late(1.);
        let heading=if self.cs {"Pozastaveno"} else {"Paused"};
        let font=Font::display(m.heading);
        let offset=m.heading*0.055;
        c.text(heading,font,m.margin+offset,m.baseline+offset,ACCENT);
        c.text(heading,font,m.margin,m.baseline,INK);
        let [l,t,r,b]=self.close();
        c.centred("×",Font::body(if self.compact {22.} else {28.},false),[l,t,r,b],INK);
        c.slant([0.,m.rule-1.,self.right(m.rule),m.rule],Ends::Right,INK,0.16);
        for (i,(label,font,rect)) in self.tabs().into_iter().enumerate() {
            let on=self.active()==TABS[i];
            if on {c.slant([rect[0]+2.,rect[1],rect[2]-2.,rect[3]],Ends::Both,ACCENT,1.);}
            c.centred(label,font,rect,if on {INK} else {DIM});
        }
        let title=lines[0].as_ref();
        if self.sub {
            let name=match self.kind {
                Kind::Saves => if self.cs {"Uložené hry"} else {"Saved games"},
                Kind::Weather => if self.cs {"Počasí"} else {"Weather"},
                Kind::Camera => if self.cs {"Pohled z první osoby"} else {"First-person view"},
                _ => title.rsplit_once(" | ").map_or(title,|(_,page)|page),
            };
            let [l,t,_,b]=self.back();
            let size=m.tab_size*1.05;
            let l=l+m.margin;
            c.text("<",Font::body(size*0.9,true),l,(t+b)*0.5+size*0.34,BRIGHT);
            c.words(name,Font::chip(size),l+size,(t+b)*0.5+size*0.37,INK,self.width*0.55);
        }
        c.panel.left=late(3.);

        if self.kind==Kind::Controls {
            self.chart(&mut c,lines);
            let mode=title.split_once(" - ").map_or("",|(_,mode)|mode);
            let font=Font::body(m.note,false);
            let w=Sentence::read(mode,false).shown().iter().map(|&ch|font.advance(ch)).sum::<f32>();
            let right=self.close()[0]-6.;
            c.prose(mode,false,font,right-w,m.baseline-2.,DIM,w);
        }
        let mut status_drawn=false;
        for (i,line) in lines.iter().enumerate() {
            let text=line.as_ref();
            if text.is_empty() {continue;}
            let rect=self.area(i);
            c.panel.left=match self.region(i) {
                Region::Item(i) if self.kind==Kind::Saves => late(2.+(i/2) as f32),
                Region::Item(i) => late(2.+0.6*i as f32),
                Region::Status => late(1.),
                _ => late(3.),
            };
            match self.region(i) {
                Region::Title | Region::About | Region::Hidden => {}
                Region::Status => {
                    // A normal output says nothing. A problem replaces the save note.
                    let quiet=self.kind==Kind::Audio && i==1
                        && matches!(text,"SOUND OUTPUT READY"|"Zvukový výstup připraven"|"SOUND OFF"|"Zvuk je vypnutý");
                    if quiet || status_drawn {continue;}
                    status_drawn=true;
                    c.right(text,Font::body(m.note,false),rect[2],m.baseline-2.,DIM,rect[2]-rect[0]);
                }
                Region::Item(_) if self.kind==Kind::Saves => self.save_card(&mut c,lines,i),
                Region::Item(_) => self.option(&mut c,rect,text,&mut advances[i]),
                Region::Text(_) => {
                    // "Subject  source" reads as a table, anything else as prose.
                    let [x,t,r,b]=rect;
                    let font=Font::body(m.note.min((b-t)*0.7),false);
                    let base=(t+b)*0.5+font.size()*0.355;
                    match text.split_once("  ") {
                        Some((subject,source)) => {
                            let end=c.prose(subject,true,font,x,base,DIM,(r-x)*0.42);
                            let from=(x+(r-x)*0.3).max(end+12.);
                            c.prose(source.trim(),true,font,from,base,INK,r-from);
                        }
                        None => {c.prose(text,true,font,x,base,TEXT,r-x);}
                    }
                }
                Region::Extra if self.kind==Kind::Camera =>
                    self.footer(&mut c,rect,text,&mut advances[i]),
                Region::Extra if shortcuts(text) => {
                    let [l,t,r,b]=rect;
                    self.footer(&mut c,[l,t,r,(t+b)*0.5],text,&mut advances[i]);
                }
                Region::Extra => {}
                Region::Footer => self.footer(&mut c,rect,text,&mut advances[i]),
            }
        }
        c.panel.left=late(3.);
        if self.items()>0 {self.about(&mut c,lines);}
        if self.kind==Kind::Audio {self.scrollbar(&mut c,lines[2].as_ref());}
    }

    // The line about the focused row. It wraps into the space above the
    // footer, and shrinks a little before it would ever be cut.
    fn about(self,c:&mut Canvas<'_>,lines:&[impl AsRef<str>]) {
        let m=self.m();
        let [x,y,r,b]=self.area(match self.kind {
            Kind::Game|Kind::Audio => 2, Kind::More => 13, Kind::Display | Kind::Saves => 12, Kind::Weather => 10, _ => 1});

        let mut parts=[""; 6];
        let mut n=0;
        let camera_note=self.kind==Kind::Camera && !lines[6].as_ref().is_empty();
        let warning=self.kind==Kind::Saves && !shortcuts(lines[12].as_ref());
        for (i,line) in lines.iter().enumerate() {
            let text=line.as_ref();
            let wanted=if warning {i==12} else {self.region(i)==Region::About}
                && !(camera_note && i==1) && !(self.kind==Kind::Audio && i==2 && range(text).is_some());
            if wanted && !text.is_empty() && n<parts.len() {parts[n]=text;n+=1;}
        }
        if n==0 {return;}
        let mut size=m.note;
        let mut wrapped=Wrap::new(&parts[..n],size,r-x);
        while wrapped.lines as f32*size*1.4>b-y && size>8. {
            size-=0.5;
            wrapped=Wrap::new(&parts[..n],size,r-x);
        }
        let font=Font::body(size,false);
        let mut baseline=y+size;
        let mut pen=x;
        for part in &parts[..n] {
            let shown=Sentence::new(part);
            for word in shown.words() {
                let w=word.iter().map(|&ch|font.advance(ch)).sum::<f32>();
                if pen>x && pen+w>r {pen=x;baseline+=size*1.4;}
                pen=c.chars(word,font,pen,baseline,if warning {INK} else {[0.60,0.545,0.47]})+font.advance(' ');
            }
        }
    }
    fn scrollbar(self,c:&mut Canvas<'_>,text:&str) {
        let Some([first,last,count])=range(text) else {return;};
        if count<=last-first+1 {return;}
        let (top,bottom)=self.list();
        let bottom=(top+self.step()*self.items() as f32-4.).min(bottom);
        // Between the rows and the wedge, and just as slanted.
        let mut bar=|t:f32,b:f32,alpha:f32| {
            let x=self.right((t+b)*0.5)+if self.compact {3.} else {14.};
            c.slant([x,t,x+4.,b],Ends::Both,INK,alpha);
        };
        let h=bottom-top;
        bar(top,bottom,0.12);
        bar(top+h*(first-1) as f32/count as f32,top+h*last as f32/count as f32,0.75);
    }
    fn save_card(self,c:&mut Canvas<'_>,lines:&[impl AsRef<str>],row:usize) {
        let text=lines[row].as_ref();
        let [x,t,r,b]=self.area(row);
        let head=row%2==0;
        let selected=lines[row & !1].as_ref().starts_with("- ");
        let slot=selected || lines[row & !1].as_ref().starts_with("  ");
        if head && slot {self.plate(c,[0.,t,r,b+(b-t)],selected);}
        let x=x+self.m().margin;
        let label=text.strip_prefix("- ").unwrap_or(text).trim_start();
        let size=(if head {if self.compact {16.} else {20.}} else {self.m().note}).min((b-t)*0.8);
        let font=if head {Font::chip(size)} else {Font::body(size,false)};
        c.words(label,font,x,(t+b)*0.5+size*0.36+if head {2.} else {-3.},
            if selected {PAPER} else if head {INK} else {DIM},r-x-self.m().pad);
    }
    fn plate(self,c:&mut Canvas<'_>,[x,y,r,b]:[f32;4],selected:bool) {
        // Only the focused row is filled, with the red print offset of the
        // wordmark. The others need just a line to follow from the name to
        // its value.
        if selected {
            let (out,offset)=if self.compact {(2.,2.)} else {(8.,4.)};
            c.slant([x,y+offset,r+out+offset,b+offset],Ends::Right,ACCENT,1.);
            c.slant([x,y,r+out,b],Ends::Right,INK,1.);
        } else {
            let m=self.m();
            c.rect([x+m.margin,b+1.,r-m.pad,b+2.],INK,0.06);
        }
    }

    fn option(self,c:&mut Canvas<'_>,rect:[f32;4],text:&str,advances:&mut [u8;MAX_COLUMNS]) {
        let m=self.m();
        let [_,y,r,b]=rect;
        let mid=(y+b)*0.5;
        let selected=text.starts_with(" - ");
        let (core,mark)=split_mark(text);
        let content=core.trim_start_matches(" - ").trim();
        let (label,value)=content.split_once("  ").map_or((content,""),|(l,v)|(l.trim_end_matches(':'),v.trim()));
        let label=name(label);
        let value=name(value);
        advances[..text.chars().count().min(MAX_COLUMNS)].fill(1);
        let off=mark==Mark::Disabled;
        let ink=match (selected,off) {(true,false)=>PAPER,(true,true)=>[0.33,0.30,0.26],(false,true)=>FAINT,_=>INK};
        if mark==Mark::Action {
            // The one button on a page that starts work stands apart.
            let button=[0.,y+if self.compact {3.} else {8.},r,b+if self.compact {2.} else {4.}];
            if selected {self.plate(c,button,true);} else {c.slant(button,Ends::Right,ACCENT,0.75);}
            c.words(label,Font::chip(m.tab_size),m.margin,(button[1]+button[3])*0.5+m.tab_size*0.37,
                if selected {PAPER} else {INK},r-m.margin-m.pad);
            return;
        }
        self.plate(c,rect,selected);
        // Commands of the front page use the poster face, options read as text.
        let big=self.kind==Kind::Game;
        let size=if big {m.tab_size} else {m.label}.min((b-y)*0.72);
        let font=if big {Font::chip(size)} else {Font::body(size,false)};
        let base=mid+size*if big {0.37} else {0.355};
        let mut left=m.margin;
        if let Mark::Radio(on)=mark {
            let radius=if self.compact {6.5} else {8.};
            c.disc([left+radius,mid],radius,ink);
            c.disc([left+radius,mid],radius-1.8,if selected {INK} else {[0.055,0.049,0.043]});
            if on {c.disc([left+radius,mid],radius-3.8,BRIGHT);}
            left+=radius*2.+12.;
        }
        let small=Font::body(m.label.min(size)*0.94,false);
        let cl=self.control(rect)[0];
        if mark!=Mark::Adjust {
            let mut end=r-m.pad;
            if mark==Mark::Open {
                let arrow=Font::body(size,true);
                let w=arrow.width(">");
                c.text(">",arrow,end-w,base,if selected {PAPER} else {DIM});
                end-=w+12.;
            }
            let value_ink=if off || selected {ink} else if matches!(mark,Mark::Radio(_)) {BRIGHT} else {[0.62,0.56,0.48]};
            let start=c.right(value,small,end,mid+small.size()*0.355,value_ink,(end-left)*0.62);
            c.words(label,font,left,base,ink,if value.is_empty() {end-left} else {start-left-12.});
            return;
        }
        c.words(label,font,left,base,ink,cl-left-10.);
        if let Some(on)=switch(value) {
            let (h,w)=if self.compact {(16.,30.)} else {(22.,42.)};
            let (track,alpha)=match (on,selected) {(true,_)=>(BRIGHT,1.),(false,true)=>(PAPER,0.45),_=>(INK,0.22)};
            let end=r-m.pad;
            c.pill([end-w,mid-h*0.5,end,mid+h*0.5],track,alpha);
            let knob=if on {end-h*0.5} else {end-w+h*0.5};
            c.disc([knob,mid],h*0.5-2.5,INK);
            let word=match (self.cs,on) {(false,true)=>"On",(false,false)=>"Off",(true,true)=>"Zapnuto",_=>"Vypnuto"};
            c.right(word,small,end-w-12.,mid+small.size()*0.355,ink,end-w-cl);
            return;
        }
        let [before,after]=self.arrows(rect);
        for (area,sign) in [(before,"<"),(after,">")] {
            if selected {c.slant([area[0],area[1]+4.,area[2],area[3]-4.],Ends::Both,ink,0.12);}
            c.centred(sign,Font::body(m.label,true),area,if selected {ink} else {DIM});
        }
        if let Some(part)=self.fraction(value) {
            let [l,_,e,_]=self.track(rect);
            let at=l+(e-l)*part;
            let h=if self.compact {1.5} else {2.};
            let fill=if selected {BRIGHT} else {[0.62,0.56,0.48]};
            c.pill([l,mid-h,e,mid+h],ink,0.25);
            c.pill([l,mid-h,at.max(l+2.*h),mid+h],fill,1.);
            c.disc([at,mid],if self.compact {6.} else {8.},fill);
            if selected {c.disc([at,mid],if self.compact {2.5} else {3.5},INK);}
            // "55 degrees" would squeeze the track; the sign says the same.
            let number=value.split(' ').next().unwrap_or(value);
            let unit=if value.ends_with('%') {" %"} else {"°"};
            let end=after[0]-8.;
            let w=small.width(unit);
            c.text(unit,small,end-w,mid+small.size()*0.355,ink);
            c.right(number,small,end-w,mid+small.size()*0.355,ink,40.);
        } else {
            c.centred_words(value,small,[before[2]+4.,y,after[0]-4.,b],ink);
        }
    }
    /// A slider position for values with a fixed range.
    fn fraction(self,value:&str)->Option<f32> {
        if !matches!(self.kind,Kind::Audio|Kind::Camera) {return None;}
        let n=value.split(' ').next()?.parse::<f32>().ok()?;
        let (low,high)=match (self.kind,value.ends_with('%')) {
            (Kind::Audio,true)=>(0.,200.),
            (Kind::Camera,true)=>(25.,200.),
            (Kind::Camera,false)=>(45.,80.),
            _=>return None,
        };
        Some(((n-low)/(high-low)).clamp(0.,1.))
    }

    /// Every key of the current way of getting about, in two columns.
    fn chart(self,c:&mut Canvas<'_>,lines:&[impl AsRef<str>]) {
        let m=self.m();
        let last=lines.len()-1;
        let cells=||lines[1..last].iter().flat_map(|line|line.as_ref().split("  ")).map(str::trim).filter(|cell|!cell.is_empty());
        let count=cells().count();
        let rows=count.div_ceil(2).max(1);
        let (top,_)=self.list();
        let step=((self.height-m.footer-top)/rows as f32).min(34.);
        let gutter=if self.compact {14.} else {36.};
        let wide=(self.right(self.height-m.footer)-m.margin-gutter)*0.5;
        let size=m.note.min(step*0.6);
        let cap=Font::body(size*0.86,true);
        let width=|word:&str| (cap.width(word)+size*0.9).max(size*1.7);
        for column in 0..2 {
            let x=m.margin+column as f32*(wide+gutter);
            let column=||cells().skip(column*rows).take(rows);
            // Labels line up behind the widest keys of their column.
            let label=column().map(|cell|{
                let (keys,n,_)=keys(cell);
                keys[..n].iter().map(|key|width(key)+4.).sum::<f32>()
            }).fold(0.,f32::max).min(wide*if self.compact {0.36} else {0.5})+8.;
            for (i,cell) in column().enumerate() {
                let mid=top+(i as f32+0.5)*step;
                let (keys,n,text)=keys(cell);
                let mut pen=x;
                for key in &keys[..n] {
                    let w=width(key);
                    let [l,t,r,b]=[pen,mid-size*0.84,pen+w,mid+size*0.84];
                    c.rect([l,t,r,b],INK,0.16);
                    c.rect([l,b-1.5,r,b],INK,0.35);
                    c.centred(key,cap,[l,t,r,b],INK);
                    pen+=w+4.;
                }
                let font=Font::body(size,false);
                // A long label starts right behind its keys rather than shrink.
                let long=font.width(text)*0.8>wide-label;
                let from=if long {pen+4.} else {(x+label).max(pen+4.)};
                c.prose(text,false,font,from,mid+size*0.355,TEXT,x+wide-from);
            }
        }
    }

    /// Shortcuts as keycaps. Every character keeps a width that adds up to
    /// what is drawn, so a click on a cap or its label still finds the key.
    fn footer(self,c:&mut Canvas<'_>,[x,y,r,b]:[f32;4],text:&str,advances:&mut [u8;MAX_COLUMNS]) {
        let shown=Sentence::new(text);
        let mut size=self.m().note;
        let mut widths=[0_f32;MAX_COLUMNS];
        let mut total=0.;
        for _ in 0..12 {
            total=shown.caps(size,&mut widths);
            if total<=r-x {break;}
            size*=((r-x)/total).max(0.93);
        }
        if total>r-x {
            let shrink=(r-x)/total;
            for w in &mut widths {*w*=shrink;}
        }
        let mid=(y+b)*0.5;
        let base=mid+size*0.355;
        let mut pen=0_f32;
        let mut i=0;
        while i<shown.n {
            if shown.key[i] {
                let end=(i..shown.n).find(|&j|!shown.key[j]).unwrap_or(shown.n);
                let w=widths[i..end].iter().sum::<f32>();
                let cap=[x+pen,mid-size*0.82,x+pen+w,mid+size*0.82];
                c.rect(cap,INK,0.16);
                c.rect([cap[0],cap[3]-1.5,cap[2],cap[3]],INK,0.35);
                let word=&shown.chars[i..end];
                if let Some(turn)=arrow(word) {
                    let (mx,k)=((cap[0]+cap[2])*0.5,size*0.3);
                    let turn=|dx:f32,dy:f32|match turn {
                        0=>[mx+dx,mid-dy],1=>[mx+dx,mid+dy],2=>[mx-dy,mid+dx],_=>[mx+dy,mid+dx]};
                    c.triangle([turn(-k,-k*0.7),turn(k,-k*0.7),turn(0.,k*0.8)],INK);
                } else {
                    let font=Font::body(size*0.86,true);
                    let wide=word.iter().map(|&ch|font.advance(ch)).sum::<f32>();
                    c.chars(word,font,(cap[0]+cap[2]-wide)*0.5,mid+size*0.31,INK);
                }
                for w in &widths[i..end] {
                    advances[i]=((pen+w).round()-pen.round()).clamp(0.,255.) as u8;
                    pen+=w;
                    i+=1;
                }
                continue;
            }
            if !shown.separator[i] {
                c.chars(&shown.chars[i..=i],Font::body(size,false),x+pen,base,TEXT);
            }
            let next=pen+widths[i];
            advances[i]=(next.round()-pen.round()).clamp(0.,255.) as u8;
            pen=next;
            i+=1;
        }
    }
}

/// The keys a cell starts with, and what they do: "W / S WALK", "SHIFT R BACK".
fn keys(cell:&str)->([&str;4],usize,&str) {
    let (mut keys,mut n,mut rest,mut joined)=([""; 4],0,cell,true);
    while let Some((word,after))=rest.split_once(' ') {
        if word=="/" && n>0 {joined=true;rest=after;continue;}
        // Only a modifier or a slash carries on to another key.
        if !joined || !word.split('/').all(is_key) {break;}
        for key in word.split('/') {if n<keys.len() {keys[n]=key;n+=1;}}
        joined=matches!(word,"SHIFT"|"ALT"|"CTRL"|"DPAD") || word=="RIGHT" && after.starts_with("DRAG ");
        rest=after;
    }
    (keys,n,rest)
}
/// "9-16 OF 36 SETTINGS", the audio list's own position line.
fn range(text:&str)->Option<[usize;3]> {
    let mut words=text.split(' ');
    let (first,last)=words.next()?.split_once('-')?;
    words.next()?;
    Some([first.parse().ok()?,last.parse().ok()?,words.next()?.parse().ok()?])
}
/// "R REFRESH - E EXPORT" rather than a message.
fn shortcuts(text:&str)->bool {
    text.contains(" - ") && is_key(text.split(' ').next().unwrap_or(""))
}
fn arrow(word:&[char])->Option<u8> {
    ["UP","DOWN","LEFT","RIGHT","NAHORU","DOLŮ","VLEVO","VPRAVO"].iter()
        .position(|name|name.chars().eq(word.iter().copied())).map(|i|(i%4) as u8)
}
// The sound page has carried short capital names since it was a text panel.
// Observers still read those. People see the full names.
fn name(label:&str)->&str {
    match label {
        "ENGINE" => "Engine",
        "TYRES" => "Tyres",
        "TRAFFIC" => "Traffic around you",
        "HORNS" => "Horns and sirens",
        "TRAMS" => "Trams",
        "CITY" => "City and birds",
        "WEATHER" => "Rain and wind",
        "RADIO VOLUME" => "Car radio volume",
        "BANGS" => "Shots, blasts and crashes",
        "SOUND" => "Sound",
        "CAR RADIO" => "Car radio",
        "NOISE CANCELLATION" => "Noise cancelling",
        "NEW CARS" => "Stations in new cars",
        "Stanice v novém autě" => "Stanice v nových autech",
        "EQUAL CHANCE" => "Equal chance",
        "BY AUDIENCE" => "By listeners",
        "Dle posluchačů" => "Podle poslechovosti",
        _ => label,
    }
}

const KEYS: [&str;52] = ["UP","DOWN","LEFT","RIGHT","ENTER","ESC","TAB","HOME","END","SHIFT","SPACE","ALT","CTRL",
    "NAHORU","DOLŮ","VLEVO","VPRAVO","MEZERNÍK","F1","F5","F10","F11","A","B","C","D","E","F","G","I","J","K","L","M","N",
    "P","Q","R","T","U","V","W","X","Y","/","DPAD/LS","CLICK","WHEEL","DRAG","KLIK","TAH","KOLO"];
const MORE_KEYS: [&str;18] = ["S","LS","RS","LT","RT","LB","RB","L3","R3","VIEW","MENU","DPAD","DPAD>","WASD","UP/DOWN",
    "ESC/P","W/S","A/D"];
fn is_key(word:&str)->bool {
    KEYS.contains(&word) || MORE_KEYS.contains(&word)
        || !word.is_empty() && word.len()<4 && word.bytes().all(|b|b.is_ascii_digit() || b==b'-')
            && word.bytes().any(|b|b.is_ascii_digit())
}
/// One line as people read it. Older panels write commands in capitals, which
/// tools and shortcut hits still match. Character positions never change.
struct Sentence {
    chars:[char;MAX_COLUMNS],
    key:[bool;MAX_COLUMNS],
    separator:[bool;MAX_COLUMNS],
    n:usize,
}
impl Sentence {
    fn new(text:&str)->Self { Self::read(text,true) }
    /// `shortcuts` is false for text that never names a key at its start.
    fn read(text:&str,shortcuts:bool)->Self {
        let mut out=Self {chars:[' ';MAX_COLUMNS],key:[false;MAX_COLUMNS],separator:[false;MAX_COLUMNS],n:0};
        let capitals=!text.chars().any(char::is_lowercase);
        let (mut start,mut keys,mut spaces)=(true,true,0);
        for piece in text.split_inclusive(' ') {
            let word=piece.trim_end_matches(' ');
            if word.is_empty() {
                // Columns of the controls list are separated by wide gaps.
                spaces+=1;
                if spaces>=2 {start=true;keys=true;}
                out.push(' ',false,false);
                continue;
            }
            spaces=1;
            let rule=matches!(word,"-"|"|");
            if rule {
                if out.n>0 {out.separator[out.n-1]=true;}
                start=true;keys=true;
            }
            let bare=word.trim_end_matches(':');
            // "E ENTER / EXIT" is one key and a verb.
            let verb=word=="ENTER" && out.n==2 && out.chars[0]=='E';
            let key=shortcuts && keys && !rule && !verb && is_key(bare);
            if !key && !rule {keys=false;}
            let fixed=!capitals || rule || key || word.contains(|c:char|c.is_ascii_digit())
                || matches!(bare,"JSON"|"GPU"|"LB"|"RB"|"LS"|"KC");
            for (i,ch) in word.chars().enumerate() {
                let named=matches!(bare,"SPACE"|"SHIFT"|"ENTER"|"MEZERNÍK");
                let ch=if fixed || i==0 && (start || named) && !rule {ch} else {ch.to_lowercase().next().unwrap_or(ch)};
                out.push(ch,key,rule);
            }
            if !key && !rule {start=word.ends_with(['.','!','?',':']);}
            if piece.len()>word.len() {out.push(' ',false,rule);}
        }
        out
    }
    fn push(&mut self,ch:char,key:bool,separator:bool) {
        if self.n<MAX_COLUMNS {
            self.chars[self.n]=ch;self.key[self.n]=key;self.separator[self.n]=separator;self.n+=1;
        }
    }
    fn shown(&self)->&[char] {&self.chars[..self.n]}
    fn words(&self)->impl Iterator<Item=&[char]> {
        self.shown().split(|c|*c==' ').filter(|w|!w.is_empty())
    }
    fn font(&self,i:usize,size:f32)->Font {Font::body(size,self.key[i])}
    /// Widths of the footer as drawn: caps with padding, wider gaps between
    /// the shortcuts and nothing for the dashes.
    fn caps(&self,size:f32,widths:&mut [f32;MAX_COLUMNS])->f32 {
        let label=Font::body(size,false);
        let cap=Font::body(size*0.86,true);
        widths.fill(0.);
        let mut i=0;
        while i<self.n {
            if !self.key[i] {
                widths[i]=if self.separator[i] {size*0.5} else if i>0 && self.key[i-1] {size*0.42} else {label.advance(self.chars[i])};
                i+=1;
                continue;
            }
            let end=(i..self.n).find(|&j|!self.key[j]).unwrap_or(self.n);
            let word=&self.chars[i..end];
            let w=if arrow(word).is_some() {size*1.64} else {
                (word.iter().map(|&c|cap.advance(c)).sum::<f32>()+size*0.8).max(size*1.64)};
            widths[i..end].fill(w/(end-i) as f32);
            i=end;
        }
        widths[..self.n].iter().sum()
    }
}
struct Wrap {lines:usize}
impl Wrap {
    fn new(parts:&[&str],size:f32,width:f32)->Self {
        let font=Font::body(size,false);
        let (mut lines,mut pen)=(1,0.);
        for part in parts {
            for word in Sentence::new(part).words() {
                let w=word.iter().map(|&c|font.advance(c)).sum::<f32>();
                if pen>0. && pen+w>width {pen=0.;lines+=1;}
                pen+=w+font.advance(' ');
            }
        }
        Self {lines}
    }
}

/// Design units in, snapped physical pixels out.
struct Canvas<'a> {p:Painter<'a>,panel:Panel}
impl Canvas<'_> {
    fn rect(&mut self,rect:[f32;4],rgb:[f32;3],alpha:f32) {
        let [l,t,r,b]=self.panel.physical(rect).map(|v|v as f32);
        self.p.rect([l,t,(r-l).max(1.),(b-t).max(1.)],rgb,alpha);
    }
    /// A plate of the poster. Its ends lean with the wedge.
    fn slant(&mut self,rect:[f32;4],ends:Ends,rgb:[f32;3],alpha:f32) {
        let [l,t,r,b]=rect;
        let p=self.panel;
        // Rows and fills stay on whole pixels. The slanted ends are smoothed.
        let y=|y:f32|p.top+(y*p.s).round();
        slant::plate(&mut self.p,[p.left+l*p.s,y(t),p.left+r*p.s,y(b).max(y(t)+1.)],p.lean,ends,rgb,alpha);
    }
    fn chars(&mut self,text:&[char],font:Font,mut x:f32,baseline:f32,color:[f32;3])->f32 {
        let s=self.panel.s;
        let face=font.scaled(s);
        let y=self.panel.top+(baseline*s).round();
        for &ch in text {
            if !ch.is_whitespace() {face.draw(self.p.out,self.p.extent,ch,[self.panel.left+x*s,y],color);}
            x+=font.advance(ch);
        }
        x
    }
    fn text(&mut self,text:&str,font:Font,mut x:f32,baseline:f32,color:[f32;3])->f32 {
        for ch in text.chars() {x=self.chars(&[ch],font,x,baseline,color);}
        x
    }
    /// Readable text that shrinks rather than leave its space.
    fn words(&mut self,text:&str,font:Font,x:f32,baseline:f32,color:[f32;3],room:f32)->f32 {
        let shown=Sentence::new(text);
        let w=shown.shown().iter().map(|&c|font.advance(c)).sum::<f32>();
        let font=font.scaled((room/w.max(1.)).clamp(0.4,1.));
        self.chars(shown.shown(),font,x,baseline,color)
    }
    /// The same for a finished line, letter for letter or as a plain sentence.
    fn prose(&mut self,text:&str,exact:bool,font:Font,x:f32,baseline:f32,color:[f32;3],room:f32)->f32 {
        if exact {
            let font=font.scaled((room/font.width(text).max(1.)).clamp(0.4,1.));
            return self.text(text,font,x,baseline,color);
        }
        let shown=Sentence::read(text,false);
        let w=shown.shown().iter().map(|&c|font.advance(c)).sum::<f32>();
        self.chars(shown.shown(),font.scaled((room/w.max(1.)).clamp(0.4,1.)),x,baseline,color)
    }
    /// Returns the left edge.
    fn right(&mut self,text:&str,font:Font,x:f32,baseline:f32,color:[f32;3],room:f32)->f32 {
        if text.is_empty() {return x;}
        let shown=Sentence::new(text);
        let w=shown.shown().iter().map(|&c|font.advance(c)).sum::<f32>();
        let k=(room/w.max(1.)).clamp(0.4,1.);
        self.chars(shown.shown(),font.scaled(k),x-w*k,baseline,color);
        x-w*k
    }
    fn centred(&mut self,text:&str,font:Font,[l,t,r,b]:[f32;4],color:[f32;3]) {
        self.text(text,font,(l+r-font.width(text))*0.5,(t+b)*0.5+font.size()*0.36,color);
    }
    fn centred_words(&mut self,text:&str,font:Font,[l,t,r,b]:[f32;4],color:[f32;3]) {
        let shown=Sentence::new(text);
        let w=shown.shown().iter().map(|&c|font.advance(c)).sum::<f32>();
        let k=((r-l)/w.max(1.)).clamp(0.4,1.);
        let font=font.scaled(k);
        self.chars(shown.shown(),font,(l+r-w*k)*0.5,(t+b)*0.5+font.size()*0.36,color);
    }
    fn triangle(&mut self,points:[[f32;2];3],color:[f32;3]) {
        let p=self.panel;
        super::board::triangle(&mut self.p,points.map(|[x,y]|[p.left+x*p.s,p.top+y*p.s]),color);
    }
    /// The shader rounds and smooths this quad.
    fn disc(&mut self,[x,y]:[f32;2],radius:f32,color:[f32;3]) {
        let p=self.panel;
        self.round([p.left+(x-radius)*p.s,p.top+(y-radius)*p.s,p.left+(x+radius)*p.s,p.top+(y+radius)*p.s],
            [0.,0.,1.,1.],color,1.);
    }
    fn round(&mut self,[l,t,r,b]:[f32;4],[u0,v0,u1,v1]:[f32;4],color:[f32;3],alpha:f32) {
        let (w,h)=(self.p.extent.0 as f32,self.p.extent.1 as f32);
        for (u,v) in [(0.,0.),(0.,1.),(1.,0.),(1.,0.),(0.,1.),(1.,1.)] {
            self.p.out.push(Vertex {
                position:[2.*(l+(r-l)*u)/w-1.,1.-2.*(t+(b-t)*v)/h,0.],
                normal:[4.+u0+(u1-u0)*u,alpha,v0+(v1-v0)*v],color,uv:[0.;2],
            });
        }
    }
    fn pill(&mut self,rect:[f32;4],color:[f32;3],alpha:f32) {
        let [l,t,r,b]=self.panel.physical(rect).map(|v|v as f32);
        let radius=((b-t)*0.5).min((r-l)*0.5);
        self.round([l,t,l+radius,b],[0.,0.,0.5,1.],color,alpha);
        self.round([r-radius,t,r,b],[0.5,0.,1.,1.],color,alpha);
        if r-radius>l+radius {self.p.rect([l+radius,t,r-l-2.*radius,b-t],color,alpha);}
    }
}

impl super::HudLayout {
    /// Tabs, the way back and the close button as drawn, for test drivers.
    pub fn menu_header(&self)->Option<(Vec<[f64;4]>,Option<[f64;4]>,[f64;4])> {
        let p=self.pause?;
        Some((p.tabs().into_iter().map(|(_,_,rect)|p.physical(rect)).collect(),
            p.sub.then(||p.physical(p.back())),p.physical(p.close())))
    }
    pub fn settings_tab_at(&self,x:f64,y:f64)->Option<usize>{
        let p=self.pause?;
        p.tabs().into_iter().position(|(_,_,rect)|p.hit(rect,x,y))
    }
    /// The title line of a page below a tab leads back.
    pub fn menu_back_hit(&self,x:f64,y:f64)->bool {
        self.pause.is_some_and(|p|p.sub && p.hit(p.back(),x,y))
    }
    /// -1 or 1 when the point is on one of a row's two arrow buttons.
    pub fn menu_step(&self,row:usize,text:&str,x:f64,y:f64)->Option<i8> {
        let [before,after]=self.menu_arrows(row,text)?;
        let inside=|[l,t,r,b]:[f64;4]|(l..r).contains(&x) && (t..b).contains(&y);
        if inside(before) {Some(-1)} else if inside(after) {Some(1)} else {None}
    }
    /// Left and right arrow buttons. A switch has none: the whole row flips it.
    pub fn menu_arrows(&self,row:usize,text:&str)->Option<[[f64;4];2]> {
        let p=self.pause?;
        let (core,mark)=split_mark(text);
        let value=core.rsplit_once("  ").map_or("",|(_,v)|v.trim());
        (p.button(row) && mark==Mark::Adjust && switch(value).is_none())
            .then(||p.arrows(p.area(row)).map(|r|p.physical(r)))
    }
    /// Caller identifies volume controls from the live mixer. Scrolling can put either a
    /// switch or a volume on the same display row.
    pub fn mixer_track(&self, row: usize, volume: bool) -> Option<[f64;4]> {
        let p = self.pause?;
        (matches!(p.kind,Kind::Audio|Kind::Camera) && p.button(row) && volume)
            .then(|| p.physical(p.track(p.area(row))))
    }
}
#[cfg(test)]
#[path = "hud_pause_tests.rs"]
mod tests;
