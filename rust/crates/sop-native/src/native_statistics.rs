//! Anonymous statistics for configured native distributions. The player
//! explicitly enables this profile key. Never send a coordinate, save,
//! free-text field, user name, device identifier or local file name.
use crate::{App, native_build_identity};
use serde_json::{Value, json};
use std::{hash::BuildHasher, time::Duration};
use tokio::{runtime::Runtime, task::JoinHandle};

const VIEWS: [&str; 3] = ["overhead", "first", "third"];
const MODES: [&str; 5] = ["foot", "car", "tram", "taxi", "other"];
struct Frames {
    seconds: f64,
    count: u64,
    histogram: [u64; 251],
    hitches: u64,
    stalls: u64,
    changed: bool,
}
impl Default for Frames {
    fn default() -> Self {
        Self {
            seconds: 0.,
            count: 0,
            histogram: [0; 251],
            hitches: 0,
            stalls: 0,
            changed: false,
        }
    }
}
impl Frames {
    fn add(&mut self, ms: f64, seconds: f64) {
        self.count += 1;
        self.seconds += seconds;
        self.histogram[ms.round().min(250.) as usize] += 1;
        if ms > 250. {
            self.stalls += 1;
        } else if ms > 100. {
            self.hitches += 1;
        }
        self.changed = true;
    }
    fn percentile(&self, p: f64) -> usize {
        let mut count = 0;
        for (i, n) in self.histogram.iter().enumerate() {
            count += n;
            if count as f64 >= self.count as f64 * p {
                return i;
            }
        }
        250
    }
    fn fields(&self, totals: &Totals) -> Value {
        json!({"seq":totals.seq,"renderer":"wgpu","graphics":totals.graphics,"tier":totals.tier,
            "seconds":self.seconds.round(),"frames":self.count,"medianMs":self.percentile(0.5),
            "p95Ms":self.percentile(0.95),"hitches":self.hitches,"stalls":self.stalls})
    }
}
macro_rules! activities {
    ($($event:ident => $name:literal),+ $(,)?) => {
        #[derive(Clone, Copy)]
        pub(crate) enum Event { $($event),+ }
        const NAMES: &[&str] = &[$($name),+];
    };
}
activities! {
    Completed => "finished a job",
    Failed => "failed or gave up a job",
    Saved => "saved the game by hand",
    Map => "opened the map",
    Walk => "picked a place to walk to",
    Drive => "picked a place to drive to",
    Jump => "jumped",
    Radio => "changed the radio station",
    Tram => "rode a tram",
    Doors => "opened the tram doors",
    Assist => "used lane assist",
    Spray => "sprayed the water cannon",
    Boat => "took a pedal boat",
    Ferry => "took a ferry",
    Funicular => "rode the funicular",
    Air => "flew a helicopter",
    BusDoors => "opened the bus doors",
    Horn => "honked",
    Driver => "took over a tram",
    Rider => "rode in a taxi",
    Call => "called a taxi",
    Dodge => "rode without a ticket",
    Fast => "sped up a ride or a wait",
    One => "wanted: 1 star",
    Two => "wanted: 2 stars",
    Three => "wanted: 3 stars",
    Four => "wanted: 4 stars",
    Five => "wanted: 5 stars",
}
#[derive(Default)]
struct Totals {
    previous_stars: u8,
    activity: [Activity; NAMES.len()],
    all: Frames,
    views: [Frames; 3],
    modes: [f64; 5],
    last: Option<[f64; 2]>,
    metres: f64,
    graphics: &'static str,
    tier: &'static str,
    changes: u64,
    seq: u64,
    stars: u64,
    money: f64,
    tally: [u64; 3],
}
#[derive(Default)]
struct Activity {
    ongoing: bool,
    times: u64,
    first_at: f64,
    changed: bool,
}
impl Totals {
    fn doing(&mut self, event: Event, on: bool) {
        let was = std::mem::replace(&mut self.activity[event as usize].ongoing, on);
        if on && !was {
            self.did(event, 1);
        }
    }
    fn wanted(&mut self, stars: u8) {
        self.stars = self.stars.max(u64::from(stars));
        if stars > self.previous_stars
            && let Some(&event) = [
                Event::One,
                Event::Two,
                Event::Three,
                Event::Four,
                Event::Five,
            ]
            .get(usize::from(stars) - 1)
        {
            self.did(event, 1);
        }
        self.previous_stars = stars;
    }
    fn did(&mut self, event: Event, n: u32) {
        if n == 0 || self.tier.is_empty() {
            return;
        }
        let a = &mut self.activity[event as usize];
        if a.times == 0 {
            a.first_at = self.all.seconds.round();
        }
        a.times += u64::from(n);
        a.changed = true;
    }
    fn sample(&mut self, frame: f64, paused: bool, view: usize, mode: usize, point: [f64; 2]) {
        let previous = self.last.replace(point);
        if !(0. ..=2.).contains(&frame) {
            return;
        }
        let dt = if paused { 0. } else { frame.min(0.05) };
        self.all.add(frame * 1000., dt);
        self.views[view].add(frame * 1000., dt);
        self.modes[mode] += dt;
        if let Some([x, y]) = previous {
            let d = (point[0] - x).hypot(point[1] - y);
            if d < 5. {
                self.metres += d;
            }
        }
    }
    fn flush(&mut self) -> Vec<(&'static str, Value)> {
        if !self.all.changed && !self.activity.iter().any(|a| a.changed) {
            return Vec::new();
        }
        self.all.changed = false;
        self.seq += 1;
        let mut frames = self.all.fields(self);
        frames["tierChanges"] = self.changes.into();
        let mut play = json!({"seq":self.seq,"seconds":self.all.seconds.round(),"metres":self.metres.round(),
            "viewOverhead":self.views[0].seconds.round(),"viewFirst":self.views[1].seconds.round(),
            "viewThird":self.views[2].seconds.round(),"money":self.money,"maxStars":self.stars,
            "wrecked":self.tally[0],"busted":self.tally[1],"wasted":self.tally[2]});
        for (name, t) in MODES.into_iter().zip(self.modes) {
            play[name] = t.round().into();
        }
        let mut views = Vec::new();
        for (i, name) in VIEWS.iter().enumerate() {
            if self.views[i].changed {
                self.views[i].changed = false;
                let mut fields = self.views[i].fields(self);
                fields["view"] = (*name).into();
                views.push(fields);
            }
        }
        play["saves"] = self.activity[Event::Saved as usize].times.into();
        let mut packets = vec![("frames", frames), ("play", play)];
        if !views.is_empty() {
            packets.push(("view", Value::Array(views)));
        }
        let mut changed = Vec::new();
        for (a, name) in self.activity.iter_mut().zip(NAMES) {
            if std::mem::take(&mut a.changed) {
                changed.push(json!({"kind":"did","name":name,"seq":self.seq,"firstAt":a.first_at,"times":a.times,"amount":0}));
            }
        }
        if !changed.is_empty() {
            packets.push(("activity", Value::Array(changed)));
        }
        packets
    }
}

