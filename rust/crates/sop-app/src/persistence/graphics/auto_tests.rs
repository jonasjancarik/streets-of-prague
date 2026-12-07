use super::*;

fn window(auto: &mut AutoTier, now: f64, ms: f64, work: Option<f64>) -> Option<Tier> {
    let mut next = None;
    for i in 0..60 {
        let at = now + f64::from(i) * ms;
        if let Some(work) = work { auto.work(work, at); }
        next = auto.record(ms, at, |_,_| false).or(next);
    }
    next
}

#[test]
fn source_auto_existing_slow_hitch_cap_and_work_windows_keep_exact_decisions() {
    // Same windows as scripts/check-graphics.mjs, without a renderer/clock fake.
    let mut auto = AutoTier::new(Tier::High, Tier::High);
    assert_eq!(window(&mut auto,1000.,35.,None),Some(Tier::Medium));
    auto.hold(4000.,4000.);
    assert_eq!(window(&mut auto,4000.,1.,None),None);
    assert_eq!(window(&mut auto,9000.,35.,None),Some(Tier::Low));
    let mut choppy = AutoTier::new(Tier::High,Tier::High);
    for (start,expected) in [(1000.,None),(4000.,Some(Tier::Medium))] {
        let mut next=None;
        for i in 0..60 { next=choppy.record(if i%6==0{120.}else{16.},start+f64::from(i)*34.,|_,_|false).or(next); }
        assert_eq!(next,expected);
    }
    let mut cap=AutoTier::new(Tier::High,Tier::High);
    for w in 0..4 { assert_eq!(window(&mut cap,1000.+f64::from(w*60)*33.,33.,Some(8.)),None); }
    assert_eq!((cap.capped(),cap.stuck()),(4,0));
    assert_eq!(window(&mut AutoTier::new(Tier::High,Tier::High),1000.,33.,Some(30.)),Some(Tier::Medium));
    assert_eq!(window(&mut AutoTier::new(Tier::High,Tier::High),1000.,70.,None),Some(Tier::Low));
}

#[test]
fn source_auto_retains_long_hitch_time_but_ignores_pauses_and_hold_work() {
    let mut auto=AutoTier::new(Tier::High,Tier::High);
    for i in 0..60 { assert_eq!(auto.record(1001.,f64::from(i)*1001.,|_,_|false),None); }
    assert_eq!((auto.sampled,auto.spent,auto.stalled),(0,0.,0.));
    // >250ms is absent from the trimmed mean but counts towards choppy time.
    for w in 0..2 {
        let now=100000.+f64::from(w)*4000.;
        assert_eq!(auto.record(500.,now,|_,_|false),None);
        assert_eq!(window(&mut auto,now+1.,16.,None),if w==0{None}else{Some(Tier::Medium)});
    }
    auto.hold(110000.,WARMUP_MS);
    auto.work(1.,110001.);
    assert_eq!(auto.working,0);
    auto.hold(110100.,1.);
    assert_eq!(auto.hold_until(),114000.);
    // Source has no paused parameter: rendered16ms intervals still count.
    assert_eq!(window(&mut auto,114000.,16.,None),None); // High retry still held.
    for value in [f64::NAN,f64::INFINITY,-1.] { assert_eq!(auto.record(value,200000.,|_,_|false),None); }
}

#[test]
fn source_auto_keeps_retry_backoff_ultra_once_target_reset_and_equivalent_steps() {
    let mut auto=AutoTier::new(Tier::High,Tier::Ultra);
    assert_eq!(window(&mut auto,1000.,16.,Some(8.)),Some(Tier::Ultra));
    assert_eq!(window(&mut auto,5000.,35.,Some(30.)),Some(Tier::High));
    assert_eq!(window(&mut auto,200000.,16.,Some(8.)),None); // Ultra failed once this visit.
    auto.target(1000./90.,210000.);
    assert_eq!(auto.failures,[0;5]);
    assert_eq!(auto.hold_until(),213000.);
    auto.target(TARGET_MS,214000.);
    assert_eq!(window(&mut auto,218000.,16.,Some(8.)),Some(Tier::Ultra));
    let mut retry=AutoTier::new(Tier::Medium,Tier::High);
    assert_eq!(window(&mut retry,1000.,35.,None),Some(Tier::Low));
    let first=retry.retry_at[rank(Tier::Medium)];
    assert_eq!(window(&mut retry,7000.,16.,None),None);
    assert_eq!(window(&mut retry,first,16.,None),Some(Tier::Medium));
    assert_eq!(window(&mut retry,first+4000.,35.,None),Some(Tier::Low));
    assert_eq!(retry.retry_at[rank(Tier::Medium)],first+4000.+59.*35.+240000.);
    let mut skip=AutoTier::new(Tier::High,Tier::High);
    let mut decision=None;
    for i in 0..60 { decision=skip.record(35.,1000.+f64::from(i)*35.,|a,b|b==Tier::High&&a==Tier::Medium); }
    assert_eq!(decision,Some(Tier::Low));
    let mut stuck=AutoTier::new(Tier::Lowest,Tier::High);
    for w in 0..5 { assert_eq!(window(&mut stuck,1000.+f64::from(w)*4000.,35.,None),None); }
    assert!(stuck.hint_due());
}

#[test]
fn source_auto_start_names_and_effective_row_equivalence_are_finite() {
    for (name,touch,expected) in [("intel gen-12lp",false,Tier::Lowest),("qualcomm adreno-6xx",true,Tier::Lowest),
        ("arm valhall",true,Tier::Low),("Adreno (TM) 650, or similar",true,Tier::Low),
        ("Intel(R) HD Graphics 630",false,Tier::Medium),("apple",true,Tier::High),
        ("nvidia ampere",false,Tier::High),("",true,Tier::Medium),("",false,Tier::High)] {
        assert_eq!(auto_start(name,touch),expected);
    }
    for a in ORDER { for b in ORDER { for xr in [false,true] { for webgpu in [false,true] {
        assert_eq!(same_settings(a,b,webgpu,xr,2.,Some(1.)),a==b);
    }}}}
    assert!(STATE_CPU_BYTES>=std::mem::size_of::<AutoTier>());
    assert_eq!(SORT_SCRATCH_BYTES,1440);
}
