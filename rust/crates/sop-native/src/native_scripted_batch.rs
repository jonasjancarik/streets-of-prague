//! Scripted receipt selection and silent scheduling; dt/count/readiness stay in Main.
use std::time::Duration;

// Re-query the post-tick ground at proposed foot positions on a single
// scripted step. These observations cannot attribute a Rapier correction
// or a mid-tick support change, and never decide or retry a move.
pub fn foot_probes(
    game: &sop_core::play::Game,
    world: &impl sop_core::play::Ground,
    before: [f64; 2],
    dt: f64,
) -> serde_json::Value {
    let w = &game.walker;
    let view = game.walker_support.view(world);
    let sample = |from: [f64; 2], [x, y]: [f64; 2]| {
        let stencil = [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]]
            .map(|[dx, dy]| {
                let (a, b) = (x + dx, y + dy);
                if !world.ready(a, b) {
                    return None;
                }
                Some((world.walker_cell_at(a, b, view.level, view.height), world.doorstep_at(a, b)))
            });
        let fence = w.fence_from(world, view.level == sop_core::support::ROOFTOP,
            from, [x, y], game.walker_support.height).ok();
        serde_json::json!({"point":[x,y],"cell_doorstep":stencil,"fence":fence})
    };
    let after_x = [w.x, before[1]];
    serde_json::json!({
        "from": before, "to": [w.x,w.y], "level":view.level, "height":view.height,
        "x":sample(before, [before[0]+w.vx*dt,before[1]]),
        "y":sample(after_x, [w.x,before[1]+w.vy*dt]),
    })
}

/// A blocked pad_step already polled the input before its support check.
/// Poll an identical retry with zero elapsed time so a release still works
/// but neither camera travel nor menu repeat gets an extra frame.
#[derive(Default)]
pub struct PadClock(Option<(u32,sop_app::gamepad::Raw,bool,f64)>);
impl PadClock {
    pub fn sample(&mut self,epoch:u32,raw:Option<sop_app::gamepad::Raw>,focused:bool,dt:f64)->f64{
        let current=raw.map(|sample|(epoch,sample,focused,dt));
        let retry=current.is_some() && self.0==current;
        self.0=current;
        if retry {0.} else {dt}
    }
    pub fn complete(&mut self){self.0=None;}
}
/// Internal Status phases, measured only when the scripted caller requests it.
/// None means an early refusal returned before that phase actually ran.
#[derive(Default)]
pub struct StatusTiming {
    pub refresh: Option<Duration>,
    pub projection: Option<Duration>,
}
#[derive(Default,serde::Serialize)]
pub struct QueuePolling {
    pub attempts: u64,
    pub redraws: u64,
    pub poll_only: u64,
}
impl QueuePolling {
    pub fn record(&mut self,poll_only:bool)->bool{
        self.attempts=self.attempts.saturating_add(1);
        if poll_only{self.poll_only=self.poll_only.saturating_add(1);}else{self.redraws=self.redraws.saturating_add(1);}
        !poll_only
    }
}
pub fn queue_poll_only(scripted:bool,mute:bool,limited:bool,submitted:bool,lost:bool,baseline_redraw:bool)->bool{
    scripted&&mute&&limited&&submitted&&!lost&&!baseline_redraw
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
    fn held_pad_retries_advance_the_lens_once_per_completed_tick() {
        use sop_app::gamepad::{Raw,State};
        let mut clock=PadClock::default();
        let mut pad=State::default();
        let raw=Some(Raw{axes:[0.,0.,0.,1.],..Default::default()});
        let mut zoom=1.;
        for retries in [0,4,0,9] {
            for _ in 0..=retries {
                zoom*=pad.poll(raw,true,false,false,clock.sample(3,raw,true,1./60.)).zoom;
            }
            clock.complete();
        }
        assert!((zoom-0.08f64.exp()).abs()<1e-12);
        assert_eq!(clock.sample(3,raw,true,0.01),0.01);
        assert_eq!(clock.sample(3,raw,true,0.01),0.);
        assert_eq!(clock.sample(4,raw,true,0.01),0.01);
        assert_eq!(clock.sample(4,raw,false,0.01),0.01);
        assert_eq!(clock.sample(4,None,false,0.01),0.01);
    }
    #[test]
    fn submitted_queue_poll_keeps_unsubmitted_recovery_and_baseline_redraw(){
        assert!(queue_poll_only(true,true,true,true,false,false));
        for facts in [(false,true,true,true,false,false),(true,false,true,true,false,false),(true,true,false,true,false,false),(true,true,true,false,false,false),(true,true,true,true,true,false),(true,true,true,true,false,true)]{
            assert!(!queue_poll_only(facts.0,facts.1,facts.2,facts.3,facts.4,facts.5));
        }
        let mut counters=QueuePolling::default();
        assert!(!counters.record(true));assert!(counters.record(false));
        assert_eq!((counters.attempts,counters.poll_only,counters.redraws),(2,1,1));
    }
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
