//! The native pause actions and shortcut rows share the settings dialog's
//! surface. Keep semantic rows intact for pointer, keyboard and controller.
use super::{MAX_COLUMNS, MAX_ROWS, Vertex, board::{Painter, INK, PAPER}, typeface::Font};

#[derive(Clone, Copy, Debug)]
pub struct Panel {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

impl Panel {
    pub(super) fn fit(lines: &[impl AsRef<str>], w:u32, h:u32) -> Option<Self> {
        if lines.len()!=16 || !matches!(lines[0].as_ref(),"GAME PAUSED"|"Hra pozastavena")
            || w < 360 || h < 450 { return None; }
        let width=(w-32).min(460) as f32;
        let height=(h-32).min(620) as f32;
        Some(Self {left:(w as f32-width)*0.5,top:(h as f32-height)*0.5,width,height})
    }
    pub(super) fn bounds(self)->[f32;4] {
        [self.left,self.top,self.left+self.width,self.top+self.height]
    }
    // The title-bar close control dispatches the same action as Resume.
    fn close(self) -> [f32;4] {
        [self.left+self.width-46., self.top+17., 26., 26.]
    }
    pub(super) fn close_hit(self, x:f64, y:f64) -> bool {
        let [l,t,w,h]=self.close().map(f64::from);
        (l..l+w).contains(&x) && (t..t+h).contains(&y)
    }
    pub(super) fn row(self, i:usize)->[f64;4] {
        let step=((self.height-196.)/9.).min(37.);
        let (y,h)=match i {
            0=>(12.,34.),1..=3=>(48.+(i-1) as f32*18.,18.),
            4..=12=>(106.+(i-4) as f32*step,step-4.),
            _=>(self.height-78.+(i-13) as f32*20.,20.),
        };
        [self.left+25.,self.top+y,self.left+self.width-20.,self.top+y+h].map(f64::from)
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
        let [cx,cy,cw,_]=self.close();
        let close=Font::body(26.,false);
        p.text("×",close,cx+(cw-close.width("×"))*0.5,cy+22.,INK);
        for (i,line) in lines.iter().enumerate() {
            let text=line.as_ref();
            let button=(4..=12).contains(&i);
            let selected=button && text.starts_with(" - ");
            let [x,y,r,b]=self.row(i).map(|v|v as f32);
            if button {
                p.rect([x,y,r-x,b-y],INK,if selected{1.}else{0.14});
                if !selected {
                    for side in [[x,y,r-x,1.],[x,b-1.,r-x,1.],[x,y+1.,1.,b-y-2.],[r-1.,y+1.,1.,b-y-2.]] {
                        p.rect(side,INK,0.35);
                    }
                }
            }
            let display=i==0 || i==1 || button;
            let face=|size|if button {Font::chip(size)}else if display {Font::display(size)}else{Font::body(size,false)};
            let target=match i {0=>30.,1=>17.,4..=12=>16.,_=>13.};
            let label=if button {text.trim_start_matches(" - ").trim_start()}else{text};
            let indent=if button {12.}else{0.};
            let right=if i==0 {cx-4.}else{r};
            let size=f32::min(target,(right-x-2.*indent)/face(1.).width(label).max(1.));
            let font=face(size);
            let ink=if selected {PAPER}else if i==1 {[0.85,0.047,0.03]}else{INK};
            p.text(label,font,x+indent,(y+b)*0.5+size*0.35,ink);
            let mut pen=0_f32;
            advances[i].fill(0);
            for (j,c) in text.chars().enumerate(){
                let next=pen+if button && j<3 {4.}else{font.advance(c)};
                advances[i][j]=(next.round()-pen.round()).max(1.) as u8;
                pen=next;
            }
        }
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
