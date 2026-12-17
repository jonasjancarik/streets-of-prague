//! Source URL inputs shared by native direct play and the held start screen.
//! Weather has its own initial roll, independent of the city sequence.
use crate::civil_time::PragueNow;
use anyhow::Result;
use sop_app::progress::Progress;
use sop_core::{
    clock::{Clock, ClockOptions},
    money::Wallet,
    season::parse_day,
    weather::Kind,
};

#[derive(clap::Args, Debug, Default)]
pub(super) struct Launch {
    /// Source start clock (HH:MM or HH.MM).
    #[arg(long)]
    time: Option<String>,
    /// Source timetable day (mon through sun).
    #[arg(long)]
    day: Option<String>,
    /// Start at 01:30 unless --time is present. Use night parking on a new game.
    #[arg(long)]
    night: bool,
    /// Source date (MM-DD, day number or season name).
    #[arg(long)]
    date: Option<String>,
    /// Source seasonal start when --date is absent or invalid.
    #[arg(long)]
    season: Option<String>,
    /// Source fixed forecast (clear, cloudy, rain, storm, mist or snow).
    #[arg(long, requires = "source_atmosphere")]
    weather: Option<String>,
    /// Initial Source wallet balance. Saved progress takes precedence.
    #[arg(long, allow_negative_numbers = true)]
    money: Option<String>,
}

