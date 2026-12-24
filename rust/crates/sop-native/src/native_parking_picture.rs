//! Same-cache cold capacity growth before a complete parking cohort publishes.
use crate::*;
use sop_render::city_cars::capacity::{NearCapacity, Ready, Selection};
use sop_world::streaming::{TemporaryCpu, TemporaryGpu};
pub(super) struct RetiredMotion {
    rows: sop_render::near_city_cars::MotionHistory,
    _credit: Option<TemporaryCpu>,
}

impl App {
    pub(super) fn retire_car_picture(&mut self, mut gpu: Box<Gpu>) {
        if let Some(stream) = &mut self.streaming {
            stream.retain_street_history(&gpu.renderer);
        }
        let Some(rows) = gpu.renderer.take_retiring_city_motion() else { return };
        let mut credit = gpu.parking_picture_cpu.take();
        // The entire old capacity loan remains live through renderer drop.
        // Only the detached rows survive. Fixed cohorts already have a
        // dedicated allowance within the ordinary body picture reservation.
        drop(gpu);
        if let Some(loan) = &mut credit {
            loan.shrink_to(rows.bytes()).expect("retired subset of paid logical car vectors");
        }
        self.retired_motion = Some(RetiredMotion { rows, _credit: credit });
    }

    pub(super) fn adopt_car_picture(&mut self, gpu: &mut Gpu) -> Result<()> {
        if let Some(saved) = &self.retired_motion {
            gpu.renderer.recover_city_motion(&saved.rows)?;
            self.retired_motion = None;
        }
        Ok(())
    }
}
const RETIRE_CPU: usize = std::mem::size_of::<(Option<TemporaryGpu>, TemporaryCpu)>()
    + 6 * std::mem::size_of::<Box<dyn FnOnce() + Send>>();
