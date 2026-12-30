//! Source map/utility.ts flat covers. These are ground decoration, never
//! standing hydrants, phone boxes, collision obstacles or simulation objects.
use crate::{Mesh,TileMetadata,Vertex,MaterialFamily,MaterialRange};
use anyhow::{Result,ensure,Context};
use std::mem::size_of;
pub type Mark=[f64;3];
const OUTPUT:usize=4*1024*1024;
const WORK:u64=20_000_000;
#[derive(Clone,Copy,Debug,Default,serde::Serialize)]pub struct Stats{
 pub requested:bool,pub rows:usize,pub manholes:usize,pub drains:usize,pub hydrant_covers:usize,pub ignored:usize,
 pub triangles:usize,pub vertices:usize,pub segments:usize,pub bytes:usize,pub phase_bytes:usize,pub work:u64,
}
impl Stats{pub(crate) fn accumulate(&mut self,s:Self){self.requested|=s.requested;self.rows+=s.rows;self.manholes+=s.manholes;self.drains+=s.drains;self.hydrant_covers+=s.hydrant_covers;self.ignored+=s.ignored;self.triangles+=s.triangles;self.vertices+=s.vertices;self.segments+=s.segments;self.bytes+=s.bytes;self.phase_bytes=self.phase_bytes.max(s.phase_bytes);self.work+=s.work;}}
pub(crate) fn plan(marks:&[Mark])->Result<Stats>{
 ensure!(marks.len()<=16384,"utility input row bound");let mut s=Stats{requested:true,rows:marks.len(),..Default::default()};
 for &[x,y,k]in marks{ensure!([x,y,k].into_iter().all(f64::is_finite)&&x.abs()<=1e7&&y.abs()<=1e7,"utility mark");match k{0.=>s.manholes+=1,1.=>s.drains+=1,4.=>s.hydrant_covers+=1,_=>s.ignored+=1}}
 s.triangles=s.manholes*24+s.drains*10+s.hydrant_covers*6;s.vertices=s.triangles*3;ensure!(s.vertices<=(OUTPUT-size_of::<Mesh>()-size_of::<MaterialRange>()-size_of::<crate::render_roles::Range>()-size_of::<std::ops::Range<usize>>())/size_of::<Vertex>(),"utility complete output bound");Ok(s)
}
pub(crate) mod geometry;
// The street survey includes drains even where sleepers now occupy
// the surface. Both the flat marks and the close castings read this
// list. Keep standing furniture and covers in paved crossings intact.
pub(crate) fn fit(tile: &mut TileMetadata) -> Result<()> {
    if tile.utility.is_empty() {
        return Ok(());
    }
    let (bed, raised) = crate::static_tram::gravel(&tile.roads);
    if bed.is_empty() && raised.is_empty() {
        return Ok(());
    }
    let edges: usize = bed.iter().chain(raised).flatten().map(Vec::len).sum();
    ensure!(tile.utility.len() <= 16384 && edges.saturating_mul(tile.utility.len()) <= WORK as usize,
        "utility track coverage bound");
    tile.utility.retain(|&[x, y, kind]| {
        !matches!(kind, 0. | 1. | 4.)
            || !bed.iter().chain(raised).any(|p| crate::bounded::in_polygon(p, x, y))
    });
    Ok(())
}
/// `available` is actual remaining caller worker credit, after all live World,
/// capture, raw/model, retained component and metadata owners. Refusal happens
/// before clipping arrays or output allocation. Cancellation drops both cohorts.
pub(crate) fn prepare(tile:&TileMetadata,available:usize,work_available:u64,mut height:impl FnMut(f64,f64)->Result<f64>,cancel:&dyn Fn()->bool)->Result<(Mesh,Stats)>{
 let mut stats=plan(&tile.utility)?;if stats.vertices==0{return Ok((Mesh::default(),stats));}
 ensure!(!cancel(),"utility preparation cancelled");
 let points=tile.drive.iter().try_fold(0usize,|sum,e|sum.checked_add(e.pts.len()+e.levels.as_ref().map_or(0,|l|l.len()*4)+8).context("utility street count"))?;
 ensure!(points<=262144,"utility street input bound");
 let output=size_of::<Mesh>()+stats.vertices*size_of::<Vertex>()+size_of::<MaterialRange>()+size_of::<crate::render_roles::Range>()+size_of::<std::ops::Range<usize>>();
 // Actual retained segment table plus sequential by-level/clip DTO scratch.
 let scratch=points.checked_mul(256).and_then(|b|b.checked_add(65536)).context("utility scratch bound")?;
 stats.phase_bytes=output.checked_add(scratch).context("utility phase bound")?;ensure!(stats.phase_bytes<=available,"utility actual held worker budget");
 let work=(stats.drains+stats.hydrant_covers)as u64*points as u64+stats.vertices as u64+points as u64*8;ensure!(work<=WORK.min(work_available),"utility nearest-street work preflight");
 let mut segments=Vec::new();segments.try_reserve_exact(points)?;
 for e in &tile.drive{ensure!(e.pts.iter().flatten().all(|v|v.is_finite()),"utility nonfinite street");ensure!(!cancel(),"utility street preparation cancelled");for span in crate::roads::by_level(e){for line in crate::roads::clip_line(&span.pts,tile.r#box){for p in line.windows(2){ensure!(segments.len()<points,"utility segment bound");segments.push([p[0][0],p[0][1],p[1][0],p[1][1]]);}}}}
 ensure!(segments.capacity()==points,"utility street allocation capacity");stats.segments=segments.len();stats.work=(stats.drains+stats.hydrant_covers)as u64*stats.segments as u64+stats.vertices as u64+points as u64*8;ensure!(stats.work<=WORK.min(work_available),"utility nearest-street work bound");
 let mut mesh=Mesh::default();mesh.vertices.try_reserve_exact(stats.vertices)?;ensure!(mesh.vertices.capacity()==stats.vertices,"utility output allocation capacity");
 let color=[63,61,59].map(crate::linear);
 geometry::emit(&tile.utility,&segments,&mut height,|t|{mesh.triangle(t.map(|p|sop_core::render_position(p[0],p[1],p[2])),color);for v in mesh.vertices.iter_mut().rev().take(3){v.normal=[0.,1.,0.];}Ok(())},cancel)?;
 ensure!(mesh.vertices.len()==stats.vertices,"utility complete geometry count");
 if !mesh.vertices.is_empty(){mesh.double_sided.try_reserve_exact(1)?;mesh.double_sided.push(0..mesh.vertices.len());mesh.materials.try_reserve_exact(1)?;mesh.materials.push(MaterialRange{vertices:0..mesh.vertices.len(),family:MaterialFamily::AreaFlatLit});crate::render_roles::mark(&mut mesh,crate::render_roles::Role::GroundUtility)?;}
 stats.bytes=crate::pavement_laying::mesh_bytes(&mesh);ensure!(stats.bytes<=output,"utility actual output invoice");Ok((mesh,stats))
}

/// Ordinary noncaptured World append: pay the old+new allocation overlap before
/// any Vec grows. Captured consumers use the existing typed RenderParts stage.
pub(crate) fn append_prepaid(target:&mut Mesh,source:Mesh,available:usize)->Result<usize>{
 fn growth<T>(v:&[T],capacity:usize,n:usize)->Result<usize>{let wanted=v.len().checked_add(n).context("utility append length")?;Ok(if wanted>capacity{wanted.checked_mul(size_of::<T>()).context("utility append bytes")?}else{0})}
 let peak=crate::streaming::checked_bytes([
  crate::pavement_laying::mesh_bytes(&source),
  growth(&target.vertices,target.vertices.capacity(),source.vertices.len())?,
  growth(&target.materials,target.materials.capacity(),source.materials.len())?,
  growth(&target.double_sided,target.double_sided.capacity(),source.double_sided.len())?,
  growth(&target.visibility,target.visibility.capacity(),source.visibility.len())?,
  growth(&target.render_roles,target.render_roles.capacity(),source.render_roles.len())?,
 ])?;ensure!(peak<=available,"utility actual append overlap budget");
 macro_rules! reserve{($field:ident)=>{{let capacity=target.$field.capacity().max(target.$field.len()+source.$field.len());target.$field.try_reserve_exact(source.$field.len())?;ensure!(target.$field.capacity()<=capacity,"utility append capacity");}}}
 reserve!(vertices);reserve!(materials);reserve!(double_sided);reserve!(visibility);reserve!(render_roles);
 target.append(source);Ok(peak)
}

#[cfg(test)]mod tests{
 use super::*;
 #[test]
 fn ballast_filters_flat_and_close_covers_but_keeps_holes_and_furniture() {
    let mut t = tile();
    t.roads.insert("bed_gravel".into(), vec![vec![
        vec![[0.,0.],[10.,0.],[10.,10.],[0.,10.]],
        vec![[3.,3.],[5.,3.],[5.,5.],[3.,5.]],
    ]]);
    fit(&mut t).unwrap();
    assert_eq!(t.utility, [[4.,4.,1.],[8.,8.,2.],[9.,9.,3.]]);
 }
 fn tile()->TileMetadata{serde_json::from_value(serde_json::json!({"i":0,"j":0,"box":[0,0,10,10],"utility":[[2,2,0],[4,4,1],[6,6,4],[8,8,2],[9,9,3]],"drive":[{"pts":[[0,0],[10,0]],"level":0}]})).unwrap()}
 #[test]fn complete_templates_refund_failure_and_ignore_unrendered_source_kinds()->Result<()>{
  let t=tile();let mut called=0;assert!(prepare(&t,0,WORK,|_,_|{called+=1;Ok(0.)},&||false).is_err());assert_eq!(called,0);
  assert!(prepare(&t,usize::MAX,0,|_,_|{called+=1;Ok(0.)},&||false).is_err());assert_eq!(called,0);
  assert!(prepare(&t,usize::MAX,WORK,|_,_|{called+=1;Ok(0.)},&||true).is_err());assert_eq!(called,0);
  let(m,s)=prepare(&t,usize::MAX,WORK,|x,y|Ok(x*0.1+y*0.2),&||false)?;
  assert_eq!((s.rows,s.manholes,s.drains,s.hydrant_covers,s.ignored,s.triangles),(5,1,1,1,2,40));assert_eq!(m.vertices.len(),120);assert_eq!(m.render_roles[0].role,crate::render_roles::Role::GroundUtility);
  assert!(m.vertices.iter().all(|v|v.normal==[0.,1.,0.]));assert_eq!(m.materials[0].family,MaterialFamily::AreaFlatLit);assert_eq!(s.bytes,crate::pavement_laying::mesh_bytes(&m));
  assert!(prepare(&t,usize::MAX,WORK,|_,_|Ok(f64::NAN),&||false).is_err());Ok(())
 }
}
