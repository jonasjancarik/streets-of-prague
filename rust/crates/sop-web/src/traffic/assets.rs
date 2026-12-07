//! Same retained Source driver, cycle/FigureKit and M013 donors as Native.
//! Every decoder and coordinator is prepaid from this Scene's actual Cache.
use crate::{
    browser::FetchAssets,
    native_cycle_view::{CycleAssets, CycleView},
};
use anyhow::{Context, Result, ensure};
use sop_app::mvp::Mvp;
use sop_render::Renderer;
use sop_world::{
    models::{
        avatar::{AvatarAppearance, AvatarChoice, PreparedAvatar},
        traffic_drivers::PreparedTrafficDrivers,
    },
    streaming::{Cache, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::{mem::size_of, sync::Arc};

pub(crate) struct Assets {
    /// Canonical process-start snapshot: its room sizes the names/pictures
    /// coordinator N and the installed simple bank C=N+64+2 for every City.
    population: super::Population,
    pub police:Arc<crate::police::Assets>,
    pub cycles: Arc<CycleAssets>,
    pub detailed: Arc<PreparedAvatar>,
    pub drivers: PreparedTrafficDrivers,
    pub gpu: usize,
    pub signals: Vec<u8>,
    _signals: TemporaryCpu,
    _cycles: TemporaryCpu,
    _detailed: TemporaryCpu,
    _drivers: TemporaryCpu,
    _pictures: TemporaryCpu,
}
impl Assets {
    pub async fn prepare(
        cache: &Cache<PreparedTile>,
        mvp: &Mvp,
        source: &FetchAssets,
        map_base: &str,
        index:&Arc<sop_world::MapIndex>,
        population: super::Population,
    ) -> Result<Self> {
        // Quote the exact room before any decode or GPU invoice exists.
        ensure!(
            population.simple() <= sop_render::simple_people::MAX_SOURCE_INSTANCES,
            "browser Source simple people bank for crowd room {}",
            population.room()
        );
        let mut signal_credit = cache
            .reserve_temporary_cpu(2 * 1024 * 1024 + 64)
            .context("traffic actual signals source retention")?;
        // Signals belong to this map, unlike the shared model/animation assets.
        let signals = FetchAssets(map_base.to_owned())
            .read_limited("signals.json", None, 1024 * 1024, false)
            .await?
            .context("actual map signals")?;
        signal_credit.shrink_to(signals.capacity() + 64)?;
        let mut cycle_credit = cache
            .reserve_temporary_cpu(32 * 1024 * 1024)
            .context("traffic actual cycles/FigureKit cold credit")?;
        let raw = source
            .read_limited("figures.glb", None, 16 * 1024 * 1024, false)
            .await?
            .context("actual figures source")?;
        let cycles = CycleAssets::prepare_with_ridden(&mvp.avatar, &raw, true)?;
        ensure!(
            raw.capacity() + cycles.retained_bytes() + 16 * 1024 * 1024 <= cycle_credit.bytes(),
            "traffic genuine FigureKit decode/current overlap"
        );
        drop(raw);
        cycle_credit.shrink_to(cycles.retained_bytes() + 2 * size_of::<usize>())?;
        let mut detailed_credit = cache
            .reserve_temporary_cpu(64 * 1024 * 1024)
            .context("traffic actual M013 cold credit")?;
        let choice = AvatarChoice::new(9)?;
        let raw = source
            .read_limited(
                &format!("rocketbox/{}.glb", choice.id()),
                None,
                16 * 1024 * 1024,
                false,
            )
            .await?
            .context("M013 actual model")?;
        let clips = source
            .read_limited("rocketbox/clips.bin", None, 8 * 1024 * 1024, false)
            .await?
            .context("actual motion")?;
        let actions = source
            .read_limited("rocketbox/actions.bin", None, 1024 * 1024, false)
            .await?
            .context("actual actions")?;
        let detailed = Arc::new(PreparedAvatar::prepare(
            choice,
            &raw,
            &clips,
            &actions,
            AvatarAppearance {
                look: None,
                outfit: -1,
            },
        )?);
        ensure!(
            raw.capacity()
                + clips.capacity()
                + actions.capacity()
                + detailed.retained_bytes()
                + 256 * 1024
                <= detailed_credit.bytes(),
            "traffic actual M013 cold/current ownership"
        );
        drop((raw, clips, actions));
        detailed_credit.shrink_to(detailed.retained_bytes() + 2 * size_of::<usize>())?;
        let mut driver_credit = cache
            .reserve_temporary_cpu(4 * 1024 * 1024)
            .context("traffic actual seated-driver decode credit")?;
        let raw = source
            .read_limited("car-drivers.glb", None, 1024 * 1024, false)
            .await?
            .context("actual driver donor source")?;
        let drivers = PreparedTrafficDrivers::decode(&raw)?;
        ensure!(
            raw.capacity() + drivers.retained_bytes() + 1024 * 1024 <= driver_credit.bytes(),
            "traffic actual seated driver decode overlap"
        );
        drop(raw);
        driver_credit.shrink_to(drivers.retained_bytes())?;
        let pictures = sop_render::city_cycles::RIDDEN_CPU_CAPACITY_BYTES
            + sop_render::ground_bags::CPU_CAPACITY_BYTES
            + sop_render::near_city_drivers::CPU_CAPACITY_BYTES
            + sop_render::city_avatars::source_people_cpu_capacity_bytes(&detailed, 48)?
            + size_of::<Self>();
        let picture_credit = cache
            .reserve_temporary_cpu(pictures)
            .context("traffic retained renderer coordinators/poses")?;
        let gpu = sop_render::city_cycles::ridden_gpu_bytes(&cycles.bodies, &cycles.parts)
            + (cycles.figures.parts().len() * 4
                + population.simple() * sop_render::simple_people::INSTANCE_BYTES)
            + sop_render::ground_bags::source_gpu_bytes(&cycles.parts)
            + sop_render::near_city_drivers::source_gpu_bytes(&drivers)
            + usize::try_from(
                sop_render::city_avatars::source_people_portable_gpu_bytes(
                    &detailed,
                    &wgpu::Limits::default(),
                    48,
                )?
                .total(),
            )?;
        let police=crate::police::Assets::prepare(cache,index,source,map_base).await?;
        Ok(Self {
            population,
            police,
            cycles,
            detailed,
            drivers,
            gpu,
            signals,
            _signals: signal_credit,
            _cycles: cycle_credit,
            _detailed: detailed_credit,
            _drivers: driver_credit,
            _pictures: picture_credit,
        })
    }
    /// The snapshot the first City is constructed from (and the room every
    /// later candidate copies). Its current factors are not reread later.
    pub fn start_population(&self) -> super::Population {
        self.population
    }
    pub fn view(&self, mvp: &Mvp, cache: &Cache<PreparedTile>) -> Result<CycleView> {
        ensure!(cache.owns_temporary_cpu(&self._cycles),"cycle picture same model Cache");
        CycleView::new_population_cached(
            self.cycles.clone(),
            &mvp.avatar,
            self.detailed.clone(),
            sop_world::models::avatar::source_outfit,
            self.population.people(),
            cache,
        )
    }
    /// Caller prepays every resident in the existing Source actor owner.
    /// Each genuine upload separately owns its same-cache copy allowance
    /// until acknowledgement, before the next constructor starts.
    pub async fn prepare_gpu(
        &self,
        mvp: &Mvp,
        r: &mut Renderer,
        graph: &sop_core::network::GraphBudget,
        cache: &Cache<PreparedTile>,
        air_capacity:usize,
        people_capacity:[usize;2],
    ) -> Result<()> {
        let upload=crate::source::ActorUpload::new(cache,r,sop_render::city_cycles::ridden_gpu_bytes(&self.cycles.bodies,&self.cycles.parts))?;
        let ready = r
            .prepare_city_cycles_with_ridden(
                &self.cycles.bodies,
                &self.cycles.parts,
                true,
                self.cycles.ridden_wheels.as_ref(),
            )
            .await?;
        r.install_city_cycles(ready, &self.cycles.bodies)?;
        upload.acknowledged(r).await?;
        // Same C as the retained invoice in `gpu`, also on GPU recovery.
        let simple=self.population.simple();
        let upload=crate::source::ActorUpload::new(cache,r,self.cycles.figures.parts().len()*4+simple*sop_render::simple_people::INSTANCE_BYTES)?;
        let ready = r
            .prepare_source_people(&mvp.avatar, &self.cycles.figures, simple, graph)
            .await?;
        r.install_simple_people(ready, &mvp.avatar)?;
        upload.acknowledged(r).await?;
        let upload=crate::source::ActorUpload::new(cache,r,sop_render::ground_bags::source_gpu_bytes(&self.cycles.parts))?;
        let ready = r.prepare_ground_bags(&self.cycles.parts).await?;
        r.install_ground_bags(ready, &self.cycles.parts)?;
        upload.acknowledged(r).await?;
        // The temporary single-avatar pose is also owned during conversion.
        let upload=crate::source::ActorUpload::new(cache,r,usize::try_from(sop_render::city_avatars::source_people_portable_gpu_bytes(&self.detailed,&r.device.limits(),48)?.total())?+5376)?;
        let ready = r.prepare_source_civilian_people(&self.detailed, 48).await?;
        ensure!(
            ready.retained_cpu_bytes()
                <= sop_render::city_avatars::source_people_cpu_capacity_bytes(&self.detailed, 48)?,
            "traffic actual shared avatar coordinator"
        );
        r.install_city_avatars(ready, &self.detailed.source)?;
        upload.acknowledged(r).await?;
        let upload=crate::source::ActorUpload::new(cache,r,sop_render::near_city_drivers::source_gpu_bytes(&self.drivers))?;
        let ready = r.prepare_near_city_drivers(&self.drivers).await?;
        r.install_near_city_drivers(ready, &self.drivers)?;
        upload.acknowledged(r).await?;
        self.police.prepare_gpu(cache,r,air_capacity,people_capacity).await?;
        Ok(())
    }
    pub fn supports(
        &self,
        mvp: &Mvp,
        need: sop_core::traffic::VehicleNeed,
        roads: &crate::van::Assets,
    ) -> bool {
        match need.kind {
            sop_core::driving::VehicleKind::FourWheel(class) => roads.near.get(class).is_some(),
            sop_core::driving::VehicleKind::TwoWheel(_) => self.cycles.owns(&mvp.avatar),
        }
    }
    pub fn person(&self, mvp: &Mvp, p: &sop_core::crowd::Person) -> bool {
        self.cycles.supports(&mvp.avatar, p.appearance.look)
    }
    pub fn cpu_bytes(&self) -> usize {
        self._signals.bytes()
            + self.police.bytes()
            + self._cycles.bytes()
            + self._detailed.bytes()
            + self._drivers.bytes()
            + self._pictures.bytes()
    }
}
