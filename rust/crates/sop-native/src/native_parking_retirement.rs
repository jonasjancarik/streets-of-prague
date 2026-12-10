//! Preflight the logical DTO boundary before transferring the same car lease.
use sop_core::network::NetworkError;
use std::sync::atomic::{AtomicU64,Ordering};
pub(crate) struct Departure<'a>{revision:&'a AtomicU64,retire:Option<(&'a AtomicU64,u64,u64)>}
pub(super) fn prepare<'a>(row:Option<(usize,&'a AtomicU64)>,expected:usize,logical:bool,revision:&'a AtomicU64)->Result<Departure<'a>,NetworkError>{
    let retire=if logical {
        let (source,retired)=row.ok_or(NetworkError::Invalid("parked DTO retirement full ID"))?;
        if source!=expected||retired.load(Ordering::Acquire)!=0{return Err(NetworkError::Invalid("pavement current logical DTO row"));}
        let before=revision.load(Ordering::Acquire);
        let next=before.checked_add(1).ok_or(NetworkError::Limit("parked DTO revision"))?;
        Some((retired,before,next))
    }else{
        // A promoted Motion car's DTO was retired at promotion. A later
        // handback rebuild may omit that row entirely; no second retirement.
        if row.is_some_and(|(source,retired)|source!=expected||retired.load(Ordering::Acquire)==0){return Err(NetworkError::Invalid("pavement active car still has logical DTO"));}
        None
    };
    Ok(Departure{revision,retire})
}
impl Departure<'_>{
    pub(crate) fn commit(self)->Result<(),NetworkError>{
        if let Some((retired,before,next))=self.retire{
            if self.revision.load(Ordering::Acquire)!=before||retired.load(Ordering::Acquire)!=0{return Err(NetworkError::Invalid("pavement DTO changed after preflight"));}
            retired.store(next,Ordering::Release);self.revision.store(next,Ordering::Release);
        }Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn active_departure_after_bank_rebuild_does_not_retire_a_missing_dto(){
        let revision=AtomicU64::new(8);
        prepare(None,17,false,&revision).unwrap().commit().unwrap();
        assert_eq!(revision.load(Ordering::Acquire),8);
        assert!(prepare(None,17,true,&revision).is_err(),"logical full ID must still exist");
        let retired=AtomicU64::new(7);
        prepare(Some((17,&retired)),17,false,&revision).unwrap().commit().unwrap();
        assert_eq!(retired.load(Ordering::Acquire),7);
    }
    #[test]
    fn logical_departure_preflights_row_revision_and_duplicate_authority(){
        let revision=AtomicU64::new(3);let retired=AtomicU64::new(0);
        assert!(prepare(Some((17,&retired)),18,true,&revision).is_err());
        assert!(prepare(Some((17,&retired)),17,false,&revision).is_err(),"active and logical cannot coexist");
        let plan=prepare(Some((17,&retired)),17,true,&revision).unwrap();
        assert_eq!(retired.load(Ordering::Acquire),0,"preflight does not retire before transfer");
        plan.commit().unwrap();assert_eq!(retired.load(Ordering::Acquire),4);assert_eq!(revision.load(Ordering::Acquire),4);
        assert!(prepare(Some((17,&retired)),17,true,&revision).is_err());
        let fresh=AtomicU64::new(0);let plan=prepare(Some((17,&fresh)),17,true,&revision).unwrap();revision.store(5,Ordering::Release);
        assert!(plan.commit().is_err());assert_eq!(fresh.load(Ordering::Acquire),0);
        assert!(prepare(Some((17,&fresh)),17,true,&AtomicU64::new(u64::MAX)).is_err(),"overflow refuses before the lease moves");
    }
}