/// Source testkit.fromLink runs once, even after Continue. These are
/// launch arguments only. A later in-game load owns all of its own state.
#[derive(clap::Args, Debug, Default)]
pub(super) struct Situation {
    #[arg(skip)]
    pub(super) shot: Option<crate::native_start_location::Shot>,
    /// TYPE[,KMH]. Walk to the vehicle to board. Optional speed uses the pedals.
    #[cfg(feature="rapier-physics")]
    #[arg(long, requires="stream", value_parser=vehicle_request)]
    car: Option<(&'static str, f64)>,
    #[cfg(feature="rapier-physics")]
    #[arg(skip)]
    exit_epoch: Option<u32>,
    /// Initial player health after the chosen game has loaded.
    #[arg(long, requires="stream", allow_negative_numbers=true)]
    health: Option<String>,
    /// Wanted stars at the start of play (0 to 5).
    #[arg(long, requires="police", allow_negative_numbers=true)]
    stars: Option<String>,
    /// Street camera yaw and optional pitch in degrees.
    #[arg(long, requires="stream", allow_negative_numbers=true)]
    look: Option<String>,
    /// Open overhead at this positive zoom factor.
    #[arg(long, requires="stream", allow_negative_numbers=true)]
    zoom: Option<String>,
}

fn numbers(value: Option<&str>) -> Option<[f64; 2]> {
    let mut out = [0.; 2];
    for (i, part) in value?.split(',').enumerate() {
        let part = part.trim();
        let n = if part.is_empty() { 0. } else { part.parse::<f64>().ok()? };
        if !n.is_finite() { return None; }
        if i < 2 { out[i] = n; }
    }
    Some(out)
}

impl crate::App {
    pub(super) fn awaiting_launch_vehicle(&self) -> bool {
        #[cfg(feature="rapier-physics")]
        { self.options.situation.car.is_some() }
        #[cfg(not(feature="rapier-physics"))]
        { false }
    }
    pub(super) fn apply_launch_situation(&mut self) -> Result<()> {
        let s = &self.options.situation;
        let vehicle=self.awaiting_launch_vehicle();
        if (!vehicle && s.shot.is_none() && s.health.is_none() && s.stars.is_none() && s.look.is_none() && s.zoom.is_none())
            || self.start.holds() || self.startup_pending() || self.game.paused || self.menu_loading
            || self.suspended || self.occluded || self.exit_requested
            || self.city_continuation.is_some() || self.fixed_frame_held() {
            return Ok(());
        }
        // Source kit.drive first relinquishes the previous seat. Request
        // exactly one ordinary exit and let the existing door/return owner
        // finish. A later scene must never inherit the old command.
        #[cfg(feature="rapier-physics")]
        if vehicle {
            if s.exit_epoch.is_some_and(|epoch|epoch!=self.scene_epoch) {
                self.options.situation=Situation::default();
                return Ok(());
            }
            if self.game.boarding.active() || self.retained_r2_frame() {
                return Ok(());
            }
            if self.game.driving && s.exit_epoch.is_none() {
                self.options.situation.exit_epoch=Some(self.scene_epoch);
                match self.interact_native() {
                    Ok(true) if self.game.boarding.active()=>return Ok(()),
                    Err(error)=>tracing::warn!(%error,"launch vehicle exit unavailable"),
                    _=>{}
                }
            }
        }
        let s = std::mem::take(&mut self.options.situation);
        #[cfg(feature="rapier-physics")]
        if let Some((name,kmh))=s.car {
            match self.place_vehicle(name) {
                Ok(Some(id))=>{
                    if kmh!=0. {
                        self.launch_drive=Some(crate::native_developer::LaunchDrive::new(self.scene_epoch,id,kmh));
                        self.ticket_notice.show(if self.pause_menu.status().language==sop_app::persistence::preferences::Lang::Cs {
                            "Po nastoupení vozidlo zrychlí. Zrušte zatočením nebo brzdou."
                        } else {"Vehicle will accelerate after boarding. Steer or brake to cancel."});
                    }
                }
                Ok(None)=>tracing::warn!(name,"no clear ground for launch vehicle"),
                Err(error)=>tracing::warn!(name,%error,"launch vehicle unavailable"),
            }
        }
        if let Some([stars, _]) = numbers(s.stars.as_deref()) {
            let heat = stars.clamp(0., 5.).powi(2);
            if let Some(police) = self.police.owner.as_mut() {
                police.wanted.import_heat(heat)?;
                if stars == 0. { police.wanted.reset_scene(); }
            } else {
                self.police.heat = heat;
            }
        }
        if let Some([health, _]) = numbers(s.health.as_deref()) {
            self.progress.health.value = health.clamp(1., 100.);
        }
        if let Some([zoom, _]) = numbers(s.zoom.as_deref()).filter(|v| v[0] > 0.) {
            self.overhead_zoom.linked_view(self.scene_epoch, zoom, self.game.driving)?;
            self.native_follow.select_view(&mut self.game, crate::View::Overhead);
        } else if self.game.view != crate::View::Overhead
            && let Some([yaw, pitch]) = numbers(s.look.as_deref()) {
            self.game.orbit_yaw = yaw.to_radians();
            self.game.orbit_pitch = pitch.to_radians();
            self.game.camera.fresh = true;
        }
        if let Some(shot)=s.shot {
            let map=self.streaming.as_ref().ok_or_else(||anyhow::anyhow!("camera map unavailable"))?.index();
            if let Some((view,altitude))=shot.resolve(map)? {
                self.photo.link(self.scene_epoch,view,altitude)?;
                self.native_follow.select_view(&mut self.game,crate::View::Overhead);
                self.release_look();
            } else {
                tracing::warn!("camera link outside indexed streets");
            }
        }
        Ok(())
    }
}

pub(super) fn mission(id: &str) -> Result<sop_core::taxi_mission::Family, String> {
    use sop_core::taxi_mission::Family::*;
    [Tram, Taxi, Ambulance, Fire, Courier, Tour, Fetch, Wreck, Getaway]
        .into_iter().find(|f| f.id() == id).ok_or_else(|| format!("unknown mission {id}"))
}

impl Launch {
    pub(super) fn weather_linked(&self) -> bool {
        self.weather.is_some()
    }

