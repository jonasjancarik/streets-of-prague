//! Bounded dry-bank connector query. It issues no walking graph edges and uses
//! the same Foot access test as WalkingWay; all traversal remains real controls.
use super::*;
use sop_core::network::WalkGraph;
const BANK_BYTES:usize=4*1024*1024;
const MAX_POINTS:usize=8192;
const SIDE:usize=1025;
const HALF:i32=512;
const CELLS:usize=SIDE*SIDE;
const NODES:usize=60000;
const GOALS:usize=8192;
const CALLS:usize=2_000_000;
const DIRS:[(i32,i32);8]=[(1,0),(-1,0),(0,1),(0,-1),(1,1),(1,-1),(-1,1),(-1,-1)];
#[derive(Clone,Copy)]
struct Goal{edge:usize,next:u16}
const _:()=assert!(CELLS*3+NODES*4+GOALS*std::mem::size_of::<Goal>()+2*MAX_POINTS*16+MAX_TEXT_BYTES+4096<=BANK_BYTES);
#[derive(Debug,Serialize)]
#[serde(tag="state",rename_all="snake_case")]
pub enum Approach{
 Ready{revision:u64,bank:Point,entry:Point,edge:String,points:Vec<Point>,world_queries:usize,visited:usize,scratch_bytes:usize,query_wall_ms:f64,#[serde(skip)]_memory:sop_core::network::GraphMemory},
 Missing{point:Point,tile:TileId},
 Unready{point:Point,reason:&'static str},
 NoRoute{visited:usize,world_queries:usize},
 Error{reason:&'static str},
}
impl Approach{pub fn missing(&self)->Option<Point>{match self{Self::Missing{point,..}|Self::Unready{point,..}=>Some(*point),_=>None}}}
fn failure(reply:Reply)->Approach{match reply{Reply::Missing{point,tile,..}=>Approach::Missing{point,tile},Reply::Unready{point,reason,..}=>Approach::Unready{point,reason},Reply::Outside{point,..}=>Approach::Unready{point,reason:"boat approach outside coverage"},Reply::Error{reason,..}=>Approach::Error{reason},_=>Approach::Error{reason:"boat approach support refused"}}}
fn at(bank:Point,i:usize)->Point{[bank[0]+((i%SIDE)as i32-HALF)as f64*0.5,bank[1]+((i/SIDE)as i32-HALF)as f64*0.5]}
fn index(bank:Point,p:Point)->Option<usize>{if (0..2).any(|a|!p[a].is_finite()||(p[a]-bank[a]).abs()>256.25){return None;}let x=((p[0]-bank[0])/0.5).round()as i32+HALF;let y=((p[1]-bank[1])/0.5).round()as i32+HALF;if x>=0&&y>=0&&x<SIDE as i32&&y<SIDE as i32{Some(y as usize*SIDE+x as usize)}else{None}}
#[expect(clippy::result_large_err,reason="Reuse the existing bounded WalkingWay access reply inline without a per-cell heap owner")]
pub fn query(graph:&WalkGraph,coverage:&Coverage,world:&impl Ground,water:&dyn Fn(Point)->Option<bool>,bank:Point,revision:u64)->Approach{
 let began=Instant::now();
 let result=(||->Result<Approach,Reply>{
  if !valid(bank){return Ok(Approach::Error{reason:"boat landing is not finite"});}
  let scratch=graph.budget().reserve_memory(BANK_BYTES).map_err(|_|Reply::Unready{revision,point:bank,reason:"boat approach navigation scratch budget"})?;
  let foot=Foot{world,coverage,revision,queries:Cell::new(0),limit:CALLS,dry:Some(water)};
  if !foot.access(bank,bank,0)?{return Ok(Approach::NoRoute{visited:0,world_queries:foot.queries.get()});}
  let mut heads=vec![0u16;CELLS];let mut parents=vec![0u8;CELLS];let mut goals=Vec::with_capacity(GOALS);
  // Sample authentic installed paths, then authenticate the final projection
  // through WalkGraph::nearest (including source-authored level intervals).
  for (edge_index,edge) in graph.edges().iter().enumerate(){
   let mut lo=[f64::INFINITY;2];let mut hi=[f64::NEG_INFINITY;2];for p in edge.path().pts(){for a in 0..2{lo[a]=lo[a].min(p[a]);hi[a]=hi[a].max(p[a]);}}
   if (0..2).any(|a|hi[a]<bank[a]-256.||lo[a]>bank[a]+256.){continue;}
   let samples=edge.path().length().ceil()as usize;if samples>65536{return Ok(Approach::Error{reason:"boat approach path sampling bound"});}
   for n in 0..=samples{let p=edge.path().at((n as f64).min(edge.path().length()));let point=[p.x,p.y];let Some(i)=index(bank,point)else{continue};
    if goals.len()==GOALS{return Ok(Approach::Error{reason:"boat approach authentic path point bound"});}
    goals.push(Goal{edge:edge_index,next:heads[i]});heads[i]=goals.len()as u16;
   }
  }
  let origin=HALF as usize*SIDE+HALF as usize;parents[origin]=9;let mut queue=Vec::with_capacity(NODES);queue.push(origin as u32);let mut cursor=0;let mut unknown=None;
  while cursor<queue.len(){let cell=queue[cursor]as usize;cursor+=1;let p=at(bank,cell);let mut g=heads[cell];
   while g!=0{let goal=goals[usize::from(g)-1];let edge=&graph.edges()[goal.edge];let mut failed=None;
    let hit=graph.nearest(std::slice::from_ref(edge),p,Some(0),0.8,|a,b,l|match foot.access(a,b,l){Ok(v)=>v,Err(e)=>{failed=Some(e);false}}).map_err(|e|error(revision,e))?;
    if let Some(e)=failed{if matches!(e,Reply::Error{..}){return Err(e);}unknown.get_or_insert(e);}
    if let Some((edge,projection))=hit{let end=edge.path().at(projection.s);let entry=[end.x,end.y];let mut path=Vec::with_capacity(MAX_POINTS);path.push(entry);let mut at_cell=cell;
     loop{if path.len()==MAX_POINTS{return Ok(Approach::Error{reason:"boat approach output point bound"});}path.push(at(bank,at_cell));let code=parents[at_cell];if code==9{break;}let (dx,dy)=DIRS[usize::from(code)-1];at_cell=((at_cell/SIDE)as i32-dy)as usize*SIDE+((at_cell%SIDE)as i32-dx)as usize;}
     let mut points=Vec::with_capacity(MAX_POINTS);let mut start=0;points.push(path[0]);while start+1<path.len(){let mut next=start+1;for n in(start+2..path.len()).rev(){if distance(path[n][0]-path[start][0],path[n][1]-path[start][1])>64.{continue;}match foot.access(path[start],path[n],0){Ok(true)=>{next=n;break},Err(e@Reply::Error{..})=>return Err(e),_=>{}}}points.push(path[next]);start=next;}
     if edge.raw().id.len()>MAX_TEXT_BYTES{return Ok(Approach::Error{reason:"boat approach edge text bound"});}
     return Ok(Approach::Ready{revision,bank,entry,edge:edge.raw().id.clone(),points,world_queries:foot.queries.get(),visited:queue.len(),scratch_bytes:BANK_BYTES,query_wall_ms:began.elapsed().as_secs_f64()*1000.,_memory:scratch});
    }g=goal.next;
   }
   for (dir,(dx,dy)) in DIRS.iter().enumerate(){let x=(cell%SIDE)as i32+dx;let y=(cell/SIDE)as i32+dy;if x<0||y<0||x>=SIDE as i32||y>=SIDE as i32{continue;}let next=y as usize*SIDE+x as usize;if parents[next]!=0{continue;}
    match foot.access(p,at(bank,next),0){Ok(true)=>{if queue.len()==NODES{return Ok(Approach::Error{reason:"boat approach local node bound"});}parents[next]=(dir+1)as u8;queue.push(next as u32);},Ok(false)=>{},Err(e)=>{if matches!(e,Reply::Error{..}){return Err(e);}unknown.get_or_insert(e);}}
   }
  }
  if let Some(e)=unknown{return Err(e);}Ok(Approach::NoRoute{visited:queue.len(),world_queries:foot.queries.get()})
 })();result.unwrap_or_else(failure)
}
