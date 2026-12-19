//! Source #offer occupies its own bottom strip on desktop. Logical row
//! identities remain unchanged for the mission host and accessibility.
use super::{MAX_VERTICES, Vertex, solid};

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct OfferDock {
    first: u8,
    count: u8,
    columns: u8,
    decline: [u8; 2],
    styled: bool,
}

impl OfferDock {
    pub(super) fn fit(
        lines: &[impl AsRef<str>],
        trailing: u8,
        count: u8,
        width: u32,
        height: u32,
        vertices: usize,
    ) -> Option<Self> {
        // Room for all street backgrounds, card, key plates and drain.
        if count < 2 || trailing == 0 || vertices + 12 * lines.len() + 48 > MAX_VERTICES {
            return None;
        }
        let end = super::street::Panel::fit(lines, trailing, vertices)?.status;
        let first = end.checked_sub(count as usize)?;
        let card = &lines[first..end];
        let columns = card
            .iter()
            .map(|line| line.as_ref().chars().count())
            .max()?;
        if columns == 0
            || width < 12 * columns as u32 + 64
            || height < 20 * lines.len() as u32 + 100
        {
            return None;
        }
        let (yes, tail) = card.last()?.as_ref().split_once(" - ")?;
        let (next, _) = tail.split_once(" - ")?;
        let start = yes.chars().count() + 3;
        Some(Self {
            styled: false,
            decline: [start as u8, next.chars().count() as u8],
            first: first as u8,
            count,
            columns: columns as u8,
        })
    }
    pub(super) fn styled(mut self) -> Self {
        self.styled=true;
        self
    }

    pub(super) fn row_bounds(self, extent:(u32,u32), row:usize)->Option<[f64;4]> {
        if !self.styled || !self.contains(row) {return None;}
        let i=row-usize::from(self.first);
        let x=f64::from(self.left(extent.0));
        let y=f64::from(self.top(extent.1));
        let meter=f64::from(self.meter(extent)[2]);
        let (top,h)=match self.count()-i {
            1=>(meter-50.,38.),
            2=>(meter-84.,24.),
            _ if i==0=>(y,16.),
            _=>(y+23.+20.*(i-1) as f64,20.),
        };
        Some([x,top,x+428.,top+h])
    }

