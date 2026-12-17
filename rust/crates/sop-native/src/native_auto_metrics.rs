//! Actual submitted-frame timing, independent of optional debug profiling.
//! Its bounded event stream feeds the independently admitted Source Auto policy.
use anyhow::{Context as _, Result};
use sop_world::streaming::{Cache, TemporaryCpu};
use std::{mem::size_of, sync::{Arc, Mutex}, time::{Duration, Instant}};

const SAMPLES: usize = 120;
const CALLBACKS: usize = 120;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Context { pub device:u64, pub scene:u32, pub viewport:[u32;2] }
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Blocked { Ready, Loading, Hidden, Minimized, ManualQuality }
impl Blocked { fn name(self)->&'static str{match self{Self::Ready=>"ready",Self::Loading=>"loading",Self::Hidden=>"hidden",Self::Minimized=>"minimized",Self::ManualQuality=>"manual_quality"}} }
#[derive(Clone, Copy, Default)]
struct Sample { frame:u64, interval_ms:f64, cpu_ms:f64, queue_ms:f64, work_ms:f64 }
#[derive(Clone,Copy)]
pub(crate) enum Event { Frame{interval_ms:f64,busy:bool},Work(f64) }
const EVENTS:usize=SAMPLES+CALLBACKS;
struct State {
    watch:sop_app::persistence::graphics::auto::SlowWatch, slow:bool, watch_after:Instant,
    credit:TemporaryCpu,
    context:Option<Context>, blocked:Blocked, automatic:bool, epoch:u64, frame:u64,
    hold_until:Instant, skipped:bool, submitted:bool, latest:Option<Sample>,
    samples:[Sample;SAMPLES], count:usize, write:usize, pending:usize,
    completed:u64, stale:u64, full:u64,
    events:[Option<(Instant,Event)>;EVENTS],event_read:usize,event_count:usize,
}
struct Owner { state:Mutex<State> }
pub(crate) struct Metrics { owner:Arc<Owner> }
pub(crate) struct Frame {
    owner:Arc<Owner>, epoch:u64, frame:u64, began:Instant, interval_ms:f64, resolved:bool,busy:bool,
}
/// Same actual allocation remains funded even after Gpu/Cache drop. A discarded
/// wgpu callback drops this token and returns its slot; it never owns the device.
pub(crate) struct Completion { owner:Arc<Owner>, epoch:u64, sample:Sample, sent:Instant, done:bool }
pub(crate) const HEADER_BYTES:usize=size_of::<Option<Metrics>>()+size_of::<Option<TemporaryCpu>>();
// Arc's two counters, retained mutex/loan/ring, one frame-local guard and every
// admitted boxed FnOnce payload plus its trait-object entry before registration.
pub(crate) const CPU_BYTES:usize=size_of::<Owner>()+2*size_of::<usize>()+size_of::<Frame>()
    +CALLBACKS*(size_of::<Completion>()+size_of::<Box<dyn FnOnce()+Send>>());

impl State {
    fn event(&mut self,at:Instant,event:Event){
        // Consume fixed samples synchronously without filling the Auto ring.
        if !self.automatic {
            if at >= self.watch_after {
                match event {
                    Event::Frame{interval_ms,busy:false} => self.slow |= self.watch.record(interval_ms),
                    Event::Frame{busy:true,..} => (),
                    Event::Work(ms) => self.watch.work(ms),
                }
            }
            return;
        }
        if self.event_count==EVENTS{self.full=self.full.saturating_add(1);self.invalidate(at);return;}let i=(self.event_read+self.event_count)%EVENTS;self.events[i]=Some((at,event));self.event_count+=1;}
    fn clear(&mut self){self.watch.reset();self.slow=false;self.count=0;self.write=0;self.latest=None;self.submitted=false;self.skipped=false;self.events.fill(None);self.event_read=0;self.event_count=0;}
    fn invalidate(&mut self, now:Instant){self.epoch=self.epoch.checked_add(1).expect("frame timing epoch exhausted");self.clear();self.hold_until=now+Duration::from_secs(4);}
}
impl Metrics {
    pub(crate) fn new<T>(cache:&Cache<T>)->Result<Self>{
        let credit=cache.reserve_temporary_cpu(CPU_BYTES).context("bounded actual frame/Queue timing CPU credit")?;
        Ok(Self{owner:Arc::new(Owner{state:Mutex::new(State{watch:Default::default(),slow:false,watch_after:Instant::now(),credit,context:None,blocked:Blocked::Loading,automatic:true,epoch:0,frame:0,
            hold_until:Instant::now(),skipped:false,submitted:false,latest:None,samples:[Sample::default();SAMPLES],count:0,write:0,pending:0,completed:0,stale:0,full:0,events:[None;EVENTS],event_read:0,event_count:0})})})
    }
    /// Existing incoming Cache boundary: prepay the SAME allocation and all its
    /// bounded pending callbacks before releasing its previous ledger receipt.
    pub(crate) fn handoff<T>(&self,cache:&Cache<T>)->Result<Option<TemporaryCpu>>{
        let s=self.owner.state.lock().unwrap();
        if cache.owns_temporary_cpu(&s.credit){return Ok(None);}
        Ok(Some(cache.reserve_temporary_cpu(CPU_BYTES).context("incoming Cache retained frame timing/callback credit")?))
    }
    pub(crate) fn rebind(&self,credit:TemporaryCpu){
        assert_eq!(credit.bytes(),CPU_BYTES,"prepaid actual frame timing handoff");
        self.owner.state.lock().unwrap().credit=credit;
    }
    #[cfg(test)]
    pub(crate) fn begin(&self,context:Context,blocked:Blocked,began:Instant,interval_ms:f64)->Frame{
        self.begin_source(context,blocked,began,interval_ms,false,true)
    }
    pub(crate) fn begin_source(&self,context:Context,blocked:Blocked,began:Instant,interval_ms:f64,busy:bool,automatic:bool)->Frame{
        let mut s=self.owner.state.lock().unwrap();
        if s.context!=Some(context)||s.blocked!=blocked{s.invalidate(began);s.context=Some(context);s.blocked=blocked;}
        if s.automatic != automatic {
            // Retire old mode callbacks by epoch. The quality policy and
            // existing visibility warmup retain their original deadlines.
            s.epoch=s.epoch.checked_add(1).expect("frame timing epoch exhausted");
            s.clear();
            s.automatic=automatic;
        }
        s.frame=s.frame.checked_add(1).expect("frame timing sequence exhausted");
        // ACKs normally arrive on the next poll. Keep their genuine completed
        // frame ID; never substitute a pending frame's latency or an FPS guess.
        s.submitted=false;
        let busy = std::mem::take(&mut s.skipped) || busy;
        Frame{owner:self.owner.clone(),epoch:s.epoch,frame:s.frame,began,interval_ms,resolved:false,busy}
    }
    pub(crate) fn settle_manual(&self){
        let mut s=self.owner.state.lock().unwrap();
        s.watch.reset();
        s.slow=false;
        s.watch_after=Instant::now()+Duration::from_secs(3);
    }
    pub(crate) fn take_slow(&self)->bool {
        std::mem::take(&mut self.owner.state.lock().unwrap().slow)
    }
    pub(crate) fn drain(&self,mut visit:impl FnMut(u64,Instant,Event)){let mut s=self.owner.state.lock().unwrap();while s.event_count>0{let i=s.event_read;let (at,event)=s.events[i].take().expect("funded timing event");s.event_read=(i+1)%EVENTS;s.event_count-=1;visit(s.epoch,at,event);}}
    pub(crate) fn block(&self,blocked:Blocked){let mut s=self.owner.state.lock().unwrap();s.invalidate(Instant::now());s.blocked=blocked;}
    // The profile can observe a real ACK that arrived during a deferred
    // redraw. Include its own capture index to distinguish repeated reads.
    pub(crate) fn ack(&self, epoch:u64, frame:u64)->Option<f64> {
        let s=self.owner.state.lock().unwrap();
        if s.epoch!=epoch { return None; }
        s.samples[..s.count].iter().find(|m|m.frame==frame).map(|m|m.queue_ms)
    }
    pub(crate) fn latest_ack(&self) -> Option<(u64, f64)> {
        self.owner.state.lock().unwrap().latest.map(|m| (m.frame, m.queue_ms))
    }
    pub(crate) fn status(&self,current:Context,allowed:bool)->serde_json::Value{
        let s=self.owner.state.lock().unwrap();let now=Instant::now();
        let active=allowed&&s.context==Some(current)&&s.submitted&&s.blocked==Blocked::Ready&&now>=s.hold_until;
        let latest=active.then_some(s.latest).flatten();
        serde_json::json!({"policy_input":true,"active":active,"blocked":s.blocked.name(),
            "epoch":s.epoch,"device":s.context.map(|c|c.device),"scene":s.context.map(|c|c.scene),
            "viewport":s.context.map(|c|c.viewport),"hold_ms":s.hold_until.saturating_duration_since(now).as_secs_f64()*1000.,
            "pending_callbacks":s.pending,"callback_limit":CALLBACKS,"retained_cpu_bytes":s.credit.bytes(),"current_capture_frame":s.frame,
            "sample_count":if active{s.count}else{0},"completed":s.completed,"stale":s.stale,"capacity_refusals":s.full,
            "latest":latest.map(|m|serde_json::json!({"frame":m.frame,"interval_ms":m.interval_ms,"cpu_to_submit_ms":m.cpu_ms,"submit_to_ack_ms":m.queue_ms,"work_ms":m.work_ms}))})
    }
}
impl Drop for Metrics {fn drop(&mut self){let mut s=self.owner.state.lock().unwrap();s.invalidate(Instant::now());s.blocked=Blocked::Loading;}}
impl Frame {
    /// A known preparation retry is neither a draw nor a lifecycle change.
    /// Keep genuine pending callbacks. The next interval includes a partial
    /// redraw attempt, so mark it busy for the Source interval policy too.
    pub(crate) fn preparing(mut self) {
        self.resolved = true;
        let mut s = self.owner.state.lock().unwrap();
        if s.epoch == self.epoch && s.frame == self.frame && s.blocked == Blocked::Ready {
            s.skipped = true;
        }
    }

