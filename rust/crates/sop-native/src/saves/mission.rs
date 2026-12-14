//! Cold source progress projection and lossless owned-path save patches.
//! Unsupported counters gate native missions, never the source save reader.
use sop_app::persistence::{SaveData, SavePatch};
use sop_core::{money::js_round, taxi_mission::Progress};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unavailable {
    Raw,
    TaxiCounter,
    CourierCounter,
    TourCounter,
    FetchCounter,
    WreckCounter,
    GetawayCounter,
    AmbulanceCounter,
    FireCounter,
    TramCounter,
    FailedCounter,
    EarnedCounter,
}
impl fmt::Display for Unavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::FireCounter=>"saved fire count is not supported by native missions",
            Self::TramCounter=>"saved tram count is not supported by native missions",
            Self::AmbulanceCounter=>"saved ambulance count is not supported by native missions",
            Self::Raw => "saved mission fields are not readable",
            Self::TaxiCounter => "saved taxi count is not supported by native missions",
            Self::CourierCounter => "saved courier count is not supported by native missions",
            Self::TourCounter => "saved tour count is not supported by native missions",
            Self::GetawayCounter => "saved getaway count is not supported by native missions",
            Self::WreckCounter => "saved wreck count is not supported by native missions",
            Self::FetchCounter => "saved fetch count is not supported by native missions",
            Self::FailedCounter => "saved failed-job count is not supported by native missions",
            Self::EarnedCounter => "saved job earnings are not supported by native missions",
        })
    }
}
impl std::error::Error for Unavailable {}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faction {
    Taxis,
    Couriers,
    Pubs,
}
impl Faction {
    fn index(self) -> usize {
        match self {
            Self::Taxis => 0,
            Self::Couriers => 1,
            Self::Pubs => 2,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    values: [Option<f64>; 3],
}
impl Standing {
    pub fn of(&self, faction: Faction) -> f64 {
        self.values[faction.index()].unwrap_or(0.)
    }
    pub fn saved(&self, faction: Faction) -> Option<f64> {
        self.values[faction.index()]
    }
    /// Source onDone(JOBS.taxi): add the gain independently to the faction and
    /// subtract half from its rival, even if the primary value saturates.
    pub(crate) fn taxi_done(&mut self, gain: f64) {
        self.values[0] = Some(normalize(self.of(Faction::Taxis) + gain));
        self.values[1] = Some(normalize(self.of(Faction::Couriers) - gain * 0.5));
    }
    pub(crate) fn fetch_done(&mut self, gain: f64) {
        self.values[2] = Some(normalize(self.of(Faction::Pubs) + gain));
    }
    pub(crate) fn courier_done(&mut self, gain: f64) {
        self.values[1] = Some(normalize(self.of(Faction::Couriers) + gain));
        self.values[0] = Some(normalize(self.of(Faction::Taxis) - gain * 0.5));
    }
}
fn normalize(n: f64) -> f64 {
    js_round(n).clamp(-100., 100.)
}
#[derive(Clone, Copy, Debug)]
pub struct Seed {
    has_done_keys: bool,
    progress: Progress,
    standing: Standing,
    courier_done: Result<f64, Unavailable>,
    tour_done: Result<f64, Unavailable>,
    fetch_done: Result<f64, Unavailable>,
    wreck_done: Result<f64, Unavailable>,
    getaway_done: Result<f64, Unavailable>,
    ambulance_done:Result<f64,Unavailable>,
    fire_done:Result<f64,Unavailable>,
    tram_done:Result<f64,Unavailable>,
}
impl Seed {
    pub fn fresh() -> Self {
        Self {
            has_done_keys: false,
            progress: Progress::default(),
            standing: Standing { values: [None; 3] },
            courier_done: Ok(0.),
            tour_done: Ok(0.),
            fetch_done: Ok(0.),
            wreck_done: Ok(0.),
            getaway_done: Ok(0.),
            ambulance_done:Ok(0.),
            fire_done:Ok(0.),
            tram_done:Ok(0.),
        }
    }
    /// Worker only. Read individual known fields without UTF-8/Value-decoding
    /// opaque sibling keys, other job counts or arbitrary future metadata.
    pub fn read(data: &SaveData) -> Result<Self, Unavailable> {
        // Source tests Object.keys(done), including unknown and zero counters.
        // Look only at the first non-whitespace byte after the object opener.
        let has_done_keys = data.field_raw(&["jobs", "done"]).map_err(|_| Unavailable::Raw)?
            .is_some_and(|raw| raw.get().trim_start().strip_prefix('{')
                .is_some_and(|rest| rest.trim_start().starts_with('"')));
        let done = match data
            .field_raw(&["jobs", "done", "taxi"])
            .map_err(|_| Unavailable::Raw)?
        {
            None => 0.,
            Some(raw) => counter(raw.get()).ok_or(Unavailable::TaxiCounter)?,
        };
        let failed = read_counter(data, &["jobs", "failed"], Unavailable::FailedCounter)?;
        let earned = read_counter(data, &["jobs", "earned"], Unavailable::EarnedCounter)?;
        let mut values = [None; 3];
        for (i, key) in ["taxis", "couriers", "pubs"].iter().enumerate() {
            values[i] = data
                .field_raw(&["rep", key])
                .map_err(|_| Unavailable::Raw)?
                .and_then(|raw| serde_json::from_str::<f64>(raw.get()).ok())
                .filter(|n| n.is_finite())
                .map(normalize);
        }
        Ok(Self {
            has_done_keys,
            progress: Progress {
                done,
                failed,
                earned,
            },
            standing: Standing { values },
            fire_done:match data.field_raw(&["jobs","done","fire"]){Ok(None)=>Ok(0.),Ok(Some(raw))=>counter(raw.get()).ok_or(Unavailable::FireCounter),Err(_)=>Err(Unavailable::Raw)},
            tram_done:match data.field_raw(&["jobs","done","tram"]){Ok(None)=>Ok(0.),Ok(Some(raw))=>counter(raw.get()).ok_or(Unavailable::TramCounter),Err(_)=>Err(Unavailable::Raw)},
            ambulance_done:match data.field_raw(&["jobs","done","ambulance"]){Ok(None)=>Ok(0.),Ok(Some(raw))=>counter(raw.get()).ok_or(Unavailable::AmbulanceCounter),Err(_)=>Err(Unavailable::Raw)},
            getaway_done: match data.field_raw(&["jobs", "done", "getaway"]) { Ok(None)=>Ok(0.), Ok(Some(raw))=>counter(raw.get()).ok_or(Unavailable::GetawayCounter), Err(_)=>Err(Unavailable::Raw) },
            wreck_done: match data.field_raw(&["jobs", "done", "wreck"]) {
                Ok(None) => Ok(0.),
                Ok(Some(raw)) => counter(raw.get()).ok_or(Unavailable::WreckCounter),
                Err(_) => Err(Unavailable::Raw),
            },
            fetch_done: match data.field_raw(&["jobs", "done", "fetch"]) {
                Ok(None) => Ok(0.),
                Ok(Some(raw)) => counter(raw.get()).ok_or(Unavailable::FetchCounter),
                Err(_) => Err(Unavailable::Raw),
            },
            tour_done: match data.field_raw(&["jobs", "done", "tour"]) {
                Ok(None) => Ok(0.),
                Ok(Some(raw)) => counter(raw.get()).ok_or(Unavailable::TourCounter),
                Err(_) => Err(Unavailable::Raw),
            },
            courier_done: match data.field_raw(&["jobs", "done", "courier"]) {
                Ok(None) => Ok(0.),
                Ok(Some(raw)) => counter(raw.get()).ok_or(Unavailable::CourierCounter),
                Err(_) => Err(Unavailable::Raw),
            },
        })
    }
    pub(crate) fn first_job(&self) -> bool {
        !self.has_done_keys && self.progress.failed == 0.
    }
    pub fn progress(&self) -> Progress {
        self.progress
    }
    pub fn standing(&self) -> Standing {
        self.standing
    }
    /// Optional worker projection: an unsupported unowned Courier counter must
    /// not invalidate legacy Taxi missions or rewrite the raw source document.
    pub fn courier_done(&self) -> Result<f64, Unavailable> {
        self.courier_done
    }
    pub fn ambulance_done(&self)->Result<f64,Unavailable>{self.ambulance_done}
    pub fn fire_done(&self)->Result<f64,Unavailable>{self.fire_done}
    pub fn tram_done(&self)->Result<f64,Unavailable>{self.tram_done}
    pub fn getaway_done(&self)->Result<f64,Unavailable>{self.getaway_done}
    pub fn wreck_done(&self) -> Result<f64, Unavailable> { self.wreck_done }
    pub fn fetch_done(&self) -> Result<f64, Unavailable> {
        self.fetch_done
    }
    pub fn tour_done(&self) -> Result<f64, Unavailable> {
        self.tour_done
    }
}
fn read_counter(data: &SaveData, path: &[&str], error: Unavailable) -> Result<f64, Unavailable> {
    data.field_raw(path)
        .map_err(|_| Unavailable::Raw)?
        .and_then(|raw| counter(raw.get()))
        .ok_or(error)
}
fn counter(raw: &str) -> Option<f64> {
    serde_json::from_str::<f64>(raw)
        .ok()
        .filter(|n| n.is_finite() && *n >= 0.)
}
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Changed {
    pub done: bool,
    pub courier_done: bool,
    pub tour_done: bool,
    pub fetch_done: bool,
    pub wreck_done: bool,
    pub getaway_done: bool,
    pub ambulance_done:bool,
    pub fire_done:bool,
    pub tram_done:bool,
    pub pubs: bool,
    pub failed: bool,
    pub earned: bool,
    pub standing: bool,
}
impl Changed {
    pub(crate) fn any(self) -> bool {
        self.done
            || self.courier_done
            || self.tour_done
            || self.fetch_done
            || self.wreck_done
            || self.getaway_done
            || self.ambulance_done
            || self.fire_done
            || self.tram_done
            || self.pubs
            || self.failed
            || self.earned
            || self.standing
    }
}
/// A fixed-size copy of genuinely observed mission changes. Opaque baseline
/// fields remain authoritative; no raw document or serialized Game is carried.
#[derive(Clone, Copy, Debug)]
pub struct Capture {
    progress: Progress,
    standing: Standing,
    changed: Changed,
    courier_done: Option<f64>,
    tour_done: Option<f64>,
    fetch_done: Option<f64>,
    wreck_done: Option<f64>,
    getaway_done: Option<f64>,
    ambulance_done:Option<f64>,
    fire_done:Option<f64>,
    tram_done:Option<f64>,
}
impl Capture {
    /// Internal native mission receipt owner only. Main obtains State.capture().
    pub(crate) fn observed(
        progress: Progress,
        standing: Standing,
        changed: Changed,
    ) -> Option<Self> {
        changed.any().then_some(Self {
            progress,
            standing,
            changed,
            courier_done: None,
            tour_done: None,
            fetch_done: None,
            wreck_done: None,
            getaway_done: None,
            ambulance_done:None,
            fire_done:None,
            tram_done:None,
        })
    }
    pub(crate) fn observed_with_courier(
        progress: Progress,
        standing: Standing,
        changed: Changed,
        courier_done: Option<f64>,
    ) -> Option<Self> {
        Self::observed(progress, standing, changed).map(|mut c| {
            c.courier_done = courier_done;
            c
        })
    }
    pub(crate) fn observed_with_activities(
        progress: Progress,
        standing: Standing,
        changed: Changed,
        courier_done: Option<f64>,
        tour_done: Option<f64>,
    ) -> Option<Self> {
        Self::observed_with_courier(progress, standing, changed, courier_done).map(|mut c| {
            c.tour_done = tour_done;
            c
        })
    }
    pub(crate) fn observed_with_work(
        progress: Progress,
        standing: Standing,
        changed: Changed,
        courier_done: Option<f64>,
        tour_done: Option<f64>,
        fetch_done: Option<f64>,
    ) -> Option<Self> {
        Self::observed_with_activities(progress, standing, changed, courier_done, tour_done).map(
            |mut c| {
                c.fetch_done = fetch_done;
                c
            },
        )
    }
    pub(crate) fn with_fire(mut self,done:Option<f64>)->Self{self.fire_done=done;self}
    pub(crate) fn with_tram(mut self,done:Option<f64>)->Self{self.tram_done=done;self}
    pub(crate) fn with_ambulance(mut self,done:Option<f64>)->Self{self.ambulance_done=done;self}
    pub(crate) fn with_getaway(mut self,done:Option<f64>)->Self{self.getaway_done=done;self}
    pub(crate) fn with_wreck(mut self, done: Option<f64>) -> Self { self.wreck_done = done; self }
    pub(crate) fn validate(&self) -> Result<(), Unavailable> {
        if self.changed.fire_done&&self.fire_done.is_none_or(|v|!v.is_finite()||v<0.){return Err(Unavailable::FireCounter);}
        if self.changed.tram_done&&self.tram_done.is_none_or(|v|!v.is_finite()||v<0.){return Err(Unavailable::TramCounter);}
        if self.changed.ambulance_done&&self.ambulance_done.is_none_or(|v|!v.is_finite()||v<0.){return Err(Unavailable::AmbulanceCounter);}
        if self.changed.getaway_done&&self.getaway_done.is_none_or(|v|!v.is_finite()||v<0.){return Err(Unavailable::GetawayCounter);}
        if self.changed.wreck_done && self.wreck_done.is_none_or(|v| !v.is_finite() || v < 0.) { return Err(Unavailable::WreckCounter); }
        if self.changed.fetch_done && self.fetch_done.is_none_or(|v| !v.is_finite() || v < 0.) {
            return Err(Unavailable::FetchCounter);
        }
        if self.changed.tour_done && self.tour_done.is_none_or(|v| !v.is_finite() || v < 0.) {
            return Err(Unavailable::TourCounter);
        }

        if self.changed.courier_done && self.courier_done.is_none_or(|v| !v.is_finite() || v < 0.) {
            return Err(Unavailable::CourierCounter);
        }
        for (n, e) in [
            (self.progress.done, Unavailable::TaxiCounter),
            (self.progress.failed, Unavailable::FailedCounter),
            (self.progress.earned, Unavailable::EarnedCounter),
        ] {
            if !n.is_finite() || n < 0. {
                return Err(e);
            }
        }
        if self
            .standing
            .values
            .into_iter()
            .flatten()
            .any(|n| !n.is_finite() || !(-100. ..=100.).contains(&n))
        {
            return Err(Unavailable::Raw);
        }
        Ok(())
    }
    pub(crate) fn patch(&self, data: SaveData) -> anyhow::Result<SaveData> {
        self.validate()?;
        let mut patches = Vec::with_capacity(14);
        if self.changed.fire_done{patches.push(SavePatch::set(&["jobs","done","fire"],serde_json::json!(self.fire_done.expect("validated owned Fire counter"))));}
        if self.changed.tram_done{patches.push(SavePatch::set(&["jobs","done","tram"],serde_json::json!(self.tram_done.expect("validated owned Tram counter"))));}
        if self.changed.ambulance_done{patches.push(SavePatch::set(&["jobs","done","ambulance"],serde_json::json!(self.ambulance_done.expect("validated owned Ambulance counter"))));}
        if self.changed.fetch_done {
            patches.push(SavePatch::set(
                &["jobs", "done", "fetch"],
                serde_json::json!(self.fetch_done.expect("validated owned Fetch counter")),
            ));
        }
        if self.changed.getaway_done {patches.push(SavePatch::set(&["jobs","done","getaway"],serde_json::json!(self.getaway_done.expect("validated owned Getaway counter"))));}
        if self.changed.wreck_done {
            patches.push(SavePatch::set(&["jobs", "done", "wreck"], serde_json::json!(self.wreck_done.expect("validated owned Wreck counter"))));
        }
        if self.changed.pubs {
            patches.push(SavePatch::set(
                &["rep", "pubs"],
                serde_json::json!(self.standing.of(Faction::Pubs)),
            ));
        }
        if self.changed.tour_done {
            patches.push(SavePatch::set(
                &["jobs", "done", "tour"],
                serde_json::json!(self.tour_done.expect("validated owned Tour counter")),
            ));
        }
        if self.changed.courier_done {
            patches.push(SavePatch::set(
                &["jobs", "done", "courier"],
                serde_json::json!(self.courier_done.expect("validated owned courier counter")),
            ));
        }
        for (changed, path, value) in [
            (
                self.changed.done,
                &["jobs", "done", "taxi"][..],
                self.progress.done,
            ),
            (
                self.changed.failed,
                &["jobs", "failed"][..],
                self.progress.failed,
            ),
            (
                self.changed.earned,
                &["jobs", "earned"][..],
                self.progress.earned,
            ),
            (
                self.changed.standing,
                &["rep", "taxis"][..],
                self.standing.of(Faction::Taxis),
            ),
            (
                self.changed.standing,
                &["rep", "couriers"][..],
                self.standing.of(Faction::Couriers),
            ),
        ] {
            if changed {
                patches.push(SavePatch::set(path, serde_json::json!(value)));
            }
        }
        Ok(data.patched(patches)?)
    }
}
#[cfg(test)]
#[path = "mission/tests.rs"]
mod tests;