    pub(super) fn combined(self,out:&mut Vec<Vertex>,extent:(u32,u32),lines:&[impl AsRef<str>],
        feedback:super::Feedback,advances:&mut [[u8;super::MAX_COLUMNS];super::MAX_ROWS])->Option<super::street::Card>{
        use super::{board::{Painter,INK,PAPER},typeface::Font};
        if self.first!=1 || self.count<4 || extent.0<720 || extent.1<540 {return None;}
        let end=1+self.count();
        let trailing=lines.get(end..)?;
        let mut street=["";super::MAX_ROWS];
        street[0]=lines[0].as_ref();
        for (dst,src) in street[2..].iter_mut().zip(trailing){*dst=src.as_ref();}
        let footer=lines[end-1].as_ref();
        let (yes,tail)=footer.split_once(" - ")?;
        let (no,seconds)=tail.split_once(" - ")?;
        let keys=[yes.split_once(' ')?,no.split_once(' ')?];
        let dock=self.styled();
        let card=super::street::card(out,extent,&street[..2+trailing.len()],trailing.len() as u8,feedback,advances,None)?;
        let x=dock.left(extent.0) as f32;
        let y=dock.top(extent.1) as f32;
        if card.bottom+20.>y && card.right+34.>x {return None;}
        advances.copy_within(2..2+trailing.len(),end);
        advances[1..end].fill([0;super::MAX_COLUMNS]);
        let bottom=dock.meter(extent)[2] as f32;
        let mut p=Painter{out,extent};
        let red=[0.57758,0.01764,0.01229];
        p.rect([x-12.,y-8.,460.,bottom-y+16.],[0.;3],0.3);
        p.rect([x-16.,y-12.,460.,bottom-y+16.],PAPER,0.9);
        let title=Font::poster(16.,0.06);
        p.text(seconds,title,x+428.-title.width(seconds),y+14.,INK.map(|c|c*0.7));
        for i in 1..end-1 {
            let label=lines[i].as_ref();
            let top=dock.row_bounds(extent,i)?[1] as f32;
            let fit=|w:f32| ((if i==1 {416.-title.width(seconds)}else{428.})/w.max(1.)).min(1.);
            let (font,baseline,ink)=if i==1 {
                (Font::poster(16.*fit(title.width(label)),0.06),14.,[0.807,0.051,0.042])
            }else if i==end-2 {
                (Font::display(24.*fit(Font::display(24.).width(label))),21.,INK)
            }else{
                (Font::body(15.*fit(Font::body(15.,false).width(label)),false),15.,INK)
            };
            p.text(label,font,x,top+baseline,ink);
            let mut pen=0f32;
            for (dst,c) in advances[i].iter_mut().zip(label.chars()){
                let start=pen.round();
                pen+=font.advance(c);
                *dst=(pen.round()-start) as u8;
            }
        }
        for (i,(key,label)) in keys.into_iter().enumerate(){
            let l=x+180.*i as f32;
            let t=bottom-50.;
            p.rect([l,t,170.,38.],if i==0 {red}else{INK},if i==0 {1.}else{0.35});
            if i==1 {p.rect([l+2.,t+2.,166.,34.],PAPER,1.);}
            let font=Font::poster(18.,0.05);
            let w=(font.width(key)+14.).clamp(32.,76.);
            p.rect([l+8.,t+7.,w,24.],INK,1.);
            let badge=Font::poster(18.*((w-8.)/font.width(key)).min(1.),0.05);
            p.text(key,badge,l+8.+(w-badge.width(key))*0.5,t+26.,PAPER);
            let role=Font::poster(18.*((144.-w)/font.width(label)).min(1.),0.05);
            p.text(label,role,l+16.+w,t+26.,INK);
        }
        let split=usize::from(self.decline[0]);
        let distribute=|dst:&mut [u8],span:usize|{
            let len=dst.len();
            for (i,w) in dst.iter_mut().enumerate(){*w=(((i+1)*span/len)-(i*span/len)) as u8;}
        };
        distribute(&mut advances[end-1][..split],180);
        distribute(&mut advances[end-1][split..split+usize::from(self.decline[1])],170);
        Some(card)
    }
    pub(super) fn count(self) -> usize {
        usize::from(self.count)
    }
    pub(super) fn contains(self, row: usize) -> bool {
        (usize::from(self.first)..usize::from(self.first + self.count)).contains(&row)
    }
    fn left(self, width: u32) -> u32 {
        if self.styled {return width.saturating_sub(460)/2+16;}
        width.saturating_sub(12 * u32::from(self.columns)) / 2
    }
    fn top(self, height: u32) -> u32 {
        if self.styled {return self.meter((460,height))[2].saturating_sub(116+20*(self.count as u32-3));}
        height.saturating_sub(40 + 20 * u32::from(self.count))
    }
    pub(super) fn origin(self, (width, height): (u32, u32), row: usize) -> [u32; 2] {
        if self.contains(row) {
            [
                self.left(width),
                self.top(height) + 20 * (row - usize::from(self.first)) as u32,
            ]
        } else {
            let above = if row >= usize::from(self.first + self.count) {
                self.count()
            } else {
                0
            };
            [16, 12 + 20 * (row - above) as u32]
        }
    }
    pub(super) fn meter(self, (width, height): (u32, u32)) -> [u32; 3] {
        if self.styled {
            let left=width.saturating_sub(460)/2;
            return [left,left+460,height.saturating_sub(88.max(height*11/100+4))];
        }
        let x = self.left(width);
        [
            x.saturating_sub(12),
            x + 12 * u32::from(self.columns) + 12,
            height.saturating_sub(32),
        ]
    }
    pub(super) fn paint(self, out: &mut Vec<Vertex>, extent: (u32, u32)) {
        let [left, right, y] = self.meter(extent);
        let x = left as f32;
        let top = self.top(extent.1) as f32 - 8.;
        let w = (right - left) as f32;
        let h = y as f32 + 4. - top;
        solid(out, extent, [x + 4., top + 4., w, h], [0.001; 3]);
        solid(out, extent, [x, top, w, h], [0.007, 0.004, 0.00368]);
        solid(out, extent, [x, top, 4., h], [0.57758, 0.01764, 0.01229]);
        let footer = usize::from(self.first + self.count - 1);
        let [l, t] = self.origin(extent, footer);
        let take = f32::from(self.decline[0] - 3) * 12.;
        solid(
            out,
            extent,
            [l as f32 - 4., t as f32, take + 6., 20.],
            [0.57758, 0.01764, 0.01229],
        );
        solid(
            out,
            extent,
            self.decline_rect(extent),
            [0.058, 0.042, 0.037],
        );
    }
    fn decline_rect(self, extent: (u32, u32)) -> [f32; 4] {
        if self.styled {
            return [(self.left(extent.0)+180) as f32,self.meter(extent)[2] as f32-50.,170.,38.];
        }
        let [l, t] = self.origin(extent, usize::from(self.first + self.count - 1));
        [
            l as f32 + 12. * f32::from(self.decline[0]) - 4.,
            t as f32,
            12. * f32::from(self.decline[1]) + 6.,
            20.,
        ]
    }
    pub(super) fn sender(self, row: usize) -> bool {
        row == usize::from(self.first)
    }
}

