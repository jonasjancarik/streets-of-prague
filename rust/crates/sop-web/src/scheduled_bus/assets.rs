//! Actual complete Praha catalogue and progressive source bank transport.
use super::*;
use crate::browser::FetchAssets;
use sop_world::{bus_service::Preparation,models::{stop_bank::Bank,stop_signs::{Expected,PreparedStopSigns}},timetables::buses::Stops};
pub const FEED_BYTES:usize=sop_world::bus_service::READ_LIMIT;
pub const SERVICE_COLD:usize=FEED_BYTES*34+65536;
pub const MANIFEST_BYTES:usize=2*1024*1024;
pub const BANK_COLD:usize=MANIFEST_BYTES*18+4*1024*1024+4*sop_world::models::stop_bank::DECODE_CREDIT;
pub struct ServicePayload{pub prepared:Arc<Prepared>,pub stops:Stops,pub memory:TemporaryCpu}
pub struct ServiceWork{pub models:Arc<crate::van::BusFamily>,pub graph:sop_core::network::DriveGraphIdentity,pub budget:sop_core::network::GraphBudget,pub staging:Preparation,pub previous:Option<Arc<Prepared>>}
impl ServiceWork{
 pub async fn run(mut self,data:&FetchAssets,signal:Option<&wasm_bindgen::JsValue>,index:&Arc<MapIndex>,cancel:&impl Fn()->bool)->Result<ServicePayload>{
  ensure!(!cancel(),"scheduled bus service cancelled");
  ensure!(self.models.owns_preparation(&self.staging),"bus actual immutable model/DOM Cache identity");
  let service=if let Some(previous)=&self.previous{
   previous.service.candidate_with_owner(self.graph.clone(),&self.budget)?
  }else{
   let raw=data.read_limited("buses.json",signal,FEED_BYTES,false).await?.context("actual selected-map complete bus feed")?;
   // prepare_source verifies the exact qualified edition hash and route counts.
   sop_world::bus_service::Prepared::prepare_source(index.clone(),self.graph,&self.budget,&raw,cancel,&mut self.staging)?
  };
  // The actual temporary Cache recipe still owns construction. Charge the real
  // escaping map-data capacities from that SAME actual Cache phase before publication.
  let stops=Stops::prepare(&service.routes);
  let edition = service.source_sha256.iter().map(|b| format!("{b:02x}")).collect::<String>();
  let expected = match edition.as_str() {
      sop_world::bus_service::SOURCE_SHA => 3102,
      sop_world::bus_service::DEC19_SHA | sop_world::bus_service::DEC23_SHA => 3127,
      sop_world::bus_service::PID_SHA => 3099,
      _ => anyhow::bail!("unrecognized bus edition"),
  };
  ensure!(stops.stops.len()==expected&&!cancel(),"complete actual source bus stop catalogue/cancel");
  let memory=self.staging.retain(stops.retained_bytes()+size_of::<ServicePayload>()+2*size_of::<usize>())?;
  let prepared=Arc::new(Prepared{models:self.models.shared_models(),service,_models:self.models});
  Ok(ServicePayload{prepared,stops,memory})
 }
}
pub struct BankPayload{pub bank:Arc<Bank>,pub template:Arc<PreparedStopSigns>}
impl BankPayload{
 pub async fn prepare(service:&sop_world::bus_service::Prepared,signal:Option<&wasm_bindgen::JsValue>,available:usize,cancel:&impl Fn()->bool)->Result<Self>{
  ensure!(available>=BANK_COLD&&!cancel(),"scheduled bus stop-bank exact cold credit/cancel");
  let source=FetchAssets("/rust-stop-bank".into());
  let manifest=source.read_limited("stop-bank-v2.json",signal,MANIFEST_BYTES,false).await?.context("complete versioned Source stop-bank manifest")?;
  // Bank::decode verifies catalogue, exporter, geometry and image ranges.
  let stops=Stops::prepare(&service.routes);
  let bank=Bank::decode(&manifest,Expected{catalog_sha256:service.source_sha256,routes:&service.routes,stops:&stops})?;
  drop(stops);drop(manifest);
  let mut shared=Vec::with_capacity(4);
  for id in [bank.distant,bank.icon].into_iter().chain(bank.tram_shared.into_iter().flatten()){
   ensure!(!cancel(),"stop bank shared image cancelled");let image=&bank.images[id];
   let encoded=source.read_range("stop-images-v2.bin",image.offset,image.bytes,bank.images_bytes,signal).await?;
   shared.push(bank.decode_image(id,&encoded,cancel)?);
  }
  let mut images=shared.into_iter();
  let distant=images.next().unwrap();
  let icon=images.next().unwrap();
  let tram=bank.tram_shared.map(|_| [images.next().unwrap(),images.next().unwrap()]);
  let template=Arc::new(bank.template_with_trams(distant,icon,tram)?);
  ensure!(!cancel()&&bank.retained_bytes()+template.retained_bytes()+Self::headers()<=available,"stop bank actual retained/current construction quote");
  Ok(Self{bank,template})
 }
 pub fn headers()->usize{size_of::<Self>()+4*size_of::<usize>()+crate::native_stop_bank::Runtime::retained_bytes_bound(std::path::Path::new("/rust-stop-bank/stop-images-v2.bin"))}
 pub fn bytes(&self)->usize{self.bank.retained_bytes()+self.template.retained_bytes()+Self::headers()}
}
