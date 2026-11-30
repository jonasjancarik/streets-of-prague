//! Bounded native save work. Snapshot small live state on the event thread;
//! encode, projection, schema validation and atomic file writes run on a worker.
use anyhow::{Context, Result, ensure};
use sop_app::{
    persistence::{
        self, FileStorage, SaveData, Storage,
        live::{self, LocalPose},
    },
    progress::Progress,
};
use sop_core::{play::Game, vehicle::FourWheelClass};
use sop_world::MapIndex;
use std::{path::PathBuf, sync::Arc};
pub mod restore;

pub struct Session {
    root: Option<PathBuf>,
    base: Option<Arc<SaveData>>,
    base_car_key: Option<u64>,
    busy: bool,
    pub interval: f64,
    pub message: String,
    pub last_slot: Option<String>,
    pub completed: u64,
}
pub struct Snapshot {
    at: f64,
    pose: LocalPose,
    progress: Progress,
    car: Option<NativeHatch>,
}
struct NativeHatch {
    key: u64,
    paint: String,
    damage: f64,
}
pub struct WriteJob {
    root: PathBuf,
    index: Arc<MapIndex>,
    base: Option<Arc<SaveData>>,
    base_car_key: Option<u64>,
    snapshot: Snapshot,
    pub slot: String,
}
pub struct Written {
    pub slot: String,
    pub result: Result<Arc<SaveData>, String>,
    car_key: Option<u64>,
}
impl Session {
    pub fn new(root: Option<PathBuf>) -> Self {
        Self {
            message: if root.is_some() {
                "F5 SAVE"
            } else {
                "SAVING OFF"
            }
            .into(),
            root,
            base: None,
            base_car_key: None,
            busy: false,
            interval: 0.,
            last_slot: None,
            completed: 0,
        }
    }
    pub fn enabled(&self) -> bool {
        self.root.is_some()
    }
    pub fn busy(&self) -> bool {
        self.busy
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"enabled":self.enabled(),"busy":self.busy,"message":self.message,"last_slot":self.last_slot,"completed":self.completed})
    }
    pub fn install_restored(&mut self, data: Arc<SaveData>, car_key: Option<u64>) -> Result<()> {
        ensure!(!self.busy, "save worker is busy");
        self.base = Some(data);
        self.base_car_key = car_key;
        self.interval = 0.;
        self.message = "RESUMED   F5 SAVE".into();
        Ok(())
    }
    pub fn snapshot(
        at: f64,
        game: &Game,
        progress: &Progress,
        paint: &str,
        key: u64,
    ) -> Result<Snapshot> {
        ensure!(!progress.health.dead(), "cannot save while dead");
        let (pose, car) = if game.driving {
            ensure!(
                game.car
                    .four_wheel()
                    .is_some_and(|c| c.class == FourWheelClass::Hatch && c.variant.is_none()),
                "vehicle model is not prepared for save capture"
            );
            ensure!(
                game.car.damage_state().is_some_and(|d| d.undamaged())
                    && game.car.rollover().is_none(),
                "vehicle dent/lamp/ram or rollover state is not prepared for native save capture"
            );
            ensure!(
                game.car
                    .bridge()
                    .is_some_and(|b| b.fatal().is_none() && b.snapshot().overboard.is_none())
                    && game
                        .car
                        .physical
                        .as_ref()
                        .is_none_or(|p| p.fatal_rim().is_none()),
                "vehicle bridge fall or failed query state is not prepared for native save capture"
            );
            (
                LocalPose {
                    east: game.car.x,
                    north: game.car.y,
                    heading: game.car.h,
                },
                Some(NativeHatch {
                    key,
                    paint: paint.to_owned(),
                    damage: game.car.damage,
                }),
            )
        } else {
            (
                LocalPose {
                    east: game.walker.x,
                    north: game.walker.y,
                    heading: game.walker.h,
                },
                None,
            )
        };
        Ok(Snapshot {
            at,
            pose,
            progress: progress.clone(),
            car,
        })
    }
    pub fn begin(
        &mut self,
        index: Arc<MapIndex>,
        snapshot: Snapshot,
        slot: Option<String>,
    ) -> Result<WriteJob> {
        let root = self.root.clone().context("saving requires --save-dir")?;
        ensure!(!self.busy, "save worker is busy");
        let slot = slot.unwrap_or_else(|| persistence::new_slot(snapshot.at as u64));
        ensure!(
            slot == "auto"
                || slot.strip_prefix("hand:").is_some_and(|n| !n.is_empty()
                    && n.len() <= 20
                    && n.bytes().all(|b| b.is_ascii_digit())),
            "invalid source save slot"
        );
        self.busy = true;
        self.message = "SAVING...".into();
        Ok(WriteJob {
            root,
            index,
            base: self.base.clone(),
            base_car_key: self.base_car_key,
            snapshot,
            slot,
        })
    }
    /// Return retired raw state to the host for worker-thread destruction.
    pub fn finish(&mut self, written: Written) -> (bool, Option<Arc<SaveData>>) {
        self.busy = false;
        match written.result {
            Ok(data) => {
                let retired = self.base.replace(data);
                self.base_car_key = written.car_key;
                self.last_slot = Some(written.slot);
                self.completed += 1;
                self.message = "SAVED   F5 SAVE AGAIN".into();
                (true, retired)
            }
            Err(error) => {
                tracing::warn!(%error,"native save failed; previous slot retained");
                self.message = "SAVE FAILED   F5 RETRY".into();
                (false, None)
            }
        }
    }
}
impl WriteJob {
    pub fn run(self) -> Written {
        let result = (|| -> Result<Arc<SaveData>> {
            let data = self.capture()?.patched([persistence::SavePatch::set(
                &["season"],
                serde_json::json!(self.snapshot.progress.season_day),
            )])?;
            let encoded = persistence::encode(&data)?;
            let mut storage = FileStorage::open(&self.root)?;
            storage.set_item(&persistence::key(&self.slot), &encoded)?;
            Ok(Arc::new(data))
        })()
        .map_err(|e| format!("{e:#}"));
        Written {
            car_key: self.snapshot.car.as_ref().map(|c| c.key),
            slot: self.slot,
            result,
        }
    }
    fn capture(&self) -> Result<SaveData> {
        let s = &self.snapshot;
        let p = &s.progress;
        let descriptor = s.car.as_ref().map(|c| live::QualifiedCarDescriptor {
            type_key: "hatch",
            paint: &c.paint,
            model: None,
        });
        let car = s
            .car
            .as_ref()
            .map(|c| {
                serde_json::value::to_raw_value(&serde_json::json!({
                    "type":"hatch", "paint":c.paint, "variant":null,
                    "damage":c.damage, "broken":0, "blows":[]
                }))
            })
            .transpose()?;
        let car_input = descriptor
            .zip(car.as_deref())
            .map(|(descriptor, raw)| live::QualifiedCarInput { descriptor, raw });
        if let Some(base) = self.base.as_deref() {
            let input = live::CaptureInput {
                at: s.at,
                pose: s.pose,
                clock: &p.clock,
                wallet: &p.wallet,
                health: &p.health,
                ticket: p.ticket_capture,
                car: match descriptor {
                    Some(descriptor) => live::CarCapture::Occupied {
                        descriptor,
                        damage: s.car.as_ref().unwrap().damage,
                    },
                    None => live::CarCapture::Exited,
                },
            };
            let baseline_on_foot = base
                .field_raw(&["car"])?
                .is_some_and(|raw| raw.get().trim() == "null");
            let same_car = self.base_car_key == s.car.as_ref().map(|c| c.key);
            let new_vehicle = car_input.filter(|_| baseline_on_foot || !same_car);
            return Ok(if let Some(car) = new_vehicle {
                live::capture_new_vehicle(base, &self.index, input, car)?
            } else {
                live::capture_existing(base, &self.index, input)?
            });
        }
        // These describe this fresh MVP session. They must never replace raw
        // state belonging to an imported document.
        let street = serde_json::value::RawValue::from_string("null".into())?;
        let weather = serde_json::value::RawValue::from_string(serde_json::to_string(
            &serde_json::json!({"kind":p.weather.kind(),"fixed":p.weather.fixed}),
        )?)?;
        let jobs = serde_json::value::RawValue::from_string(
            r#"{"done":{},"failed":0,"earned":0}"#.into(),
        )?;
        let rep = serde_json::value::RawValue::from_string("{}".into())?;
        Ok(live::capture_fresh(
            &self.index,
            live::FreshCaptureInput {
                at: s.at,
                pose: s.pose,
                clock: &p.clock,
                wallet: &p.wallet,
                health: &p.health,
                street: &street,
                heat: 0.,
                season: Some(p.season_day),
                weather: &weather,
                jobs: &jobs,
                rep: &rep,
                car: car_input.map_or(live::FreshCar::OnFoot, live::FreshCar::Occupied),
                ticket: live::FreshTicket::Absent,
            },
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unsupported_owned_dents_and_undamaged_rollover_never_lose_state_in_capture() {
        let mut game = Game::default();
        game.driving = true;
        game.car.damage = 7.5;
        let progress = Progress::new(
            sop_core::clock::PragueTime {
                day: 0,
                seconds: 0.,
            },
            110.,
        )
        .unwrap();
        assert!(Session::snapshot(1., &game, &progress, "#a03f3f", 1).is_ok());
        game.car.dent_at(0.1, 0.2, 2., None).unwrap();
        assert!(!game.car.damage_state().unwrap().blows().is_empty());
        assert!(Session::snapshot(1., &game, &progress, "#a03f3f", 1).is_err());
        game.car = sop_core::driving::Car::new(1., -179., 0.);
        let mut wire = serde_json::to_value(&game.car).unwrap();
        wire["bridge"] = serde_json::json!({"overboard":{"level":1,"z":10.,"down":true}});
        game.car = serde_json::from_value(wire).unwrap();
        assert!(game.car.bridge().unwrap().snapshot().overboard.is_some());
        assert!(Session::snapshot(1., &game, &progress, "#a03f3f", 1).is_err());
        game.car = sop_core::driving::Car::new(1., -179., 0.);
        let profile = sop_core::vehicle::profile(FourWheelClass::Hatch, None).unwrap();
        let rollover = sop_core::rollover::Rollover::lying(&profile, std::f64::consts::PI).unwrap();
        let mut wire = serde_json::to_value(&game.car).unwrap();
        wire["rollover"] = serde_json::to_value(rollover.snapshot()).unwrap();
        game.car = serde_json::from_value(wire).unwrap();
        assert!(game.car.damage_state().unwrap().undamaged());
        assert!(game.car.rollover().is_some());
        assert!(Session::snapshot(1., &game, &progress, "#a03f3f", 1).is_err());
    }
}
