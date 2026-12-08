//! Scripted receipt selection and silent scheduling; dt/count/readiness stay in Main.
use std::time::Duration;
/// Internal Status phases, measured only when the scripted caller requests it.
/// None means an early refusal returned before that phase actually ran.
#[derive(Default)]
pub struct StatusTiming {
    pub refresh: Option<Duration>,
    pub projection: Option<Duration>,
}
// An explicit count1 requests the existing structured receipt without opting
// into multiple steps, a silent renderer mode, or a larger event-turn budget.
pub fn structured(explicit_count:bool,count:u16,render_limit:bool,pad:bool)->bool{
    explicit_count||count>1||render_limit||pad
}
pub fn budget(requested:Option<u16>,scripted:bool,mute:bool)->Result<Duration,&'static str>{
    match requested{
        None=>Ok(Duration::from_millis(25)),
        Some(ms)if scripted&&mute&&(25..=250).contains(&ms)=>Ok(Duration::from_millis(u64::from(ms))),
        Some(_)=>Err("--test-step-budget-ms requires --scripted --mute and25..250ms"),
    }
}
// This only selects normal test-window presentation cadence. Queue ACK,
// preparation events, required-page work and fixed simulation are not gated.
pub fn presentation_settled(started:bool,lifecycle_pending:bool,required_missing:usize)->bool{
    started && !lifecycle_pending && required_missing==0
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn explicit_one_receipt_preserves_legacy_and_default_unmuted_budget(){
        assert!(structured(true,1,false,false));
        assert!(!structured(false,1,false,false));
        assert!(structured(true,2,false,false));
        assert!(structured(false,1,true,false));
        assert!(structured(false,1,false,true));
        assert_eq!(budget(None,true,false).unwrap(),Duration::from_millis(25));
        assert!(budget(Some(25),true,false).is_err());
    }
    #[test]
    fn presentation_limit_ignores_only_optional_work(){
        // R220: thirteen coarse pages of thirteen wanted and one optional job.
        // Optional job/coarse counts are deliberately not admission inputs.
        assert!(presentation_settled(true,false,0));
        assert!(!presentation_settled(false,false,0));
        assert!(!presentation_settled(true,true,0));
        for missing in [1,5,usize::MAX]{assert!(!presentation_settled(true,false,missing));}
    }
    #[test]
    fn silent_batch_budget_keeps_default_and_refuses_unqualified_requests(){
        assert_eq!(budget(None,false,false).unwrap(),Duration::from_millis(25));
        assert_eq!(budget(Some(25),true,true).unwrap(),Duration::from_millis(25));
        assert_eq!(budget(Some(250),true,true).unwrap(),Duration::from_millis(250));
        for ms in [0,24,251,u16::MAX]{assert!(budget(Some(ms),true,true).is_err());}
        assert!(budget(Some(250),false,true).is_err());
        assert!(budget(Some(250),true,false).is_err());
    }
}