    fn clock(&self) -> ClockOptions<'_> {
        ClockOptions {
            time: self.time.as_deref(),
            day: self.day.as_deref(),
            night: self.night,
        }
    }
    fn date(&self) -> Option<f64> {
        self.date
            .as_deref()
            .and_then(parse_day)
            .or_else(|| self.season.as_deref().and_then(parse_day))
    }
    fn weather(&self) -> Option<Kind> {
        self.weather.as_deref().and_then(Kind::parse)
    }
    pub(super) fn sources(&self, linked_time: bool) -> [&'static str; 3] {
        [self.weather().is_some(), self.date().is_some(), linked_time]
            .map(|linked| if linked { "link" } else { "default" })
    }
    pub(super) fn screen(&self, screen: &mut sop_app::start::Screen) {
        screen.launch_choices(self.date(), self.weather());
    }
    pub(super) fn new_game(&self, now: PragueNow, atmosphere: bool) -> Result<Progress> {
        let seed = if atmosphere {
            let draw = crate::native_start_place::draw_entropy();
            1 + ((u128::from(draw) * 2_147_483_646) >> 64) as u32
        } else {
            11
        };
        let mut p = Progress::at_launch(
            now.time,
            self.date().unwrap_or(f64::from(now.season_day)),
            self.clock(),
            if atmosphere {
                self.weather()
            } else {
                Some(Kind::Clear)
            },
            seed,
        )?;
        p.wallet = Wallet::from_money_param(self.money.as_deref());
        Ok(p)
    }
    // Continue builds the Source population before restoring the save clock.
    // Keep the independent forecast sequence across candidate retries.
    pub(super) fn resume_base(&self, now: PragueNow, current: &Progress) -> Result<Progress> {
        let mut p = Progress::at_launch(
            now.time,
            self.date().unwrap_or(f64::from(now.season_day)),
            self.clock(),
            Some(Kind::Clear),
            11,
        )?;
        p.weather = current.weather.clone();
        Ok(p)
    }
    pub(super) fn choose_time(&self, p: &mut Progress, seconds: Option<f64>, now: PragueNow) {
        if let Some(seconds) = seconds {
            p.clock.set_time(seconds);
        } else if self.time.is_none() && !self.night {
            p.clock = Clock::new(self.clock(), now.time);
        }
        p.parking_night = self.night || p.clock.night();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn now(day: i32) -> PragueNow {
        PragueNow {
            time: sop_core::clock::PragueTime {
                day,
                seconds: 36000.,
            },
            season_day: 110,
            at_millis: 0,
        }
    }
    #[test]
    fn linked_start_overrides_now_but_a_chip_replaces_only_the_hour() {
        let l = Launch {
            time: Some("12.34".into()),
            day: Some("Friday".into()),
            night: true,
            date: Some("13-1".into()),
            season: Some("winter".into()),
            weather: Some("snow".into()),
            money: Some("31.8".into()),
        };
        let mut p = l.new_game(now(0), true).unwrap();
        l.choose_time(&mut p, None, now(1));
        assert_eq!(p.clock.t, 4. * 86400. + 45240.);
        assert_eq!(p.season_day, 15.);
        assert_eq!(p.wallet.balance, 31.);
        assert!(p.weather.fixed && p.weather.kind() == Kind::Snow);
        l.choose_time(&mut p, Some(43200.), now(2));
        assert_eq!(p.clock.t, 4. * 86400. + 43200.);
        assert!(p.parking_night);
    }
    #[test]
    fn default_forecast_changes_and_now_follows_civil_midnight() {
        let l = Launch::default();
        let mut p = l.new_game(now(0), true).unwrap();
        assert!(!p.weather.fixed);
        l.choose_time(&mut p, None, now(1));
        assert_eq!(p.clock.t, 122400.);
        assert!(!p.parking_night);
    }
}

#[test]
fn source_situation_list_rejects_the_whole_nonfinite_tuple() {
    assert_eq!(numbers(Some("-23.5")), Some([-23.5, 0.]));
    assert_eq!(numbers(Some(" ,12")), Some([0., 12.]));
    assert_eq!(numbers(Some("1,2,NaN")), None);
    assert_eq!(numbers(None), None);
}

#[cfg(feature="rapier-physics")]
fn vehicle_request(raw:&str)->Result<(&'static str,f64),String> {
    let (name,speed)=raw.split_once(',').unwrap_or((raw,"0"));
    let name=sop_core::traffic::developer::MENU.into_iter().find(|k|*k==name)
        .ok_or_else(||format!("unknown launch vehicle {name}"))?;
    let speed=speed.trim().parse::<f64>().ok().filter(|v|v.is_finite())
        .ok_or_else(||"launch speed must be finite km/h".to_owned())?;
    Ok((name,speed))
}
#[cfg(all(test,feature="rapier-physics"))]
#[test]
fn launch_vehicle_speed_is_signed_and_opt_in(){
    assert_eq!(vehicle_request("hatch").unwrap(),("hatch",0.));
    assert_eq!(vehicle_request("bike,-5").unwrap(),("bike",-5.));
    assert!(vehicle_request("truck,NaN").is_err());
    assert!(vehicle_request("bus,2,7").is_err());
    assert!(vehicle_request("missing,10").is_err());
}
