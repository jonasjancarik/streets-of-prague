//! The native pause actions and shortcut rows share the settings dialog's
//! surface. Keep semantic rows intact for pointer, keyboard and controller.
use super::{MAX_COLUMNS, MAX_ROWS, Vertex, board::{Painter, INK, PAPER}, typeface::Font};

#[derive(Clone, Copy, Debug)]
pub struct Panel {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    kind: Kind,
    cs: bool,
    radio_note: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind { Game, Display, Controls, Audio, More, Saves }

const TABS: [Kind;5] = [Kind::Game, Kind::Display, Kind::Controls, Kind::Audio, Kind::More];

impl Panel {
    pub(super) fn game(self) -> bool { self.kind == Kind::Game }
    pub(super) fn button(self, row: usize) -> bool {
        match self.kind {
            Kind::Saves => (2..12).contains(&row),
            Kind::Game => (4..=12).contains(&row),
            Kind::Display => (3..=11).contains(&row),
            Kind::Audio => (3..=10).contains(&row),
            Kind::Controls | Kind::More => false,
        }
    }
    pub(super) fn fit(lines: &[impl AsRef<str>], w:u32, h:u32) -> Option<Self> {
        if w < 360 || h < 450 { return None; }
        let title = lines.first()?.as_ref();
        let kind = match (lines.len(), title) {
            (14, s) if s.starts_with("SAVED GAMES") || s.starts_with("Uložené hry") => Kind::Saves,
            (16, "GAME PAUSED" | "Hra pozastavena") => Kind::Game,
            (14 | 19, "SOUND SETTINGS - GAME PAUSED" | "Nastavení zvuku - hra pozastavena") => Kind::Audio,
            (15, s) if s.starts_with("KEYBOARD CONTROLS - ") || s.starts_with("OVLÁDÁNÍ KLÁVESNICÍ - ") => Kind::Controls,
            (15, "PUBLISHED GAME VERSION" | "VERZE ZVEŘEJNĚNÉ HRY") => Kind::More,
            (15, s) if matches!(s.split(" | ").next(), Some("SETTINGS - GAME PAUSED" | "Nastavení - hra pozastavena")) => Kind::Display,
            _ => return None,
        };
        let width=(w-32).min(460) as f32;
        let height=(h-32).min(620) as f32;
        let cs = ["Hra ", "Nastavení", "OVLÁDÁNÍ", "VERZE "].iter().any(|prefix| title.starts_with(prefix));
        Some(Self {left:(w as f32-width)*0.5,top:(h as f32-height)*0.5,width,height,kind,cs,
            radio_note:kind==Kind::Audio && lines.len()==19})
    }
    pub(super) fn bounds(self)->[f32;4] {
        [self.left,self.top,self.left+self.width,self.top+self.height]
    }
    // settings.ts keeps the same heading across tab changes. Keep the
    // native subpage and control mode visible beside it when applicable.
    fn heading(self, title: &str) -> (&'static str, Option<&str>) {
        let context = match self.kind {
            Kind::Display => title.split_once(" | ").map(|(_,page)| page),
            Kind::Controls => title.split_once(" - ").map(|(_,mode)| mode),
            Kind::More => Some(title),
            Kind::Game | Kind::Audio | Kind::Saves => None,
        };
        let heading=match (self.kind,self.cs) {
            (Kind::Game,false)=>"Game paused",
            (Kind::Game,true)=>"Hra pozastavena",
            (_,true)=>"Nastavení",
            (_,false)=>"Settings",
        };
        (heading,context)
    }
    // The title-bar close control dispatches the same action as Resume.
    fn close(self) -> [f32;4] {
        [self.left+self.width-46., self.top+17., 26., 26.]
    }
    pub(super) fn close_hit(self, x:f64, y:f64) -> bool {
        if self.kind==Kind::Saves {return false;}
        let [l,t,w,h]=self.close().map(f64::from);
        (l..l+w).contains(&x) && (t..t+h).contains(&y)
    }
    pub(super) fn row(self, i:usize)->[f64;4] {
        let left=self.left+25.;
        let right=self.left+self.width-20.;
        if self.kind == Kind::Saves {
            let step = (self.height - 166.) / 5.;
            let (top,h) = match i {
                0 => (12., 36.),
                1 => (48., 24.),
                2..=11 => {
                    let half = (step - 6.) / 2.;
                    (82. + ((i-2)/2) as f32 * step + (i%2) as f32 * half, half)
                }
                _ => (self.height - 72. + (i - 12) as f32 * 28., 28.),
            };
            return [left,self.top+top,right,self.top+top+h].map(f64::from);
        }
        if i==0 {return [left,self.top+10.,right,self.top+42.].map(f64::from);}
        if matches!(self.kind,Kind::Controls|Kind::More) {
            let step=(self.height-106.)/14.;
            let y=self.top+94.+(i-1) as f32*step;
            return [left,y,right,y+step].map(f64::from);
        }
        if i==1 || i==2 {
            let split=left+(right-left)*if self.game(){0.34}else{0.65};
            let (x,r)=if i==1 {(left,split-5.)}else{(split,right)};
            return [x,self.top+42.,r,self.top+59.].map(f64::from);
        }
        if !self.game() {
            let count = if self.kind==Kind::Audio {8} else {9};
            let leading=if self.radio_note {(self.height/32.).min(16.)}else{0.};
            let step=((self.height-182.-5.*leading)/count as f32).min(46.);
            let (y,h)=match i {
                i if self.button(i)=>(94.+(i-3) as f32*step,step-4.),
                14.. if self.radio_note=>(self.height-83.-(19.-i as f32)*leading,leading),
                _=>(self.height-78.+(i-3-count) as f32*20.,20.),
            };
            return [self.left+25.,self.top+y,self.left+self.width-20.,self.top+y+h].map(f64::from);
        }
        let step=((self.height-196.)/9.).min(37.);
        let (y,h)=match i {
            3=>(88.,18.),
            4..=12=>(106.+(i-4) as f32*step,step-4.),
            _=>(self.height-78.+(i-13) as f32*20.,20.),
        };
        [self.left+25.,self.top+y,self.left+self.width-20.,self.top+y+h].map(f64::from)
    }
    // Each save owns two semantic rows. Keep both halves clickable and
    // preserve shortcut columns for confirmation, import and export.
    fn paint_saves(self, p: &mut Painter<'_>, lines: &[impl AsRef<str>],
        advances: &mut [[u8;MAX_COLUMNS];MAX_ROWS]) {
        advances.fill([0;MAX_COLUMNS]);
        let edge = [0.57758,0.01764,0.01229];
        for (i,line) in lines.iter().enumerate() {
            let s = line.as_ref();
            if s.is_empty() { continue; }
            let [x,t,r,b] = self.row(i).map(|v|v as f32);
            let slot = self.button(i);
            let selected = slot && lines[i & !1].as_ref().starts_with("- ");
            let mut label = s;
            let mut left = x;
            if slot {
                if i.is_multiple_of(2) && (selected || s.starts_with("  ")) {
                    p.rect([x,t,r-x,2.*(b-t)],INK,if selected {1.} else {0.09});
                    p.rect([x,t,4.,2.*(b-t)],if selected {edge} else {INK},if selected {1.} else {0.3});
                }
                label = s.strip_prefix("- ").unwrap_or(s).trim_start();
                left += 12.;
            }
            if i==12 {p.rect([x,t-4.,r-x,1.],INK,0.25);}
            let face = |size| if i==1 || (slot && i%2==1) {
                Font::body(size,false)
            } else { Font::chip(size) };
            let target: f32 = match i {0=>29.,1|3|5|7|9|11=>14.,12|13=>16.,_=>20.};
            let size = target.min((r-left-if slot {12.} else {0.})/face(1.).width(label).max(1.)).min(0.84*(b-t));
            let ink = if selected {PAPER} else if i==12 {[0.96,0.17,0.12]}
                else if i%2==1 && i<12 {[0.58,0.53,0.47]} else {INK};
            let font = face(size);
            p.text(label,font,left,(t+b)*0.5+size*0.35,ink);
            if i>=12 {
                let mut pen = 0_f32;
                for (j,ch) in s.chars().enumerate() {
                    let next = pen + font.advance(ch);
                    advances[i][j]=(next.round()-pen.round()).max(1.) as u8;
                    pen=next;
                }
            }
        }
    }