    /// Call ONLY immediately after the draw's actual queue.submit, before
    /// surface present/diagnostic JSON. The returned token must be registered
    /// with that Queue's on_submitted_work_done, never against earlier work.
    pub(crate) fn submitted(mut self,sent:Instant)->Option<Completion>{
        self.resolved=true;
        let mut s=self.owner.state.lock().unwrap();
        if s.epoch!=self.epoch||s.frame!=self.frame||s.blocked!=Blocked::Ready||sent<s.hold_until
            ||!self.interval_ms.is_finite()||self.interval_ms<0.{return None;}
        let cpu_ms=sent.checked_duration_since(self.began)?.as_secs_f64()*1000.;
        if s.pending==CALLBACKS{s.full=s.full.saturating_add(1);return None;}
        s.pending+=1;s.submitted=true;
        s.event(self.began,Event::Frame{interval_ms:self.interval_ms,busy:self.busy});
        Some(Completion{owner:self.owner.clone(),epoch:self.epoch,sample:Sample{frame:self.frame,interval_ms:self.interval_ms,cpu_ms,..Default::default()},sent,done:false})
    }
}
impl Drop for Frame {
    fn drop(&mut self){
        if !self.resolved{
            let mut s=self.owner.state.lock().unwrap();
            if s.epoch==self.epoch&&s.frame==self.frame{s.invalidate(self.began);}
        }
    }
}
impl Completion {
    pub(crate) fn identity(&self)->(u64,u64){(self.epoch,self.sample.frame)}
    pub(crate) fn complete(mut self,now:Instant){
        let mut s=self.owner.state.lock().unwrap();self.done=true;s.pending-=1;
        if s.epoch!=self.epoch||s.blocked!=Blocked::Ready||now<s.hold_until{s.stale=s.stale.saturating_add(1);return;}
        let Some(elapsed)=now.checked_duration_since(self.sent)else{s.stale=s.stale.saturating_add(1);return;};
        self.sample.queue_ms=elapsed.as_secs_f64()*1000.;self.sample.work_ms=self.sample.cpu_ms.max(self.sample.queue_ms);
        s.event(now,Event::Work(self.sample.work_ms));
        let at=s.write;s.samples[at]=self.sample;s.write=(at+1)%SAMPLES;s.count=(s.count+1).min(SAMPLES);s.completed=s.completed.saturating_add(1);
        if s.latest.is_none_or(|old|self.sample.frame>=old.frame){s.latest=Some(self.sample);}
    }
}
impl Drop for Completion {
    fn drop(&mut self){if !self.done{let mut s=self.owner.state.lock().unwrap();s.pending-=1;s.stale=s.stale.saturating_add(1);}}
}

#[cfg(test)]
mod tests{
    use super::*;
    fn cache(bytes:usize)->Cache<()>{Cache::new(sop_world::streaming::Budget{tiles:1,jobs:1,cpu_bytes:bytes,gpu_bytes:1}).unwrap()}
    fn context()->Context{Context{device:1,scene:7,viewport:[960,640]}}
    fn ready(metrics:&Metrics,at:Instant)->Instant{drop(metrics.begin(context(),Blocked::Ready,at,16.));at+Duration::from_secs(5)}
    #[test]
    fn actual_frame_callbacks_are_ordered_by_ack_and_stale_or_no_submit_is_not_work(){
        println!("actual retained+callback CPU quote={CPU_BYTES}B, headers={HEADER_BYTES}B, callbacks={CALLBACKS}");
        let c=cache(CPU_BYTES);let metrics=Metrics::new(&c).unwrap();let now=ready(&metrics,Instant::now());
        let first=metrics.begin(context(),Blocked::Ready,now,16.).submitted(now+Duration::from_millis(6)).unwrap();
        let second=metrics.begin(context(),Blocked::Ready,now+Duration::from_millis(16),16.).submitted(now+Duration::from_millis(22)).unwrap();
        second.complete(now+Duration::from_millis(27));first.complete(now+Duration::from_millis(32));
        {let s=metrics.owner.state.lock().unwrap();assert_eq!((s.count,s.pending,s.completed),(2,0,2));assert_eq!(s.samples[0].work_ms,6.);assert_eq!(s.samples[1].work_ms,26.);assert_eq!(s.latest.unwrap().frame,3);}
        let mut events=Vec::new();metrics.drain(|_,_,event|events.push(event));assert_eq!(events.len(),4);
        assert!(matches!(events[0],Event::Frame{interval_ms:16.,busy:false}));assert!(matches!(events[1],Event::Frame{interval_ms:16.,busy:false}));
        assert!(matches!(events[2],Event::Work(6.)));assert!(matches!(events[3],Event::Work(26.)));
        let busy=metrics.begin_source(context(),Blocked::Ready,now+Duration::from_millis(32),16.,true,true).submitted(now+Duration::from_millis(33)).unwrap();busy.complete(now+Duration::from_millis(35));
        let mut count=0;metrics.drain(|_,_,event|{if matches!(event,Event::Frame{busy:true,..}){count+=1;}});assert_eq!(count,1,"busy is a skip input, not a visibility/load epoch reset");
        let hidden=metrics.status(context(),false);assert_eq!(hidden["active"],false);assert_eq!(hidden["sample_count"],0);assert!(hidden["latest"].is_null());
        drop(metrics.begin(context(),Blocked::Ready,now+Duration::from_millis(40),16.));
        let s=metrics.owner.state.lock().unwrap();assert_eq!(s.count,0);assert!(s.latest.is_none());assert!(!s.submitted);
    }
    #[test]
    fn fixed_timing_rolls_without_auto_overflow_or_cross_mode_work() {
        let c = cache(CPU_BYTES);
        let metrics = Metrics::new(&c).unwrap();
        let now = ready(&metrics,Instant::now());
        let fixed = |at| metrics.begin_source(context(),Blocked::Ready,at,16.,false,false);
        for i in 0..600 {
            let at = now+Duration::from_millis(i*16);
            fixed(at).submitted(at).unwrap().complete(at+Duration::from_millis(8));
        }
        let status = metrics.status(context(),true);
        assert_eq!(status["completed"],600);
        assert_eq!(status["capacity_refusals"],0);
        assert_eq!(metrics.latest_ack().unwrap().1,8.);
        metrics.drain(|_,_,_|panic!("fixed sample entered Auto"));
        let at = now+Duration::from_secs(10);
        let old = fixed(at).submitted(at).unwrap();
        let auto = metrics.begin(context(),Blocked::Ready,at,16.).submitted(at).unwrap();
        old.complete(at+Duration::from_millis(45));
        assert!(metrics.latest_ack().is_none());
        auto.complete(at+Duration::from_millis(47));
        let mut events=Vec::new();
        metrics.drain(|_,_,event| events.push(event));
        assert_eq!(events.len(),2);
        assert!(matches!(events[0],Event::Frame{busy:false,..}));
        assert!(matches!(events[1],Event::Work(ms) if ms == 47.));
    }

