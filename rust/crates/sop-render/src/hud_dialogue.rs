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
        let extra=if objective>0 {11.+1.4*goal*objective as f32} else {0.};
        let height=name+8.+1.5*body*speech as f32+12.+extra+8.+22.;
        let scale=ratio.min((bottom-top)/height);
        Self {origin:[left,bottom-height*scale],scale,dialogue:Some((right,bottom,compact))}
    }
}

#[cfg(test)]
#[test]
fn caption_bounds_follow_portrait_at_both_breakpoints() {
    let rows=["Taxi dispečink","","Vyzvedni zákazníka","u Švandova divadla.","","E  Pokračovat"].map(String::from);
    for (width, compact, x) in [(960,false,252.),(390,true,140.)] {
        let mut hud=super::State::new();
        let p=HudPlacement::mission(&rows,[x,20.,width as f32-36.,600.],compact,1.);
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
