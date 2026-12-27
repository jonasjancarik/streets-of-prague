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
#[path = "saves/catalog.rs"]
pub mod catalog;
#[path = "saves/cycle.rs"]
pub mod cycle;
#[path = "saves/damage.rs"]
mod damage;
#[path = "saves/four_wheel.rs"]
pub mod four_wheel;
#[path = "saves/constructor.rs"]
mod constructor;
#[path = "saves/load.rs"]
pub mod load;
#[path = "saves/mission.rs"]
#[allow(
    dead_code,
    reason = "Live sealed mission receipts are integration-owner wiring"
)]
pub mod mission;
#[path = "saves/radio.rs"]
pub mod radio;
#[path = "saves/restore.rs"]
pub mod restore;
#[path = "saves/transfer.rs"]
#[allow(
    dead_code,
    reason = "Explicit file-transfer host wiring is integration-owner work"
)]
pub mod transfer;

type RetiredDocuments = (Arc<SaveData>, Option<Arc<SaveData>>);

pub struct Session {
    root: Option<PathBuf>,
    base: Option<Arc<SaveData>>,
    base_car_key: Option<u64>,
    // At most the last occupied document while the current save is Foot.
    // Never serialized into Foot or reused across a scene installation.
    last_occupied: Option<(u64, Arc<SaveData>)>,
    constructor_choice:Option<constructor::Choice>,
    busy: bool,
    pub interval: f64,
    pub message: String,
    pub last_slot: Option<String>,
    pub completed: u64,
}
/// A snapshot may outlive the graph receipt. Hold only the paid name, never
/// its tile or graph edge, through completion of an asynchronous write.
pub(crate) struct Street {
    pub name: Box<str>,
    _memory: sop_core::network::GraphMemory,
}

impl Street {
    pub fn retain(name: &str, budget: &sop_core::network::GraphBudget) -> Result<Arc<Self>> {
        let bytes = name.len().checked_add(size_of::<Self>() + 2 * size_of::<usize>())
            .context("street name size overflow")?;
        let memory = budget.reserve_memory(bytes)?;
        Ok(Arc::new(Self { name: name.into(), _memory: memory }))
    }
}