/// Rebuild the already-paid host census room before a replacement Gpu publishes.
/// Loans remain outside the fallible Renderer future until it is safely owned by
/// Gpu (whose Renderer drops first), including stale/cancelled preparation.
pub(super) struct Recovery {
    count: usize,
    cpu: TemporaryCpu,
    gpu: TemporaryGpu,
}
impl Recovery {
    pub(super) fn reserve<T>(
        cache: &sop_world::streaming::Cache<T>,
        count: usize,
        near: bool,
    ) -> Result<Option<Self>> {
        if count <= sop_render::city_cars::MAX_INSTANCES {
            return Ok(None);
        }
        let quote = sop_render::city_cars::capacity::quote(count, near)?;
        let bytes = quote
            .cpu_bytes
            .checked_add(std::mem::size_of::<Self>() + 1024)
            .context("recovered logical car CPU invoice overflow")?;
        let cpu = cache
            .reserve_temporary_cpu(bytes)
            .context("recovered complete car picture CPU credit")?;
        let gpu = cache
            .reserve_temporary_gpu(quote.gpu_bytes)
            .context("recovered complete car buffer/Queue credit")?;
        Ok(Some(Self { count, cpu, gpu }))
    }
    pub(super) async fn prepare(&self, renderer: &mut sop_render::Renderer) -> Result<()> {
        let quote = renderer.city_car_capacity_quote(self.count)?;
        anyhow::ensure!(
            quote.cpu_bytes <= self.cpu.bytes() && quote.gpu_bytes <= self.gpu.bytes(),
            "recovered complete car picture exceeds prepaid quote"
        );
        let request = renderer.city_car_capacity_request(quote)?;
        let ready = request.prepare().await?;
        renderer.install_city_car_capacity(ready)?;
        // Observe actual submission completion before publishing the replacement.
        renderer.wait_source_preparation().await?;
        anyhow::ensure!(
            renderer.city_car_logical_capacity() >= self.count,
            "recovered complete car picture room not installed"
        );
        Ok(())
    }
    pub(super) fn into_loans(self) -> (Option<TemporaryCpu>, Option<TemporaryGpu>) {
        (Some(self.cpu), Some(self.gpu))
    }
}
pub(super) struct Pending {
    serial: u64,
    owner: sop_render::RendererOwner,
    count: usize,
}
pub(super) struct Finished {
    result: Result<Ready>,
    serial: u64,
    owner: sop_render::RendererOwner,
    count: usize,
    cpu: TemporaryCpu,
    gpu: TemporaryGpu,
    retire: TemporaryCpu,
}
/// Existing retained allocations only: no actor, copy, request or GPU work.
/// Any private old-Cache capacity worker must complete before this publication.
pub(super) struct CacheHandoff{
    mission:crate::native_mission_portraits_main::CacheHandoff,
    avatars:crate::native_avatar_donors::CacheHandoff,
    services:crate::native_service_gpu::CacheHandoff,
    renderer_cpu:Option<TemporaryCpu>,renderer_gpu:Option<TemporaryGpu>,host:Option<TemporaryCpu>,
    areas:crate::native_car_environment::CacheHandoff,lights:Option<TemporaryCpu>,
    simple:crate::native_simple_people_gpu::CacheHandoff,
}
pub(super) const HANDOFF_CPU_BYTES:usize=std::mem::size_of::<CacheHandoff>();
impl CacheHandoff{
    pub(super) fn prepare<T>(cache:&sop_world::streaming::Cache<T>,app:&App)->Result<Self>{
        anyhow::ensure!(app.parking.picture_pending.is_none(),"parking capacity worker acknowledgement pending; old Cache retained");
        let mission=crate::native_mission_portraits_main::CacheHandoff::prepare(cache,app)?;
        let avatars=crate::native_avatar_donors::CacheHandoff::prepare(cache,app)?;
        let services=crate::native_service_gpu::CacheHandoff::prepare(cache,app.gpu.as_deref())?;
        let simple=crate::native_simple_people_gpu::CacheHandoff::prepare(cache,app.gpu.as_deref())?;
        let areas=app.car_areas.prepare_cache_handoff(cache)?;
        let lights=app.street_lamps.vehicles.prepare_cache_handoff(cache)?;
        let host=if app.near_instances.capacity()>sop_render::city_cars::MAX_INSTANCES
            &&!app.parking.picture_memory.as_ref().is_some_and(|p|cache.owns_temporary_cpu(p)){
            let bytes=std::mem::size_of::<Vec<sop_render::near_city_cars::Instance>>()
                +app.near_instances.capacity()*std::mem::size_of::<sop_render::near_city_cars::Instance>()+64;
            Some(cache.reserve_temporary_cpu(bytes).context("incoming Cache retained host car picture vector")?)
        }else{None};
        let (mut renderer_cpu,mut renderer_gpu)=(None,None);
        if let Some(gpu)=&app.gpu{
            let(cpu_bytes,gpu_bytes)=gpu.renderer.retained_city_car_capacity_bytes()?;
            if (cpu_bytes>0||gpu.parking_picture_cpu.is_some())&&!gpu.parking_picture_cpu.as_ref().is_some_and(|p|cache.owns_temporary_cpu(p)){
                renderer_cpu=Some(cache.reserve_temporary_cpu(cpu_bytes).context("incoming Cache retained logical car picture vectors")?);
            }
            if (gpu_bytes>0||gpu.parking_picture_gpu.is_some())&&!gpu.parking_picture_gpu.as_ref().is_some_and(|p|cache.owns_temporary_gpu(p)){
                renderer_gpu=Some(cache.reserve_temporary_gpu(gpu_bytes).context("incoming Cache retained logical car buffer and Queue prefix")?);
            }
        }
        Ok(Self{mission,renderer_cpu,renderer_gpu,host,areas,lights,simple,avatars,services})
    }
    pub(super) fn publish(self,app:&mut App){
        assert!(self.avatars.validates(app)&&self.services.validates(app.gpu.as_deref()),"same avatar/service Cache owners before any handoff mutation");
        self.mission.publish(app);
        self.avatars.publish(app);
        self.services.publish(app.gpu.as_deref_mut());
        self.simple.publish(app.gpu.as_deref_mut());
        if let Some(gpu)=&mut app.gpu{
            if let Some(memory)=self.renderer_cpu{gpu.parking_picture_cpu=Some(memory);}
            if let Some(memory)=self.renderer_gpu{gpu.parking_picture_gpu=Some(memory);}
        }
        if let Some(memory)=self.host{app.parking.picture_memory=Some(memory);}
        app.car_areas.publish_cache_handoff(self.areas);
        app.street_lamps.vehicles.publish_cache_handoff(self.lights);
    }
}
impl App {
    pub(super) fn prepare_parking_render_capacity(&mut self, count: usize) -> Result<bool> {
        let (Some(stream), Some(gpu)) = (&mut self.streaming, &self.gpu) else {
            return Ok(false);
        };
        if !gpu.renderer.city_cars_ready()
            || self.options.near_traffic_cache.is_some() && !gpu.renderer.near_city_cars_ready()
        {
            self.parking.wait = Some("actual parking prepared car model bank");
            return Ok(false);
        }
        if gpu.renderer.city_car_logical_capacity() >= count {
            stream.actor_funding().cancel_scoped(&mut self.parking.picture_request);
            return self.parking_picture_selection_ready();
        }
        if self
            .parking
            .picture_pending
            .as_ref()
            .is_some_and(|p| p.owner.current(&gpu.renderer))
        {
            self.parking.wait = Some("actual parking car picture capacity preparing");
            return Ok(false);
        }
        self.parking.picture_pending = None;
        if self
            .parking
            .picture_failed
            .as_ref()
            .is_some_and(|(owner, n)| owner.current(&gpu.renderer) && *n == count)
        {
            self.parking.wait = Some("actual parking car picture preparation refused");
            return Ok(false);
        }
        if count > sop_render::city_cars::MAX_CANDIDATES {
            self.parking.wait = Some("actual parking logical candidate work capacity");
            return Ok(false);
        }
        let quote = gpu.renderer.city_car_capacity_quote(count)?;
        let bytes = quote
            .cpu_bytes
            .checked_add(std::mem::size_of::<Finished>() + std::mem::size_of::<Pending>() + 1024)
            .context("parking renderer CPU invoice overflow")?;
        let Some(cpu) = stream.cache.reserve_temporary_cpu(bytes) else {
            self.parking.wait = Some("actual parking renderer CPU credit");
            return Ok(false);
        };
        // A live addition can wait for its own quote. It must not clear
        // another actor's request when the current cars already fit.
        let mut funding = stream.actor_funding();
        let credit = if self.parking.live_mode {
            funding.reserve_scoped(quote.gpu_bytes, &mut self.parking.picture_request)?
        } else {
            funding.reserve(quote.gpu_bytes)
        };
        let Some(gpu_credit) = credit else {
            self.parking.wait = Some("actual parking renderer GPU credit");
            return Ok(false);
        };
        let Some(retire) = stream.cache.reserve_temporary_cpu(RETIRE_CPU) else {
            self.parking.wait = Some("actual parking renderer Queue callback credit");
            return Ok(false);
        };
        let request = gpu.renderer.city_car_capacity_request(quote)?;
        let owner = gpu.renderer.owner_stamp();
        self.parking.picture_serial = self
            .parking
            .picture_serial
            .checked_add(1)
            .context("parking renderer serial exhausted")?;
        let serial = self.parking.picture_serial;
        self.parking.picture_pending = Some(Pending {
            serial,
            owner: owner.clone(),
            count,
        });
        self.parking.wait = Some("actual parking car picture capacity preparing");
        let proxy = self.proxy.clone();
        self.runtime.spawn(async move {
            let result = request.prepare().await;
            let _ = proxy.send_event(Event::ParkingPictureReady(Box::new(Finished {
                result,
                serial,
                owner,
                count,
                cpu,
                gpu: gpu_credit,
                retire,
            })));
        });
        Ok(false)
    }
    pub(super) fn parking_picture_finished(&mut self, done: Finished) -> Result<()> {
        if !self.parking.picture_pending.as_ref().is_some_and(|p| {
            p.serial == done.serial && p.owner.same(&done.owner) && p.count == done.count
        }) {
            return Ok(());
        }
        self.parking.picture_pending = None;
        let Some(gpu) = &mut self.gpu else {
            return Ok(());
        };
        if !done.owner.current(&gpu.renderer) {
            return Ok(());
        }
        let next = match done.result {
            Ok(ready) => ready,
            Err(error) => {
                self.parking.wait = Some("actual parking car picture preparation refused");
                self.parking.picture_error = Some(error.to_string().chars().take(512).collect());
                self.parking.picture_failed = Some((done.owner, done.count));
                return Ok(());
            }
        };
        if !next.current(&gpu.renderer) {
            return Ok(());
        }
        gpu.renderer.install_city_car_capacity(next)?;
        let old_cpu = gpu.parking_picture_cpu.replace(done.cpu);
        drop(old_cpu);
        let old_gpu = gpu.parking_picture_gpu.replace(done.gpu);
        // Flush any queued old-buffer writes before recording its last-use fence.
        gpu.renderer.queue.submit([]);
        gpu.renderer.queue.on_submitted_work_done(move || {
            drop(old_gpu);
            drop(done.retire);
        });
        self.parking.picture_error = None;
        self.parking.picture_failed = None;
        self.parking.wait = None;
        Ok(())
    }
    pub(super) fn parking_picture_selection_ready(&mut self) -> Result<bool> {
        let Some(gpu) = &self.gpu else {
            return Ok(false);
        };
        let Some(camera) = self.camera else {
            return Ok(false);
        };
        let held = self.population_picture_held()?;
        // A cold replacement prepares its own picture, not an old+new actor
        // draw union. Both resource owners remain paid until publication.
        let replacing = !self.parking.live_mode
            && (self.parking.cold.is_some() || self.parking.candidate.is_some());
        let player = self.controlled_view.packet();
        let source = gpu.renderer.source_hatch_id();
        let visible = |id, class| {
            source != Some(id)
                && !matches!(
                    class,
                    sop_core::vehicle::FourWheelClass::Police
                        | sop_core::vehicle::FourWheelClass::Bus
                        | sop_core::vehicle::FourWheelClass::Minibus
                        | sop_core::vehicle::FourWheelClass::Ambulance
                        | sop_core::vehicle::FourWheelClass::Fire
                )
                && !player.is_some_and(|v| v.id() == id)
        };
        let live = self
            .city_traffic
            .as_ref()
            .zip(self.city_motion.as_ref())
            .into_iter()
            .flat_map(|(t, (_, b))| b.merged_poses(t))
            .copied()
            .filter(move |p| !replacing && !held && visible(p.id,p.class))
            .map(|p| Selection {
                id: Some(p.id),
                position: [p.x, p.y],
                ordinary: p.paint[3] == 1.,
            });
        let parked = self.parking.live.iter().filter(|_| !replacing && !held)
            .flat_map(|r| r.selections())
            .filter(|(id,class,_,_)| visible(*id,*class))
            .map(|(id,_,position,ordinary)| Selection { id: Some(id), position, ordinary });
        let accepted = self
            .near_instances
            .iter()
            .filter(move |_| held && !replacing)
            .map(|p| Selection {
                id: Some(p.id),
                position: p.position,
                ordinary: p.paint[3] == 1. && p.lamps & 128 == 0,
            });
        let fresh = self
            .parking
            .cold
            .iter()
            .flat_map(|c| c.recipes())
            .flat_map(|r| &r.output.cars.cars)
            .filter(|p| p.car.four_wheel().is_some())
            .map(|p| Selection {
                id: None,
                position: [p.car.x, p.car.y],
                ordinary: p.car.burnt != Some(true),
            });
        let replacement = self
            .parking
            .candidate
            .iter()
            .filter(move |_| replacing)
            .flat_map(|c| c.registry.selections())
            .map(|(id,_,position,ordinary)| Selection { id: Some(id), position, ordinary });
        let result = gpu.renderer.preflight_city_car_near(
            camera,
            sop_render::near_city_cars::NearView {
                street: self.render_models(),
                reach: self.model_quality().car_reach as f32,
                cockpit: None,
            },
            live.chain(parked).chain(accepted).chain(fresh).chain(replacement),
            player,
        );
        match result {
            Ok(()) => Ok(true),
            Err(e) if e.downcast_ref::<NearCapacity>().is_some() => {
                self.parking.wait = Some("actual selected near car picture capacity");
                Ok(false)
            }
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    #[test]
    fn complete_retained_city_room_is_paid_before_recovery_and_refunds_only_its_candidate()
    -> Result<()> {
        let count = 2590;
        let quote = sop_render::city_cars::capacity::quote(count, true)?;
        assert_eq!(quote.count, count);
        // Full resident pose and 16-wide damage rows, each with queue overlap.
        assert_eq!(quote.gpu_bytes, 2 * (2590 * 80 + 2592 * 256));
        let cpu = quote.cpu_bytes + std::mem::size_of::<Recovery>() + 1024;
        let cache = sop_world::streaming::Cache::<()>::new(sop_world::streaming::Budget {
            tiles: 1,
            jobs: 1,
            cpu_bytes: cpu * 2,
            gpu_bytes: quote.gpu_bytes * 2 - 1,
        })?;
        assert!(Recovery::reserve(&cache, 1024, true)?.is_none());
        let live = Recovery::reserve(&cache, count, true)?.unwrap();
        assert_eq!(live.count, count);
        assert_eq!(live.cpu.bytes(), cpu);
        assert_eq!(live.gpu.bytes(), quote.gpu_bytes);
        let before = cache.counts();
        // CPU is acquired first; GPU refuses the second complete owner. Only
        // that unpublished candidate's CPU loan is refunded, retaining live.
        assert!(Recovery::reserve(&cache, count, true).is_err());
        assert_eq!(cache.counts().cpu_bytes, before.cpu_bytes);
        assert_eq!(cache.counts().external_gpu_bytes, before.external_gpu_bytes);
        assert!(
            Recovery::reserve(&cache, sop_render::city_cars::MAX_CANDIDATES + 1, true).is_err()
        );
        let (cpu, gpu) = live.into_loans();
        assert_eq!(cache.counts().external_gpu_bytes, quote.gpu_bytes);
        drop((cpu, gpu));
        assert_eq!(cache.counts().cpu_bytes, 0);
        assert_eq!(cache.counts().external_gpu_bytes, 0);
        Ok(())
    }
}
