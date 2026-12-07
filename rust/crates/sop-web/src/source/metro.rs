//! Metro purposes in the existing single Source slot, with actual Cache loans.
use super::*;
use crate::metro::{self,Key as MetroKey,Purpose};
use std::mem::size_of;

fn cold_headers()->usize{size_of::<metro::Work>()+size_of::<metro::Finished>()+size_of::<SourceJob>()+size_of::<SourceResult>()}
const PRINT_SCRATCH:usize=64*1024; // Existing miniz inflate state plus fixed decoder stack/header room.
impl State{
    pub(super) fn metro_job(&mut self,renderer:&sop_render::Renderer)->Result<Option<(MetroKey,TemporaryCpu,metro::Work)>>{
        if self.arrival.is_some()||self.arrival_request.is_some(){return Ok(None);}
        let Some(city)=self.traffic.as_ref().filter(|c|c.ready())else{return Ok(None)};
        let epoch=city.epoch;
        if self.metro_error.is_some(){return Ok(None);}
        if self.metro.is_none(){
            let bytes=metro::network::ASSET_COLD.checked_add(cold_headers()).context("Metro actual source headers")?;
            let Some(permit)=self.cache.reserve_temporary_cpu(bytes)else{self.cold_wait=true;return Ok(None)};
            return Ok(Some((MetroKey{epoch,serial:0,purpose:Purpose::Assets},permit,metro::Work::Assets)));
        }
        let metro=self.metro.as_mut().expect("actual Metro owner");
        if metro.epoch!=epoch{metro.reset_scene(epoch)?;}
        if metro.pending.is_some()||metro.error.is_some(){return Ok(None);}
        if !self.actor_frame.as_ref().is_none_or(|f|f.done.load(Ordering::Acquire)){return Ok(None);}
        if let Some(model)=metro.markers.source().filter(|_|metro.marker_credit.is_none()){
            let quote=renderer.metro_marker_preparation_bytes(model)?;
            let scratch=quote.candidate_cpu.checked_add(cold_headers()+2*sop_render::shadow_quality::SHADER_CPU_BYTES).context("Metro marker cold CPU")?;
            let Some(permit)=self.cache.reserve_temporary_cpu(scratch)else{self.cold_wait=true;return Ok(None)};
            let Some(cpu)=self.cache.reserve_temporary_cpu(quote.candidate_cpu)else{self.cold_wait=true;return Ok(None)};
            let gpu=self.cache.reserve_temporary_gpu(0).context("Metro marker resident identity")?;
            let total=quote.resident_gpu.checked_add(quote.initial_queue_gpu).and_then(|n|n.checked_add(quote.recurring_queue_gpu)).context("Metro marker candidate/current/Queue quote")?;
            let Some(upload)=ActorUpload::try_new(&self.cache,renderer,usize::try_from(total)?)else{self.cold_wait=true;return Ok(None)};
            let request=renderer.request_metro_markers(model)?;
            let key=metro.next_key(Purpose::Markers)?;
            return Ok(Some((key,permit,metro::Work::Markers{request,upload,retained:metro::PictureCredit{cpu,gpu}})));
        }
        if metro.opening.is_some()&&metro.trip.prepared.is_none(){
            let Some(density)=&self.density else{return Ok(None)};
            let Some(permit)=self.cache.reserve_temporary_cpu(metro::network::RIDE_COLD+cold_headers())else{self.cold_wait=true;return Ok(None)};
            let field=metro::network::Field::new(density,&self.index,&city.roads.walk)?;
            ensure!(self.cache.owns_temporary_cpu(&city.graph_owner()),"Metro actual City Graph credit");
            if let Some(previous)=metro.reusable.as_ref().filter(|p|p.network.budget().same_owner(&city.graph)){
                let prepared=previous.candidate(&self.cache,&self.index,&city.roads.walk,field,city.graph_owner())?;
                metro.trip.install_prepared(u32::try_from(epoch)?,&self.index,&city.roads.walk,&metro.assets.source.catalogue,prepared)?;
                metro.reusable=None;
                if metro.ride_credit.is_some()&&renderer.metro_ride_admission(&metro.trip.prepared.as_ref().expect("actual reused Metro book").geometry).is_ok(){metro.trip.gpu_owner=Some(renderer.owner_stamp());}
                return Ok(None);
            }
            if !metro.trip.preparation_available(u32::try_from(epoch)?,&city.roads.walk){return Ok(None);}
            let key=metro.trip.begin_preparation(u32::try_from(epoch)?,Arc::new(AtomicBool::new(false)))?;
            metro.network=Some(key.clone());
            let work=metro::Work::Network{key,assets:metro.assets.clone(),field,budget:city.graph.clone(),credit:city.graph_owner()};
            return Ok(Some((metro.next_key(Purpose::Network)?,permit,work)));
        }
        if let Some(prepared)=metro.trip.prepared.as_ref().filter(|p|metro.ride_credit.is_none()||renderer.metro_ride_admission(&p.geometry).is_err()){
            let quote=sop_render::metro_ride::preparation_bytes(&prepared.geometry)?;
            let Some(permit)=self.cache.reserve_temporary_cpu(quote.candidate_cpu+cold_headers()+sop_render::shadow_quality::SHADER_CPU_BYTES)else{self.cold_wait=true;return Ok(None)};
            let Some(cpu)=self.cache.reserve_temporary_cpu(quote.candidate_cpu)else{self.cold_wait=true;return Ok(None)};
            let gpu=self.cache.reserve_temporary_gpu(0).context("Metro ride resident identity")?;
            let total=quote.resident_gpu.checked_add(quote.initial_queue_gpu).and_then(|n|n.checked_add(quote.recurring_queue_gpu)).context("Metro ride candidate/current/Queue quote")?;
            let Some(upload)=ActorUpload::try_new(&self.cache,renderer,usize::try_from(total)?)else{self.cold_wait=true;return Ok(None)};
            let request=renderer.request_metro_ride(prepared.geometry.clone())?;
            return Ok(Some((metro.next_key(Purpose::Ride)?,permit,metro::Work::Ride{request,upload,retained:metro::PictureCredit{cpu,gpu}})));
        }
        if metro.marker_credit.is_some(){
            let Some(permit)=self.cache.reserve_temporary_cpu(sop_world::models::metro_markers::Print::retained_bytes_bound()+PRINT_SCRATCH+cold_headers())else{return Ok(None)};
            if let Some(request)=metro.markers.decode_request()?{
                return Ok(Some((metro.next_key(Purpose::Print)?,permit,metro::Work::Print(request))));
            }
        }
        Ok(None)
    }
    pub(super) fn finish_metro(&mut self,key:MetroKey,result:Result<metro::Finished>,permit:TemporaryCpu,cancelled:bool,renderer:Option<&mut sop_render::Renderer>)->Result<()>{
        if key.purpose==Purpose::Assets{
            if cancelled||self.traffic.as_ref().is_none_or(|c|c.epoch!=key.epoch){return Ok(());}
            match result{
                Ok(metro::Finished::Assets(payload))=>{ensure!(self.metro.is_none(),"Metro single published catalogue");self.metro=Some(metro::State::publish(payload,&self.cache,&self.index,key.epoch,permit)?);}
                Ok(_)=>anyhow::bail!("Metro assets returned another purpose"),
                Err(error)=>self.metro_error=Some(format!("{error:#}")),
            }
            return Ok(());
        }
        let Some(metro)=self.metro.as_mut()else{return Ok(())};
        let current=metro.current(key);if metro.pending==Some(key){metro.pending=None;}
        // A genuine completion releases the matching Native print request even
        // when a new scene has made its context/epoch obsolete.
        if let Ok(metro::Finished::Print(completion))=result{return metro.markers.complete(completion).map(|_|());}
        if !current||cancelled{
            if key.purpose==Purpose::Network&&let Some(key)=metro.network.take(){metro.trip.discard_preparation(&key);}
            return Ok(());
        }
        if key.purpose==Purpose::Network&&result.is_err()&&let Some(key)=metro.network.take(){metro.trip.discard_preparation(&key);}
        match result{
            Ok(metro::Finished::Network{key,prepared})=>{
                metro.network=None;
                let city=self.traffic.as_ref().filter(|c|c.epoch==metro.epoch).context("Metro actual current arrival City")?;
                if metro.trip.complete_preparation(key,u32::try_from(metro.epoch)?,&self.index,&city.roads.walk,&metro.assets.source.catalogue,||prepared)? {
                    // A distinct budget prepared an authentic new network.
                    // Keep the old reusable owner through stale/error paths.
                    metro.reusable=None;
                }
            }
            Ok(metro::Finished::Markers{ready,mut upload,mut retained})=>{
                let r=renderer.context("Metro actual marker publication renderer")?;
                let model=metro.markers.source().context("Metro actual marker model")?;
                let quote=r.metro_marker_preparation_bytes(model)?;
                let bytes=usize::try_from(quote.resident_gpu+quote.recurring_queue_gpu)?;
                let transfer=retained.gpu.prepare_transfer(upload.gpu_credit()?,bytes)?;
                r.install_metro_markers(*ready,model)?;transfer.publish();drop(upload);
                retained.cpu.shrink_to(r.retained_metro_marker_cpu_bytes())?;
                metro.marker_credit=Some(retained);
            }
            Ok(metro::Finished::Ride{ready,mut upload,mut retained})=>{
                let r=renderer.context("Metro actual ride publication renderer")?;
                let prepared=metro.trip.prepared.as_ref().context("Metro actual prepared trip")?;
                let quote=sop_render::metro_ride::preparation_bytes(&prepared.geometry)?;
                let transfer=retained.gpu.prepare_transfer(upload.gpu_credit()?,usize::try_from(quote.resident_gpu+quote.recurring_queue_gpu)?)?;
                r.install_metro_ride(*ready,&prepared.geometry)?;transfer.publish();drop(upload);
                metro.trip.gpu_owner=Some(r.owner_stamp());metro.trip.gpu_error=None;metro.ride_credit=Some(retained);
            }
            Ok(_)=>anyhow::bail!("Metro worker purpose mismatch"),
            Err(error)=>metro.error=Some(format!("{error:#}")),
        }
        drop(permit);Ok(())
    }
}
