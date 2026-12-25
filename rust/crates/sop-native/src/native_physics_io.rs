//! R1 worker envelopes retain their reservation through event/stale completion.
use crate::{Event, native_physics_main, profiling::TrackedAssets};
use anyhow::Result;
use crate::native_urgent::Urgent;
use sop_world::{
    AssetSource,
    streaming::{TemporaryCpu, Ticket},
    tile_job::PreparedTile,
};
use std::{sync::Arc, time::Instant};
use winit::event_loop::EventLoopProxy;

// The per-file R1 limit is for tile metadata and geometry. The map-wide
// sign catalogue and the authenticated passage banks have their own
// bounded decoders and separate owner accounting.
fn input_limit(path: &str) -> usize {
    use sop_world::{passages, tile_job::physics_budget};
    match path {
        p if p.starts_with("tiles/") && p.ends_with(".passages.bin.gz") => passages::PACKED_LIMIT,
        p if p.starts_with("tiles/") && p.ends_with(".passages.json.gz") => passages::ENCODED_LIMIT,
        _ => physics_budget::source_input_limit(path),
    }
}

pub struct Capped<'a>(pub &'a TrackedAssets);
#[allow(clippy::too_many_arguments,reason="same Native seed with an owned validated work descriptor")]
pub async fn load_seed(
    index: Arc<sop_world::MapIndex>,
    data: &TrackedAssets,
    assets: &TrackedAssets,
    at: [f64; 2],
    facades: Option<&crate::assets::Assets>,
    requested: bool,
    standing:sop_world::standing_trees::Request,
    shell:sop_world::building_shell::Request,
    ground_work:sop_world::ground_work::Profile,
) -> Result<(sop_app::mvp::Mvp, PreparedTile)> {
    let assets = &Urgent(assets);
    let facades = facades.map(Urgent);
    let facades = facades.as_ref();
    let overhead_windows = crate::streaming::overhead_windows();
    if data.inner.dynamic_country().is_some(){
        let home=sop_world::streaming::Coverage::new(&index).at(at).ok_or_else(||anyhow::anyhow!("initial position outside actual country domain"))?;
        // This is the existing one-home cold Source worker recipe, before
        // Streaming/actors exist; generation borrows up to one third before geometry starts.
        let scope=data.inner.scoped_country(index.clone(),home,Arc::new(std::sync::atomic::AtomicBool::new(false)),crate::assets::dynamic_country::Credit::Initial(sop_world::tile_job::physics_budget::WorkerBudget::Maximum))?;
        let bounded=CountryCapped{scope:&scope,trace:&data.trace};
        return sop_app::mvp::load_streamed_from_index(index,&Urgent(&bounded),assets,at,facades,true,requested,standing,shell,ground_work,overhead_windows).await;
    }
    if requested {
        sop_app::mvp::load_streamed_from_index(
            index,
            &Urgent(&Capped(data)),
            assets,
            at,
            facades,
            true,
            true,
            standing,shell,ground_work,overhead_windows,
        )
        .await
    } else {
        sop_app::mvp::load_streamed_from_index(index,&Urgent(data), assets, at, facades, true,false,standing,shell,ground_work,overhead_windows).await
    }
}
impl AssetSource for Capped<'_> {
    fn countryside(&self)->Option<Arc<sop_world::countryside::Extent>>{self.0.countryside()}
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        let began = Instant::now();
        let tile_json = path.starts_with("tiles/") && path.ends_with(".json");
        let result = self
            .0
            .inner
            .read_bounded(path, input_limit(path))
            .await;
        self.0.trace.span(
            format!("r1:{path}"),
            began,
            result.as_ref().ok().map(Vec::len),
        );
        let bytes = result?;
        anyhow::ensure!(
            !tile_json || !bytes.starts_with(&[0x1f, 0x8b, 8]),
            "R1 tile metadata requires bounded actual plain JSON"
        );
        Ok(bytes)
    }
    async fn read_optional(&self, path: &str) -> Result<Option<Vec<u8>>> {
        match self.read(path).await {
            Ok(v) => Ok(Some(v)),
            Err(e) if crate::assets::missing(&e, false) => Ok(None),
            Err(e) => Err(e),
        }
    }
}
pub struct TileFinished {
    pub ticket: Ticket,
    pub result: Result<PreparedTile, String>,
    permit: PublicationPermit,
    map_scope:Option<Arc<native_physics_main::MapScope>>,
    retry_scope:Option<Arc<TemporaryCpu>>,
}
enum PublicationPermit {
    Worker(TemporaryCpu),
    Joined(TemporaryCpu),
    Retained(sop_world::streaming::RetainedPermit),
    Dual { worker: TemporaryCpu, retained: sop_world::streaming::RetainedPermit },
}
impl TileFinished {
    /// Only after the builder has joined, its scratch and inputs are gone,
    /// and the host has exclusive ownership of the actual worker loan. The
    /// charged payload continues to travel with its ticket until admission.
    pub(super) fn joined_build(
        ticket: Ticket,
        result: Result<PreparedTile, String>,
        mut loan: TemporaryCpu,
        map_scope: Option<Arc<native_physics_main::MapScope>>,
    ) -> Self {
        if let Ok(p) = &result
            && loan.shrink_to(p.cpu_budget_bytes).is_ok()
        {
            return Self { ticket, result, permit: PublicationPermit::Joined(loan),
                map_scope, retry_scope: None };
        }
        Self::new_with_scope(ticket, result, loan, map_scope)
    }

