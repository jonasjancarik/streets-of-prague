//! Mission captions share the portrait's CSS box and the existing glyph atlas.
use super::{HudPlacement, Vertex, board::{INK, Painter}, typeface::Font};

fn sizes(compact: bool) -> (f32, f32, f32) {
    if compact { (28.,14.,13.) } else { (40.,18.,16.) }
}

impl HudPlacement {
    /// Name, spacer, speech, optional spacer and objective, spacer, action.
    pub fn mission(lines: &[String], bounds: [f32;4], compact: bool, ratio: f32) -> Self {
        let [left,top,right,bottom]=bounds;
        let (name,body,goal)=sizes(compact);
        let content=lines.get(2..lines.len().saturating_sub(2)).unwrap_or_default();
        let speech=content.iter().take_while(|line|!line.is_empty()).count();
        let objective=content.len().saturating_sub(speech+1);
        // Adjacent speech and action margins collapse without an objective.
        let extra=if objective>0 {11.+1.4*goal*objective as f32+8.} else {0.};
        let height=name+8.+1.5*body*speech as f32+12.+extra+22.;
        let scale=ratio.min((bottom-top)/height);
        Self {origin:[left,bottom-height*scale],scale,dialogue:Some((right,bottom,compact))}
    }
}


/// Keep the Source street name, clock and balance above a conversation.
/// The transient corner pass shares the existing vertex loan and hit regions.
#[cfg(any(test, not(target_arch="wasm32")))]
pub(super) fn status(out: &mut Vec<Vertex>, extent: (u32,u32),
    (scale, left, cs): (f32,f32,bool),
    (place, clock, money): (&str, &sop_core::clock::Clock, f64), room: usize) {
    use std::io::Write;
    let days = if cs { ["PO","ÚT","ST","ČT","PÁ","SO","NE"] }
        else { ["MON","TUE","WED","THU","FRI","SAT","SUN"] };
    let Some(day) = days.get(clock.day() as usize) else { return; };
    let mut time = [0;16];
    let mut cash = [0;64];
    let mut t = &mut time[..];
    let mut m = &mut cash[..];
    if write!(t,"{day} {:02}:{:02}",clock.hour() as u8,clock.minute() as u8).is_err()
        || write!(m,"{}",sop_core::money::kc(money,cs)).is_err() {return;}
    let (tn,mn) = (16-t.len(),64-m.len());
    let time = std::str::from_utf8(&time[..tn]).expect("formatted time");
    let cash = std::str::from_utf8(&cash[..mn]).expect("formatted money");
    let face = Font::display(18.*scale);
    let title = Font::display(22.*scale);
    let cap = (left-64.)*scale;
    let place = if title.width(place)+12.*scale+face.width(time) <= cap { place } else { "" };
    let content = (title.width(place)+12.*scale+face.width(time)).max(face.width(cash));
    if content>cap || 6*(3+tn+mn+place.chars().count())>room {return;}
    let w = content+32.*scale;
    let mut p = Painter{out,extent};
    p.rect([20.*scale,20.*scale,w,66.*scale],[0.;3],0.3);
    p.rect([16.*scale,16.*scale,w,66.*scale],super::board::PAPER,0.8);
    p.rect([16.*scale,16.*scale,4.*scale,66.*scale],[0.57758,0.01764,0.01229],1.);
    let x = 34.*scale;
    p.text(place,title,x,43.*scale,INK);
    p.text(time,face,x+content-face.width(time),43.*scale,[0.54,0.50,0.43]);
    p.text(cash,face,x,68.*scale,[0.54,0.50,0.43]);
}

#[cfg(test)]
#[test]
fn conversation_status_uses_current_clock_and_fits_the_corner_loan() {
    let mut clock = sop_core::clock::Clock { t:133200., linked_time:false };
    let mut out = Vec::new();
    for cs in [false,true] {
        let mut draw = |clock: &sop_core::clock::Clock, room| {
            out.clear();
            status(&mut out,(960,640),(1.,786.,cs),("Praha",clock,10000.),room);
            assert!(out.len() <= room);
            bytemuck::cast_slice::<_,u8>(&out).to_vec()
        };
        assert!(draw(&clock,12).is_empty());
        let start = draw(&clock,512);
        assert!(!start.is_empty());
        clock.t += 60.;
        assert_ne!(draw(&clock,512),start);
    }
}

