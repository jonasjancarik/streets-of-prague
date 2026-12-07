//! Opt-in silent correctness scheduling; fixed dt/count/readiness stay in Main.
use std::time::Duration;
pub fn budget(requested:Option<u16>,scripted:bool,mute:bool)->Result<Duration,&'static str>{
    match requested{
        None=>Ok(Duration::from_millis(25)),
        Some(ms)if scripted&&mute&&(25..=250).contains(&ms)=>Ok(Duration::from_millis(u64::from(ms))),
        Some(_)=>Err("--test-step-budget-ms requires --scripted --mute and25..250ms"),
    }
}
#[cfg(test)]
mod tests{
    use super::*;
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
