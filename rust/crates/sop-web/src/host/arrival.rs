//! Atomic browser Source replacement using the existing Scene-city owners.
use super::*;
impl WebGame{
    pub(super) fn prepare_traffic_arrival(&mut self,request:crate::source::arrival::Request)->Result<()> {
        let source=self.source.as_mut().context("actual Source arrival owner")?;
        ensure!(source.arrival.is_none(),"one Source arrival candidate");
        let current=source.physics.as_ref().context("actual old Scene")?;
        let old=source.traffic.as_ref().context("actual old city")?;
        ensure!(old.ready()&&!old.held&&!old.take.active()&&!old.cycle_take.active(),"Source load waits for the actual Traffic/driver phase");
        let ground=crate::source::SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&source.cache,index:&source.index,coverage:&source.coverage},roofs:&source.roofs,sources:&source.sources,grounds:source.grounds.as_ref()};
        let assets=self.van.as_ref().context("Source arrival real road bank")?;
        let (session,mut game,restored)=self.session.candidate_restore_with_request(&self.mvp,&ground,&self.game,&request.raw,assets.request())?;
        let mut seed=if restored.is_some(){Game::default()}else{game.clone()};seed.refresh_support(&ground);
        let epoch=current.epoch.checked_add(1).context("Source arrival epoch overflow")?;
        let mut city=old.candidate(&source.cache,&source.index,&source.coverage,epoch)?;
        old.roads.seed_candidate(&source.index,&mut city.roads)?;
        let traffic=self.traffic_assets.as_ref().context("Source arrival actual traffic bank")?;
        city.view=Some(Box::new(traffic.view(&self.mvp,&source.cache)?));
        // Definitions retain the old Graph owner. The new mutable City has a
        // distinct paid budget, so decode its exact authenticated source once.
        let signal_bound=sop_world::signals::Source::preparation_bound(&traffic.signals)?;
        let signal_cold=source.cache.reserve_temporary_cpu(signal_bound+std::mem::size_of::<sop_world::signals::Source>()+2*std::mem::size_of::<usize>()).context("candidate signal decode cold prepayment")?;
        let signals=std::sync::Arc::new(sop_world::signals::Source::decode(source.index.clone(),&traffic.signals,&city.graph)?);
        ensure!(signals.preparation_bytes()<=signal_bound,"candidate signal decode prepaid bound");
        city.runtime.traffic.install_signals(signals,&source.index)?;drop(signal_cold);
        let data=session.baseline.as_ref().context("Source arrival imported document")?;
        city.wanted=crate::police::Law::cold(&city.graph,data.field_value(&["heat"])?.and_then(|v|v.as_f64()).context("Source arrival heat")?)?;
        city.stock.saved();
        let plan=sop_app::persistence::live::prepare_restore(data,&source.index)?;
        if data.field_value(&["car","type"])?.is_some_and(|v|v.as_str()==Some("police")){city.stock.saved_police(data.clone(),&plan)?;}
        city.at=if game.driving{[game.car.x,game.car.y]}else{[game.walker.x,game.walker.y]};
        let owner=if let Some(restored)=restored{crate::van::Owner::restore_in_city(&source.cache,assets,&self.mvp,&mut game,restored,&ground,epoch,Some((&city.graph,&city.ids)))?}
            else{crate::van::Owner::traffic_startup(&source.cache,&self.mvp,epoch,&city.graph,&city.ids)?};
        if game.car.two_wheel().is_some()&&game.driving{city.carried.carry(game.car.courier);}
        let grounds=crate::source::grounds::State::new(&source.cache,&source.index,epoch,source.order.as_ref())?;
        source.arrival=Some(Box::new(crate::source::arrival::Candidate{session,game,seed,city,grounds,owner:Some(Box::new(owner)),physics:None,detailed:None,previous_epoch:current.epoch,ready:false,request}));
        Ok(())
    }
    pub(super) fn poll_traffic_arrival(&mut self)->Result<()> {
        let source=self.source.as_mut().context("Source arrival owner")?;
        let Some(a)=source.arrival.as_mut()else{return Ok(());};
        if a.ready||source.arrival_error.is_some(){return Ok(());}
        let field=source.density.as_ref().context("Source arrival Footfall")?.map(&source.index)?;
        ensure!(source.physics.as_ref().is_some_and(|p|p.epoch==a.previous_epoch),"old Scene changed during Source arrival");
        let ground=crate::source::SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&source.cache,index:&source.index,coverage:&source.coverage},roofs:&source.roofs,sources:&source.sources,grounds:Some(&a.grounds)};
        let mut query=a.game.clone();query.paused=false;
        let camera=query.camera(&ground,0.);
        let gpu=self.gpu.as_ref().context("Source arrival current renderer")?;
        let radius=self.overhead_zoom.offscreen_radius(camera.fov,gpu.config.width.max(1)as f64/gpu.config.height.max(1)as f64)?;
        let season=sop_core::season::Season::at(a.session.progress.season_day).context("Source arrival season")?;
        let wardrobe=sop_core::crowd::Wardrobe{cold:season.cold,warm:season.shares()[1]};
        let traffic=self.traffic_assets.as_ref().context("Source arrival actual traffic bank")?;
        let roads=self.van.as_ref().context("Source arrival road bank")?;
        ensure!(a.physics.is_none(),"cold stock precedes candidate Scene adoption");
        let owner=a.owner.as_mut().context("same candidate cold body owner")?;
        if !a.city.boot(&mut a.game,owner,None,&ground,&self.mvp,traffic,roads,camera,radius,a.session.progress.clock.t,wardrobe,&mut a.session.random,field,&gpu.renderer)?{return Ok(());}
        if a.city.roads.missing_police_domain()?.is_some(){a.city.wait=Some("actual_source_police_navigation_cohort");return Ok(());}
        // All genuine CPU support is present BEFORE reserving the second
        // rigid Scene. Its allocation and final cooks remain prepaid together
        // with the old complete Scene; refusal never publishes the candidate.
        let owner=a.owner.take().context("Source arrival same prepared body")?;
        let mut physics=crate::rapier::State::from_prepared_owner(&source.cache,source.index.clone(),&source.coverage,&a.game,&ground,a.city.epoch,owner)?;
        let mut detailed=crate::detailed::State::new(&self.mvp,&a.seed)?;
        if let Some(owner)=physics.owner.as_mut(){
            owner.picture(roads,&a.game,&ground,camera,gpu.config.width as f32/gpu.config.height as f32,a.session.progress.clock.night())?;
            if let Some(d)=detailed.as_mut(){d.reset_original(&self.mvp,owner.player.original_storage(&a.game).0)?;d.update_with_owner(&self.mvp,&a.game,&ground,camera,0.,a.session.progress.clock.night(),Some((owner,roads)))?;}
        }
        a.city.wanted.admit(&source.cache,&source.index,&a.city.roads,&a.city.runtime.traffic,&physics.owner.as_ref().context("same candidate actual motion")?.motion,&traffic.police,&gpu.renderer,source.density.as_ref().context("Source candidate actual arrival density")?,&physics.scene,a.city.epoch,a.city.police_air_seed)?;
        a.physics=Some(physics);a.detailed=detailed;a.ready=true;Ok(())
    }
    pub(super) fn publish_traffic_arrival(&mut self,raw:&str)->Result<()> {
        let source=self.source.as_mut().context("Source arrival owner")?;
        let a=source.arrival.as_ref().context("Source load requires a prepared arrival")?;
        ensure!(a.ready&&a.request.raw==raw&&source.physics.as_ref().is_some_and(|p|p.epoch==a.previous_epoch),"Source arrival current document/scene/readiness");
        if let Some(metro)=source.metro.as_ref(){metro.preflight_scene_reset(a.physics.as_ref().context("Source actual prepared Scene")?.epoch)?;}
        // Source car.radio of the arriving car, checked before any commit.
        let radio_saved=crate::native_saves_radio::read(source.arrival.as_ref().and_then(|a|a.session.baseline.as_ref()).context("arriving Source document")?)?;
        let mut a=source.arrival.take().expect("checked linear Source candidate");
        let old=source.traffic.as_mut().context("old Source city")?;
        a.city.pictures=old.pictures.take();if let Some(p)=a.city.pictures.as_mut(){p.reset_scene();}
        if let Some(gpu)=self.gpu.as_mut(){gpu.renderer.reset_city_car_scene();gpu.renderer.clear_buses();gpu.renderer.clear_police_cars();gpu.renderer.clear_police_people();gpu.renderer.clear_police_air();}
        if let Some(areas)=self.car_areas.as_mut(){areas.reset_scene();}
        if let Some(umbrellas)=self.umbrellas.as_mut(){umbrellas.clear();}
        if let Some(spray)=self.spray.as_mut(){spray.clear();}
        if let Some(mist)=self.mist.as_mut(){mist.clear();}
        if let Some(volume)=self.volume.as_mut(){volume.clear();}
        if let Some(gpu)=&self.gpu{gpu.renderer.clear_umbrellas();gpu.renderer.clear_spray();}
        a.session.constructor_choice=a.city.stock.take_choice();
        a.session.base_car=a.physics.as_ref().and_then(|p|p.owner.as_ref()).map(|o|(o.epoch,o.player.city_id()));
        source.cancel();source.physics=a.physics.take();source.traffic=Some(a.city);source.grounds=Some(a.grounds);source.bus_scene_published();
        if let Some(metro)=source.metro.as_mut(){metro.reset_scene(source.physics.as_ref().context("published Metro scene epoch")?.epoch)?;}
        source.reset_recovery_after_scene();
        self.session=a.session;self.game=a.game;self.detailed=a.detailed;self.post_picture.clear();
        // The imported document/controller storage escapes into the public
        // scene. Keep its actual input credit until that scene is replaced.
        let crate::source::arrival::Request{raw,loan}=a.request;drop(raw);source.arrival_credit=Some(loan);
        self.horn_gameplay.release();self.accumulator=0.;self.frame_control.discard();self.pad.focus_lost();self.haptic_impact=0.;self.jump_pending=false;self.touch=Default::default();self.eye.reset();self.cockpit.reset();
        if let Some(x)=self.xr_graphics.as_mut(){self.game.view=View::Eye;x.seat_turn=0.;x.driving=self.game.driving;x.foot_heading=self.game.walker.h-x.head_heading;x.anchor_heading=if x.driving{self.game.car.h-x.head_heading}else{x.foot_heading};}
        self.audio.begin_epoch();self.radio_scene(radio_saved);let source=self.source.as_mut().context("Source arrival owner")?;source.weather_reset()?;self.audio_throttle=0.;if let Some(map)=self.minimap.as_mut(){map.reset_scene();}
        // A new scene: no plan, route values, map, Shift assist or blink phase
        // survives; the same authenticated map keeps the picked place (native rebind).
        if let Some(d)=self.directions.as_deref_mut(){d.reset_scene(&source.index);}
        Ok(())
    }
}
