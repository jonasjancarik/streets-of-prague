//! Existing same-Cache CPU lease implementation, shared below World so escaped
//! immutable Source Lines can retain genuine credit. No allocator or new ledger.
use std::sync::{Arc,atomic::{AtomicUsize,Ordering}};
#[derive(Debug)]
pub enum Error{Foreign,Exceeds,Overflow,Grow}
impl std::fmt::Display for Error{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(match self{Self::Foreign=>"foreign CPU reservation transfer",Self::Exceeds=>"CPU transfer exceeds current owner",Self::Overflow=>"CPU transfer overflow",Self::Grow=>"temporary CPU credit cannot grow during phase transfer"})}}
impl std::error::Error for Error{}
#[derive(Debug)]
pub struct CpuLease{used:Arc<AtomicUsize>,bytes:usize}
impl CpuLease{
 /// Debit before construction. World supplies its existing actual ledger and
 /// current resident-adjusted allowance, then authenticates it before escape.
 pub fn try_reserve(used:&Arc<AtomicUsize>,available:usize,bytes:usize)->Option<Self>{
  used.try_update(Ordering::AcqRel,Ordering::Acquire,|n|n.checked_add(bytes).filter(|n|*n<=available)).ok()?;
  Some(Self{used:used.clone(),bytes})
 }
 pub fn bytes(&self)->usize{self.bytes}
 pub fn belongs_to(&self,used:&Arc<AtomicUsize>)->bool{Arc::ptr_eq(&self.used,used)}
 pub fn same_ledger(&self,other:&Self)->bool{Arc::ptr_eq(&self.used,&other.used)}
 pub fn move_bytes_to(&mut self,target:&mut Self,bytes:usize)->Result<(),Error>{
  if !Arc::ptr_eq(&self.used,&target.used){return Err(Error::Foreign);}
  if bytes>self.bytes{return Err(Error::Exceeds);}
  let next=target.bytes.checked_add(bytes).ok_or(Error::Overflow)?;
  self.bytes-=bytes;target.bytes=next;Ok(())
 }
 pub fn shrink_to(&mut self,bytes:usize)->Result<(),Error>{
  if bytes>self.bytes{return Err(Error::Grow);}
  let released=self.bytes-bytes;let previous=self.used.fetch_sub(released,Ordering::AcqRel);debug_assert!(previous>=released);self.bytes=bytes;Ok(())
 }
 /// Divide an exclusive paid owner without acquire/refund/re-reserve or cloning
 /// the credit. Every returned byte remains on the original real ledger.
 pub fn split_owned(&mut self,bytes:usize)->Result<Self,Error>{
  if bytes>self.bytes{return Err(Error::Exceeds);}
  self.bytes-=bytes;Ok(Self{used:self.used.clone(),bytes})
 }
}
impl Drop for CpuLease{fn drop(&mut self){let previous=self.used.fetch_sub(self.bytes,Ordering::AcqRel);debug_assert!(previous>=self.bytes);}}
const _:()=assert!(std::mem::size_of::<CpuLease>()==2*std::mem::size_of::<usize>());
