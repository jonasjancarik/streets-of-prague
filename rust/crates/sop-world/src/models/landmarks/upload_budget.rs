//! Actual finite Native RGB stripe staging, independent of cumulative work.
pub const FRAME_BYTES:usize=4*1024*1024;
pub const QUEUE_BYTES:usize=FRAME_BYTES/2;
pub const ROW_ALIGNMENT:usize=256;
pub const MIP_UNIFORM_BYTES:usize=16;
pub fn row_stride(width:u32)->Option<usize>{
    (256..=4096).contains(&width).then(||(width as usize*4).div_ceil(ROW_ALIGNMENT)*ROW_ALIGNMENT)
}
pub fn max_rows(width:u32)->Option<usize>{Some(QUEUE_BYTES/row_stride(width)?)}
pub fn queue_peak(size:[u32;2])->Option<usize>{
    let [width,height]=size;
    if !(256..=4096).contains(&height){return None;}
    Some(row_stride(width)?*max_rows(width)?.min(height as usize))
}
pub fn admission_bytes(retained:usize,mut sizes:impl Iterator<Item=[u32;2]>)->Option<usize>{
    let peak=sizes.try_fold(0usize,|peak,size|Some(peak.max(queue_peak(size)?)))?;
    retained.checked_add(peak)?.checked_add(MIP_UNIFORM_BYTES)
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test]
 fn actual_peak_uses_padded_rows_and_one_real_uniform(){
  assert_eq!(queue_peak([4096,4096]),Some(2*1024*1024));
  assert_eq!(queue_peak([257,4096]),Some(2_096_640));
  assert_eq!(queue_peak([256,256]),Some(262_144));
  assert_eq!(admission_bytes(100,[[256,256],[4096,4096]].into_iter()),Some(100+2*1024*1024+16));
  assert!(admission_bytes(usize::MAX,[[4096,4096]].into_iter()).is_none());
  for invalid in [[0,4096],[255,4096],[4097,4096],[256,255]]{assert!(queue_peak(invalid).is_none());}
 }
}