    pub fn new_dual_with_scope(ticket:Ticket,result:Result<PreparedTile,String>,worker:TemporaryCpu,retained:sop_world::streaming::RetainedPermit,map_scope:Option<Arc<native_physics_main::MapScope>>,scope:Arc<TemporaryCpu>)->Self{
        Self{ticket,result,permit:PublicationPermit::Dual{worker,retained},map_scope,retry_scope:Some(scope)}
    }
    pub fn new_retained_with_scope(result:Result<PreparedTile,String>,permit:sop_world::streaming::RetainedPermit,map_scope:Option<Arc<native_physics_main::MapScope>>,scope:Arc<TemporaryCpu>)->Self{
        Self{ticket:permit.ticket(),result,permit:PublicationPermit::Retained(permit),map_scope,retry_scope:Some(scope)}
    }
    #[allow(dead_code,reason="Legacy envelope without shared-map context remains available")]
    pub fn new(ticket: Ticket, result: Result<PreparedTile, String>, permit: TemporaryCpu) -> Self {
        Self::new_with_scope(ticket,result,permit,None)
    }
    pub fn new_with_scope(ticket:Ticket,result:Result<PreparedTile,String>,permit:TemporaryCpu,map_scope:Option<Arc<native_physics_main::MapScope>>)->Self {
        Self {
            ticket,
            result,
            permit:PublicationPermit::Worker(permit),
            map_scope,
            retry_scope:None,
        }
    }
    pub fn publish(self, cache: &mut sop_world::streaming::Cache<PreparedTile>) -> (Ticket, bool) {
        let _retry_scope=self.retry_scope;
        let _map_scope=self.map_scope;
        if _map_scope.as_ref().is_some_and(|scope|!scope.uses_cache(cache)) {
            // Destroy the actual stale payload while both reservations remain.
            drop(self.result);drop(self.permit);return(self.ticket,false);
        }
        // Unjoined worker/input envelopes keep their conservative overlap.
        // A measured retained retry instead transfers its authenticated charge;
        // both retain payload/metadata scope through stale/refused destruction.
        let result=self.result.map(|p|{let bytes=p.cpu_budget_bytes;(p,bytes)});
        let accepted=match self.permit{
            PublicationPermit::Worker(permit)=>publish_with_permit(cache,self.ticket,result,permit),
            PublicationPermit::Joined(permit)=>cache.finish_prepared(self.ticket,result.map_err(anyhow::Error::msg),permit),
            PublicationPermit::Retained(permit)=>cache.finish_reserved(self.ticket,result.map_err(anyhow::Error::msg),permit),
            PublicationPermit::Dual{worker,retained}=>publish_with_dual_permits(cache,self.ticket,result,worker,retained),
        };
        (self.ticket, accepted)
    }
}
fn publish_with_dual_permits<T>(cache:&mut sop_world::streaming::Cache<T>,ticket:Ticket,result:Result<(T,usize),String>,worker:TemporaryCpu,retained:sop_world::streaming::RetainedPermit)->bool{
    if !cache.owns_temporary_cpu(&worker){drop(result);drop(retained);drop(worker);return false;}
    // The real worker stays charged through exact retained admission OR all
    // stale/refused/cancelled payload destruction. Only output credit transfers.
    let accepted=cache.finish_reserved(ticket,result.map_err(anyhow::Error::msg),retained);
    drop(worker);accepted
}
#[cfg(feature="rapier-physics")]
pub fn start_cook(
    work: native_physics_main::Work,
    runtime: &tokio::runtime::Runtime,
    proxy: &EventLoopProxy<Event>,
) {
    let proxy = proxy.clone();
    let key = work.key();
    runtime.spawn(async move {
        match tokio::task::spawn_blocking(move || work.prepare()).await {
            Ok(done) => {
                let _ = proxy.send_event(Event::PhysicsCook(Box::new(done)));
            }
            Err(e) => {
                let _ = proxy.send_event(Event::PhysicsCookFailed(
                    key,
                    format!("R1 cook worker: {e}"),
                ));
            }
        }
    });
}
#[cfg(not(feature="rapier-physics"))]
pub fn start_cook(work:native_physics_main::Work,_runtime:&tokio::runtime::Runtime,_proxy:&EventLoopProxy<Event>){match work {}}
fn publish_with_permit<T>(
    cache: &mut sop_world::streaming::Cache<T>,
    ticket: Ticket,
    result: Result<(T, usize), String>,
    permit: TemporaryCpu,
) -> bool {
    let accepted = cache.finish(ticket, result.map_err(anyhow::Error::msg));
    drop(permit);
    accepted
}
pub type Cancel = Arc<std::sync::atomic::AtomicBool>;
/// Same actual R1 plain-input caps over a borrowed country generation scope.
pub struct CountryCapped<'a>{pub scope:&'a crate::assets::dynamic_country::Scoped<'a>,pub trace:&'a crate::profiling::Trace}
impl AssetSource for CountryCapped<'_>{
 fn countryside(&self)->Option<Arc<sop_world::countryside::Extent>>{self.scope.countryside()}
 async fn read(&self,path:&str)->Result<Vec<u8>>{
  let begin=Instant::now();let json=path.starts_with("tiles/")&&path.ends_with(".json");let result=self.scope.read_bounded(path,input_limit(path)).await;
  self.trace.span(format!("country-source:{path}"),begin,result.as_ref().ok().map(Vec::len));let b=result?;anyhow::ensure!(!json||!b.starts_with(&[31,139,8]),"country Source metadata plain JSON");Ok(b)
 }
 async fn read_optional(&self,path:&str)->Result<Option<Vec<u8>>>{match self.read(path).await{Ok(b)=>Ok(Some(b)),Err(e) if crate::assets::missing(&e, false)=>Ok(None),Err(e)=>Err(e)}}
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::{Budget, Cache, Demand, TileId};
    #[test]
    fn survey_files_have_their_own_read_limits() {
        assert!(input_limit("traffic-signs.json") >= 2_632_292);
        assert!(input_limit("tiles/76_39.passages.bin.gz") >= 38_833_600);
        for path in ["tiles/76_39.json", "tiles/76_39.ipr.bin.gz", "other.passages.bin.gz"] {
            assert_eq!(input_limit(path), sop_world::tile_job::physics_budget::READ_BYTES);
        }
    }
    #[test]
    fn dual_publication_preserves_actual_output_credit_stale_cancel_and_foreign_guards() {
        use std::sync::atomic::{AtomicUsize,Ordering};
        struct Payload(Arc<AtomicUsize>);
        impl Drop for Payload{fn drop(&mut self){self.0.fetch_add(1,Ordering::SeqCst);}}
        fn queued()->(Cache<Payload>,Ticket,sop_world::streaming::RetainedPermit,Arc<AtomicUsize>){
            let mut cache=Cache::new(Budget{tiles:1,jobs:1,cpu_bytes:128,gpu_bytes:1}).unwrap();
            cache.reconcile([Demand{tile:TileId(49,64),priority:0,required:false,cpu_required:true,gpu_requested:false}]).unwrap();
            let dropped=Arc::new(AtomicUsize::new(0));let ticket=cache.requests()[0];
            let worker=cache.reserve_temporary_cpu(64).unwrap();
            assert!(publish_with_permit(&mut cache,ticket,Ok((Payload(dropped.clone()),80)),worker));
            assert_eq!(dropped.load(Ordering::SeqCst),1);cache.requeue_cpu_capacity();
            let mut retained=None;
            assert_eq!(cache.requests_admitted(0,|c,t|{retained=c.reserve_retained_retry(t);retained.is_some()}),[ticket]);
            (cache,ticket,retained.unwrap(),dropped)
        }
        for kind in 0..7{
            let (mut cache,ticket,retained,dropped)=queued();
            let (foreign,_,foreign_retained,_)=queued();
            let worker=if kind==4{foreign.reserve_temporary_cpu(32).unwrap()}else{cache.reserve_temporary_cpu(32).unwrap()};
            if kind==2{cache.reconcile([]).unwrap();}
            let result=if kind==3{Err("tile preparation cancelled".into())}else{Ok((Payload(dropped.clone()),if kind==1{81}else{80}))};
            let permit=if kind==5{drop(retained);foreign_retained}else{drop(foreign_retained);retained};
            let job=if kind==6{Ticket{generation:ticket.generation+1,..ticket}}else{ticket};
            assert_eq!(publish_with_dual_permits(&mut cache,job,result,worker,permit),matches!(kind,0|1|3));
            assert_eq!(cache.counts().cpu_bytes,if kind==0{80}else{0});
            assert_eq!(dropped.load(Ordering::SeqCst),if kind==0||kind==3{1}else{2});
            if kind==0{assert!(cache.resident(ticket.tile).unwrap().payload.is_some());}
            if kind==1{assert_eq!(cache.resident(ticket.tile).unwrap().cpu_rejection.unwrap().needed_bytes,81);}
            if kind==3{assert!(cache.resident(ticket.tile).unwrap().error.as_ref().unwrap().contains("cancelled"));}
        }
    }
    #[test]
    fn actual_vysehrad_cold_json_uses_shared_charged_metadata_limit() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
        let data = TrackedAssets {
            inner: crate::assets::Assets::Local(root),
            trace: Arc::new(crate::profiling::Trace::new(false)),
            kind: "data",
        };
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            assert!(data.inner.read_bounded("tiles/55_54.json", 256*1024).await.is_err());
            let raw = Capped(&data).read("tiles/55_54.json").await.unwrap();
            assert_eq!(raw.len(),294521);
            assert!(raw.len() <= sop_world::tile_job::physics_budget::METADATA);
            let json: serde_json::Value = serde_json::from_slice(&raw).unwrap();
            assert!(json.is_object());
            assert_eq!(sop_world::tile_job::physics_budget::READ_BYTES,2*1024*1024);
        });
    }
    #[test]
    fn publication_holds_actual_reservation_through_refusal_and_stale_drop() {
        let mut cache = Cache::<()>::new(Budget {
            tiles: 1,
            jobs: 1,
            cpu_bytes: 128,
            gpu_bytes: 128,
        })
        .unwrap();
        let demand = Demand { cpu_required: false, gpu_requested: true,
            tile: TileId(2, 1),
            priority: 0,
            required: true,
        };
        cache.reconcile([demand]).unwrap();
        let ticket = cache.requests()[0];
        let permit = cache.reserve_temporary_cpu(64).unwrap();
        assert!(publish_with_permit(&mut cache,ticket,Ok(((),80)),permit));
        let refused=cache.resident(demand.tile).unwrap();
        assert!(refused.payload.is_none()&&refused.readiness==sop_world::streaming::Readiness::Failed,
            "premature permit release would incorrectly admit80");
        assert_eq!(cache.counts().cpu_bytes, 0);
        cache.retry(demand.tile);
        let ticket = cache.requests()[0];
        let permit = cache.reserve_temporary_cpu(64).unwrap();
        assert!(publish_with_permit(
            &mut cache,
            ticket,
            Ok(((), 32)),
            permit
        ));
        assert_eq!(cache.counts().cpu_bytes, 32);
        cache.reconcile([]).unwrap();
        let permit = cache.reserve_temporary_cpu(64).unwrap();
        assert!(!publish_with_permit(
            &mut cache,
            ticket,
            Ok(((), 32)),
            permit
        ));
        assert_eq!(cache.counts().cpu_bytes, 0);
    }
}
