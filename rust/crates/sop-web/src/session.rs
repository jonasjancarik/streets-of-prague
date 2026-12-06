//! Bounded browser MVP session using the existing lossless Source save adapters.
use anyhow::{Context, Result, ensure};
use serde_json::{
    json,
    value::{RawValue, to_raw_value},
};
use sop_app::{
    mvp::Mvp,
    persistence::{self, SaveData, live},
    progress::Progress,
};
use sop_core::{clock::PragueTime, play::Game};

#[derive(Clone)]
pub(super) struct Session {
    pub progress: Progress,
    pub random:sop_core::random::SessionRandom,
    pub baseline: Option<std::sync::Arc<SaveData>>,
    pub constructor_choice:Option<persistence::constructor::Choice>,
    pub base_car:Option<(u64,Option<sop_core::city_identity::CityActorId>)>,
    /// Ambient Math.random draws taken by Weather's lightning (observer only).
    pub lightning_draws: u64,
}
impl Session {
    /// Startup keeps the shared Progress default, Source fixed Clear: this
    /// host has no start screen or `?weather` link, and every existing
    /// browser reference/observer starts from it. Settings > Game > Weather
    /// (Changing or a kind) and a loaded save are the ways to change it.
    pub fn new(day: i32, seconds: f64, season: f64) -> Result<Self> {
        Ok(Self {
            progress: Progress::new(PragueTime { day, seconds }, season)?,
            baseline: None,
            constructor_choice:None,
            base_car:None,
            random:Default::default(),
            lightning_draws: 0,
        })
    }
    /// One fixed simulation step, in native order: the clock (step prefix),
    /// then the Weather tail on the same clock and step (Source
    /// weather.update(dt * run, clock.t, dt)), then the wallet. This is the
    /// only Weather producer; pause runs no step, so it holds the forecast,
    /// transitions, flash and lightning stream. Lightning draws ambient
    /// Math.random, never the gameplay stream or Weather's own forecast roll.
    pub fn advance(&mut self, dt: f64) -> Result<()> {
        self.progress.clock.advance(dt);
        self.weather_tail(dt,dt)?;
        self.progress.wallet.update(dt);
        Ok(())
    }
    /// Metro's existing Trip owns virtual Clock advancement and wallet update.
    /// It uses the SAME Weather tail with that actual clock delta/real frame.
    pub(crate) fn weather_tail(&mut self,clock_delta:f64,dt:f64)->Result<()>{
        let season = sop_core::season::Season::at(self.progress.season_day)
            .context("weather actual season")?;
        // Live following starts only from a Source start screen, which this
        // host does not have, so no report wall clock is read otherwise.
        let wall = if self.progress.weather.live { js_sys::Date::now() } else { 0. };
        let draws = &mut self.lightning_draws;
        self.progress
            .weather
            .update(clock_delta, self.progress.clock.t, dt, wall, season, || {
                *draws = draws.saturating_add(1);
                js_sys::Math::random()
            })
            .context("Source weather step")?;
        Ok(())
    }
    pub fn capture(&self, mvp: &Mvp, ground: &impl Ground, game: &Game, at: f64) -> Result<SaveData> {
        self.capture_with_owner(mvp,ground,game,at,None)
    }
    pub fn capture_with_owner(&self,mvp:&Mvp,ground:&impl Ground,game:&Game,at:f64,owner:Option<&crate::van::Owner>)->Result<SaveData>{
        ensure!(
            game.boarding.play.is_none(),
            "finish entering or leaving before saving"
        );
        // Movement admission intentionally rejects pause. A cold read-only
        // snapshot checks the same support geometry without advancing a tick.
        let mut support_query = game.clone();
        support_query.paused = false;
        ensure!(
            support_query.step_ready_with_options(ground, 1. / 60.,owner.map_or(Default::default(),|o|o.player.play_options(Default::default()))),
            "save awaits actual collision support"
        );
        let p = &self.progress;
        let pose = if game.driving {
            live::LocalPose {
                east: game.car.x,
                north: game.car.y,
                heading: game.car.h,
            }
        } else {
            live::LocalPose {
                east: game.walker.x,
                north: game.walker.y,
                heading: game.walker.h,
            }
        };
        let descriptor = owner.filter(|o|o.player.city_id().is_some()).map_or(live::QualifiedCarDescriptor{type_key:"hatch",paint:owner.and_then(|o|o.player.original_paint()).unwrap_or(&mvp.car_paint),model:owner.and_then(|o|o.player.original_paint()).and_then(|_|game.car.four_wheel()).and_then(|p|p.variant.as_ref()).map(|v|v.name.as_str())},|o|o.descriptor());
        let raw_car = if game.car.two_wheel().is_some()&&owner.is_some_and(|o|o.player.city_id().is_some()){
            persistence::cycle::raw(descriptor.type_key,descriptor.paint,game.car.courier,game.car.damage)?
        }else{to_raw_value(&json!({"type":descriptor.type_key,"paint":descriptor.paint,"variant":descriptor.model,"damage":game.car.damage}))?};
        let car = live::QualifiedCarInput {
            descriptor,
            raw: &raw_car,
        };
        if let Some(base) = &self.baseline {
            let baseline_foot = base
                .field_raw(&["car"])?
                .is_some_and(|r| r.get().trim() == "null");
            let normalized=if game.driving&&!baseline_foot{match descriptor.type_key{"taxi"=>Some(persistence::four_wheel::taxi_capture_baseline(base,descriptor)?),"bus"|"minibus"=>Some(persistence::four_wheel::bus_capture_baseline(base,descriptor)?),_=>None}}else{None};
            let base=normalized.as_ref().unwrap_or(base.as_ref());
            let chosen=self.constructor_choice.as_ref().zip(self.baseline.as_ref()).filter(|(c,d)|self.base_car==owner.map(|o|(o.epoch,o.player.city_id()))&&c.matches_descriptor(d,descriptor.type_key,descriptor.model,descriptor.paint));
            let chosen_raw=chosen.map(|_|{
                let raw=persistence::RawObject::parse(&raw_car)?;
                let actual=base.patched(["type","paint","variant","damage"].into_iter().map(|k|raw.get(k).map(|v|persistence::SavePatch::from_raw(&["car",k],v.get())).context("actual chosen car descriptor")).collect::<Result<Vec<_>>>()?)?;
                let actual=persistence::damage::patch(actual,game.car.damage_state().context("same chosen body damage")?)?;
                persistence::constructor::replacement(base,&actual.field_raw(&["car"])?.context("actual chosen capture")?)
            }).transpose()?;
            let input = live::CaptureInput {
                at,
                pose,
                clock: &p.clock,
                wallet: &p.wallet,
                health: &p.health,
                ticket: p.ticket_capture,
                car: if game.driving {
                    live::CarCapture::Occupied {
                        descriptor,
                        damage: game.car.damage,
                    }
                } else if baseline_foot {
                    live::CarCapture::StillOnFoot
                } else {
                    live::CarCapture::Exited
                },
            };
            let data=if game.driving && (baseline_foot || chosen_raw.is_some() || self.base_car!=owner.map(|o|(o.epoch,o.player.city_id()))) {
                let car=live::QualifiedCarInput{descriptor,raw:chosen_raw.as_deref().unwrap_or(&raw_car)};
                live::capture_new_vehicle(base, &mvp.world.index, input, car)?
            } else {
                live::capture_existing(base, &mvp.world.index, input)?
            };
            // Weather is a live owner here (as native): patch only its two
            // Source keys; imported sibling metadata stays lossless.
            let data=data.patched(sop_app::weather_settings::save_patches(&p.weather)?)?;
            return Self::capture_damage(data,game,owner.is_some_and(|o|o.player.city_id().is_some()));
        }
        // Same explicit fresh-session fields as the native MVP. Imported opaque
        // weather/jobs/reputation/street siblings are never replaced with these.
        let street = RawValue::from_string("null".into())?;
        let weather = to_raw_value(&json!({"kind":p.weather.kind(),"fixed":p.weather.fixed}))?;
        let jobs = RawValue::from_string(r#"{"done":{},"failed":0,"earned":0}"#.into())?;
        let rep = RawValue::from_string("{}".into())?;
        let data=live::capture_fresh(
            &mvp.world.index,
            live::FreshCaptureInput {
                at,
                pose,
                clock: &p.clock,
                wallet: &p.wallet,
                health: &p.health,
                street: &street,
                heat: 0.,
                season: Some(p.season_day),
                weather: &weather,
                jobs: &jobs,
                rep: &rep,
                car: if game.driving {
                    live::FreshCar::Occupied(car)
                } else {
                    live::FreshCar::OnFoot
                },
                ticket: if p.wallet.held().is_some() {
                    live::FreshTicket::Purchased
                } else {
                    live::FreshTicket::Absent
                },
            },
        )?;
        Self::capture_damage(data,game,owner.is_some_and(|o|o.player.city_id().is_some()))
    }
    fn capture_damage(data:SaveData,game:&Game,owned:bool)->Result<SaveData>{
        if game.driving&&game.car.two_wheel().is_some(){
            return persistence::cycle::patch(data,game.car.courier);
        }
        if game.driving {
            {let data=persistence::damage::patch(data,game.car.damage_state().context("actual body damage state absent")?)?;if owned&&game.car.four_wheel().is_some_and(|p|p.class!=sop_core::vehicle::FourWheelClass::Sedan){persistence::four_wheel::source_optionals(data)}else{Ok(data)}}
        }else{Ok(data)}
    }
    /// Validate host capability without changing gameplay, inputs or streaming.
    pub fn prepare_restore(&self,mvp:&Mvp,raw:&str)->Result<(SaveData,live::RestorePlan)>{self.prepare_restore_with_owned(mvp,raw,false)}
    pub fn prepare_restore_with_owned(&self,mvp:&Mvp,raw:&str,van:bool)->Result<(SaveData,live::RestorePlan)>{self.prepare_restore_with_request(mvp,raw,if van{crate::van::Request::Van}else{crate::van::Request::None}).map(|(d,p,_)|(d,p))}
    pub fn prepare_restore_with_request(&self,mvp:&Mvp,raw:&str,request:crate::van::Request)->Result<(SaveData,live::RestorePlan,bool)>{
        let data = match persistence::check(raw, &mvp.world.index.area) {
            persistence::Check::Ok(data) => data,
            persistence::Check::OtherArea => {
                anyhow::bail!("save belongs to another map area; original retained")
            }
            persistence::Check::Unreadable => {
                anyhow::bail!("save is corrupt or newer than this host; original retained")
            }
        };
        let plan = live::prepare_restore(&data, &mvp.world.index)?;
        ensure!(
            plan.vitals.heat == 0. || request==crate::van::Request::Traffic,
            "saved police state requires the wider browser profile; original retained"
        );
        // Every Source weather kind/mode is admitted: the browser now owns the
        // Weather producer (Settings > Game > Weather) and its consumers.
        // Falling-rain/snow particles remain an unshown picture, not a refusal.
        let mut weather = self.progress.weather.clone();
        sop_app::weather_settings::restore(&mut weather, &data, plan.clock_t)
            .context("saved weather; original retained")?;
        let mut owned=false;
        if let Some(car) = &plan.car {
            // Use the canonical pure Native codec BEFORE descriptor admission:
            // Source Taxi ignores requested paint, including opaque UTF16.
            let police=request==crate::van::Request::Traffic&&data.field_value(&["car","type"])?.is_some_and(|v|v.as_str()==Some("police"));
            if police{ensure!(persistence::constructor::Pending::read(&data,&plan)?.is_some_and(|p|p.class==sop_core::vehicle::FourWheelClass::Police),"actual Source Police restore");}
            let candidate=if !police&&request!=crate::van::Request::None{crate::van::read_restored(&data,&plan,plan.target,&mvp.car_paint,request)?}else{None};
            if let Some(candidate)=candidate {
                ensure!(request.admits(candidate.car()),"saved class requires its actual additional browser model/lifecycle; original retained");
                owned=true;
            }else if !police{
                let d=car.descriptor.as_ref().context("saved vehicle identity is not representable")?;
                ensure!(d.type_key=="hatch"&&d.paint==mvp.car_paint&&d.model.is_none(),"saved vehicle is not prepared by this browser profile; original retained");
            }
            ensure!(request==crate::van::Request::Traffic&&plan.car.as_ref().and_then(|c|c.descriptor.as_ref()).is_some_and(|d|matches!(d.type_key.as_str(),"bike"|"moto"))||data.field_raw(&["car","box"])?.is_none(),"saved vehicle box requires the wider browser profile; original retained");
        }
        if plan.car.is_some(){persistence::damage::read(&data)?;}
        Ok((data, plan,owned))
    }
    /// Validate every admitted consumer before mutating live state or storage.
    pub fn candidate_restore(&self,mvp:&Mvp,ground:&impl Ground,game:&Game,raw:&str)->Result<(Self,Game)>{
        let (session,game,owned)=self.candidate_restore_with_owned(mvp,ground,game,raw,false)?;
        ensure!(owned.is_none(),"unrequested owned browser body");Ok((session,game))
    }
    pub fn candidate_restore_with_owned(&self,mvp:&Mvp,ground:&impl Ground,game:&Game,raw:&str,van:bool)->Result<(Self,Game,Option<crate::van::Restored>)>{self.candidate_restore_with_request(mvp,ground,game,raw,if van{crate::van::Request::Van}else{crate::van::Request::None})}
    pub fn candidate_restore_with_request(&self,mvp:&Mvp,ground:&impl Ground,game:&Game,raw:&str,request:crate::van::Request)->Result<(Self,Game,Option<crate::van::Restored>)>{
        let (data, plan,wants_owned) = self.prepare_restore_with_request(mvp, raw,request)?;
        let season = data
            .field_value(&["season"])?
            .and_then(|v| v.as_f64())
            .unwrap_or(self.progress.season_day);
        let mut progress = Progress::new(
            PragueTime {
                day: 0,
                seconds: 0.,
            },
            season,
        )?;
        progress.clock.t = plan.clock_t;
        // Source main.ts load: weather.begin(fixed ? kind : automatic(kind),
        // clock.t); weather.fixed = fixed. Shared with the admission above.
        sop_app::weather_settings::restore(&mut progress.weather, &data, plan.clock_t)?;
        progress.wallet.balance = plan.vitals.money;
        progress.wallet.set_held(plan.held_ticket);
        progress.health.resume_value(plan.vitals.health);
        let mut next = Game::default();
        ensure!(
            ground.ready(plan.target[0], plan.target[1]),
            "saved position is outside this bounded browser map; original retained"
        );
        let police=request==crate::van::Request::Traffic&&data.field_value(&["car","type"])?.is_some_and(|v|v.as_str()==Some("police"));
        let owned=if wants_owned{crate::van::read_restored(&data,&plan,plan.target,&mvp.car_paint,request)?}else{None};
        if let Some(body)=owned.as_ref(){
            ensure!(request.admits(body.car()),"actual requested ordinary Source profile");
            next.refresh_support(ground);
        }else if police{
            [next.walker.x,next.walker.y]=plan.target;next.walker.h=game.walker.h;next.refresh_support(ground);
        }else if let Some(car) = &plan.car {

            next.car =
                sop_core::driving::Car::new(plan.target[0], plan.target[1], plan.car_heading);
            next.car.damage = car.damage;
            next.car.restore_dents(persistence::damage::read(&data)?).map_err(|e|anyhow::anyhow!("saved Hatch damage: {e:?}"))?;
            next.refresh_support(ground);
            next.take_seat();
        } else {
            next.walker.x = plan.target[0];
            next.walker.y = plan.target[1];
            next.walker.h = game.walker.h; // Source on-foot resume ignores saved heading.
            next.refresh_support(ground);
            ensure!(
                !sop_core::play::foot_blocked(ground, next.walker.x, next.walker.y),
                "saved foot position has no supported placement; original retained"
            );
        }
        ensure!(
            next.step_ready(ground, 1. / 60.),
            "saved vehicle support is not ready; original retained"
        );
        next.paused = game.paused;
        Ok((Self{progress,baseline:Some(std::sync::Arc::new(data)),constructor_choice:None,base_car:None,lightning_draws:self.lightning_draws,random:self.random},next,owned))
    }
}
use sop_core::play::Ground;
