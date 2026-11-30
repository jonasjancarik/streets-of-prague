//! Restore admission is narrower than save decoding. Unsupported live systems
//! are reported explicitly and their original files are never rewritten.
use anyhow::{Context, Result, ensure};
use sop_app::{
    persistence::{self, FileStorage, SaveData, Storage, live::RestorePlan},
    progress::Progress,
};
use sop_core::{money::js_round, play::Game};
use sop_world::{
    MapIndex,
    bounded::World,
    streaming::{Coverage, TileId},
};
use std::{collections::BTreeMap, path::Path, sync::Arc};

pub struct Resume {
    pub data: Arc<SaveData>,
    pub plan: RestorePlan,
    pub target: [f64; 2],
    pub placing: bool,
}
impl Resume {
    pub fn read(root: &Path, slot: &str, index: &MapIndex) -> Result<Self> {
        let storage = FileStorage::open(root)?;
        let raw = storage
            .get_item(&persistence::key(slot))?
            .context("save slot is absent")?;
        let data = match persistence::check(&raw, &index.area) {
            persistence::Check::Ok(data) => Arc::new(data),
            persistence::Check::OtherArea => {
                anyhow::bail!("save belongs to another map area; original retained")
            }
            persistence::Check::Unreadable => {
                anyhow::bail!("save is unreadable or unsupported; original retained")
            }
        };
        let plan = persistence::live::prepare_restore(&data, index)?;
        let coverage = Coverage::new(index);
        // This host has no country provider. Available map-tile coverage is its
        // actual world.hasAt boundary, not current transient cache residency.
        let target = if coverage.at(plan.target).is_some() {
            plan.target
        } else {
            plan.unavailable_fallback
        };
        ensure!(
            coverage.at(target).is_some(),
            "resume fallback has no available map tile"
        );
        Ok(Self {
            data,
            plan,
            target,
            placing: false,
        })
    }
    pub fn qualify(&self, paint: &str) -> Result<()> {
        let d = &self.data;
        ensure!(
            d.field_value(&["weather", "kind"])? == Some(serde_json::json!("clear"))
                && d.field_value(&["weather", "fixed"])? == Some(serde_json::json!(true)),
            "saved weather is not implemented by native presentation; original retained"
        );
        ensure!(
            self.plan.vitals.heat == 0.,
            "saved police heat requires the unported responders; original retained"
        );
        if let Some(car) = &self.plan.car {
            let desc = car
                .descriptor
                .as_ref()
                .context("saved vehicle identity is not representable; original retained")?;
            ensure!(
                desc.type_key == "hatch" && desc.paint == paint && desc.model.is_none(),
                "saved vehicle model/paint is not prepared; original retained"
            );
            for field in ["box", "radio", "crush"] {
                ensure!(
                    d.field_raw(&["car", field])?.is_none(),
                    "saved car {field} is not implemented; original retained"
                );
            }
            ensure!(
                d.field_value(&["car", "broken"])?
                    .is_none_or(|v| v.as_f64() == Some(0.)),
                "saved broken parts are not implemented; original retained"
            );
            ensure!(
                d.field_value(&["car", "ram"])?
                    .is_none_or(|v| v == serde_json::Value::Bool(false)),
                "saved car armour is not implemented; original retained"
            );
            let blows = d.field_raw(&["car", "blows"])?;
            if blows.is_some() {
                ensure!(
                    d.field_value(&["car", "blows"])?
                        .is_some_and(|v| v.as_array().is_some_and(Vec::is_empty)),
                    "saved dents are not implemented; original retained"
                );
            }
        }
        Ok(())
    }
    /// Apply after the actual collision snapshot and renderer are ready. Source
    /// on-foot resume retains the existing walker heading, ignoring saved h.
    pub fn apply(
        self,
        game: &mut Game,
        progress: &mut Progress,
        foot: [f64; 2],
        ground: &impl sop_core::play::Ground,
    ) -> Result<Arc<SaveData>> {
        let heading = game.walker.h;
        game.walker.end_flight();
        game.walker_support = Default::default();
        [game.walker.x, game.walker.y] = foot;
        game.walker.h = heading;
        game.walker.vx = 0.;
        game.walker.vy = 0.;
        game.boarding = Default::default();
        game.driving = false;
        // Loading held the world paused. The admitted destination is now ready,
        // so the ordinary E controller can start the source resume transition.
        game.paused = false;
        progress.clock.t = self.plan.clock_t;
        progress.weather.set(sop_core::weather::Kind::Clear, true);
        progress.wallet.balance = self.plan.vitals.money;
        progress.wallet.set_held(self.plan.held_ticket);
        progress.health.resume_value(self.plan.vitals.health);
        progress.ticket_capture = persistence::live::TicketCapture::Unchanged;
        if let Some(day) = self
            .data
            .field_value(&["season"])?
            .and_then(|v| v.as_f64())
            .filter(|v| *v != 0.)
        {
            progress.season_day = js_round(day).clamp(1., 365.);
        }
        if let Some(car) = self.plan.car {
            game.car =
                sop_core::driving::Car::new(self.target[0], self.target[1], self.plan.car_heading);
            game.car.damage = car.damage;
            game.car_support = Default::default();
            let side = game.car.dimensions().width / 2. + 0.6;
            game.walker.x = game.car.x - game.car.h.sin() * side;
            game.walker.y = game.car.y + game.car.h.cos() * side;
            game.walker.h = game.car.h;
            game.refresh_support(ground);
            ensure!(
                game.interact(ground),
                "saved car timed entry is blocked; original retained"
            );
        }
        game.camera.fresh = true;
        Ok(self.data)
    }
}

/// Owned bounded collision references, held only while this restore is paused.
pub struct CollisionSnapshot {
    pub coverage: Coverage,
    pub worlds: BTreeMap<TileId, Arc<World>>,
}
impl CollisionSnapshot {
    pub fn place(self, target: [f64; 2]) -> Result<[f64; 2]> {
        sop_world::placement::nearest_walkable(
            |x, y| {
                let Some(id) = self.coverage.at([x, y]) else {
                    return Ok(255);
                };
                let world = self
                    .worlds
                    .get(&id)
                    .context("restore collision tile not ready")?;
                Ok(if world.blocked(x, y) { 255 } else { 0 })
            },
            target[0],
            target[1],
            150.,
        )
    }
}