impl super::HudLayout {
    /// main.ts dispatches the card background to J, including margins
    /// and the drain. Only .job-no (including its padding) dispatches K.
    pub fn job_cell_at(&self, x: f64, y: f64) -> Option<(usize, usize)> {
        if let Some(d) = self.offer_dock {
            let extent = (self.width, self.height);
            let [left, right, meter] = d.meter(extent).map(f64::from);
            if x >= left && x < right && y >= f64::from(d.top(self.height)) - if d.styled {12.}else{8.} && y < meter + 4. {
                let [l, t, w, h] = d.decline_rect(extent).map(f64::from);
                if x >= l && x < l + w && y >= t && y < t + h {
                    return Some((
                        usize::from(d.first + d.count - 1),
                        usize::from(d.decline[0]),
                    ));
                }
                return Some((usize::from(d.first), 0));
            }
        }
        self.cell_at(x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::State;
    #[test]
    fn driving_offer_keeps_street_controls_and_real_decline_target() {
        let mut s=State::new();
        let rows=["Fofr dispatch - job offer","A parcel is waiting at Na Groši.","Pay: about 440 Kč",
            "J take the job - K another one - 2 s","TUE 13:02   10,000 Kč   9 KM/H",
            "E EXIT CAR   P PAUSE   H HIDE","SAVED   F5 SAVE AGAIN   N MAP   J JOBS"];
        s.stage_street(3,4);
        s.update_gameplay("PRAHA",&rows,960,640,true).unwrap();
        let l=s.layout().unwrap();
        let d=l.offer_dock.unwrap();
        assert!(d.styled);
        assert!(l.row_rect(5).unwrap()[1]<140.);
        assert!(l.row_rect(7).unwrap()[1]>560.);
        let [x,y,w,h]=d.decline_rect((960,640)).map(f64::from);
        assert_eq!(l.job_cell_at(x+w/2.,y+h/2.),Some((4,d.decline[0] as usize)));
        assert_eq!(l.job_cell_at(x-50.,y+h/2.),Some((1,0)));
        assert_eq!(l.job_cell_at(x,551.),Some((1,0)));
        assert_eq!(l.job_cell_at(x,558.),None);
        use crate::car_environment::frame::{Districts, titles::Titles};
        use crate::navigation_indicators::destinations::{Distance, Edge};
        let mut district = Districts::default();
        let mut titles = Titles::default();
        titles.reserve().unwrap();
        for dt in [1.5, 0.54] {
            titles.update(&mut district, dt, [0.; 2], false, false, || Some("Malá Strana"));
        }
        s.title(Some(titles.picture().unwrap()));
        let mut edge = Edge { viewport:[960,640], pixel:[54,285], degrees:-90, distance:Distance::Metres(320) };
        s.edges([None,Some(edge)]);
        s.stage_street(3,4);
        s.update_gameplay("PRAHA",&rows,960,640,true).unwrap();
        assert!(s.layout().unwrap().offer_dock.unwrap().styled);
        edge.pixel=[480,586];
        s.edges([None,Some(edge)]);
        s.stage_street(3,4);
        s.update_gameplay("PRAHA",&rows,960,640,true).unwrap();
        assert!(s.layout().unwrap().offer_dock.is_none());
        assert!(s.vertices().iter().all(|v|v.position[..2].iter().all(|x|x.abs()<=1.)));
    }
    #[test]
    fn reflow_and_meter_follow_actual_offer_while_preserving_row_identity() {
        for footer in [
            "J take the job - K another one - 20 s",
            "DPAD> vzít práci - K jinou - 2 s",
        ] {
            let rows = [
                "Taxi",
                "Újezd",
                "300 Kč",
                footer,
                "PO 03:15   100 Kč",
                "E AKCE",
                "N MAPA",
            ];
            let mut s = State::new();
            let bytes = s.retained_bytes();
            for (width, height, offer, action, docked) in [
                (960, 640, 4, None, true),
                (400, 640, 4, None, false),
                (960, 640, 0, None, false),
                (960, 210, 4, None, false),
                (960, 640, 4, Some(6), false),
                (1280, 720, 4, None, true),
            ] {
                s.stage_street(3, offer);
                s.stage_action(3, action);
                assert!(
                    s.update_gameplay("PRAHA", &rows, width, height, true)
                        .unwrap()
                );
                let l = s.layout().unwrap();
                assert_eq!(l.offer_dock.is_some(), docked);
                for i in 0..8 {
                    let [x, y, _, _] = l.row_rect(i).unwrap();
                    assert_eq!(l.cell_at(x + 1., y + 1.), Some((i, 0)));
                    assert_eq!(y > 300., docked && (1..=4).contains(&i));
                }
                assert_eq!(l.cell_at(17., 33.), Some((if docked { 5 } else { 1 }, 0)));
                let col = footer.split_once(" - ").unwrap().0.chars().count() + 3;
                let [x, y, r, b] = l.span_rect(4, col, col + 1).unwrap();
                assert_eq!(l.cell_at((x + r) / 2., (y + b) / 2.), Some((4, col)));
                if docked {
                    assert_eq!(l.job_cell_at(x - 4., y), Some((4, col)));
                    assert_eq!(l.job_cell_at(x - 5., y), Some((1, 0)));
                    assert_eq!(l.job_cell_at(480., height as f64 - 29.), Some((1, 0)));
                    assert_eq!(l.job_cell_at(480., height as f64 - 27.), None);
                }
                let base = s.vertices().len();
                for fraction in [1., 0.5, 0.] {
                    assert_eq!(s.offer(Some((4, fraction))), Some(base));
                    assert_eq!(s.layout().unwrap().revision, l.revision);
                    if docked {
                        let point = s.vertices()[base + 8].position;
                        let [left, right, top] = l.offer_dock.unwrap().meter((width, height));
                        let end = left as f64 + (right - left) as f64 * fraction;
                        assert!(((1. + point[0] as f64) * width as f64 / 2. - end).abs() < 0.01);
                        assert!(((1. - point[1]) * height as f32 / 2. - top as f32).abs() < 0.01);
                    }
                }
                assert_eq!(s.retained_bytes(), bytes);
            }
            assert!(OfferDock::fit(&rows, 3, 4, 960, 640, MAX_VERTICES - 12).is_none());
        }
    }
}
