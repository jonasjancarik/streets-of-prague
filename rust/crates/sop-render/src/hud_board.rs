//! Source #hud and board.ts at a live stop. Keep the published row indices
//! for jobs, speech and controller input while the board flows visually.
use super::{DepartureBadges, MAX_COLUMNS, Vertex, solid, typeface::Font};
pub(super) const INK: [f32;3] = [0.8388,0.7758,0.6724];
pub(super) const PAPER: [f32;3] = [0.007,0.004,0.00368];

#[derive(Clone,Copy,Debug)]
pub enum Board {
    Start(super::poster_menu::Menu),
    Beta(super::beta::Note),
    Transit(Transit),
    Taxi(super::taxi::Panel),
    Line9(super::line9::Panel),
    Street(super::street::Card),
}
impl Board {
    pub fn rect(self,row:usize)->Option<[f64;4]> {
        match self { Self::Beta(b)=>b.rect(row),Self::Start(m)=>m.rect(row),Self::Line9(s)=>s.rect(row),Self::Taxi(t)=>t.rect(row),Self::Transit(t)=>t.rect(row),Self::Street(s)=>s.rect(row) }
    }
    pub(super) fn occupied_rows(self)->usize {
        match self { Self::Start(_)|Self::Beta(_)=>22,Self::Line9(s)=>(s.bounds()[3]/20.).ceil() as usize,Self::Taxi(t)=>(t.bottom()/20.).ceil() as usize,Self::Transit(t)=>t.occupied_rows,Self::Street(s)=>s.occupied_rows }
    }
}
#[derive(Clone,Copy,Debug)]
pub struct Transit {
    base: usize,
    pub(super) occupied_rows: usize,
    right: f32,
    tram: bool,
    prompt: Option<[f32;4]>,
}
impl Transit {
    pub fn rect(self, row:usize)->Option<[f64;4]> {
        if row==self.base+if self.tram {2}else{1} && let Some(rect)=self.prompt {
            return Some(rect.map(f64::from));
        }
        let y=if row==0 {26.} else if row<self.base {114.} else {
            match row-self.base {
                0=>52.,1 if self.tram=>140.,2 if !self.tram=>140.,1|2=>76.,i @ 3..=8=>165.+(i-3) as f64*28.,_=>return None,
            }
        };
        Some([34.,y,self.right as f64,y+20.])
    }
}
pub(super) struct Painter<'a> {
    pub(super) out:&'a mut Vec<Vertex>,
    pub(super) extent:(u32,u32),
}
pub(super) fn triangle(p: &mut Painter<'_>, points: [[f32; 2]; 3], color: [f32; 3]) {
    for [x, y] in points {
        p.out.push(Vertex {
            position: [
                2. * x / p.extent.0 as f32 - 1.,
                1. - 2. * y / p.extent.1 as f32,
                0.,
            ],
            normal: [0., 1., 0.],
            color,
            uv: [0.; 2],
        });
    }
}

impl Painter<'_> {
    pub(super) fn rect(&mut self, xywh:[f32;4], rgb:[f32;3], alpha:f32) {
        let i=self.out.len();
        solid(self.out,self.extent,xywh,rgb);
        for v in &mut self.out[i..] {v.normal[1]=alpha;}
    }
    pub(super) fn text(&mut self, text:&str, font:Font, mut x:f32, baseline:f32, color:[f32;3])->f32 {
        for c in text.chars(){
            if !c.is_whitespace(){font.draw(self.out,self.extent,c,[x,baseline],color);}
            x+=font.advance(c);
        }
        x
    }
}
fn width(text:&str,font:Font)->f32{text.chars().map(|c|font.advance(c)).sum()}

