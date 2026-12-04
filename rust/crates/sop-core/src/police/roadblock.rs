//! Source roadblock.ts geometry/policy. No vehicle, lease or movement authority.
use crate::network::{NetworkError,Point};
use serde::Serialize;
#[derive(Clone,Copy,Debug,Serialize)]
pub struct Spot{pub point:Point,pub heading:f64,pub right:f64,pub left:f64,pub distance:f64}
#[derive(Clone,Copy,Debug,Serialize)]
pub struct Placed{pub point:Point,pub heading:f64}
/// Source ahead walks at most40 edges, resetting its10m sampling at each
/// junction. Across <=330m there are <=34 interior samples +40 boundary samples.
pub const AHEAD_CAPACITY:usize=74;
pub struct Ahead{pub(crate) rows:[Option<Spot>;AHEAD_CAPACITY],pub(crate) len:usize}
impl Default for Ahead{fn default()->Self{Self{rows:[None;AHEAD_CAPACITY],len:0}}}
impl Ahead{pub fn spots(&self)->impl Iterator<Item=&Spot>{self.rows[..self.len].iter().flatten()}}
pub struct Layout{rows:[Option<Placed>;4],len:usize}
impl Layout{pub fn cars(&self)->impl Iterator<Item=&Placed>{self.rows[..self.len].iter().flatten()}pub fn len(&self)->usize{self.len}pub fn is_empty(&self)->bool{self.len==0}}
fn span(length:f64,width:f64,turn:f64)->f64{length*turn.cos()+width*turn.sin()}
fn turn_for(reach:f64,length:f64,width:f64,mut low:f64,mut high:f64)->f64{
 for _ in 0..20{let mid=(low+high)*0.5;if span(length,width,mid)>reach{low=mid}else{high=mid}}low
}
pub fn layout(spot:Spot,right:f64,left:f64,gap:f64,most:usize,length:f64,width:f64)->Result<Option<Layout>,NetworkError>{
 if !spot.point.into_iter().chain([spot.heading,right,left,gap,length,width]).all(f64::is_finite)||right<0.||left<0.||gap<=0.||length<=0.||width<=0.||!matches!(most,2|4){return Err(NetworkError::Invalid("Source roadblock layout"));}
 let centre=(left-right)*0.5;let arm=(left+right-gap)*0.5;let widest=width.atan2(length);let wide=span(length,width,widest);
 let mut extra=0usize;while arm-extra as f64*(wide+0.3)>wide+1.2{extra+=1;if 2+2*extra>most{return Ok(None);}}
 let each=if extra>0{((arm-wide)/extra as f64-0.3).min(wide).max(width)}else{0.};
 let reach=if extra>0{arm-extra as f64*(each+0.3)}else{arm};if reach<span(length,width,1.4){return Ok(None);}
 let turn=turn_for(reach,length,width,widest,1.4);let outer=if extra>0{turn_for(each,length,width,widest,std::f64::consts::FRAC_PI_2)}else{0.};
 let ca=spot.heading.cos();let sa=spot.heading.sin();let mut offset=gap*0.5+span(length,width,turn)*0.5;let mut result=Layout{rows:[None;4],len:0};
 for index in 0..=extra{let angle=if index>0{outer}else{turn};let along=-width*0.5*angle.cos()+length*0.5*angle.sin();
  for side in [-1.,1.]{let across=centre+side*offset;let p=Placed{point:[spot.point[0]+along*ca-across*sa,spot.point[1]+along*sa+across*ca],heading:spot.heading-side*(std::f64::consts::FRAC_PI_2+angle)};
   result.rows[result.len]=Some(p);result.len+=1;
  }
  offset+=span(length,width,angle)*0.5+0.3+span(length,width,outer)*0.5;
 }
 Ok(Some(result))
}
#[derive(Clone,Copy)]
pub struct Tier{pub rest:f64,pub gap:f64,pub cars:usize}
pub fn tier(stars:u8)->Result<Tier,NetworkError>{if !(3..=5).contains(&stars){return Err(NetworkError::Invalid("Source roadblock heat tier"));}let i=stars as usize;Ok(Tier{rest:[0.,0.,0.,30.,22.,15.][i],gap:[0.,0.,0.,3.,2.7,2.4][i],cars:[0,0,0,2,4,4][i]})}
pub fn clears(point:Point,heading:f64,elapsed:f64,heat:f64,target:Point)->bool{let dx=target[0]-point[0];let dy=target[1]-point[1];let d=dx.hypot(dy);let past=dx*heading.cos()+dy*heading.sin();heat<=0.||past>20.&&d>25.||d>=450.||elapsed>90.&&d>150.}
