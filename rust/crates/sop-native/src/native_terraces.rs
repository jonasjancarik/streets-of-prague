//! Source maps without a terrace catalogue have no summer seating.
use crate::{App, GroundView, assets::Assets};
use anyhow::Result;
use sop_core::play::Ground;
use sop_world::terraces::{MAX_FILE, Site, Terraces};

pub(super) async fn load(data: &Assets) -> Result<Terraces> {
    match data.read_bounded("terraces.json", MAX_FILE).await {
        Ok(raw) if raw.is_empty() => Ok(Terraces::default()),
        Ok(raw) => Terraces::decode(&raw),
        Err(e)
            if e.chain().any(|cause| {
                cause
                    .downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                    || cause
                        .downcast_ref::<reqwest::Error>()
                        .is_some_and(|e| e.status() == Some(reqwest::StatusCode::NOT_FOUND))
            }) =>
        {
            Ok(Terraces::default())
        }
        Err(e) => Err(e),
    }
}
impl Site for GroundView<'_> {
    fn loaded(&self, x: f64, y: f64) -> bool {
        self.ready(x, y)
    }
    fn open(&self, x: f64, y: f64) -> bool {
        sop_core::support::untracked_cell(self, x, y) == Some(0)
            && self.road_at(x, y) != Some(true)
            && self.water_at(x, y) != Some(true)
    }
    fn ground(&self, x: f64, y: f64) -> f64 {
        sop_core::support::guess(self, x, y).1
    }
}
impl App {
    pub(super) fn refresh_seasonal_streets(&mut self, dt: f64) -> Result<()> {
        if let Some(gpu) = &mut self.gpu {
            let festive = sop_core::season::Season::at(self.progress.season_day)
                .is_some_and(|s| s.festive > 0.5);
            let windows = self.lighting_state.map_or(0., |s| s.windows as f32);
            gpu.renderer.banner_season(self.progress.season_day);
            gpu.renderer.show_christmas_lights(festive, windows)?;
        }
        let street=self.render_detail();
        if self.options.source_atmosphere && self.bin_source.is_some()
            && let (Some(stream),Some(gpu))=(&mut self.streaming,&self.gpu)
        {
            if let Some(camera)=self.camera {
                let plants=|radius|stream.cache.residents().filter(|r|stream.cache.playable(r.ticket.tile))
                    .filter_map(|r|r.payload.as_ref()?.world.standing.as_ref())
                    .flat_map(move |t|t.instances.perennials.candidates(camera.eye, radius));
                gpu.renderer.stage_park_beds(self.progress.season_day,camera.eye,plants)?;
            }
            let mut markets=std::mem::take(&mut stream.markets);
            markets.update(stream,dt,self.progress.clock.day(),self.progress.clock.hour(),self.progress.season_day,street);
            let anchors = std::array::from_fn(|i| {
                let site=markets.festive.iter().find(|site|site.index==i)?;
                markets.locations[i][0]?;
                let r=stream.cache.resident(stream.coverage.at(site.centre)?)?;
                Some((r.ticket,site.centre,&*r.payload.as_ref()?.world))
            });
            gpu.renderer.stage_festive(markets.locations,anchors,self.lighting_state.map_or(0.,|s|s.windows as f32),self.progress.weather.conditions().cover as f32)?;
            stream.markets=markets;
            let open=(8.0..18.0).contains(&self.progress.clock.hour()) && self.lighting_state.is_some_and(|s|s.dark<0.1);
            let mut rows=std::mem::take(&mut stream.markets.rows);
            stream.close.shop_displays(stream,open,&mut rows);
            stream.markets.rows=rows;
            #[cfg(feature="rapier-physics")]
            self.physics.sync_markets(u64::from(self.scene_epoch),&stream.markets.bodies)?;
            if self.terraces.places()==0{return gpu.renderer.stage_stalls(&stream.markets.rows);}
        }
        if self.terraces.places() == 0 {
            return Ok(());
        }
        let (Some(gpu), Some(mvp), Some(origin)) = (&self.gpu, &self.mvp, self.street_lamps.view)
        else {
            return Ok(());
        };
        let reach = if self.render_models() {
            self.model_quality().car_reach
        } else {
            0.
        };
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        self.terraces.update(
            dt,
            origin.point,
            origin.radius - 10.,
            self.progress.season_day,
            reach,
            &world,
        );
        gpu.renderer.stage_terraces(self.terraces.tables(), street)?;
        if let Some(stream)=&self.streaming{gpu.renderer.stage_stalls(&stream.markets.rows)?;}
        Ok(())
    }
}