    // settings.ts uses five flex buttons. Distribute the space remaining
    // after measuring the translated labels, using the same boxes for hits.
    fn tabs(self) -> [(&'static str,Font,[f32;4]);5] {
        let labels=if self.cs {["Hra","Obraz","Ovládání","Zvuk","Další"]}
            else {["Game","Display","Controls","Sound","More"]};
        let width=self.width-45.;
        let measure=|font:Font| labels.iter().map(|s|font.width(s)).sum::<f32>();
        let font=Font::chip(17_f32.min((width-40.)/measure(Font::chip(1.)).max(1.)));
        let extra=(width-measure(font))/5.;
        let mut x=self.left+25.;
        labels.map(|label|{
            let w=font.width(label)+extra;
            let rect=[x,self.top+59.,w,29.];
            x+=w;
            (label,font,rect)
        })
    }
    pub(super) fn paint(self,out:&mut Vec<Vertex>,extent:(u32,u32),lines:&[impl AsRef<str>],
        advances:&mut [[u8;MAX_COLUMNS];MAX_ROWS]) {
        out.clear();
        let mut p=Painter{out,extent};
        let edge=[0.57758,0.01764,0.01229];
        p.rect([0.,0.,extent.0 as f32,extent.1 as f32],[0.;3],0.35);
        p.rect([self.left+6.,self.top+6.,self.width,self.height],[0.;3],0.4);
        p.rect([self.left,self.top,self.width,self.height],PAPER,0.96);
        p.rect([self.left,self.top,5.,self.height],edge,1.);
        if self.kind == Kind::Saves {
            self.paint_saves(&mut p,lines,advances);
            return;
        }
        let [cx,cy,cw,_]=self.close();
        let close=Font::body(26.,false);
        p.text("×",close,cx+(cw-close.width("×"))*0.5,cy+22.,INK);
        p.rect([self.left+25.,self.top+87.,self.width-45.,1.],INK,0.2);
        for (i,(label,font,[x,y,w,h])) in self.tabs().into_iter().enumerate() {
            let active=self.kind==TABS[i];
            if active { p.rect([x,y+h-3.,w,3.],edge,1.); }
            p.text(label,font,x+(w-font.width(label))*0.5,y+20.,
                if active {INK} else {[0.33,0.29,0.25]});
        }
        for (i,line) in lines.iter().enumerate() {
            let text=line.as_ref();
            advances[i].fill(0);
            if text.is_empty() {continue;}
            let button=self.button(i);
            let selected=button && text.starts_with(" - ");
            let [x,y,r,b]=self.row(i).map(|v|v as f32);
            if i==0 {
                let (heading,context)=self.heading(text);
                let font=Font::display(30.);
                p.text(heading,font,x,self.top+40.,INK);
                if let Some(context)=context {
                    let room=cx-10.-(x+font.width(heading)+12.);
                    let size=15_f32.min(room/Font::chip(1.).width(context).max(1.));
                    let face=Font::chip(size);
                    p.text(context,face,cx-10.-face.width(context),self.top+30.+size*0.35,INK);
                }
                continue;
            }
            if self.kind==Kind::Audio && button && let Some(switch)=SoundSwitch::parse(text) {
                switch.paint(&mut p,[x,y,r,b],selected);
                continue;
            }
            if button {
                p.rect([x,y,r-x,b-y],INK,if selected{1.}else{0.14});
                if !selected {
                    for side in [[x,y,r-x,1.],[x,b-1.,r-x,1.],[x,y+1.,1.,b-y-2.],[r-1.,y+1.,1.,b-y-2.]] {
                        p.rect(side,INK,0.35);
                    }
                }
            }
            if button && !self.game() {
                option_row(&mut p, [x,y,r,b], text, selected, &mut advances[i]);
                continue;
            }
            let display=(i==1 && !matches!(self.kind,Kind::Controls|Kind::More)) || button;
            let face=|size|if button {Font::chip(size)}else if display {Font::display(size)}else{Font::body(size,false)};
            let target=if button {16.} else if display {15.} else if self.radio_note && i>=14 {12.} else {13.};
            let label=if button {text.trim_start_matches(" - ").trim_start()}else{text};
            let indent=if button {12.}else{0.};
            let size=f32::min(target,(r-x-2.*indent)/face(1.).width(label).max(1.));
            let font=face(size);
            let ink=if selected {PAPER}else if i==1 {[0.85,0.047,0.03]}else{INK};
            p.text(label,font,x+indent,(y+b)*0.5+size*0.35,ink);
            let mut pen=0_f32;
            for (j,c) in text.chars().enumerate(){
                let next=pen+if button && j<3 {4.}else{font.advance(c)};
                advances[i][j]=(next.round()-pen.round()).max(1.) as u8;
                pen=next;
            }
        }
    }
}

// Only the three settings.ts onOff rows use these controls. The station
// policy and individual stations have different semantics even when they
// share the same translated value. Use the actual published row after scroll.
struct SoundSwitch<'a> {
    label: &'a str,
    choices: [&'static str;2],
    on: bool,
}
impl<'a> SoundSwitch<'a> {
    fn parse(line:&'a str)->Option<Self> {
        let content=line.strip_suffix(" [<] [>]")?.trim_start_matches(" - ").trim();
        let (name,value)=content.split_once("  ")?;
        let (label,choices)=match name {
            "SOUND"=>("Sound",["On","Off"]),
            "CAR RADIO"=>("Car radio",["On","Off"]),
            "NOISE CANCELLATION"=>("Noise cancelling",["On","Off"]),
            "Zvuk"|"Rádio v autě"|"Potlačení hluku"=>(name,["Zapnutý","Vypnutý"]),
            _=>return None,
        };
        let on=match value.trim() {
            "ON"|"Zapnutý"=>true,
            "OFF"|"Vypnutý"=>false,
            _=>return None,
        };
        Some(Self {label,choices,on})
    }

