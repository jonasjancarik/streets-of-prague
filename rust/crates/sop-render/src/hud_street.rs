//! Source .panel and #hud. Keep pointer, reader and radio geometry in
//! the original grid. Only the backing follows the visible text contour.
use super::{typeface::Row, MAX_VERTICES, ORIGIN, Vertex, solid};
#[path="hud_pad_guide.rs"]
pub(super) mod guide;
const PAPER: [f32; 3] = [0.007, 0.004, 0.00368];
const EDGE: [f32; 3] = [0.57758, 0.01764, 0.01229];
const INK: [f32; 3] = [0.84, 0.776, 0.672];

pub(super) struct Panel {
    pub status: usize,
    clock_end: usize,
    pub(super) speed: Option<(usize, usize)>,
}

impl Panel {
    pub fn fit(lines: &[impl AsRef<str>], trailing: u8, expected: usize) -> Option<Self> {
        // Two rectangles per row plus one optional speed key. Under
        // pressure leave room for the original text-only path instead.
        if trailing == 0 || expected + 12 * lines.len() > MAX_VERTICES {
            return None;
        }
        let status = lines.len().checked_sub(usize::from(trailing))?;
        let text = lines[status].as_ref();
        // Only read the host's clock, wallet, optional HP and speed row.
        // Never interpret a station, street name or job label as markup.
        let clock_end = text.split_once("   ")?.0.chars().count();
        let speed = text.strip_suffix(" KM/H").and_then(|prefix| {
            let (before, n) = prefix.rsplit_once("   ")?;
            let start = before.chars().count() + 3;
            (!n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
                .then_some((start, start + n.len()))
        });
        Some(Self {
            status,
            clock_end,
            speed,
        })
    }

    pub fn ink(&self, col: usize) -> [f32; 3] {
        if col < self.clock_end {
            [0.67, 0.62, 0.54]
        } else if let Some((start, end)) = self.speed
            && col >= start
        {
            if col < end { PAPER } else { [0.58, 0.54, 0.48] }
        } else {
            INK
        }
    }

    pub fn paint(
        &self,
        out: &mut Vec<Vertex>,
        extent: (u32, u32),
        lines: &[impl AsRef<str>],
        action: Option<(usize, usize)>,
        dock: Option<super::OfferDock>,
    ) {
        for (i, line) in lines.iter().enumerate() {
            let mut cells = line.as_ref().trim_end().chars().count();
            if let Some((row, n)) = action
                && i == row
            {
                cells = cells.saturating_sub(n + 3);
            }
            if cells == 0 {
                continue;
            }
            let text = line.as_ref();
            let fixed = dock.is_some() || text.contains('[');
            let row = Row::measure(text, i == 0 && !fixed, i == self.status, fixed);
            let skip = text.trim_end().chars().count() - cells;
            let position = |col:usize| row.widths[skip..col].iter().map(|&w| f32::from(w)).sum::<f32>();
            // Adjacent alpha rectangles must not overlap. The original
            // glyphs occupy y=12..30, including Czech accents.
            if dock.is_some_and(|d|d.contains(i)){continue;}
            let y = dock.map_or(ORIGIN + 20. * i as f32,|d|d.origin(extent,i)[1] as f32-2.);
            let h = if i + 1 == lines.len() { 26. } else { 20. };
            solid(out, extent, [ORIGIN, y, 4., h], EDGE);
            solid(
                out,
                extent,
                [ORIGIN + 4., y, position(skip + cells) + 10., h],
                PAPER,
            );
            for v in out.iter_mut().rev().take(6) {
                v.normal[1] = 0.8;
            }
            if i == self.status
                && let Some((start, end)) = self.speed
            {
                solid(
                    out,
                    extent,
                    [
                        14. + position(start),
                        y + 3.,
                        position(end) - position(start) + 4.,
                        18.,
                    ],
                    INK,
                );
            }
        }
    }
}

// The ordinary desktop street uses the same mission card as a platform.
// Keep the two keyboard rows anchored separately so save, map and help
// retain their published columns even when the job moves above them.
#[derive(Clone, Copy, Debug)]
pub struct Card {
    pub(super) right: f32,
    pub(super) bottom: f32,
    controls: [[f32;4];2],
    task_offset: f32,
    wallet_offset: f32,
    turn: Option<usize>,
    pub(super) occupied_rows: usize,
}

impl Card {
    pub(super) fn rect(self, row:usize)->Option<[f64;4]> {
        let y=match row {
            0=>26., 1=>92.+f64::from(self.task_offset), 2=>52.+f64::from(self.wallet_offset),
            3|4=>return (self.controls[row-3][2]>0.).then(||self.controls[row-3].map(f64::from)),
            i=>120.+f64::from(self.task_offset)+20.*(i-5) as f64
                +match self.turn {Some(n) if i==n=>11.,Some(n) if i>n=>15.,_=>0.},
        };
        Some([34.,y,self.right as f64,y+20.])
    }
}

// The text-only and accessible layouts retain explicit status. Suppress
// only exact duplicates of gauges painted in the graphical street card.
fn balance(text: &str, feedback: super::Feedback) -> &str {
    let Some(hp) = feedback.hp else { return text };
    let separator = if feedback.czech { "   ZDRAVÍ " } else { "   HP " };
    if let Some((money, value)) = text.rsplit_once(separator)
        && value.strip_suffix('%').and_then(|v| v.parse::<u8>().ok()) == Some(hp)
    {
        return money;
    }
    text
}

fn pursuit_only(text: &str, feedback: super::Feedback) -> bool {
    if feedback.stars == 0 { return false; }
    let Some(label) = text.strip_prefix(if feedback.czech { "HLEDÁN " } else { "WANTED " })
        else { return false };
    let rest = label.trim_start_matches('*');
    label.len() - rest.len() == usize::from(feedback.stars)
        && matches!(rest, "  POLICE" | "  SEARCH" | "  POLICIE TĚ VIDÍ" | "  POLICIE TĚ HLEDÁ")
}

pub(super) fn card(
    out:&mut Vec<Vertex>,extent:(u32,u32),lines:&[impl AsRef<str>],trailing:u8,
    feedback:super::Feedback, advances:&mut [[u8;super::MAX_COLUMNS];super::MAX_ROWS],
    guide:Option<guide::Guide>,
)->Option<Card>{
    use super::{board::Painter,typeface::Font};
    let (w,h)=(extent.0 as f32,extent.1 as f32);
    if lines.len()!=2+usize::from(trailing) || !(4..=14).contains(&lines.len()) || w<640. || h<420. {return None;}
    let line=|i:usize|lines[i].as_ref();
    let (key,prefix,task)=match line(1){
        ""=>("",0,""),
        "J  look for work"|"J  hledat práci"=>("J",3,&line(1)[3..]),
        "DPAD>  look for work"|"DPAD>  hledat práci"=>("D-pad",7,&line(1)[7..]),
        _=>return None,
    };
    let (clock,wallet)=line(2).split_once("   ")?;
    if !clock.contains(':') {return None;}
    let (wallet,speed)=if let Some(row)=wallet.strip_suffix(" KM/H") {
        let (money,value)=row.rsplit_once("   ")?;
        if value.is_empty() || !value.bytes().all(|c|c.is_ascii_digit()) {return None;}
        (money,Some(value))
    }else{(wallet,None)};
    let wallet=balance(wallet,feedback);
    // The host appends pursuit last. Preserve any fine or other notice,
    // and never renumber an interactive row.
    let lines=if lines.len()>5 && pursuit_only(line(lines.len()-1),feedback) {
        &lines[..lines.len()-1]
    }else{lines};
    let dy=if speed.is_some(){48.}else{0.};
    let action=line(3);
    // main.ts shows the same bottom action for the pad. Only the button
    // changes. Keep the original row and column offsets for pointer input.
    let (button_key,rest)=action.split_once(' ')?;
    let split=match button_key {
        "E" if prefix!=7=>rest.rfind("   P ").or_else(||rest.rfind("   H "))?,
        "X" if prefix!=3=>rest.rfind("   MENU ")?,
        _=>return None,
    };
    let verb=&rest[..split];
    let controls=if speed.is_some() || (button_key=="E" && matches!(verb,"INTERACT"|"AKCE")) {action}else{&rest[split+3..]};
    let save=lines.get(4).map_or("",AsRef::as_ref);
    // Folding controls removes the Ready row. A notice in its place
    // must not be interpreted as a keyboard shortcut.
    let folded=action.contains("   H ") && !action.contains("   P ");
    if folded && !save.is_empty() && !(save.contains("F5 ") || save.starts_with("SAV") || save.starts_with("ULO")) {return None;}
    let title=Font::display(22.);
    let face=Font::display(18.);
    let body=Font::body(13.,true);
    let button=Font::body(16.,false);
    let badge=if prefix==7 {body.width(key).ceil()+28.}else{19.};
    let mut right=34.+(title.width(line(0))+12.+face.width(clock)).max(face.width(wallet)).max(badge+7.+body.width(task));
    let dial=Font::display(44.);
    if let Some(value)=speed {
        right=right.max(224.).max(40.+dial.width(value)+face.width("km/h"));
    }
    let turn=(5..lines.len()).find(|&i|line(i).chars().next().is_some_and(|c|super::typeface::TURNS.contains(&c)));
    let nav_height=if turn.is_some(){15.}else{0.};
    let nav_font=|i:usize|match turn {
        Some(n) if n==i=>Font::display(20.),
        Some(n) if n+1==i=>Font::body(13.,false),
        _=>Font::body(12.,false),
    };
    for (i,row) in lines.iter().enumerate().skip(5) {
        let text=row.as_ref();
        if let Some(n)=turn && (n..n+4).contains(&i) {
            let label=if i==n {text.split_once(' ')?.1}else{text};
            right=right.max(68.+nav_font(i).width(label));
            continue;
        }
        right=right.max(34.+body.width(text)+if text.starts_with("[<][>]"){36.}else{0.});
    }
    let extra=lines.len().saturating_sub(5);
    out.clear();
    let gauges=super::feedback::street(out,extent,feedback,right,34.+face.width(wallet),68.+dy)?;
    right=gauges.right;
    let wallet_offset=dy+gauges.before_wallet;
    let task_offset=dy+gauges.before_task-if task.is_empty(){28.}else{0.};
    let height=105.+task_offset+nav_height+20.*extra as f32;
    let prompt=speed.is_none() && !matches!(verb,"INTERACT"|"AKCE");
    let pw=60.+button.width(verb);
    if right>w-210. || height+200.>h || pw>w-32. || body.width(controls).max(body.width(save))>w-60. {return None;}
    let mut p=Painter{out,extent};
    let foreground=p.out.len();
    advances.fill([0;super::MAX_COLUMNS]);
    let dim=[0.54,0.50,0.43];
    p.rect([20.,20.,right-2.,height],[0.;3],0.3);
    p.rect([16.,16.,right-2.,height],PAPER,0.8);
    p.rect([16.,16.,4.,height],EDGE,1.);
    p.out.rotate_left(foreground);
    p.text(line(0),title,34.,43.,INK);
    p.text(clock,face,right-face.width(clock),43.,dim);
    if let Some(value)=speed {
        let x=p.text(value,dial,34.,88.,INK);
        p.text("km/h",face,x+6.,88.,dim);
    }
    p.text(wallet,face,34.,68.+wallet_offset,dim);
    if task.is_empty() && extra>0 && turn!=Some(5) {
        p.rect([34.,111.+task_offset,right-34.,1.],INK,0.18);
    }
    if !task.is_empty() {
    p.rect([34.,80.+task_offset,right-34.,2.],INK,0.15);
    p.rect([34.,94.+task_offset,badge,17.],INK,0.75);
    p.text(key,body,40.,106.+task_offset,PAPER);
    if prefix==7 {
        // gamepad.ts uses a right arrow. The atlas has the up arrow
        // for navigation but no horizontal arrow glyph.
        let x=34.+badge-17.;
        let y=102.+task_offset;
        p.rect([x,y-1.,7.,2.],PAPER,1.);
        super::board::triangle(&mut p,[[x+6.,y-4.],[x+12.,y],[x+6.,y+4.]],PAPER);
    }
    p.text(task,body,41.+badge,106.+task_offset,dim);
    if prefix==3 {
        advances[1][..3].copy_from_slice(&[18,4,4]);
    } else {
        let width=(badge+7.) as usize;
        for (i,col) in advances[1][..prefix].iter_mut().enumerate() {
            *col=(width*(i+1)/prefix-width*i/prefix) as u8;
        }
    }
    }
    let measure=|text:&str,dst:&mut [u8]| {
        let mut x=0f32;
        for (c,a) in text.chars().zip(dst) {
            let from=x.round();
            x+=body.advance(c);
            *a=(x.round()-from) as u8;
        }
    };
    measure(task,&mut advances[1][prefix..]);
    for (i,widths) in advances.iter_mut().enumerate().take(lines.len()).skip(5){
        let mut y=134.+task_offset+20.*(i-5) as f32;
        let text=line(i);
        if let Some(n)=turn && i>=n {
            if i==n {
                let blue=[0.15,0.552,1.];
                let (symbol,label)=text.split_once(' ')?;
                p.rect([34.,y-12.,right-34.,2.],blue,1.);
                p.text(symbol,Font::body(26.,false),34.,y+17.,blue);
                let end=p.text(label,nav_font(i),68.,y+13.,INK);
                widths[0]=26;
                widths[1]=8;
                if text.chars().count()>2 {
                    let font=nav_font(i);
                    for (dst,ch) in widths[2..].iter_mut().zip(label.chars()) {
                        *dst=font.advance(ch).round() as u8;
                    }
                }
                debug_assert!(end<=right+0.01);
                continue;
            }
            y+=nav_height;
            if i<n+4 {
                let font=nav_font(i);
                p.text(text,font,68.,y,if i==n+1 {INK}else{dim});
                for (col,ch) in text.chars().enumerate() {
                    widths[col]=font.advance(ch).round() as u8+if col==0{34}else{0};
                }
                continue;
            }
        }
        measure(text,widths);
        if speed.is_some() && (text.starts_with("[<][>][RADIO] [") || text.starts_with("[<][>][RÁDIO] [")) {
            // The four controls retain the host's bracket spans. Replace
            // each bracket with padding whose pixels belong to that key.
            let mut x=34.;
            let mut col=0;
            let mut rest=text;
            while let Some((label,tail))=rest.strip_prefix('[').and_then(|r|r.split_once(']')) {
                let end=col+label.chars().count()+1;
                widths[col]=7;
                widths[end]=10;
                measure(label,&mut widths[col+1..end]);
                let width=widths[col..=end].iter().map(|&v|f32::from(v)).sum::<f32>();
                p.rect([x,y-14.,width-3.,19.],INK,0.15);
                p.text(label,body,x+7.,y,INK);
                x+=width;
                col=end+1;
                rest=tail;
                if col==13 && rest.starts_with(' ') {
                    x+=f32::from(widths[col]);col+=1;rest=&rest[1..];
                }
            }
            p.text(rest,body,x,y,dim);
        } else {
            p.text(text,body,34.,y,INK);
        }
    }
    if prompt {
        let x=((w-pw)*0.5).floor();
        let y=h-(h*0.11).max(84.).min(h*0.18)-44.;
        p.rect([x+4.,y+4.,pw,44.],[0.002;3],1.);
        p.rect([x,y,pw,44.],PAPER,1.);
        p.rect([x+8.,y+7.,30.,30.],INK,1.);
        p.text(button_key,title,x+18.,y+26.,PAPER);
        p.text(verb,button,x+44.,y+26.,INK);
    }
    let mut bounds=[[0.;4];2];
    let status=!matches!(save,""|"MENU SAVE"|"MENU SAVE MENU>L3 MAP"|"MENU ULOŽIT"|"MENU ULOŽIT MENU>L3 MAPA");
    let guided=button_key=="X" && matches!(prefix,0|7) && guide.is_some_and(|g|
        g.paint(&mut p,right,if prompt {pw}else{0.},if status {body.width(save)}else{0.}));
    let top=h-if save.is_empty(){44.}else{68.};
    // Keep a single lower-right edge when status strings change. The text
    // and hit boxes retain the original column offsets for every shortcut.
    let keyboard=button_key=="E";
    let left=w-28.-body.width(controls).max(body.width(save)).ceil();
    if keyboard {
        let height=if save.is_empty(){30.}else{54.};
        p.rect([left-12.,top-5.,w-left-4.,height],PAPER,0.86);
        if !save.is_empty(){p.rect([left,top+21.,w-left-28.,1.],INK,0.18);}
    }
    for (i,text) in [controls,save].into_iter().enumerate(){
        if text.is_empty() || (guided && (i==0 || !status)){continue;}
        let y=top+24.*i as f32;
        let x=if keyboard{left}else{w-28.-body.width(text).ceil()};
        if !keyboard {p.rect([x-10.,y-2.,w-6.-x,24.],PAPER,0.8);}
        p.text(text,body,x,y+15.,if keyboard && i==1 && !status{dim}else{INK});
        let skip=line(3+i).chars().count()-text.chars().count();
        measure(text,&mut advances[3+i][skip..]);
        bounds[i]=[x,y,x+body.width(text).ceil(),y+20.];
    }
    Some(Card{right,bottom:16.+height,controls:bounds,task_offset,wallet_offset,turn,occupied_rows:6+extra+((task_offset+nav_height) as usize).div_ceil(20)})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::{MAX_ROWS, State, compact_cards};
    #[test]
    fn navigation_turn_uses_the_symbol_and_keeps_its_live_click_row() {
        let mut s=State::new();
        s.stage_street(7,0);
        let rows=["J  look for work","TUE 13:02   10,000 Kč   36 KM/H",
            "E EXIT CAR   P PAUSE   F1 HELP   H HIDE","F5 SAVE   N MAP",
            "↱ Turn right  90 m","U Modré školy","Opatovská · Háje","910 m to go"];
        s.update_gameplay("HVĚZDOSLAVOVA",&rows,960,640,true).unwrap();
        let layout=s.layout().unwrap();
        let [l,t,r,b]=layout.span_rect(5,0,1).unwrap();
        assert_eq!(r-l,26.);
        assert_eq!(layout.cell_at((l+r)*0.5,(t+b)*0.5),Some((5,0)));
        assert!(s.vertices.iter().any(|v|v.normal[0]<0. && v.color==[0.15,0.552,1.]));
    }

    #[test]
    fn accessible_status_is_only_folded_when_the_same_gauge_is_present() {
        let f = crate::hud::Feedback { hp: Some(82), stars: 2, ..Default::default() };
        assert_eq!(balance("900 Kč   HP 82%", f), "900 Kč");
        assert_eq!(balance("900 Kč   HP 72%", f), "900 Kč   HP 72%");
        assert!(pursuit_only("WANTED **  SEARCH", f));
        assert!(!pursuit_only("WANTED **  POLICE  Fine owed 100 Kč", f));
        let cs = crate::hud::Feedback { czech: true, ..f };
        assert_eq!(balance("900 Kč   ZDRAVÍ 82%", cs), "900 Kč");
        assert!(pursuit_only("HLEDÁN **  POLICIE TĚ VIDÍ", cs));
        assert!(!pursuit_only("HLEDÁN *  POLICIE TĚ VIDÍ", cs));
    }

    #[test]
    fn feedback_keeps_job_and_station_hit_regions_aligned() {
        let mut s=State::new();
        s.stage_street(4,0);
        s.feedback(crate::hud::Feedback {
            stars: 2, hp: Some(26), tank: Some(90), tally: [2,1,1],
            paid: 46., ticket: Some((89,false)), czech: true, ..Default::default()
        });
        let rows=["J  hledat práci","ÚT 13:16   9 954 Kč   47 KM/H",
            "E VYSTOUPIT   SHIFT ASISTENT   P PAUZA   F1 NÁPOVĚDA   H SKRÝT",
            "F5 ULOŽIT   N MAPA","[<][>][RÁDIO] [ČRo Vltava]   SHIFT R PŘEDCHOZÍ"];
        s.update_gameplay("ÚJEZD - PRAIRIE",&rows,960,640,true).unwrap();
        let layout=s.layout().unwrap();
        let shift=26.+13.+14.+21.;
        assert_eq!(layout.cell_at(40.,150.+shift),Some((1,0)));
        let [l,t,r,b]=layout.span_rect(5,15,16).unwrap();
        assert_eq!(t,168.+shift);
        assert_eq!(layout.cell_at((l+r)*0.5,(t+b)*0.5),Some((5,15)));
        assert_eq!(s.vertices.iter().filter(|v|v.normal[1]==0.22).count(),90);
    }

    #[test]
    fn driving_speed_and_radio_share_the_published_controls() {
        let mut s=State::new();
        s.stage_street(4,0);
        let rows=["J  hledat práci","ÚT 13:16   10 000 Kč   47 KM/H",
            "E VYSTOUPIT   SHIFT ASISTENT   P PAUZA   F1 NÁPOVĚDA   H SKRÝT",
            "F5 ULOŽIT   N MAPA","[<][>][RÁDIO] [ČRo Vltava]   SHIFT R PŘEDCHOZÍ"];
        s.update_gameplay("ÚJEZD - PRAIRIE",&rows,960,640,true).unwrap();
        let layout=s.layout().unwrap();
        assert_eq!(layout.cell_at(40.,150.),Some((1,0)));
        for col in [1,4,8,15] {
            let [l,t,r,b]=layout.span_rect(5,col,col+1).unwrap();
            assert!(t>=168. && b<200.);
            assert_eq!(layout.cell_at((l+r)*0.5,(t+b)*0.5),Some((5,col)));
        }
    }

    #[test]
    fn idle_work_and_keyboard_hints_follow_the_painted_card() {
        for (job,controls,save) in [
            ("J  look for work","E INTERACT   P PAUSE   F1 HELP   H HIDE","F5 SAVE   N MAP"),
            ("J  hledat práci","E AKCE   P PAUZA   F1 NÁPOVĚDA   H SKRÝT","F5 ULOŽIT   N MAPA"),
        ] {
            let mut s=State::new();
            s.stage_street(3,0);
            s.update_gameplay("ÚJEZD",&[job,"ÚT 13:16   10 000 Kč",controls,save],960,640,true).unwrap();
            let layout=s.layout().unwrap();
            assert_eq!(layout.cell_at(40.,102.),Some((1,0)));
            for (row,line,key) in [(3,controls,"P "),(3,controls,"H "),(4,save,"F5 "),(4,save,"N ")] {
                let col=line.split_once(key).unwrap().0.chars().count();
                let [l,t,r,b]=layout.span_rect(row,col,col+1).unwrap();
                assert!(t>540. && r<=960. && b<=640.);
                assert_eq!(layout.cell_at((l+r)*0.5,(t+b)*0.5),Some((row,col)));
            }
        }
    }

    // The host reserves the empty task slot above the real street suffix.
    #[test]
    fn pad_without_job_hides_only_replaced_shortcuts() {
        for (cs,clock,action,ready,saved,failed) in [
            (false,"SAT 07:56   10,000 Kč","X GET IN   MENU PAUSE   THEN X HELP",
                "MENU SAVE MENU>L3 MAP","SAVED   MENU SAVE AGAIN MENU>L3 MAP","SAVE FAILED   MENU RETRY MENU>L3 MAP"),
            (true,"ÚT 13:16   10 000 Kč   47 KM/H","X VYSTOUPIT   MENU PAUZA   PAK X NÁPOVĚDA",
                "MENU ULOŽIT MENU>L3 MAPA","ULOŽENO   MENU ZNOVU ULOŽIT MENU>L3 MAPA","ULOŽENÍ SELHALO   MENU ZKUSIT ZNOVU MENU>L3 MAPA"),
        ] {
            let mut s=State::new();
            let driving=clock.ends_with("KM/H");
            for save in [saved,failed,ready] {
                s.stage_street(3,0);
                s.stage_pad_guide(driving,true,false,cs);
                s.update_gameplay("ÚJEZD",&["",clock,action,save],1280,900,false).unwrap();
                let l=s.layout().unwrap();
                assert!(l.row_rect(1).is_none() && l.row_rect(3).is_none());
                assert!(l.row_rect(2).is_some());
                // The speed dial moves the passive wallet down by 48 px.
                // Probe both the fixed point and the absent job's own centre.
                assert_eq!(l.cell_at(52.,102.),driving.then_some((2,1)));
                assert_eq!(l.cell_at(52.,if driving {150.} else {102.}),None);
                assert_eq!(l.cell_at(1240.,842.),None);
                if save==ready {
                    assert!(l.row_rect(4).is_none());
                    assert_eq!(l.cell_at(1240.,866.),None);
                } else {
                    let col=save.split_once("MENU>L3").unwrap().0.chars().count();
                    let [a,t,b,u]=l.span_rect(4,col,col+1).unwrap();
                    assert_eq!(t,856.);
                    assert_eq!(l.cell_at((a+b)*0.5,(t+u)*0.5),Some((4,col)));
                }
            }
            // Compact hints return in both locales, but the job stays absent.
            s.stage_street(3,0);
            s.stage_pad_guide(driving,true,false,cs);
            s.update_gameplay("ÚJEZD",&["",clock,action,ready],640,900,false).unwrap();
            let l=s.layout().unwrap();
            assert!(l.row_rect(1).is_none());
            assert_eq!(l.cell_at(52.,if driving {150.} else {102.}),None);
            assert!(l.row_rect(3).is_some() && l.row_rect(4).is_some());
        }
    }

    #[test]
    fn empty_task_pad_falls_back_when_prompt_or_viewport_needs_space() {
        let mut s=State::new();
        let interact="X AKCE   MENU PAUZA   PAK X NÁPOVĚDA";
        let board="X NASTOUPIT   MENU PAUZA   PAK X NÁPOVĚDA";
        for (w,h,action,compact) in [
            (700,900,interact,false),(700,900,board,true),(1280,900,board,false),
            (640,900,interact,true),(1280,420,interact,true),
        ] {
            s.stage_street(3,0);
            s.stage_pad_guide(false,false,false,true);
            s.update_gameplay("ÚJEZD",&["","ÚT 13:16   10 000 Kč",action,"MENU ULOŽIT MENU>L3 MAPA"],w,h,false).unwrap();
            let l=s.layout().unwrap();
            assert!(l.row_rect(1).is_none());
            assert_eq!(l.row_rect(3).is_some(),compact);
            assert_eq!(l.row_rect(4).is_some(),compact);
            if compact {
                let col=action.split_once("MENU").unwrap().0.chars().count();
                let [a,t,b,u]=l.span_rect(3,col,col+1).unwrap();
                assert_eq!(t,f64::from(h)-68.);
                assert_eq!(l.cell_at((a+b)*0.5,(t+u)*0.5),Some((3,col)));
            }
        }
    }

    #[test]
    fn pad_guide_tracks_view_and_device_and_preserves_save_feedback(){
        let mut s=State::new();
        let mut rows=["DPAD>  look for work","SAT 07:56   10,000 Kč","X GET IN   MENU PAUSE   THEN X HELP","MENU SAVE MENU>L3 MAP"];
        for (look,armed,cs) in [(true,false,false),(false,false,false),(true,true,true)]{
            s.stage_street(3,0);
            s.stage_pad_guide(false,look,armed,cs);
            assert!(s.update_gameplay("ÚJEZD",&rows,960,640,true).unwrap());
            let l=s.layout().unwrap();
            assert!(l.row_rect(3).is_none() && l.row_rect(4).is_none());
            assert_eq!(l.cell_at(52.,102.).unwrap().0,1);
        }
        rows[3]="SAVE FAILED   MENU RETRY MENU>L3 MAP";
        s.stage_street(3,0);
        s.stage_pad_guide(false,true,false,false);
        s.update_gameplay("ÚJEZD",&rows,960,640,true).unwrap();
        assert!(s.layout().unwrap().row_rect(4).is_some());
        s.stage_street(3,0);
        assert!(s.update_gameplay("ÚJEZD",&rows,960,640,true).unwrap());
        assert!(s.layout().unwrap().row_rect(3).is_some());
    }

    #[test]
    fn pad_job_and_menu_keep_published_columns_across_device_changes() {
        let mut s=State::new();
        for (job,controls,save) in [
            ("DPAD>  look for work","X GET IN   MENU PAUSE   THEN X HELP","MENU SAVE MENU>L3 MAP"),
            ("J  hledat práci","E NASTOUPIT   P PAUZA   F1 NÁPOVĚDA   H SKRÝT","F5 ULOŽIT   N MAPA"),
            ("DPAD>  hledat práci","X NASTOUPIT   MENU PAUZA   PAK X NÁPOVĚDA","MENU ULOŽIT MENU>L3 MAPA"),
        ] {
            for (w,h) in [(640,420),(960,640),(1440,900)] {
                s.stage_street(3,0);
                s.update_gameplay("ÚJEZD",&[job,"ÚT 13:16   10 000 Kč",controls,save],w,h,true).unwrap();
                let layout=s.layout().unwrap();
                let pad=controls.starts_with("X ");
                for (row,line,key) in [(1,job,"  "),(3,controls,if pad{"MENU"}else{"P PAUZA"}),
                    (4,save,if pad{"MENU>L3"}else{"N MAPA"})] {
                    let col=line.split_once(key).unwrap().0.chars().count();
                    let [l,t,r,b]=layout.span_rect(row,col,col+1).unwrap();
                    assert!(r<=f64::from(w)&&b<=f64::from(h));
                    if row==1 { assert_eq!(t,92.); } else { assert!(t>=f64::from(h)-68.); }
                    assert_eq!(layout.cell_at((l+r)*0.5,(t+b)*0.5),Some((row,col)));
                }
            }
        }
    }

    #[test]
    fn street_suffix_survives_heading_fallback_action_and_job() {
        for (clock, label, speed) in [
            ("MON 22:00", "PRAHA", "10,000 Kč   104 KM/H"),
            ("ÚT 08:02", "ÚJEZD", "10 000 Kč   ZDRAVÍ 70%   0 KM/H"),
        ] {
            let street = [
                format!("{clock}   {speed}"),
                "E METRO   F1 HELP".into(),
                "N MAP".into(),
                "R RADIO".into(),
            ];
            let card = ["JOB", "", "12 s"];
            let mut rows = [""; MAX_ROWS];
            let n = compact_cards(&mut rows, &card, &street).unwrap();
            let rows = &rows[..n];
            let mut s = State::new();
            for height in [640, 136] {
                s.update_gameplay(label, rows, 960, height, true).unwrap();
                let last = s.layout().unwrap().rows as usize - 1;
                let radio = s.layout().unwrap().row_rect(last);
                let bytes = s.retained_bytes();
                let draw = |s: &mut State| {
                    s.stage_street(street.len(),0);
                    s.stage_action(street.len(), Some(7));
                    s.update_gameplay(label, rows, 960, height, true).unwrap()
                };
                assert!(draw(&mut s));
                assert!(!draw(&mut s));
                assert_eq!(s.retained_bytes(), bytes);
                assert_eq!(s.layout().unwrap().row_rect(last), radio);
                assert!(s.lines().unwrap().ends_with(&street));
                let painted = s.vertices();
                assert_eq!(
                    painted.iter().filter(|v| v.color == EDGE).count(),
                    (last + 1) * 6
                );
                assert_eq!(
                    painted.iter().filter(|v| v.normal[1] == 0.8).count(),
                    (last + 1) * 6
                );
                let panel = Panel::fit(rows, 4, 0).unwrap();
                assert_eq!(panel.status, 2);
                let (start, end) = panel.speed.unwrap();
                assert_eq!(panel.ink(start), PAPER);
                assert_ne!(panel.ink(end), PAPER);
                assert!(
                    painted
                        .iter()
                        .any(|v| v.color == PAPER && v.normal[1] == 1.)
                );
                assert!(s.update_gameplay(label, rows, 960, height, true).unwrap());
                assert!(!s.vertices().iter().any(|v| v.color == EDGE));
            }
        }
    }
    #[test]
    fn no_backing_for_empty_or_relocated_rows_and_bounded_fallback() {
        let rows = ["PO 07:04   300 Kč", "", "E METRO", "N MAP"];
        assert!(Panel::fit(&rows, 4, MAX_VERTICES - 47).is_none());
        assert!(Panel::fit(&rows, 5, 0).is_none());
        let mut s = State::new();
        s.stage_street(4,0);
        s.stage_row_action(1, rows[2]);
        s.update_gameplay("", &rows, 480, 320, false).unwrap();
        let right: Vec<_> = s
            .vertices()
            .chunks_exact(6)
            .filter(|q| q[0].normal[1] == 0.8)
            .map(|q| ((q[2].position[0] + 1.) * 240.).round() as usize)
            .collect();
        let layout = s.layout().unwrap();
        let edge = |i: usize| 24 + layout.advances[i].iter().map(|&w| usize::from(w)).sum::<usize>();
        assert_eq!(right, [edge(0), edge(3)]);
        assert!(s.vertices().iter().any(|v| v.position[1] < -0.3));
    }
}
