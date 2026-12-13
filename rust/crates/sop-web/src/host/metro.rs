//! Ordinary input/modal/trip adapters; shared Metro and Inspector own all rules.
use super::*;
use crate::native_metro_trip::{Key,Phase};
use sop_core::play::Ground;
impl WebGame{
    pub(super) fn try_metro_entry(&mut self)->Result<bool>{
        if self.game.paused||self.game.driving||self.game.boarding.active()||self.game.walker.flight.is_some()||self.game.walker_support.level!=Some(0){return Ok(false);}
        let Some(source)=self.source.as_mut()else{return Ok(false)};
        let Some(city)=source.traffic.as_ref()else{return Ok(false)};
        if city.held||!city.ready(){return Ok(false);}
        let Some(metro)=source.metro.as_mut()else{return Ok(false)};
        if metro.trip.active(){return Ok(true);}
        let Some((station,_,_))=metro.nearest_entry([self.game.walker.x,self.game.walker.y]).filter(|(_,_,d)|*d<5.)else{return Ok(false)};
        if source.physics.as_ref().is_none_or(|p|!p.credit_ready()||p.scene.r2_pending_contacts()){return Ok(true);}
        metro.opening=Some(station);
        let Some(prepared)=metro.trip.prepared.as_ref()else{metro.trip.hold=Some("The metro is preparing");return Ok(true)};
        let Some(gpu)=self.gpu.as_ref()else{return Ok(true)};
        let Ok(ready)=gpu.renderer.metro_ride_admission(&prepared.geometry)else{metro.trip.hold=Some("The metro is preparing");return Ok(true)};
        let ground=crate::source::SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&source.cache,index:&source.index,coverage:&source.coverage},roofs:&source.roofs,sources:&source.sources,grounds:source.grounds.as_ref()};
        let w=&self.game.walker;ensure!(ground.ready(w.x,w.y),"Metro actual entrance support");
        let height=self.game.walker_support.view(&ground).height(w.x,w.y);
        metro.trip.open(u32::try_from(city.epoch)?,station,[w.x,w.y],height,self.overhead_zoom.factor(),&mut self.session.progress,&ready)?;
        // This is a choice, not an admission receipt. The ordinary action below
        // must still reserve every real Inspector resource before authorizing it.
        metro.trip.inspector_option(true);
        self.interrupt_control_frame()?;self.pad.suspend();self.touch=Default::default();self.jump_pending=false;self.horn_gameplay.release();Ok(true)
    }
    pub(super) fn metro_tick(&mut self,dt:f64)->Result<bool>{
        let Some(source)=self.source.as_mut()else{return Ok(false)};
        let Some(metro)=source.metro.as_mut().filter(|m|m.active())else{return Ok(false)};
        if source.arrival.is_some()||source.arrival_request.is_some(){return Ok(true);}
        if let Some(error)=&metro.trip.fault{bail!("Metro: {error}");}
        let ground=crate::source::SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&source.cache,index:&source.index,coverage:&source.coverage},roofs:&source.roofs,sources:&source.sources,grounds:source.grounds.as_ref()};
        let real=if self.game.paused{0.}else{dt};
        // Same1/60 control cadence as the host; street Game/Traffic/Scene never
        // advances inside this modal. A held destination is still real IO.
        let mut remaining=real;let mut once=true;
        while once||remaining>0.{once=false;let step=remaining.min(1./60.);remaining=(remaining-step).max(0.);
            let before=self.session.progress.clock.t;
            metro.trip.tick(&mut self.session.progress,&ground,step)?;
            self.session.weather_tail((self.session.progress.clock.t-before).max(0.),step)?;source.weather.advance(step)?;
            if metro.trip.phase()!=Some(Phase::Arriving){continue;}
            let city=source.traffic.as_mut().context("Metro actual arrival City")?;
            ensure!(!city.held,"Metro arrival cannot replace a held Source prefix");
            if let Some(i)=city.wanted.police_mut().and_then(|p|p.inspector.as_deref_mut()){i.reset_for_teleport();}
            let arrived=crate::native_metro_arrival::step_with_reset(&mut metro.trip,&mut self.game,&city.roads,&source.coverage,&ground,&mut city.crowd,&mut city.runtime.traffic,&mut||self.session.random.draw(),&mut|traffic|{
                let released=traffic.release_agents_for_arrival()?;
                if let Some(police)=city.wanted.police_mut(){police.owner.reset_for_arrival()?;}
                Ok(released)
            })?;
            // The common Source arrival has now genuinely moved the walker,
            // even while its density/scatter waits. Follow that actual position
            // so the existing local topology job can load the destination.
            if metro.trip.arrival.as_ref().is_some_and(|a|a.began){city.at=[self.game.walker.x,self.game.walker.y];}
            if arrived{
                let dodging=metro.trip.take_dodging_arrival().context("Metro actual completed arrival")?;
                let police=city.wanted.police_mut().context("Metro sole Wanted owner")?;
                police.owner.wanted.forgive();
                if let Some(i)=police.inspector.as_deref_mut(){i.arrived(dodging,dodging.then(js_sys::Math::random),[self.game.walker.x,self.game.walker.y])?;}else{ensure!(!dodging,"Metro actual inspector owner absent");}
                city.at=[self.game.walker.x,self.game.walker.y];metro.opening=None;
                self.eye.reset();self.cockpit.reset();self.last_camera=None;self.accumulator=0.;self.frame_control.discard();break;
            }
        }
        Ok(true)
    }
}
#[wasm_bindgen]
impl WebGame{
    pub fn metro_active(&self)->bool{self.source.as_ref().and_then(|s|s.metro.as_ref()).is_some_and(|m|m.active())}
    pub fn metro_state(&mut self)->Result<String,JsValue>{
        let Some(source)=self.source.as_mut()else{return Ok("{\"active\":false}".into())};
        let inspector=source.traffic.as_ref().and_then(|c|c.wanted.police()).and_then(|p|p.inspector.as_deref()).map(|i|i.status());
        let Some(metro)=source.metro.as_mut()else{return serde_json::to_string(&serde_json::json!({"active":false,"preparing":source.metro_pending(),"inspector":inspector})).map_err(js_error)};
        let lang=self.settings.as_ref().map_or(sop_app::persistence::preferences::Lang::En,|s|s.language());
        let active=metro.active();let phase=metro.trip.phase();let hold=metro.trip.hold;
        let entrance=metro.nearest_entry([self.game.walker.x,self.game.walker.y]).map(|(station,point,distance)|serde_json::json!({"station":station,"name":metro.assets.source.catalogue.stations()[station].name,"point":point,"distance":distance,"epoch":metro.epoch}));
        let fares=metro.trip.fare_status(&self.session.progress.wallet);
        let rows=metro.trip.rows(lang,&self.session.progress.wallet,false).map_err(js_error)?;
        serde_json::to_string(&serde_json::json!({"active":active,"rows":rows,"phase":phase,"hold":hold,"entrance":entrance,"inspector":inspector,"czech":lang==sop_app::persistence::preferences::Lang::Cs,"fine":sop_core::money::FINE,"fares":fares})).map_err(js_error)
    }
    pub fn metro_input(&mut self,key:&str,repeat:bool)->Result<bool,JsValue>{self.metro_action(key,repeat).map_err(js_error)}
    pub fn inspector_pay(&mut self)->Result<bool,JsValue>{self.pay_inspector().map_err(js_error)}
}
impl WebGame{
    fn pay_inspector(&mut self)->Result<bool>{
        if self.game.paused||self.metro_active()||self.graphics_lost(){return Ok(false);}
        let Some(source)=self.source.as_mut()else{return Ok(false)};
        if source.arrival.is_some()||source.arrival_request.is_some(){return Ok(false);}
        let Some(city)=source.traffic.as_mut().filter(|c|c.ready()&&!c.held)else{return Ok(false)};
        let Some(physics)=source.physics.as_mut().filter(|p|p.credit_ready()&&!p.scene.r2_pending_contacts())else{return Ok(false)};
        let Some(police)=city.wanted.police_mut().filter(|p|p.inspector.as_ref().is_some_and(|i|i.core.phase==sop_core::inspector::Phase::Decide))else{return Ok(false)};
        let owner=physics.owner.as_mut().context("Inspector actual player owner")?;
        let camera=self.last_camera.context("Inspector actual accepted camera")?;
        let size=self.gpu.as_ref().context("Inspector actual renderer")?;
        let radius=self.overhead_zoom.offscreen_radius(camera.fov,size.config.width as f64/size.config.height.max(1)as f64)?;
        let season=sop_core::season::Season::at(self.session.progress.season_day).context("Inspector actual season")?;
        let scope=crate::traffic::Scope{epoch:city.epoch,clock:self.session.progress.clock.t,camera,radius,wardrobe:sop_core::crowd::Wardrobe{cold:season.cold,warm:season.shares()[1]},foot_before:[self.game.walker.x,self.game.walker.y],dim:Self::source_input(&self.session,&self.game).sample()?.0.dark,guns:self.settings.as_ref().map_or(Default::default(),|s|s.gun_difficulty())};
        let ground=crate::source::SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&source.cache,index:&source.index,coverage:&source.coverage},roofs:&source.roofs,sources:&source.sources,grounds:source.grounds.as_ref()};
        let assets=self.traffic_assets.as_ref().context("Inspector actual FigureKit assets")?;
        police.inspector_step(owner,&mut self.game,&city.runtime.traffic,&city.crowd,&city.roads,&source.coverage,&source.index,&city.ids,&assets.police.tracks,&self.mvp.avatar,&assets.cycles.figures,&ground,scope,&mut self.session.progress,&mut self.session.random,0.,true,city.buses.as_ref().is_some_and(|b|b.active()),false)?;Ok(true)
    }
    fn metro_action(&mut self,key:&str,repeat:bool)->Result<bool>{
        if !self.metro_active(){return Ok(false);}
        if self.game.paused||self.graphics_lost(){return Ok(true);}
        let key=match key{"up"=>Key::Up,"down"=>Key::Down,"left"=>Key::Left,"right"=>Key::Right,"confirm"=>Key::Confirm,"back"=>Key::Back,"ticket1"=>Key::Ticket1,"ticket2"=>Key::Ticket2,"ticket3"=>Key::Ticket3,"ticket4"=>Key::Ticket4,"without"=>Key::Without,_=>bail!("unknown Metro action")};
        let source=self.source.as_mut().context("Metro actual Source owner")?;
        let metro=source.metro.as_mut().context("Metro actual modal")?;
        let city=source.traffic.as_mut().context("Metro actual City")?;
        let physics=source.physics.as_ref().context("Metro actual Scene")?;
        if !physics.credit_ready()||source.arrival.is_some()||source.arrival_request.is_some(){return Ok(true);}
        let owner=physics.owner.as_ref().context("Metro actual ordinary owner")?;
        let renderer=&self.gpu.as_ref().context("Metro actual renderer")?.renderer;
        if metro.trip.needs_inspector(key){
            let police=city.wanted.police_mut().context("Metro sole Police/Inspector owner")?;
            let permit=police.reserve_inspector(city.epoch,&city.ids,&city.roads,&city.runtime.traffic,&city.crowd,&owner.motion,&self.mvp,self.traffic_assets.as_ref().context("Metro actual FigureKit")?,renderer)?;
            let Some(permit)=permit else{metro.trip.inspector_preparing();return Ok(true)};
            metro.trip.inspector_option(true);
            metro.trip.authorize_without(permit,police.inspector.as_deref().context("actual admitted Inspector")?)?;
        }
        let ground=crate::source::SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&source.cache,index:&source.index,coverage:&source.coverage},roofs:&source.roofs,sources:&source.sources,grounds:source.grounds.as_ref()};
        let prepared=metro.trip.prepared.as_ref().context("Metro actual prepared book")?;
        let ready=renderer.metro_ride_admission(&prepared.geometry).ok();
        metro.trip.key(key,repeat,&mut self.session.progress,&ground,ready.as_ref(),&mut js_sys::Math::random)?;
        if !metro.active()&&let Some(i)=city.wanted.police_mut().and_then(|p|p.inspector.as_deref_mut()){i.cancel_trip();}
        self.interrupt_control_frame()?;Ok(true)
    }
}