    fn boxes(&self,[_,y,r,b]:[f32;4])->[[f32;4];2] {
        let widths=self.choices.map(|name|Font::chip(16.).width(name).ceil()+24.);
        let top=y+((b-y-30.)*0.5).max(0.);
        let left=r-widths[1];
        [[left-5.-widths[0],top,left-5.,b-(top-y)],[left,top,r,b-(top-y)]]
    }

    fn paint(&self,p:&mut Painter<'_>,rect:[f32;4],selected:bool) {
        let [x,y,_,b]=rect;
        let boxes=self.boxes(rect);
        let accent=[0.85,0.047,0.03];
        let size=17_f32.min((boxes[0][0]-x-10.)/Font::chip(1.).width(self.label).max(1.));
        p.text(self.label,Font::chip(size),x,(y+b)*0.5+size*0.35,accent);
        for (i,[l,t,r,b]) in boxes.into_iter().enumerate() {
            let active=self.on==(i==0);
            p.rect([l,t,r-l,b-t],INK,if active {1.} else {0.14});
            if !active || selected {
                let (ink,a)=if selected && active {(accent,1.)} else {(INK,0.35)};
                for side in [[l,t,r-l,1.],[l,b-1.,r-l,1.],[l,t+1.,1.,b-t-2.],[r-1.,t+1.,1.,b-t-2.]] {
                    p.rect(side,ink,a);
                }
            }
            let font=Font::chip(16.);
            let label=self.choices[i];
            p.text(label,font,(l+r-font.width(label))*0.5,(t+b)*0.5+5.6,if active {PAPER} else {INK});
        }
    }
}

// The value and both arrow buttons retain their own space on the right.
fn track([x,y,r,b]: [f32;4]) -> [f32;4] {
    let end = r - 124.;
    [end - ((r-x)*0.25).min(108.), y, end, b]
}

impl super::HudLayout {
    /// Ordered On, Off, matching settings.ts in both languages.
    pub fn mixer_choices(&self,row:usize,text:&str)->Option<[[f64;4];2]> {
        let panel=self.pause?;
        if panel.kind!=Kind::Audio || !panel.button(row) {return None;}
        Some(SoundSwitch::parse(text)?.boxes(panel.row(row).map(|v|v as f32))
            .map(|r|r.map(f64::from)))
    }
    pub fn settings_tab_at(&self,x:f64,y:f64)->Option<usize>{
        if self.pause?.kind == Kind::Saves {return None;}
        self.pause?.tabs().into_iter().position(|(_,_,[l,t,w,h])|
            (f64::from(l)..f64::from(l+w)).contains(&x) && (f64::from(t)..f64::from(t+h)).contains(&y))
    }
    /// Caller identifies volume controls from the live mixer. Scrolling can put either a
    /// switch or a volume on the same display row.
    pub fn mixer_track(&self, row: usize, volume: bool) -> Option<[f64;4]> {
        let p = self.pause?;
        (p.kind == Kind::Audio && p.button(row) && volume)
            .then(|| track(p.row(row).map(|a| a as f32)).map(f64::from))
    }
}

// The audio writer appends two semantic shortcut spans. Publish their
// actual button widths so pointer presses and observer rectangles agree.
fn option_row(p:&mut Painter<'_>, [x,y,r,b]:[f32;4], text:&str, selected:bool,
    advances:&mut [u8;MAX_COLUMNS]) {
    let ink=if selected {PAPER}else{INK};
    let core=text.strip_suffix(" [<] [>]");
    let right=if core.is_some(){r-68.}else{r};
    let content=core.unwrap_or(text).trim_start_matches(" - ").trim();
    // The full ambient-occlusion label fills every column in the legacy
    // text row, so it only has one space before the value.
    let (label,value)=if let Some(value)=content.strip_prefix("AO (shade in corners and under cars) "){
        ("Ambient occlusion",value.trim())
    }else{
        content.split_once("  ").map_or((content,""),|(l,v)|(l,v.trim()))
    };
    // The F10 command rows carry legacy English shortcut labels. Render
    // the Source control names in Inter, keeping their semantic spans.
    let label = match label {
        "ENGINE" => "Engine",
        "TYRES" => "Tyres",
        "TRAFFIC" => "Traffic around you",
        "HORNS" => "Horns and sirens",
        "TRAMS" => "Trams",
        "CITY" => "City and birds",
        "WEATHER" => "Rain and wind",
        "RADIO VOLUME" => "Car radio",
        "BANGS" => "Bangs",
        "SOUND" => "Sound",
        "CAR RADIO" => "Car radio",
        "NOISE CANCELLATION" => "Noise cancelling",
        "NEW CARS" => "Stations in new cars",
        "Stanice v novém autě" => "Stanice v nových autech",
        _ => label,
    };
    let value = match value {
        "EQUAL CHANCE" => "Equal chance",
        "BY AUDIENCE" => "By listener numbers",
        "Stejná šance" => "Stejná pravděpodobnost",
        "Dle posluchačů" => "Podle poslechovosti",
        _ => value,
    };
    let mid=(y+b)*0.5;
    if core.is_some() && let Some(n) = value.strip_suffix('%').and_then(|v| v.trim().parse::<u8>().ok()) {
        let [left,_,end,_] = track([x,y,r,b]);
        let size = 13_f32.min((left-x-18.) / Font::body(1.,false).width(label).max(1.));
        p.text(label,Font::body(size,false),x+10.,mid+size*0.35,ink);
        let chip = Font::chip(15.);
        p.text(value,chip,right-8.-chip.width(value),mid+5.,ink);
        let thumb = left+(end-left)*f32::from(n.min(200))/200.;
        // Match the Source range accent, retaining contrast on keyboard focus.
        let accent = [0.83,0.052,0.038];
        p.rect([left,mid-3.5,end-left,7.],if selected { PAPER } else { [0.86;3] },1.);
        p.rect([left,mid-3.5,thumb-left,7.],accent,1.);
        let rim = |i: i32| {
            let (sin,cos) = (std::f32::consts::TAU * i as f32 / 20.).sin_cos();
            [thumb + 7.5*cos, mid + 7.5*sin]
        };
        for i in 0..20 {
            super::board::triangle(p, [[thumb,mid],rim(i),rim(i+1)], accent);
        }
    } else {
        let width=right-x-20.;
        let unit=Font::body(1.,false).width(label)+Font::chip(1.).width(value)*1.2;
        let size=13_f32.min((width-8.)/unit.max(1.));
        p.text(label,Font::body(size,false),x+10.,mid+size*0.35,ink);
        let chip=Font::chip(size*1.2);
        p.text(value,chip,right-10.-chip.width(value),mid+size*0.42,ink);
    }
    if core.is_some() {
        let n=text.chars().count();
        let start=n-7;
        let width=(right-x) as usize;
        for (i,w) in advances[..start].iter_mut().enumerate() {
            *w=(((i+1)*width/start)-(i*width/start)) as u8;
        }
        advances[start..n].copy_from_slice(&[11,10,11,4,11,10,11]);
        for (left,s) in [(right,"<"),(right+36.,">")] {
            p.rect([left,y,32.,b-y],ink,0.16);
            let f=Font::body(17.,true);
            p.text(s,f,left+16.-f.width(s)*0.5,mid+5.,ink);
        }
    } else {
        advances[..text.chars().count()].fill(1);
    }
}

#[test]
fn bilingual_tab_hits_follow_the_measured_labels_and_exclude_menu_rows() {
    let mut state=super::State::new();
    for (count,title,kind) in [
        (16,"GAME PAUSED",Kind::Game),
        (15,"Nastavení - hra pozastavena",Kind::Display),
        (14,"SOUND SETTINGS - GAME PAUSED",Kind::Audio),
        (15,"OVLÁDÁNÍ KLÁVESNICÍ - PĚŠKY",Kind::Controls),
        (15,"PUBLISHED GAME VERSION",Kind::More),
    ] {
        let mut rows=vec![String::new();count];
        rows[0]=title.into();
        rows[1]="State".into();
        rows[2]="Notice".into();
        for (w,h) in [(360,450),(960,640),(1920,1080)] {
            state.update(&rows,w,h).unwrap();
            let layout=state.layout().unwrap();
            let panel=layout.pause.unwrap();
            assert_eq!(panel.kind,kind);
            let (heading,context)=panel.heading(title);
            assert_eq!(heading,match kind {Kind::Game=>"Game paused",Kind::Controls|Kind::Display=>"Nastavení",_=>"Settings"});
            if kind==Kind::Controls {assert_eq!(context,Some("PĚŠKY"));}
            if kind==Kind::Display {assert_eq!(panel.heading("Nastavení - hra pozastavena | Střechy").1,Some("Střechy"));}
            assert!(panel.left+25.+Font::display(30.).width(heading)+22.<panel.close()[0]);
            for (i,(label,font,[x,y,width,height])) in panel.tabs().into_iter().enumerate() {
                assert!(font.width(label)+7. <= width);
                let mid=f64::from(y+height*0.5);
                for pos in [x+0.5,x+width-0.5] {
                    assert_eq!(layout.settings_tab_at(f64::from(pos),mid),Some(i));
                    assert_eq!(layout.cell_at(f64::from(pos),mid),None);
                }
            }
            for i in [1,2] {
                let [x,y,_,b]=layout.row_rect(i).unwrap();
                assert_eq!(layout.cell_at(x+1.,(y+b)/2.).unwrap().0,i);
            }
            assert_eq!(layout.settings_tab_at(f64::NAN,0.),None);
        }
    }
}

#[test]
fn mixer_switches_follow_translated_rows_after_scroll() {
    let mut state=super::State::new();
    for (title,line,on) in [
        ("SOUND SETTINGS - GAME PAUSED"," - SOUND                ON [<] [>]",true),
        ("SOUND SETTINGS - GAME PAUSED","   CAR RADIO            OFF [<] [>]",false),
        ("Nastavení zvuku - hra pozastavena","   Potlačení hluku      Zapnutý [<] [>]",true),
        ("Nastavení zvuku - hra pozastavena"," - Rádio v autě         Vypnutý [<] [>]",false),
    ] {
        let mut rows=vec![String::new();14];
        rows[0]=title.into();
        rows[9]=line.into();
        rows[10]="   Radio station       ON [<] [>]".into();
        let switch=SoundSwitch::parse(line).unwrap();
        assert_eq!(switch.on,on);
        for (w,h) in [(360,450),(960,640),(1920,1080)] {
            state.update(&rows,w,h).unwrap();
            let layout=state.layout().unwrap();
            let [l,t,r,b]=layout.row_rect(9).unwrap();
            let boxes=layout.mixer_choices(9,line).unwrap();
            assert_eq!(boxes[1][0]-boxes[0][2],5.);
            assert!(boxes[0][0]>l+80.);
            for (name,[left,top,right,bottom]) in switch.choices.into_iter().zip(boxes) {
                assert!(left>=l && right<=r && top>=t && bottom<=b);
                assert!(f64::from(Font::chip(16.).width(name))+20.<=right-left);
                assert_eq!(layout.cell_at((left+right)*0.5,(top+bottom)*0.5).unwrap().0,9);
            }
            assert_eq!(layout.mixer_choices(10,&rows[10]),None);
            assert_eq!(layout.mixer_choices(11,line),None);
        }
    }
}

#[test]
fn station_notes_leave_all_eight_controls_and_shortcuts_reachable() {
    let mut state=super::State::new();
    let mut rows=vec![String::new();19];
    rows[0]="Nastavení zvuku - hra pozastavena".into();
    rows[10]=" - Stanice v novém autě  Dle posluchačů [<] [>]".into();
    rows[14]="podle údajů zveřejněných v květnu 2026. Stanice".into();
    rows[18]="stanici ponechají.".into();
    for (w,h) in [(360,450),(960,640),(1920,1080)] {
        state.update(&rows,w,h).unwrap();
        let l=state.layout().unwrap();
        let p=l.pause.unwrap();
        assert!(p.radio_note);
        assert!(p.row(10)[3]<p.row(14)[1] && p.row(18)[3]<p.row(11)[1]);
        let [_,y,r,b]=p.row(10);
        let (row,col)=l.cell_at(r-16.,(y+b)/2.).unwrap();
        assert_eq!(row,10);
        assert!(col>=rows[10].chars().count()-3);
        for i in 14..19 { assert!(!p.button(i)); }
    }
}

#[test]
fn sound_buttons_keep_their_semantic_spans() {
    let mut state=super::State::new();
    let mut rows=vec![String::new();14];
    rows[0]="Nastavení zvuku - hra pozastavena".into();
    rows[3]=" - Okolní doprava       90 % [<] [>]".into();
    let n=rows[3].chars().count();
    for (w,h) in [(960,640),(360,450),(1920,1080)] {
        state.update(&rows,w,h).unwrap();
        let l=state.layout().unwrap();
        let [_,y,r,b]=l.row_rect(3).unwrap();
        assert!(l.mixer_track(3,false).is_none());
        let [start,_,end,_] = l.mixer_track(3,true).unwrap();
        assert!(start<end && end<r-68.);
        assert_eq!(l.cell_at(start,(y+b)/2.).unwrap().0,3);
        for (offset,start) in [(52.,n-7),(16.,n-3)] {
            let (row,col)=l.cell_at(r-offset,(y+b)/2.).unwrap();
            assert_eq!(row,3);
            assert!((start..start+3).contains(&col));
            let [a,_,z,_]=l.span_rect(3,start,start+3).unwrap();
            assert_eq!(z-a,32.);
        }
        assert!(l.settings_close_hit(r-13.,y-64.));
    }
}

#[test]
fn pause_selection_tracks_published_pixels() {
    let mut state=super::State::new();
    let mut rows=vec![String::new();16];
    rows[0]="Hra pozastavena".into();
    rows[5]=" - Uložit hru".into();
    rows[15]="D OBTÍŽNOST | V VIBRACE".into();
    for (w,h) in [(960,640),(360,450),(1920,1080)] {
        state.update(&rows,w,h).unwrap();
        let l=state.layout().unwrap();
        let [x,y,r,b]=l.row_rect(5).unwrap();
        assert_eq!(l.cell_at(r-1.,b-1.).unwrap().0,5);
        assert!(l.cell_at(x,y-1.).is_none());
        let [x,y,r,b]=l.span_rect(15,14,15).unwrap();
        assert_eq!(l.cell_at((x+r)/2.,(y+b)/2.),Some((15,14)));
    }
}

#[test]
fn saved_game_cards_keep_both_rows_and_footer_actions() {
    let mut state = super::State::new();
    let mut rows = vec![String::new();14];
    rows[2] = "- 1 Jáchymova".into();
    rows[3] = "  10 000 Kč".into();
    rows[13] = "UP DOWN - ENTER LOAD - D DELETE - ESC BACK".into();
    for title in ["SAVED GAMES | Winter", "Uložené hry"] {
        rows[0] = title.into();
        for (w,h) in [(360,450),(1280,800)] {
            state.update(&rows,w,h).unwrap();
            let layout = state.layout().unwrap();
            assert_eq!(layout.pause.unwrap().kind,Kind::Saves);
            for row in [2,3] {
                let [l,t,r,b] = layout.row_rect(row).unwrap();
                assert_eq!(layout.cell_at((l+r)*0.5,(t+b)*0.5).unwrap().0,row);
            }
            let [l,t,r,b] = layout.span_rect(13,23,24).unwrap();
            assert_eq!(layout.cell_at((l+r)*0.5,(t+b)*0.5),Some((13,23)));
            assert_eq!(layout.settings_tab_at(180.,75.),None);
        }
    }
}
