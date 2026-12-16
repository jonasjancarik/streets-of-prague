//! Source main.ts birdsView. Read the completed city hash and current owners.
use crate::{App, GroundView, native_motion, native_traffic};
use anyhow::{Context, Result};
use glam::{DVec2, DVec3};
use sop_core::{
    birds::{CAR, Habitat, SHY, View},
    play::Ground,
};
use sop_world::models::birds::{FILE, FILE_BYTES, decode};
use std::cell::Cell;

pub(super) async fn prepare(renderer: &mut sop_render::Renderer, location: &str) -> Result<()> {
    let bytes = crate::assets::Assets::new(location)?
        .read_bounded(FILE, FILE_BYTES)
        .await?;
    let geometry = tokio::task::spawn_blocking(move || decode(&bytes)).await??;
    renderer.prepare_birds(&geometry).await
}

struct City<'a> {
    app: &'a App,
    world: GroundView<'a>,
    error: Cell<Option<sop_core::network::NetworkError>>,
}
impl Habitat for City<'_> {
    fn ground(&self, p: DVec2) -> f64 {
        sop_core::support::guess(&self.world, p.x, p.y).1
    }
    fn water(&self, p: DVec2) -> bool {
        self.world.water_at(p.x, p.y) == Some(true)
    }
    fn open(&self, p: DVec2) -> bool {
        sop_world::terraces::Site::open(&self.world, p.x, p.y)
    }
    fn threat(&self, p: DVec2) -> Option<DVec2> {
        let a = self.app;
        let g = &a.game;
        let (me, r) = if g.driving {
            (DVec2::new(g.car.x, g.car.y), CAR)
        } else {
            (DVec2::new(g.walker.x, g.walker.y), SHY)
        };
        if !a.player_air.active() && (me.x - p.x).hypot(me.y - p.y) < r {
            return Some(me);
        }
        let traffic = a.city_traffic.as_ref()?;
        let mut hit = None;
        if let Err(e) = traffic.frozen_cars_near(p.to_array(), CAR, &mut |key| {
            if hit.is_none()
                && let Some(car) = a.current_near_car(traffic, key)
                && car.vx.hypot(car.vy) > 1.5
            {
                hit = Some(DVec2::new(car.x, car.y));
            }
            Ok(())
        }) {
            self.error.set(Some(e));
        }
        hit
    }
}
impl App {
    pub(super) fn current_near_car<'a>(
        &'a self,
        traffic: &'a native_traffic::NativeTraffic,
        key: native_traffic::BodyKey,
    ) -> Option<&'a sop_core::driving::Car> {
        let body = match key {
            native_traffic::BodyKey::Foreground => native_motion::Key::Foreground,
            native_traffic::BodyKey::City(id) => native_motion::Key::City(id),
        };
        self.player_vehicle
            .body(&self.game, body)
            .map(|(car, _)| car)
            .or_else(|| {
                let native_traffic::BodyKey::City(id) = key else {
                    return None;
                };
                self.city_motion
                    .as_ref()
                    .and_then(|(m, _)| m.vehicle(id))
                    .or_else(|| traffic.vehicle(id))
                    .or_else(|| self.police.owner.as_ref().and_then(|p| p.vehicle(id)))
                    .or_else(|| self.medical.owner.as_deref().and_then(|p| p.vehicle(id)))
                    .or_else(|| self.fire.owner.as_deref().and_then(|p| p.vehicle(id)))
                    .map(|v| &v.car)
            })
    }
    pub(super) fn refresh_birds(&mut self, dt: f64) -> Result<()> {
        if !self.options.stream || !self.options.source_atmosphere {
            return Ok(());
        }
        let (Some(gpu), Some(mvp), Some(camera), Some(origin), Some(light)) = (
            &self.gpu,
            &self.mvp,
            self.camera,
            self.street_lamps.view,
            self.lighting_state,
        ) else {
            return Ok(());
        };
        let weather = self.progress.weather.conditions();
        let v = View {
            at: DVec2::from_array(origin.point),
            radius: origin.radius - 10.,
            height: if self.render_life_size() {
                1000.
            } else {
                origin.height
            },
            dark: light.dark,
            rain: weather.rain,
            snow: weather.snow,
        };
        let street = self.render_models().then(|| {
            (
                DVec3::from_array(self.model_eye(camera)),
                self.model_quality().car_reach,
            )
        });
        let mut birds = std::mem::take(&mut self.birds);
        let world = City {
            app: self,
            world: GroundView::new(&mvp.world, self.streaming.as_ref()),
            error: Cell::new(None),
        };
        if dt > 0. {
            birds.update(dt, v, &world);
        }
        let result = gpu.renderer.stage_birds(&mut birds, v, &world, street);
        let error = world.error.take();
        self.birds = birds;
        if let Some(e) = error {
            anyhow::bail!("Source birds traffic: {e:?}")
        }
        result.context("Source bird picture")
    }
}
