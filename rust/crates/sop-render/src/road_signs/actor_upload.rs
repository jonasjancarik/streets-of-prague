//! Exact immutable actor reuse and mapped-buffer invoice, no device allocation.
use std::sync::{Arc,Weak};
pub(crate) fn same<S,A>(old:&Weak<S>,source:&Arc<S>,old_atlas:&Arc<A>,atlas:&Arc<A>)->bool {
    old.ptr_eq(&Arc::downgrade(source))&&Arc::ptr_eq(old_atlas,atlas)
}
pub(crate) fn bytes(vertices:usize,stride:usize,alignment:u64,limit:u64)->Option<u64>{
    if !alignment.is_power_of_two(){return None;}
    let n=u64::try_from(vertices.checked_mul(stride)?).ok()?;
    if n==0{return Some(0);}
    let padded=n.checked_add(alignment-1)?&!(alignment-1);
    (padded<=limit).then_some(padded)
}
/// Configured actor pool times the largest genuine known part. Each buffer is
/// individually padded/limited; the whole recurring loan is checked for overflow.
pub(crate) fn pool_bytes(vertices:usize,stride:usize,alignment:u64,limit:u64,capacity:usize)->Option<usize>{
    usize::try_from(bytes(vertices,stride,alignment,limit)?).ok()?.checked_mul(capacity)
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test]fn configured_pool_prepays_growth_without_invented_margin(){
  assert_eq!(pool_bytes(432,44,4,u64::MAX,32),Some(608256));
  assert_eq!(pool_bytes(0,44,4,u64::MAX,32),Some(0));
  assert_eq!(pool_bytes(432,44,4,19007,32),None);
  assert_eq!(pool_bytes(432,44,4,u64::MAX,usize::MAX),None);
  // Padding is per buffer, not the aggregate unpadded stream.
  assert_eq!(pool_bytes(1,3,4,u64::MAX,32),Some(128));
 }

 #[test]fn reuse_requires_same_immutable_source_and_current_atlas(){
  let source=Arc::new((52,61,3));let atlas=Arc::new(1);let old=Arc::downgrade(&source);
  assert!(same(&old,&source,&atlas,&atlas));assert!(!same(&old,&Arc::new(*source),&atlas,&atlas));assert!(!same(&old,&source,&atlas,&Arc::new(1)));
  let cloned=source.clone();drop(source);assert!(same(&old,&cloned,&atlas,&atlas));drop(cloned);assert!(old.upgrade().is_none());
 }
 #[test]fn mapped_source_vertices_have_one_exact_allocation(){
  assert_eq!(bytes(1752,44,4,u64::MAX),Some(77088));assert!(77088<=95600);assert!(2*77088>95600);
  for n in [0,1,2,3,4,1752,10000]{let quote=bytes(n,44,4,u64::MAX).unwrap();assert_eq!(quote,n as u64*44);if quote>0{assert_eq!(bytes(n,44,4,quote-1),None);}}
  assert_eq!(bytes(usize::MAX,44,4,u64::MAX),None);assert_eq!(bytes(1,44,3,u64::MAX),None);
 }
}
