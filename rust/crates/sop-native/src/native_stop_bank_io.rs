//! Main adapter: map-scoped cold preparation and bounded image completions.
use crate::*;
use sop_world::{
    MapIndex,
    models::{
        stop_bank::{Bank, MANIFEST_LIMIT, PREPARE_CREDIT},
        stop_signs::{Expected, PreparedStopSigns},
    },
    streaming::TemporaryCpu,
    timetables::buses::{Routes, Stops},
};
use std::sync::{
    Weak,
    atomic::{AtomicBool, Ordering},
};
struct Prepared {
    bank: Arc<Bank>,
    template: Arc<PreparedStopSigns>,
    images: PathBuf,
    index: Arc<MapIndex>,
}
impl Prepared {
    fn retained_credit(&self)->Result<usize>{
        // Every ready Decoded now retains its exact original worker loan;
        // only actual immutable inputs and bounded runtime tables remain here.
        let bytes=self.bank.retained_bytes()+self.template.retained_bytes()
            +native_stop_bank::Runtime::retained_bytes_bound(&self.images);
        anyhow::ensure!(bytes<=PREPARE_CREDIT,"stop bank retained CPU residency credit");
        Ok(bytes)
    }
}
pub struct Completed {
    scope: Arc<()>,
    result: Result<(Prepared, TemporaryCpu), String>,
    _job: native_stop_bank::Job,
}
pub struct State {
    prepared: Option<Prepared>,
    pub owner: Option<native_stop_bank::Runtime>,
    workers: native_stop_bank::Workers,
    map: Weak<MapIndex>,
    scope: Arc<()>,
    pending: Option<Arc<AtomicBool>>,
    cpu: Option<Arc<TemporaryCpu>>,
    gpu_attempt: Option<sop_render::RendererOwner>,
    pub error: Option<String>,
    pub gpu_error: Option<String>,
}
impl State {
    fn with_workers(workers: native_stop_bank::Workers) -> Self {
        Self {
            prepared: None,
            owner: None,
            workers,
            map: Weak::new(),
            scope: Arc::new(()),
            pending: None,
            cpu: None,
            gpu_attempt: None,
            error: None,
            gpu_error: None,
        }
    }
}
impl Default for State {
    fn default() -> Self {
        Self::with_workers(Default::default())
    }
}
impl State {
    pub fn complete(&mut self, c: Completed, index: Option<&Arc<MapIndex>>) {
        if !Arc::ptr_eq(&self.scope, &c.scope) {
            return;
        }
        self.pending = None;
        match c.result {
            Ok((p, cpu)) => {
                if index.is_some_and(|i| Arc::ptr_eq(i, &p.index)) {
                    let cpu = Arc::new(cpu);
                    self.owner = Some(native_stop_bank::Runtime::new(
                        p.bank.clone(),
                        p.images.clone(),
                        cpu.clone(),
                        self.workers.clone(),
                    ));
                    self.prepared = Some(p);
                    self.cpu = Some(cpu);
                }
            }
            Err(e) => self.error = Some(e),
        }
    }
    pub(super) fn post_sources<'a>(&'a self, buses:Option<&'a crate::native_departures::Prepared>,
        catalog:Option<[u8;32]>, waiting:&'a crate::native_stop_waiting::State,
        trams:Option<&crate::native_tram_service::State>, view:sop_world::timetables::buses::StopView)->Result<Option<native_stop_bank::StopPosts<'a>>>{
        let (Some(p),Some(buses),Some(catalog))=(&self.prepared,buses,catalog) else{return Ok(None)};
        anyhow::ensure!(p.bank.catalog==catalog && p.bank.bus_count()==buses.stops.stops.len(),"stop post catalog mismatch");
        let trams=if p.bank.tram_shared.is_some(){waiting.tram_sites(trams)?}else{&[]};
        Ok(Some(native_stop_bank::StopPosts{bank:&p.bank,template:&p.template,platforms:native_stop_bank::Platforms{buses:&buses.stops,trams,view}}))
    }
    pub fn image_complete(&mut self, c: native_stop_bank::Completed) {
        if let Some(o) = &mut self.owner
            && let Err(e) = o.complete(c)
        {
            self.error = Some(format!("{e:#}"));
        }
    }
    pub fn reset_scene(&mut self) {
        if let Some(o) = &mut self.owner {
            o.reset();
        }
    }
    pub fn status(&self, r: Option<&Renderer>) -> serde_json::Value {
        serde_json::json!({"profile":"native_known_complete_source_stop_bank","preparing":self.pending.is_some(),"decode_jobs":self.workers.pending(),"error":self.error,"gpu_error":self.gpu_error,"map_signs":self.prepared.as_ref().map(|p|p.bank.signs.len()),"metadata_bytes":self.prepared.as_ref().map(|p|p.bank.retained_bytes()),"cold_cpu_reservation":PREPARE_CREDIT,"cpu_reservation":self.cpu.as_ref().map(|credit|credit.bytes()),"runtime":self.owner.as_ref().map(|o|o.status()),"gpu":r.and_then(|r|r.stop_residency_status()),"required_gaps":["live_stop_queues","live_falling_post_impacts","device_appearance_acceptance"]})
    }
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some(c) = &self.pending {
            c.store(true, Ordering::Release);
        }
    }
}
fn bounded(path: &std::path::Path, limit: usize) -> Result<Vec<u8>> {
    use std::io::Read;
    let f = std::fs::File::open(path)?;
    anyhow::ensure!(
        f.metadata()?.len() <= limit as u64,
        "stop bank bounded input"
    );
    let mut out = Vec::new();
    f.take(limit as u64 + 1).read_to_end(&mut out)?;
    anyhow::ensure!(out.len() <= limit, "stop bank input grew");
    Ok(out)
}
async fn prepare(
    data: &str,
    cache: &std::path::Path,
    index: Arc<MapIndex>,
    cancel: &AtomicBool,
) -> Result<Prepared> {
    let assets = assets::Assets::new(data)?;
    let raw = assets.read_bounded("buses.json", 8 * 1024 * 1024).await?;
    let catalog_sha256 = sop_world::asset_hash::sha256(&raw);
    let routes = Routes::decode(&raw)?;
    drop(raw);
    let stops = Stops::prepare(&routes);
    anyhow::ensure!(
        !cancel.load(Ordering::Acquire),
        "stop bank preparation cancelled"
    );
    let manifest = bounded(&cache.join("stop-bank-v2.json"), MANIFEST_LIMIT)?;
    let bank = Bank::decode(
        &manifest,
        Expected {
            catalog_sha256,
            routes: &routes,
            stops: &stops,
        },
    )?;
    drop(manifest);
    drop(routes);
    drop(stops);
    anyhow::ensure!(
        bank.map.strip_suffix("_now").unwrap_or(&bank.map) == index.area,
        "stop bank actual map"
    );
    let images = cache.join("stop-images-v2.bin");
    let distant = native_stop_bank::read_image(&bank, &images, bank.distant, cancel)?;
    let icon = native_stop_bank::read_image(&bank, &images, bank.icon, cancel)?;
    let tram = if let Some([far,top]) = bank.tram_shared {
        let raw = assets.read_bounded("lines.json", sop_world::tram_service::READ_LIMIT).await?;
        anyhow::ensure!(sop_world::asset_hash::sha256(&raw) == sop_world::models::stop_bank::tram_catalog(bank.catalog),
            "tram stop bank and actual track catalogue differ");
        Some([native_stop_bank::read_image(&bank,&images,far,cancel)?,
            native_stop_bank::read_image(&bank,&images,top,cancel)?])
    } else { None };
    let template = Arc::new(bank.template_with_trams(distant, icon, tram)?);
    anyhow::ensure!(
        bank.retained_bytes() + template.retained_bytes() + native_stop_bank::Runtime::retained_bytes_bound(&images) <= PREPARE_CREDIT,
        "stop bank fixed CPU residency credit"
    );
    Ok(Prepared {
        bank,
        template,
        images,
        index,
    })
}
impl App {
    pub(super) fn prepare_stop_bank(&mut self) -> Result<()> {
        let Some(cache) = self.options.stop_bank_cache.clone() else {
            return Ok(());
        };
        let Some(stream) = &self.streaming else {
            return Ok(());
        };
        if !self.stop_bank.map.ptr_eq(&Arc::downgrade(stream.index())) {
            let workers = self.stop_bank.workers.clone();
            self.stop_bank = State::with_workers(workers);
            self.stop_bank.map = Arc::downgrade(stream.index());
        }
        if self.stop_bank.prepared.is_none()
            && self.stop_bank.pending.is_none()
            && self.stop_bank.error.is_none()
            && let Some(job) = self.stop_bank.workers.reserve()
            && let Some(mut cpu) = stream.cache.reserve_temporary_cpu(PREPARE_CREDIT)
        {
            let scope = self.stop_bank.scope.clone();
            let cancel = Arc::new(AtomicBool::new(false));
            self.stop_bank.pending = Some(cancel.clone());
            let index = stream.index().clone();
            let data = self.options.data.clone();
            let proxy = self.proxy.clone();
            let handle = self.runtime.handle().clone();
            self.runtime.spawn_blocking(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let p=handle.block_on(prepare(&data,&cache,index,&cancel))?;
                    // Raw route/manifest/decoder preparation buffers are gone.
                    // Transfer this exact loan to its retained phase before
                    // publishing/sharing it; stale completions still drop it.
                    cpu.shrink_to(p.retained_credit()?)?;
                    Ok::<_,anyhow::Error>((p,cpu))
                }))
                .map_err(|_| "stop bank worker panicked".to_owned())
                .and_then(|r| r.map_err(|e| format!("{e:#}")));
                let _ = proxy.send_event(Event::StopBankPrepared(Box::new(Completed {
                    scope,
                    result,
                    _job: job,
                })));
            });
        }
        let Some(p) = &self.stop_bank.prepared else {
            return Ok(());
        };
        let Some(gpu) = &mut self.gpu else {
            return Ok(());
        };
        if !gpu.renderer.stop_bank_ready(&p.bank)
            && !self
                .stop_bank
                .gpu_attempt
                .as_ref()
                .is_some_and(|o| o.current(&gpu.renderer))
        {
            self.stop_bank.gpu_attempt = Some(gpu.renderer.owner_stamp());
            let result = self.runtime.block_on(async {
                let _phase = crate::native_cpu_phase("prepare_stop_signs_gpu");
                let ready = gpu.renderer.prepare_stop_signs(&p.template).await?;
                gpu.renderer.install_stop_signs(ready, &p.template)
            });
            self.stop_bank.gpu_error = result.err().map(|e| format!("{e:#}"));
        }
        Ok(())
    }
}