struct Session {
    id: String,
    totals: Totals,
    worker: Option<JoinHandle<()>>,
    start: Option<Value>,
}
#[derive(Default)]
pub(crate) struct Statistics {
    endpoint: Option<reqwest::Url>,
    session: Option<Box<Session>>,
}
impl Statistics {
    pub fn configure(&mut self, go: bool, on: bool) -> Option<bool> {
        if go {
            return None;
        }
        let endpoint = reqwest::Url::parse(option_env!("VITE_TELEMETRY_URL")?).ok()?;
        if endpoint.scheme() != "https"
            || !endpoint.username().is_empty()
            || endpoint.password().is_some()
            || endpoint.fragment().is_some()
        {
            return None;
        }
        self.endpoint = Some(endpoint);
        self.enable(on);
        Some(on)
    }
    pub fn enable(&mut self, on: bool) {
        if let Some(mut old) = self.session.take()
            && let Some(worker) = old.worker.take()
        {
            worker.abort();
        }
        if on && self.endpoint.is_some() {
            // Ephemeral correlation, independent of all gameplay RNG streams.
            let nonce = std::collections::hash_map::RandomState::new().hash_one(0u64);
            self.session = Some(Box::new(Session {
                id: format!("{nonce:016x}"),
                totals: Totals::default(),
                worker: None,
                start: None,
            }));
        }
    }
    pub fn did(&mut self, event: Event) {
        if let Some(s) = self.session.as_mut() {
            s.totals.did(event, 1);
        }
    }
    pub fn flush(&mut self, runtime: &Runtime) {
        let (Some(s), Some(url)) = (&mut self.session, &self.endpoint) else {
            return;
        };
        if s.worker.as_ref().is_some_and(|t| !t.is_finished()) {
            return;
        }
        let mut packets = if s.start.is_some() {
            Vec::new()
        } else {
            s.totals.flush()
        };
        if let Some(start) = s.start.take() {
            packets.insert(0, ("start", start));
        }
        if packets.is_empty() {
            return;
        }
        let url = url.clone();
        let session = s.id.clone();
        s.worker=Some(runtime.spawn(async move{
            let Ok(client)=reqwest::Client::builder().https_only(true).redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(3)).build() else{return;};
            for (event,fields) in packets {
                let mut body=json!({"e":event,"s":session,"v":native_build_identity::game().unwrap_or(native_build_identity::VERSION),
                    "d":option_env!("SOP_DATA_VERSION").unwrap_or("")});
                let key=if fields.is_array(){"rows"}else{"f"};
                body[key]=fields;
                let _=client.post(url.clone()).header("Content-Type","text/plain;charset=UTF-8")
                    .body(body.to_string()).send().await;
            }
        }));
    }
    pub fn finish(&mut self, runtime: &Runtime) {
        self.flush(runtime);
        if let Some(s) = self.session.as_mut()
            && let Some(mut job) = s.worker.take()
        {
            runtime.block_on(async {
                if tokio::time::timeout(Duration::from_millis(300), &mut job)
                    .await
                    .is_err()
                {
                    job.abort();
                }
            });
        }
    }
}
impl App {
    pub(super) fn sample_statistics(&mut self, dt: f64) {
        let jobs = self
            .mission_progress
            .as_mut()
            .map_or([0; 2], |p| p.take_job_events());
        if self.statistics.session.is_none() {
            return;
        }
        let point = self.place_point();
        let mode = if self.tram_service.active() || self.bus_service.active() {
            2
        } else if self.taxi.riding() {
            3
        } else if self.game.driving {
            1
        } else if self.player_air.active()
            || self.boats.active()
            || self.funicular.active()
            || self.metro_trip.active()
        {
            4
        } else {
            0
        };
        let view = match self.game.view {
            sop_core::play::View::Overhead => 0,
            sop_core::play::View::Eye => 1,
            sop_core::play::View::Third => 2,
        };
        let session = self.statistics.session.as_mut().unwrap();
        let totals = &mut session.totals;
        let prefs = self.audio_preferences.graphics();
        let tier = prefs.tier().as_str();
        totals.graphics = prefs.choice.as_str();
        if totals.tier.is_empty() {
            let (width, height) = self
                .gpu
                .as_ref()
                .map_or((0, 0), |g| (g.config.width, g.config.height));
            session.start = Some(
                json!({"renderer":"wgpu","graphics":totals.graphics,"tier":tier,
                "lang":if self.audio_preferences.startup_language()==sop_app::persistence::preferences::Lang::Cs{"cs"}else{"en"},
                "input":if self.street_touch.enabled(){"touch"}else{"keyboard"},
                "os":std::env::consts::OS,"width":width,"height":height}),
            );
        } else if tier != totals.tier {
            totals.changes += 1;
        }
        totals.tier = tier;
        totals.did(Event::Completed, jobs[0]);
        totals.did(Event::Failed, jobs[1]);
        totals.money = self.progress.wallet.balance;
        totals.tally = [
            self.wrecked,
            self.police.arrest.as_ref().map_or(0, |a| a.busted),
            self.recovery.wasted,
        ];
        totals.wanted(self.police.owner.as_ref().map_or(0, |p| p.wanted.stars()));
        totals.doing(
            Event::Assist,
            self.game.driving && self.lane_assist.hint().is_some(),
        );
        totals.doing(
            Event::Spray,
            self.game.driving && self.fire.cannon.jet.is_some(),
        );
        totals.doing(Event::Horn, self.audio_events.horn_held());
        totals.doing(Event::Driver, self.tram_service.driving());
        totals.doing(Event::Rider, self.taxi.riding());
        totals.doing(Event::Call, self.taxi.coming());
        let dodging = Some(sop_core::money::PidState::Dodging);
        totals.doing(
            Event::Dodge,
            self.metro_trip.dodging()
                || self.tram_service.active()
                    && self.tram_service.owner.as_ref().and_then(|o| o.pid.state) == dodging
                || self.bus_service.active() && self.bus_service.pid.state == dodging
                || self.funicular.active() && self.funicular.pid.state == dodging
                || self.ferries.active() && self.ferries.pid.state == dodging,
        );
        totals.doing(
            Event::Fast,
            self.tram_service.wait_scale > 1.5
                || self.input.run
                    && (self.tram_service.active()
                        || self.bus_service.active()
                        || self.taxi.riding()
                        || self.funicular.active()
                        || self.ferries.active()),
        );
        let start = session.start.is_some();
        totals.sample(dt, self.game.paused, view, mode, point);
        if start {
            self.statistics.flush(&self.runtime);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn held_actions_survive_flush_and_wanted_counts_only_increases() {
        let mut t = Totals {
            tier: "high",
            ..Default::default()
        };
        t.doing(Event::Horn, true);
        t.wanted(3);
        t.flush();
        t.doing(Event::Horn, true);
        t.wanted(2);
        assert!(t.flush().is_empty());
        t.doing(Event::Horn, false);
        t.doing(Event::Horn, true);
        t.wanted(3);
        assert_eq!(t.stars, 3);
        let packets = t.flush();
        let activity = packets.last().unwrap().1.as_array().unwrap();
        assert_eq!(activity.len(), 2);
        assert!(activity.iter().all(|a| a["times"] == 2));
    }
    #[test]
    fn totals_exclude_pause_gaps_and_jumps_and_never_serialize_points() {
        let mut t = Totals::default();
        for (dt, x) in [
            (0.01, 12345.),
            (0.11, 12346.),
            (0.26, 12347.),
            (2.1, 12348.),
            (0.02, 12358.),
        ] {
            t.sample(dt, false, 1, 0, [x, -40000.]);
        }
        assert_eq!((t.all.count, t.all.hitches, t.all.stalls), (4, 1, 1));
        assert_eq!(t.all.percentile(0.95), 250);
        let packets = t.flush();
        assert_eq!(packets[1].1["metres"], 2.);
        assert!(!serde_json::to_string(&packets).unwrap().contains("12345"));
        assert!(t.flush().is_empty());
    }
}
