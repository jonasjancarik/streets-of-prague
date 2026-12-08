//! A byte cursor over the original ordered streams; no geometry copy or reorder.
use anyhow::{Result,ensure,Context};
pub fn total(sizes:&[usize])->Result<usize>{sizes.iter().try_fold(0usize,|n,&b|{ensure!(b.is_multiple_of(4),"Source stream copy alignment");n.checked_add(b).context("Source stream byte overflow")})}
pub fn count(sizes:&[usize],offset:usize,limit:usize)->Result<usize>{let all=total(sizes)?;ensure!(offset.is_multiple_of(4)&&offset<=all,"Source stream cursor bounds/alignment");if offset==all{return Ok(0);}let n=(all-offset).min(limit)&!3;ensure!(n>0,"Source stream Queue window below copy alignment");Ok(n)}
pub fn complete(sizes:&[usize],written:usize)->bool{total(sizes).is_ok_and(|all|written==all)}

pub fn ranges<const N:usize>(sizes:[usize;N],offset:usize,bytes:usize)->Result<[(usize,usize);N]>{
 let all=total(&sizes)?;let end=offset.checked_add(bytes).context("Source stream range overflow")?;
 ensure!(offset.is_multiple_of(4)&&bytes.is_multiple_of(4)&&end<=all,"Source stream range bounds/alignment");
 let mut base=0;Ok(sizes.map(|size|{let tail=base+size;let from=offset.max(base).min(tail);let to=end.min(tail).max(from);let range=(from-base,to-from);base=tail;range}))
}
