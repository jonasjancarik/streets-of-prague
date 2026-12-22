//! Actual learned emergency graph traversal shared by blocks and cut-off.
use super::*;
use crate::police::roadblock::{Ahead,Spot};
impl Network{
 #[allow(clippy::too_many_arguments)]
 pub fn ahead(&self,drive:&DriveGraph,walk:&WalkGraph,at:Point,velocity:Point,aligned:bool,near:f64,far:f64,query:&mut impl Nearby)->Result<Ahead,NetworkError>{
  point(at)?;point(velocity)?;if !near.is_finite()||!far.is_finite()||near<0.||far<near||far>330.||!self.valid(drive,walk){return Err(NetworkError::Invalid("Source ahead graph/frame"));}
  self.work.set(0);
  let hit=if !aligned{self.nearest(at,12.,false,None,query)?}else{
   let speed=velocity[0].hypot(velocity[1]);if speed==0.{return Ok(Ahead::default());}
   let mut best=None;let mut least=f64::INFINITY;let mut failure=None;
   query.drive(at,12.,&mut |edge|{
    let Some(&index)=self.index.get(&Key::Drive(edge.serial()))else{failure=Some(NetworkError::Invalid("foreign Source ahead edge"));return;};
    let Owner::Drive(owner)=&self.edges[index].owner else{unreachable!()};if !Arc::ptr_eq(owner,edge)||!self.edges[index].owner.live(){failure=Some(NetworkError::Invalid("retired Source ahead edge"));return;}
    let line=self.edges[index].line();if let Err(error)=self.charge(line.pts().len()){failure=Some(error);return;}
    let p=project(line,at[0],at[1],0.,line.length());let q=line.at(p.s);let off=p.d+10.*(1.-(velocity[0]/speed*q.ang.cos()+velocity[1]/speed*q.ang.sin()).abs());
    if p.d<12.&&off<least{least=off;best=Some(Hit{edge:index,s:p.s,d:p.d});}
   })?;if let Some(error)=failure{return Err(error);}best
  };
  let Some(hit)=hit else{return Ok(Ahead::default());};let mut street=hit.edge;let mut station=hit.s;let q=self.edges[street].line().at(station);let mut back=velocity[0]*q.ang.cos()+velocity[1]*q.ang.sin()<0.;let mut distance=0.;let mut result=Ahead::default();
  for _ in 0..40{
   if distance>=far{break;}let edge=&self.edges[street];if !edge.owner.live(){return Err(NetworkError::Invalid("retired Source ahead continuation"));}
   let line=edge.line();let raw=edge.owner.raw();self.charge(line.pts().len())?;let length=line.length();let rest=if back{station}else{length-station};
   if !raw.bridge&&!raw.tunnel{
    let kerb=raw.kerb.unwrap_or([None,None]);let kr=kerb[0].unwrap_or(raw.width*0.5);let kl=kerb[1].unwrap_or(raw.width*0.5);let(right,left)=if back{(kl,kr)}else{(kr,kl)};
    let mut along=0.;while along<rest&&distance+along<=far{let s=if back{station-along}else{station+along};
     if distance+along>=near&&s>=14.&&s<=length-14.{let p=line.at(s);let spot=Spot{point:[p.x,p.y],heading:p.ang+if back{std::f64::consts::PI}else{0.},right,left,distance:distance+along};
      *result.rows.get_mut(result.len).ok_or(NetworkError::Limit("Source ahead sample proof"))?=Some(spot);result.len+=1;
     }along+=10.;
    }
   }
   distance+=rest;let node=if back{&raw.u}else{&raw.v};let heading=if back{line.at(0.).ang+std::f64::consts::PI}else{line.at(length).ang};
   let Some(node)=self.nodes.get(node.as_str())else{break;};let twin=match &edge.owner{Owner::Drive(e)=>e.twin(),_=>None};let mut best=None;let mut least=0.8;
   for link in self.adjacent(node){let next=&self.edges[link.edge];if next.foot()||link.edge==street||matches!(next.owner.key(),Key::Drive(id)if Some(id)==twin){continue;}self.charge(next.line().pts().len())?;
    let length=next.line().length();let angle=if link.back{next.line().at(length-8_f64.min(length)).ang+std::f64::consts::PI}else{next.line().at(8_f64.min(length)).ang};let turn=turn_of(heading,angle).abs();if turn<least{least=turn;best=Some(link);}
   }
   let Some(best)=best else{break;};street=best.edge;back=best.back;station=if back{self.edges[street].line().length()}else{0.};
  }
  Ok(result)
 }
}