    #[test]
    fn retries_do_not_sample_or_discard_submitted_work() {
        let c=cache(CPU_BYTES);
        let metrics=Metrics::new(&c).unwrap();
        let now=ready(&metrics,Instant::now());
        let earlier=metrics.begin(context(),Blocked::Ready,now,17.).submitted(now).unwrap();
        for ms in 1..=12 {
            metrics.begin(context(),Blocked::Ready,now+Duration::from_millis(ms),1.).preparing();
        }
        earlier.complete(now+Duration::from_millis(13));
        let next=now+Duration::from_millis(14);
        metrics.begin(context(),Blocked::Ready,next,2.).submitted(next).unwrap().complete(next);
        let later=now+Duration::from_millis(32);
        metrics.begin(context(),Blocked::Ready,later,18.).submitted(later).unwrap().complete(later);
        let mut frames=Vec::new();
        metrics.drain(|_,_,event|if let Event::Frame{interval_ms,busy}=event {frames.push((interval_ms,busy))});
        assert_eq!(frames,[(17.,false),(2.,true),(18.,false)]);
        let s=metrics.owner.state.lock().unwrap();
        assert_eq!((s.completed,s.stale,s.count),(3,0,3));
    }

    #[test]
    fn actual_frame_epoch_visibility_and_callback_limit_keep_payment_until_last_drop(){
        let c=cache(CPU_BYTES);let metrics=Metrics::new(&c).unwrap();let now=ready(&metrics,Instant::now());
        let mut tokens=Vec::new();for i in 0..CALLBACKS{tokens.push(metrics.begin(context(),Blocked::Ready,now+Duration::from_millis(i as u64),16.).submitted(now+Duration::from_millis(i as u64+1)).unwrap());}
        assert!(metrics.begin(context(),Blocked::Ready,now+Duration::from_secs(1),16.).submitted(now+Duration::from_secs(1)).is_none());
        drop(metrics.begin(context(),Blocked::Hidden,now+Duration::from_secs(2),16.));
        {let s=metrics.owner.state.lock().unwrap();assert_eq!(s.pending,CALLBACKS);assert_eq!(s.full,1);assert_eq!(s.count,0);}
        tokens.pop().unwrap().complete(now+Duration::from_secs(3));assert_eq!(metrics.owner.state.lock().unwrap().stale,1);
        drop(metrics);assert_eq!(c.counts().cpu_bytes,CPU_BYTES);drop(tokens);assert_eq!(c.counts().cpu_bytes,0);
    }
    #[test]
    fn actual_frame_cache_handoff_refuses_short_credit_and_retains_all_pending_callbacks(){
        let old=cache(CPU_BYTES);let metrics=Metrics::new(&old).unwrap();let now=ready(&metrics,Instant::now());
        let callback=metrics.begin(context(),Blocked::Ready,now,16.).submitted(now).unwrap();
        let short=cache(CPU_BYTES-1);assert!(metrics.handoff(&short).is_err());assert_eq!(old.counts().cpu_bytes,CPU_BYTES);
        let next=cache(CPU_BYTES);let candidate=metrics.handoff(&next).unwrap().unwrap();assert_eq!(next.counts().cpu_bytes,CPU_BYTES);
        drop(candidate);assert_eq!(next.counts().cpu_bytes,0);
        metrics.rebind(metrics.handoff(&next).unwrap().unwrap());assert_eq!(old.counts().cpu_bytes,0);assert!(metrics.handoff(&next).unwrap().is_none());
        let mut changed=context();changed.scene+=1;changed.device+=1;changed.viewport=[800,600];
        drop(metrics.begin(changed,Blocked::Ready,now+Duration::from_secs(1),16.));
        drop(metrics);assert_eq!(next.counts().cpu_bytes,CPU_BYTES);callback.complete(now+Duration::from_secs(2));assert_eq!(next.counts().cpu_bytes,0);
    }
}
