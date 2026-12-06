//! Pure Source map/utility.ts templates and ordered height queries.
use anyhow::{Result,ensure};
pub type Mark=[f64;3];
pub(crate) fn angle(segments:&[[f64;4]],x:f64,y:f64)->f64{
 let mut best=625.;let mut angle=0.;for &[ax,ay,bx,by]in segments{let dx=bx-ax;let dy=by-ay;
  if x<ax.min(bx)-25.||x>ax.max(bx)+25.||y<ay.min(by)-25.||y>ay.max(by)+25.{continue;}
  let len=dx*dx+dy*dy;let t=if len!=0.{((x-ax)*dx+(y-ay)*dy)/len}else{0.}.clamp(0.,1.);
  let d=(ax+dx*t-x).powi(2)+(ay+dy*t-y).powi(2);if d<best{best=d;angle=dy.atan2(dx);}
 }angle
}
struct Template{xy:[[f64;2];25],indices:[[usize;3];24],v:usize,t:usize}
impl Template{
 fn new()->Self{Self{xy:[[0.;2];25],indices:[[0;3];24],v:0,t:0}}
 fn point(&mut self,p:[f64;2])->usize{let n=self.v;self.xy[n]=p;self.v+=1;n}
 fn triangle(&mut self,a:usize,b:usize,c:usize){self.indices[self.t]=[a,b,c];self.t+=1;}
 fn disc(&mut self,x:f64,y:f64,rx:f64,ry:f64,n:usize,turn:f64){let(c,s)=(turn.cos(),turn.sin());let centre=self.point([x,y]);let first=self.v;
  for k in 0..n{let a=k as f64/n as f64*std::f64::consts::PI*2.;let u=a.cos()*rx;let v=a.sin()*ry;self.point([x+c*u-s*v,y+s*u+c*v]);}
  for k in 0..n{self.triangle(centre,first+k,first+(k+1)%n);}
 }
 fn ring(&mut self,x:f64,y:f64){let first=self.v;for k in 0..8{let a=k as f64/8.*std::f64::consts::PI*2.;let(c,s)=(a.cos(),a.sin());self.point([x+c*0.29,y+s*0.29]);self.point([x+c*0.35,y+s*0.35]);}
  for k in 0..8{let a=first+k*2;let b=first+((k+1)%8)*2;self.triangle(a,a+1,b+1);self.triangle(a,b+1,b);}
 }
}
/// Output is [east,north,height], before the existing Float32 render conversion.
/// Source-ignored standing hydrants/phone boxes produce no ground or queries.
pub fn emit(marks:&[Mark],segments:&[[f64;4]],mut height:impl FnMut(f64,f64)->Result<f64>,mut output:impl FnMut([[f64;3];3])->Result<()>,cancel:&dyn Fn()->bool)->Result<()>{
 for &[x,y,kind]in marks{ensure!(!cancel(),"utility geometry cancelled");let mut s=Template::new();match kind{
  0.=>{s.ring(x,y);s.disc(x,y,0.265,0.265,8,0.);}
  1.=>{let a=angle(segments,x,y);let(c,sin)=(a.cos(),a.sin());for b in -2..=2{let v=f64::from(b)*0.11;let first=s.v;for(du,dv)in [(-0.25,-0.032),(0.25,-0.032),(0.25,0.032),(-0.25,0.032)]{s.point([x+c*du-sin*(v+dv),y+sin*du+c*(v+dv)]);}s.triangle(first,first+1,first+2);s.triangle(first,first+2,first+3);}}
  4.=>s.disc(x,y,0.17,0.12,6,angle(segments,x,y)),_=>{}
 }
 let mut p=[[0.;3];25];for(i,xy)in s.xy[..s.v].iter().enumerate(){let h=height(xy[0],xy[1])?;ensure!(h.is_finite(),"utility actual ground unavailable");p[i]=[xy[0],xy[1],h];}
 for indices in &s.indices[..s.t]{output(indices.map(|i|p[i]))?;}
 }Ok(())
}