pub(super) fn paint(
    out:&mut Vec<Vertex>,extent:(u32,u32),lines:&[impl AsRef<str>],
    data:DepartureBadges, action:Option<[u8;2]>, job:&mut [u8;MAX_COLUMNS],
)->Option<Board>{
    let [day,hour,minute]=data.time?;
    let base=lines.len().checked_sub(12)?;
    if !(1..=2).contains(&base)||extent.0<480||extent.1<380{return None;}
    let prefix=lines[0].as_ref();
    let task=if base==2 {lines[1].as_ref()}else{""};
    if !matches!(task,""|"J  look for work"|"J  hledat práci"){return None;}
    let row=|i:usize|lines[base+i].as_ref();
    let tram=row(0).starts_with("TRAM ");
    if (!tram && !row(0).starts_with("BUS   ")) || (9..12).any(|i|!row(i).is_empty()){return None;}
    let money=row(0).split_once("   ")?.1;
    let stop=if tram{row(1)}else{prefix};
    let (place,platform)=stop.split_once(" · ").unwrap_or((stop,""));
    let prompt_row=if tram{2}else{1};
    let text=row(prompt_row);
    let mut prompt=None;
    let mut instruction=text;
    if let Some([below,n])=action {
        if below as usize + prompt_row != 11 || !(text.starts_with("E ")||text.starts_with("X ")){return None;}
        let (command,tail)=text.split_once("   ").unwrap_or((text,""));
        // Transit publishes the whole row so compact layouts retain the
        // wait key. Here the board paints that suffix above the departures.
        if text.chars().count()!=n as usize || command.len()<3 {return None;}
        instruction=tail;
        let label=Font::body(16.,false);
        let w=60.+width(&command[2..],label);
        if w+24.>extent.0 as f32{return None;}
        let x=((extent.0 as f32-w)*0.5).floor();
        let h=extent.1 as f32;
        let y=h-(h*0.11).max(84.).min(h*0.18)-44.;
        if y<16.+155.+28.*6.{return None;}
        prompt=Some((command,x,y,w));
    }
    let cs=match instruction {
        "HOLD SPACE TO WAIT FOR A TRAM"|"HOLD SPACE TO WAIT FOR A BUS"|"HOLD A TO WAIT FOR A TRAM"|"HOLD A TO WAIT FOR A BUS"=>false,
        "PODRŽENÍM MEZERNÍKU POČKÁŠ NA TRAMVAJ"|"PODRŽENÍM MEZERNÍKU POČKÁŠ NA AUTOBUS"|"PODRŽENÍM A POČKÁŠ NA TRAMVAJ"|"PODRŽENÍM A POČKÁŠ NA AUTOBUS"=>true,
        "" if prompt.is_some() && (text.contains(" NASTOUPIT DO LINKY ")||task.ends_with("hledat práci"))=>true,
        "" if prompt.is_some() && (text.contains(" GET ON THE ")||task.ends_with("look for work"))=>false,
        s if s.starts_with("WAITING FOR A ")=>false,
        s if s.starts_with("ČEKÁNÍ NA ")=>true,
        _=>return None,
    };
    let body=Font::body(13.,true);
    let time=Font::body(13.,false);
    let face=Font::display(18.);
    let route_font=Font::display(20.);
    // Source uses tabular figures for the countdown. Centre each
    // proportional numeral in the widest digit cell of this face.
    let digit = ('0'..='9').map(|c|time.advance(c)).fold(0.,f32::max);
    let advance=|c:char|if c.is_ascii_digit(){digit}else{time.advance(c)};
    let eta_width=|eta:&str|eta.chars().flat_map(char::to_lowercase).map(advance).sum::<f32>();
    let title=Font::display(22.);
    let hold=if cs{"Podržením "}else{"Hold "};
    let key=if instruction.starts_with("HOLD A ")||instruction.starts_with("PODRŽENÍM A "){"A"}else if cs{"mezerníku"}else{"Space"};
    let wait=match (cs,tram){(true,true)=>" počkáš na tramvaj",(true,false)=>" počkáš na autobus",(false,true)=>" to wait for a tram",_=>" to wait for a bus"};
    let from=match (cs,tram){(true,true)=>"Tramvaje z ",(true,false)=>"Autobusy z ",(false,true)=>"Trams from ",_=>"Buses from "};
    let at=if platform.is_empty(){""}else if cs{", nástupiště "}else{", platform "};
    let mut right=265_f32.max(34.+width(prefix,title)+94.).max(34.+width(place,body)+156.)
        .max(34.+width(hold,body)+width(key,body)+15.+width(wait,body))
        .max(34.+width(from,body)+width(place,body)+width(at,body)+width(platform,body));
    let mut n=0;
    for i in 0..6 {
        let line=row(i+3);
        if line.is_empty(){continue;}
        let badge=data.row(8-i)?;
        let [a,b]=data.stops[i].map(usize::from);
        if a<2+usize::from(badge.count) || b<=a || badge.start!=2{return None;}
        let destination=line.get(b..)?;
        let eta=line.get(a..b)?.trim();
        line.get(..a)?.get(..2+usize::from(badge.count))?;
        right=right.max(84.+width(destination,body)+34.+eta_width(eta));
        n=i+1;
    }
    if n==0 || right>extent.0 as f32-180.{return None;}
    let mut p=Painter{out,extent};
    p.out.clear();
    job.fill(0);
    let h=155.+28.*n as f32;
    p.rect([20.,20.,right-2.,h],[0.;3],0.3);
    p.rect([16.,16.,right-2.,h],PAPER,0.8);
    p.rect([16.,16.,4.,h],[0.57758,0.01764,0.01229],1.);
    p.text(prefix,title,34.,43.,INK);
    let days=if cs{["Po","Út","St","Čt","Pá","So","Ne"]}else{["Mon","Tue","Wed","Thu","Fri","Sat","Sun"]};
    let label=days[usize::from(day)];
    let x=right-width(label,face)-width(" 00:00",face);
    let dim=[0.54,0.50,0.43];
    let mut x=p.text(label,face,x,43.,dim);
    for c in [' ',char::from(b'0'+hour/10),char::from(b'0'+hour%10),':',char::from(b'0'+minute/10),char::from(b'0'+minute%10)] {
        face.draw(p.out,extent,c,[x,43.],dim);x+=face.advance(c);
    }
    p.text(money,face,34.,68.,dim);
    if instruction.starts_with("WAITING FOR ") || instruction.starts_with("ČEKÁNÍ NA "){
        p.text(instruction,body,34.,90.,INK);
    }else if !instruction.is_empty(){
    let x=p.text(hold,body,34.,90.,INK);
    let kw=width(key,body)+12.;
    p.rect([x,76.,kw,18.],INK,1.);
    p.text(key,body,x+6.,90.,PAPER);
    p.text(wait,body,x+kw+3.,90.,INK);
    }
    p.rect([34.,102.,right-34.,2.],INK,0.15);
    if !task.is_empty() {
        p.rect([34.,116.,19.,17.],INK,0.75);
        p.text("J",body,40.,128.,PAPER);
        p.text(&task[3..],body,60.,128.,dim);
        *job=super::typeface::Row::measure(task,false,false,false).widths;
        job[..3].copy_from_slice(&[18,4,4]);
    }
    let x=p.text(from,body,34.,155.,INK);
    let x=p.text(place,body,x,155.,INK);
    if !platform.is_empty(){
        let x=p.text(at,body,x,155.,INK);
        p.text(platform,body,x,155.,INK);
    }
    for i in 0..n {
        let line=row(i+3);if line.is_empty(){continue;}
        let badge=data.row(8-i)?;
        let [a,b]=data.stops[i].map(usize::from);
        let end=2+usize::from(badge.count);
        let reference=&line[2..end];
        let platform=line[end..a].trim();
        let eta=line[a..b].trim();
        let y=165.+i as f32*28.;
        p.rect([34.,y,42.,24.],badge.board_colour(badge.board_background()),1.);
        p.text(reference,route_font,55.-width(reference,route_font)*0.5,y+19.,badge.board_colour([1.;3]));
        let color=badge.board_colour(INK);
        p.text(&line[b..],body,84.,y+17.,color);
        let x=right-29.-eta_width(eta);
        if !platform.is_empty(){
            for rect in [[x,y+3.,20.,1.],[x,y+21.,20.,1.],[x,y+3.,1.,18.],[x+19.,y+3.,1.,18.]] {p.rect(rect,color,1.);}
            let letter=Font::body(12.,true);
            p.text(platform,letter,x+10.-width(platform,letter)*0.5,y+16.,color);
        }
        let eta_color=badge.board_colour(super::departures::ACCENT);
        let mut x=right-eta_width(eta);
        for c in eta.chars().flat_map(char::to_lowercase){
            time.draw(p.out,extent,c,[x+(advance(c)-time.advance(c))*0.5,y+17.],eta_color);x+=advance(c);
        }
    }
    let prompt=prompt.map(|(command,x,y,w)|{
        p.rect([x+4.,y+4.,w,44.],[0.002;3],1.);
        p.rect([x,y,w,44.],PAPER,1.);
        p.rect([x+8.,y+7.,30.,30.],INK,1.);
        p.text(&command[..1],Font::display(22.),x+18.,y+26.,PAPER);
        p.text(&command[2..],Font::body(16.,false),x+44.,y+26.,INK);
        [x,y,x+w,y+44.]
    });
    // Feedback starts at y = 18 + 20 * rows. Clear the painted shadow,
    // including the 28 px departure rows rather than the logical line count.
    let occupied_rows = (20 + 155 + 28 * n).div_ceil(20);
    Some(Board::Transit(Transit{base,right,tram,prompt,occupied_rows}))
}