pub struct Snapshot {
    pub(crate) street: Option<Arc<Street>>,
    at: f64,
    pose: LocalPose,
    progress: Progress,
    car: Option<NativeCar>,
    mission: Option<mission::Capture>,
    police_heat:Option<f64>,
    /// Station, floor and seat of a player who saved in the metro.
    metro:Option<String>,
}
struct NativeCar {
    returning_source: Option<Arc<SaveData>>,
    source_owned_hatch:bool,
    key: u64,
    type_key: &'static str,
    paint: String,
    variant_name: Option<String>,
    damage: f64,
    dents: Option<sop_core::damage::DentState>,
    courier: Option<sop_core::driving::cycle::bags::BagColour>,
    radio: Option<i32>,
    preserved_radio: Option<Box<serde_json::value::RawValue>>,
}
impl Snapshot {
    /// Source captures the cable car's base anchor. The geometry-derived rider
    /// attachment is presentation support and does not add transport save state.
    pub fn with_funicular_anchor(mut self,anchor:[f64;2])->Result<Self>{
        ensure!(self.car.is_none()&&anchor.into_iter().all(f64::is_finite),"actual on-foot funicular capture anchor");
        self.pose.east=anchor[0];self.pose.north=anchor[1];Ok(self)
    }
    pub fn with_metro(mut self,at:Option<sop_metro::world::Saved>)->Self{
        self.metro=at.and_then(|at|serde_json::to_string(&at).ok());self
    }
    pub fn with_police_heat(mut self,heat:f64)->Result<Self>{
        ensure!(heat.is_finite()&&(0. ..=40.).contains(&heat),"actual police heat");self.police_heat=Some(heat);Ok(self)
    }
    /// Scalar receipt from the admitted mission owner, cumulative across worker
    /// saves. This cannot clear unrelated progress or decode raw state on frame.
    #[allow(dead_code, reason = "Live mission owner capture is host wiring")]
    pub fn with_mission_progress(mut self, capture: mission::Capture) -> Result<Self> {
        capture.validate()?;
        self.mission = Some(capture);
        Ok(self)
    }
    /// The caller retains this document for the SAME actual car lifetime even
    /// after an on-foot save changes Session.base to car:null. Keep source
    /// finite Numbers opaquely; RejectedNumber's private runtime marker is never
    /// a serialized substitute. An actual OwnerStation write always wins.
    #[allow(
        dead_code,
        reason = "Host retains the keyed source radio document separately"
    )]
    pub fn with_preserved_radio(mut self, key: u64, data: &SaveData) -> Result<Self> {
        let car = self
            .car
            .as_mut()
            .context("preserved radio requires an occupied car")?;
        ensure!(
            car.key == key,
            "preserved radio belongs to another car lifetime"
        );
        if data
            .field_raw(&["car"])?
            .as_ref()
            .is_none_or(|value| value.get().trim() == "null")
        {
            return Ok(self);
        }
        if let Some(raw) = data.field_raw(&["car", "radio"])? {
            let value: f64 =
                serde_json::from_str(raw.get()).context("validated preserved car radio number")?;
            ensure!(value.is_finite(), "preserved car radio must be finite");
            car.preserved_radio = Some(raw);
        }
        Ok(self)
    }
    /// Only actual source OwnerStation writes for this occupied lifetime may
    /// replace car.radio. Absence of a live radio owner leaves the raw field alone.
    #[allow(
        dead_code,
        reason = "Actual radio owner capture awaits integration-owner host wiring"
    )]
    pub fn with_radio_station(mut self, key: u64, station: i32) -> Result<Self> {
        radio::validate_station(station)?;
        let car = self
            .car
            .as_mut()
            .context("radio capture requires an occupied car")?;
        ensure!(
            car.key == key,
            "radio station belongs to another car lifetime"
        );
        car.radio = Some(station);
        Ok(self)
    }
}
pub struct WriteJob {
    create_new: bool,
    root: PathBuf,
    index: Arc<MapIndex>,
    base: Option<Arc<SaveData>>,
    base_car_key: Option<u64>,
    constructor_choice:Option<constructor::Choice>,
    snapshot: Snapshot,
    pub slot: String,
}
pub struct Written {
    pub slot: String,
    pub result: Result<Arc<SaveData>>,
    car_key: Option<u64>,
}
impl Written {
    pub fn storage_full(&self) -> bool {
        self.result.as_ref().err()
            .and_then(|error| error.downcast_ref::<std::io::Error>())
            .is_some_and(|error| matches!(error.kind(),
                std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded))
    }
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
            last_occupied: None,
            constructor_choice:None,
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
    /// Borrow the authoritative document; clone its Arc for cold worker-only
    /// projection, rather than JSON work or default replacement on frame.
    #[allow(dead_code, reason = "Live mission seed preparation is host wiring")]
    pub fn source_data(&self) -> Option<&Arc<SaveData>> {
        self.base.as_ref()
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"enabled":self.enabled(),"busy":self.busy,"message":self.message,"last_slot":self.last_slot,"completed":self.completed})
    }
    pub fn install_restored(&mut self, data: Arc<SaveData>, car_key: Option<u64>) -> Result<()> {
        self.install_restored_choice(data,car_key,None)
    }
    /// The held start screen has no live document baseline: New removed auto,
    /// while Return saved it for the real Continue reader to restore later.
    /// Preferences/manual slots and the monotonic worker receipt stay intact.
    pub fn clear_source_baseline(&mut self) -> Result<()> {
        ensure!(!self.busy,"save worker is busy");
        self.base=None;self.base_car_key=None;self.constructor_choice=None;
        self.last_occupied = None;
        self.interval=0.;self.last_slot=None;self.message="F5 SAVE".into();
        Ok(())
    }
    pub fn install_restored_choice(&mut self,data:Arc<SaveData>,car_key:Option<u64>,choice:Option<constructor::Choice>)->Result<()>{
        ensure!(!self.busy, "save worker is busy");
        ensure!(choice.as_ref().is_none_or(|c|car_key.is_some()&&c.owns(&data)),"constructor receipt belongs to another document or car lifetime");
        self.base = Some(data);
        self.base_car_key = car_key;
        self.last_occupied = None;
        self.constructor_choice=choice;
        self.interval = 0.;
        self.message = "RESUMED   F5 SAVE".into();
        Ok(())
    }
    /// Source capture() chooses the walker even when the controlled car
    /// has burnt before the driving role has been released. This decision
    /// only affects the document, never the active physical owner.
    pub fn captures_car(game: &Game) -> bool {
        game.driving && game.car.burnt != Some(true)
    }
    pub fn snapshot(
        at: f64,
        game: &Game,
        progress: &Progress,
        paint: &str,
        key: u64,
    ) -> Result<Snapshot> {
        ensure!(!progress.health.dead(), "cannot save while dead");
        let (pose, car) = if Self::captures_car(game) {
            ensure!(
                game.car
                    .four_wheel()
                    .is_some_and(|c| c.class == FourWheelClass::Hatch && c.variant.is_none()),
                "vehicle model is not prepared for save capture"
            );
            ensure!(
                game.car.bridge().is_some_and(|b| b.fatal().is_none())
                    && game
                        .car
                        .physical
                        .as_ref()
                        .is_none_or(|p| p.fatal_rim().is_none()),
                "vehicle failed query state is not prepared for native save capture"
            );
            (
                LocalPose {
                    east: game.car.x,
                    north: game.car.y,
                    heading: game.car.h,
                },
                Some(NativeCar {
                    returning_source: None,
                    source_owned_hatch:false,
                    key,
                    type_key: "hatch",
                    paint: paint.to_owned(),
                    variant_name: None,
                    damage: game.car.damage,
                    dents: Some(
                        *game
                            .car
                            .damage_state()
                            .context("vehicle dent state is absent")?,
                    ),
                    courier: None,
                    radio: None,
                    preserved_radio: None,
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
            street: None,
            at,
            pose,
            progress: progress.clone(),
            car,
            mission: None,
            police_heat:None,
            metro:None,
        })
    }
    pub fn begin(
        &mut self,
        index: Arc<MapIndex>,
        mut snapshot: Snapshot,
        slot: Option<String>,
    ) -> Result<WriteJob> {
        let root = self.root.clone().context("saving requires --save-dir")?;
        ensure!(!self.busy, "save worker is busy");
        let create_new = slot.is_none();
        let slot = slot.unwrap_or_else(|| persistence::new_slot(snapshot.at as u64));
        ensure!(
            slot == "auto"
                || slot.strip_prefix("hand:").is_some_and(|n| !n.is_empty()
                    && n.len() <= 20
                    && n.bytes().all(|b| b.is_ascii_digit())),
            "invalid source save slot"
        );
        if let Some(car) = &mut snapshot.car {
            car.returning_source = self.last_occupied.as_ref()
                .filter(|(key, _)| *key == car.key)
                .map(|(_, source)| source.clone());
        }
        self.busy = true;
        self.message = "SAVING...".into();
        Ok(WriteJob {
            create_new,
            root,
            index,
            base: self.base.clone(),
            base_car_key: self.base_car_key,
            constructor_choice:self.constructor_choice.clone(),
            snapshot,
            slot,
        })
    }
    /// Return retired raw state to the host for worker-thread destruction.
    pub fn finish(&mut self, written: Written) -> (bool, Option<RetiredDocuments>) {
        self.busy = false;
        let full = written.storage_full();
        match written.result {
            Ok(data) => {
                let mut retired = self.base.replace(data);
                let older = if written.car_key.is_some() {
                    self.constructor_choice = None;
                    self.last_occupied.take().map(|(_, data)| data)
                } else {
                    if let Some(key) = self.base_car_key {
                        self.last_occupied = retired.take().map(|data| (key, data));
                    }
                    None
                };
                self.base_car_key = written.car_key;
                self.last_slot = Some(written.slot);
                self.completed += 1;
                self.message = "SAVED   F5 SAVE AGAIN".into();
                (true, retired.map(|document| (document, older)))
            }
            Err(error) => {
                tracing::warn!(error = %format_args!("{error:#}"),"native save durability not confirmed");
                self.message = if full {
                    "STORAGE FULL   F5 RETRY"
                } else {
                    "SAVE FAILED   F5 RETRY"
                }.into();
                (false, None)
            }
        }
    }
}
impl WriteJob {
    pub fn run(self) -> Written {
        self.run_with(|job| {
            let data = job.capture()?.patched([persistence::SavePatch::set(
                &["season"],
                serde_json::json!(job.snapshot.progress.season_day),
            )])?;
            let encoded = persistence::encode(&data)?;
            let mut storage = FileStorage::open(&job.root)?;
            // Source newSlot uses Date.now(). A clock rollback or another
            // writer can win that name between capture and publication.
            let key = persistence::key(&job.slot);
            if job.create_new {
                storage.insert_item(&key, &encoded)?;
            } else {
                storage.set_item(&key, &encoded)?;
            }
            Ok(Arc::new(data))
        })
    }
    fn run_with(self, write: impl FnOnce(&Self) -> Result<Arc<SaveData>>) -> Written {
        // An unwinding adapter must still release the event thread's busy
        // flag via the normal failed receipt. Never claim a successful write.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| write(&self)))
            .unwrap_or_else(|_| Err(anyhow::anyhow!("save worker failed")));
        Written {
            car_key: self.snapshot.car.as_ref().map(|c| c.key),
            slot: self.slot,
            result,
        }
    }
    fn capture(&self) -> Result<SaveData> {
        let data = self.capture_fields()?;
        let data = if let Some(capture) = self.snapshot.mission {
            capture.patch(data)?
        } else {
            data
        };
        let car = self.snapshot.car.as_ref();
        let data = if car.is_some_and(|c| {
            matches!(
                c.type_key,
                "van" | "suv" | "estate" | "mini" | "mpv" | "smallvan" | "classic" | "coupe" | "pickup" | "taxi" | "bus" | "minibus" | "ambulance" | "fire" | "truck" | "artic" | "garbage"
            ) || c.source_owned_hatch
        }) {
            four_wheel::source_optionals(data)?
        } else {
            data
        };
        if let Some(station) = car.and_then(|c| c.radio) {
            radio::capture(data, Some(station))
        } else if let Some(raw) = car.and_then(|c| c.preserved_radio.as_deref()) {
            Ok(data.patched([persistence::SavePatch::from_raw(
                &["car", "radio"],
                raw.get(),
            )])?)
        } else {
            Ok(data)
        }
    }
    fn capture_fields(&self) -> Result<SaveData> {
        let s = &self.snapshot;
        let p = &s.progress;
        let descriptor = s.car.as_ref().map(|c| live::QualifiedCarDescriptor {
            type_key: c.type_key,
            paint: &c.paint,
            model: c.variant_name.as_deref(),
        });
        let car = s
            .car
            .as_ref()
            .map(|c| {
                match &c.dents {
                    Some(dents) => serde_json::value::to_raw_value(&serde_json::json!({
                        "type":c.type_key, "paint":c.paint, "variant":c.variant_name,
                        "damage":c.damage, "broken":dents.broken(), "blows":dents.blows(), "ram":dents.ram()
                    })),
                    None => cycle::raw(c),
                }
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
            // Merge only the returning vehicle into the latest Foot document.
            // The newer wallet, mission, weather and all other fields win.
            let returning = s.car.as_ref().and_then(|car| car.returning_source.as_ref());
            let rejoined = if let Some(previous) = returning {
                let raw = previous.field_raw(&["car"])?.context("returning vehicle absent")?;
                Some(base.patched([persistence::SavePatch::from_raw(&["car"], raw.get())])?)
            } else {
                None
            };
            let base = rejoined.as_ref().unwrap_or(base);
            let baseline_on_foot = base
                .field_raw(&["car"])?
                .is_some_and(|raw| raw.get().trim() == "null");
            let same_car = returning.is_some() || self.base_car_key == s.car.as_ref().map(|c| c.key);
            let constructor_choice=same_car&&self.constructor_choice.as_ref().zip(returning.or(self.base.as_ref())).zip(s.car.as_ref()).is_some_and(|((choice,data),car)|choice.matches_descriptor(data,car.type_key,car.variant_name.as_deref(),&car.paint));
            let taxi_baseline = descriptor
                .filter(|d| d.type_key == "taxi" && same_car && !baseline_on_foot&&!constructor_choice)
                .map(|d| four_wheel::taxi_capture_baseline(base, d))
                .transpose()?;
            let base = taxi_baseline.as_ref().unwrap_or(base);
            let bus_baseline=descriptor.filter(|d|matches!(d.type_key,"bus"|"minibus")&&same_car&&!baseline_on_foot).map(|d|four_wheel::bus_capture_baseline(base,d)).transpose()?;
            let base=bus_baseline.as_ref().unwrap_or(base);
            let ambulance_baseline=descriptor.filter(|d|d.type_key=="ambulance"&&same_car&&!baseline_on_foot).map(|d|four_wheel::ambulance_capture_baseline(base,d)).transpose()?;
            let base=ambulance_baseline.as_ref().unwrap_or(base);
            let fire_baseline=descriptor.filter(|d|d.type_key=="fire"&&same_car&&!baseline_on_foot).map(|d|four_wheel::fire_capture_baseline(base,d)).transpose()?;
            let base=fire_baseline.as_ref().unwrap_or(base);
            let chosen_raw = if constructor_choice {
                let actual = car.as_deref().context("chosen actual car absent")?;
                // This is the same leased car with a resolved descriptor.
                // Keep its original blow objects until damage::patch applies
                // the live fields by Source index, including merges at cap.
                let merged = constructor::replacement(base, actual)?;
                Some(if let Some(blows) = base.field_raw(&["car", "blows"])? {
                    persistence::RawObject::parse(&merged)?.patched([
                        persistence::SavePatch::from_raw(&["blows"], blows.get()),
                    ])?
                } else {
                    merged
                })
            } else {
                None
            };
            let chosen_input=descriptor.zip(chosen_raw.as_deref()).map(|(descriptor,raw)|live::QualifiedCarInput{descriptor,raw});
            let new_vehicle = car_input.filter(|_| baseline_on_foot || !same_car).or(chosen_input);
            let data = if let Some(car) = new_vehicle {
                live::capture_new_vehicle(base, &self.index, input, car)?
            } else {
                live::capture_existing(base, &self.index, input)?
            };
            // Weather is now a genuine native owner. Patch only its two Source
            // fields on capture; imported sibling metadata remains lossless.
            let kind=serde_json::to_string(&p.weather.kind())?;
            let fixed=if p.weather.fixed{"true"}else{"false"};
            let data=data.patched([
                persistence::SavePatch::set(&["street"], serde_json::json!(s.street.as_ref().map(|s| s.name.as_ref()))),
                persistence::SavePatch::from_raw(&["weather","kind"],&kind),
                persistence::SavePatch::from_raw(&["weather","fixed"],fixed),
            ])?;
            let data=if let Some(heat)=s.police_heat{data.patched([persistence::SavePatch::from_raw(&["heat"],&serde_json::to_string(&heat)?)])?}else{data};
            // An earlier trip in the same slot must not put the player back underground.
            let data=if s.metro.is_some()||data.field_value(&["metro"]).ok().flatten().is_some(){data.patched([persistence::SavePatch::from_raw(&["metro"],s.metro.as_deref().unwrap_or("null"))])?}else{data};
            return match &s.car {
                Some(c) => match &c.dents {
                    Some(dents) => damage::patch(data, dents),
                    None => cycle::patch(data, c.courier),
                },
                None => Ok(data),
            };
        }
        // These describe this fresh MVP session. They must never replace raw
        // state belonging to an imported document.
        let street = serde_json::value::to_raw_value(&s.street.as_ref().map(|s| s.name.as_ref()))?;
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
                heat: s.police_heat.unwrap_or(0.),
                season: Some(p.season_day),
                weather: &weather,
                jobs: &jobs,
                rep: &rep,
                car: car_input.map_or(live::FreshCar::OnFoot, live::FreshCar::Occupied),
                // The first save may follow a purchase without any prior
                // document. Preserve the adapter's wallet consistency check.
                ticket: match p.ticket_capture {
                    live::TicketCapture::Purchased => live::FreshTicket::Purchased,
                    _ => live::FreshTicket::Absent,
                },
            },
        )?)
    }
}

#[cfg(test)]
#[path = "saves/tests.rs"]
pub(crate) mod tests;