#[cfg(test)]
#[test]
fn caption_bounds_follow_portrait_at_both_breakpoints() {
    let rows=["Taxi dispečink","","Vyzvedni zákazníka","u Švandova divadla.","","E  Pokračovat"].map(String::from);
    for (width, compact, x) in [(960,false,252.),(390,true,140.)] {
        let mut hud=super::State::new();
        let p=HudPlacement::mission(&rows,[x,20.,width as f32-36.,600.],compact,1.);
        // Two speech lines and a single 12px gap before the action.
        assert_eq!(p.origin[1], if compact {488.} else {464.});
        assert_eq!(hud.update_at(&rows,width,640,Some(p)),Ok(true));
        assert_eq!(hud.update_at(&rows,width,640,Some(p)),Ok(false));
        assert!(hud.vertices().iter().all(|v|v.position[..2].iter().all(|z|z.abs()<=1.)));
        assert!(hud.status().contains_pixel(x as f64+1.,590.));
        assert!(!hud.status().contains_pixel(8.,590.));
    }
}

pub(super) fn paint(out:&mut Vec<Vertex>,extent:(u32,u32),lines:&[impl AsRef<str>],
    placement:HudPlacement,(right,bottom,compact):(f32,f32,bool)) {
    out.clear();
    let mut p=Painter{out,extent};
    let [x,top]=placement.origin;
    let s=placement.scale;
    let (name,body,goal)=sizes(compact);
    let width=right-x;
    let title=lines[0].as_ref();
    let fit=|w:f32| if w>width {width/w} else {1.};
    let font=Font::poster(name*s,0.03);
    p.text(title,Font::poster(name*s*fit(font.width(title)),0.03),x,top+name*s*0.85,INK);
    let mut y=top+(name+8.)*s;
    let mut objective=false;
    for row in &lines[2..lines.len()-2] {
        let line=row.as_ref();
        if line.is_empty() {
            y+=12.*s;
            p.rect([x,y,width,s],INK,0.3);
            y+=11.*s;
            objective=true;
            continue;
        }
        let size=if objective {goal} else {body}*s;
        if objective && let Some(prefix)=["New objective ","Nový úkol "].into_iter().find(|k|line.starts_with(k)) {
            let text=&line[prefix.len()..];
            let title=if compact {18.}else{22.}*s;
            let f=Font::display(title);
            let scale=fit(f.width("◎ ")+f.width(prefix.trim_end())+10.*s+Font::mono(size).width(text));
            let color=[0.807,0.051,0.042];
            let title=Font::display(title*scale);
            let start=p.text("◎ ",title,x,y+size*1.1,color);
            let end=p.text(prefix.trim_end(),title,start,y+size*1.1,color);
            p.text(text,Font::mono(size*scale),end+10.*s*scale,y+size*1.1,INK);
            y+=size*1.4;
            continue;
        }
        let font=Font::mono(size);
        p.text(line,Font::mono(size*fit(font.width(line))),x,y+size*1.1,INK);
        y+=size*if objective {1.4} else {1.5};
    }
    let footer=lines.last().unwrap().as_ref();
    let (key,label)=footer.split_once("  ").unwrap_or(("",footer));
    let raw=Font::mono(14.*s);
    let k=fit(raw.width(key)+raw.width(label)+if key.is_empty(){0.}else{28.*s});
    let font=Font::mono(14.*s*k);
    let left=right-font.width(label);
    let ink=INK.map(|c|c*0.8);
    p.text(label,font,left,bottom-6.*s,ink);
    if !key.is_empty() {
        let w=font.width(key)+14.*s*k;
        let a=left-14.*s*k-w;
        for b in [bottom-22.*s,bottom-s] {p.rect([a,b,w,s],INK,0.8);}
        for b in [a,a+w-s] {p.rect([b,bottom-21.*s,s,20.*s],INK,0.8);}
        p.text(key,font,a+7.*s*k,bottom-6.*s,ink);
    }
}
