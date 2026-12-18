//! Source .panel and #hud. Keep pointer, reader and radio geometry in
//! the original grid. Only the backing follows the visible text contour.
use super::{typeface::Row, MAX_VERTICES, ORIGIN, Vertex, solid};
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
    right: f32,
    controls: [[f32;4];2],
    pub(super) occupied_rows: usize,
}

impl Card {
    pub(super) fn rect(self, row:usize)->Option<[f64;4]> {
        let y=match row {
            0=>26., 1=>92., 2=>52.,
            3|4=>return Some(self.controls[row-3].map(f64::from)),
            i=>120.+20.*(i-5) as f64,
        };
        Some([34.,y,self.right as f64,y+20.])
    }
}

pub(super) fn card(
    out:&mut Vec<Vertex>,extent:(u32,u32),lines:&[impl AsRef<str>],trailing:u8,
    advances:&mut [[u8;super::MAX_COLUMNS];super::MAX_ROWS],
)->Option<Card>{
    use super::{board::Painter,typeface::Font};
    let (w,h)=(extent.0 as f32,extent.1 as f32);
    if lines.len()!=2+usize::from(trailing) || !(4..=12).contains(&lines.len()) || w<640. || h<420. {return None;}
    let line=|i:usize|lines[i].as_ref();
    let task=match line(1){
        "J  look for work"|"J  hledat práci"=>&line(1)[3..],
        _=>return None,
    };
    let (clock,wallet)=line(2).split_once("   ")?;
    if !clock.contains(':') || wallet.contains(" KM/H") {return None;}
    let action=line(3);
    let (verb,hints)=action.rsplit_once("   P ").or_else(||action.rsplit_once("   H "))?;
    let verb=verb.strip_prefix("E ")?;
    let controls=&action[action.len()-hints.len()-2..];
    let save=lines.get(4).map_or("",AsRef::as_ref);
    // Folding controls removes the Ready row. A notice in its place
    // must not be interpreted as a keyboard shortcut.
    let folded=controls.starts_with("H ");
    if folded && !save.is_empty() && !(save.contains("F5 ") || save.starts_with("SAV") || save.starts_with("ULO")) {return None;}
    let title=Font::display(22.);
    let face=Font::display(18.);
    let body=Font::body(13.,true);
    let button=Font::body(16.,false);
    let mut right=34.+(title.width(line(0))+12.+face.width(clock)).max(face.width(wallet)).max(26.+body.width(task));
    for row in &lines[5.min(lines.len())..] {right=right.max(34.+body.width(row.as_ref()));}
    let extra=lines.len().saturating_sub(5);
    let height=105.+20.*extra as f32;
    let prompt=!matches!(verb,"INTERACT"|"AKCE");
    let pw=60.+button.width(verb);
    if right>w-210. || height+200.>h || pw>w-32. || body.width(controls).max(body.width(save))>w-60. {return None;}
    let mut p=Painter{out,extent};
    p.out.clear();
    advances.fill([0;super::MAX_COLUMNS]);
    let dim=[0.54,0.50,0.43];
    p.rect([20.,20.,right-2.,height],[0.;3],0.3);
    p.rect([16.,16.,right-2.,height],PAPER,0.8);
    p.rect([16.,16.,4.,height],EDGE,1.);
    p.text(line(0),title,34.,43.,INK);
    p.text(clock,face,right-face.width(clock),43.,dim);
    p.text(wallet,face,34.,68.,dim);
    p.rect([34.,80.,right-34.,2.],INK,0.15);
    p.rect([34.,94.,19.,17.],INK,0.75);
    p.text("J",body,40.,106.,PAPER);
    p.text(task,body,60.,106.,dim);
    advances[1][..3].copy_from_slice(&[18,4,4]);
    let measure=|text:&str,dst:&mut [u8]| {
        let mut x=0f32;
        for (c,a) in text.chars().zip(dst) {
            let from=x.round();
            x+=body.advance(c);
            *a=(x.round()-from) as u8;
        }
    };
    measure(task,&mut advances[1][3..]);
    for (i,widths) in advances.iter_mut().enumerate().take(lines.len()).skip(5){
        p.text(line(i),body,34.,134.+20.*(i-5) as f32,INK);
        measure(line(i),widths);
    }
    if prompt {
        let x=((w-pw)*0.5).floor();
        let y=h-(h*0.11).max(84.).min(h*0.18)-44.;
        p.rect([x+4.,y+4.,pw,44.],[0.002;3],1.);
        p.rect([x,y,pw,44.],PAPER,1.);
        p.rect([x+8.,y+7.,30.,30.],INK,1.);
        p.text("E",title,x+18.,y+26.,PAPER);
        p.text(verb,button,x+44.,y+26.,INK);
    }
    let mut bounds=[[0.;4];2];
    let top=h-if save.is_empty(){44.}else{68.};
    for (i,text) in [controls,save].into_iter().enumerate(){
        if text.is_empty(){continue;}
        let y=top+24.*i as f32;
        let x=w-28.-body.width(text).ceil();
        p.rect([x-10.,y-2.,w-6.-x,24.],PAPER,0.8);
        p.text(text,body,x,y+15.,INK);
        let skip=line(3+i).chars().count()-text.chars().count();
        measure(text,&mut advances[3+i][skip..]);
        bounds[i]=[x,y,w-28.,y+20.];
    }
    Some(Card{right,controls:bounds,occupied_rows:6+extra})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::{MAX_ROWS, State, compact_cards};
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
