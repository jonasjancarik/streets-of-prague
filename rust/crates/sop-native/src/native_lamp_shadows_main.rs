//! Same actual source actors/support/pool rows as the current Native picture.
use crate::{
    App,
    native_lamp_shadows::Key,
};
use anyhow::{Context as _, Result, ensure};
use sop_app::persistence::preferences::Lang;
use sop_app::persistence::graphics::Tier;
use sop_render::car_environment::frame::titles::{Banner, Title};
use std::time::{Duration, Instant};

/// Session controls survive renderer rebuilds and never change a save or camera.
pub(super) struct LocalLight {
    lamps: bool,
    bounce: bool,
    probe_gi: bool,
    pub(super) local_reflections: bool,
    notice_until: Option<Instant>,
}

impl LocalLight {
    pub(super) fn from_env() -> Self {
        let (lamps, bounce) = match std::env::var("SOP_LOCAL_LIGHT").as_deref() {
            Ok("off") => (false, false),
            Ok("lamps") => (true, false),
            Ok("bounce") => (false, true),
            _ => (true, true),
        };
        Self {
            lamps,
            bounce,
            probe_gi: std::env::var("SOP_PROBE_GI").as_deref() == Ok("1"),
            local_reflections: std::env::var("SOP_LOCAL_REFLECTIONS").as_deref() == Ok("1"),
            notice_until: None,
        }
    }

    pub(super) fn requested(&self) -> bool {
        self.probe_gi
    }

    pub(super) fn toggle_probe_gi(&mut self) {
        self.probe_gi = !self.probe_gi;
        self.notice_until = Some(Instant::now() + Duration::from_secs(2));
    }

    pub(super) fn notice(&mut self, lang: Lang, active: bool) -> Option<Title> {
        let left = self.notice_until?.saturating_duration_since(Instant::now());
        if left.is_zero() {
            self.notice_until = None;
            return None;
        }
        let text = match (lang, self.probe_gi, self.bounce && active) {
            (Lang::Cs, false, _) => "GI vypnuto",
            (Lang::Cs, true, true) => "GI zapnuto",
            (Lang::Cs, true, false) => "GI zapnuto · zde neaktivní",
            (_, false, _) => "GI off",
            (_, true, true) => "GI on",
            (_, true, false) => "GI on · inactive here",
        };
        Title::notice(text, Banner::Card, left.as_secs_f64())
    }
}

impl App {
    pub(super) fn update_lamp_shadows(&mut self) -> Result<()> {
        let Some(state) = self.lamp_shadows.as_mut() else {
            return Ok(());
        };
        state.prepared = false;
        let (Some(source), Some(view), Some(input), Some(mvp), Some(gpu)) = (
            self.street_lamp_source.as_ref(),
            self.street_lamps.view,
            self.street_lamps.input,
            self.mvp.as_ref(),
            self.gpu.as_mut(),
        ) else {
            return Ok(());
        };
        if !gpu.renderer.street_lamps_ready() || self.street_lamps.error.is_some() {
            return Ok(());
        }
        ensure!(
            source.survey.owns(&mvp.world.index),
            "Source lamp blockers current map"
        );
        let level = self.options.lamp_shadows.unwrap_or(self.graphics_settings.inputs().cars);
        state.begin(self.scene_epoch, &mvp.world.index, level)?;
        // The accepted Source car grid also owns beam reach/glint eligibility.
        // Shadow level zero disables picks/maps, not those genuine inputs.
        let active = self.lighting_state.is_some_and(|s| s.dark > 0.005);
        if active {
            let mut failure = None;
            self.street_lamps
                .vehicles
                .shadow_bodies(|key, p, h, halves, ground, tall, _| {
                    if failure.is_none() {
                        failure = state
                            .push(Key::Vehicle(key), p, h, halves, ground, tall)
                            .err();
                    }
                });
            if let Some(error) = failure {
                return Err(error);
            }
            state.pending += self.street_lamps.vehicles.status.pending;
            if level == 3 {
                if let Some(crowd) = &self.city_crowd {
                    for p in crowd.poses() {
                        state.person(
                            view,
                            Key::Person(p.id),
                            [p.x, p.y],
                            p.h,
                            Some(p.height),
                            matches!(p.state, sop_core::crowd::State::Down),
                        )?;
                    }
                }
                if let Some(police) = &self.police.owner {
                    for p in police.contact_officers() {
                        state.person(
                            view,
                            Key::Person(p.id()),
                            p.actor.point,
                            p.actor.heading,
                            p.support.height,
                            p.state.down > 0.,
                        )?;
                    }
                }
                if let Some(fire) = &self.fire.owner {
                    for p in fire.crew() {
                        if !p.policy.gone {
                            state.person(
                                view,
                                Key::Person(p.id()),
                                p.policy.point,
                                p.policy.heading,
                                p.support.height,
                                p.policy.down > 0.,
                            )?;
                        }
                    }
                }
                if let Some(medical) = &self.medical.owner {
                    for p in medical.crew() {
                        if !p.policy.gone {
                            state.person(
                                view,
                                Key::Person(p.id()),
                                p.policy.point,
                                p.policy.heading,
                                p.support.height,
                                p.policy.down > 0.,
                            )?;
                        }
                    }
                }
                if let Some(inspector) = &self.police.inspector
                    && inspector.core.delay <= 0.
                    && let (Some(id), Some(p)) = (inspector.id(), inspector.core.person.as_ref())
                {
                    state.person(
                        view,
                        Key::Person(id),
                        p.point,
                        p.heading,
                        inspector.support.height,
                        p.down > 0.,
                    )?;
                }
                // Source main.ts lightOpt.blocks: refuse.walking follows the
                // other people and precedes the walker. This is the complete
                // live provider, not the sixteen-figure presentation envelope.
                if let Some(refuse) = &self.refuse.owner {
                    for p in refuse.people() {
                        state.person(
                            view,
                            Key::Person(p.id),
                            p.policy.point,
                            p.policy.heading,
                            p.support.height,
                            p.policy.down > 0.,
                        )?;
                    }
                }
                if !self.game.driving
                    && self.game.boarding.play.is_none()
                    && !self.tram_service.active()
                    && !self.bus_service.active()
                    && !self.funicular.active()
                    && !self.ferries.active()
                    && !self.boats.active()
                    && !self.metro_trip.active()
                {
                    let w = &self.game.walker;
                    state.person(
                        view,
                        Key::Walker,
                        [w.x, w.y],
                        w.h,
                        self.game.walker_support.height,
                        w.down > 0.,
                    )?;
                }
                let mut failure = None;
                self.street_lamps
                    .vehicles
                    .shadow_bodies(|key, p, h, _, ground, _, rider| {
                        if rider && failure.is_none() {
                            failure = state
                                .push(
                                    Key::Rider(key),
                                    [p[0] - h.cos() * 0.15, p[1] - h.sin() * 0.15],
                                    h,
                                    [0.15 * 1.3, -0.22],
                                    ground + 0.75,
                                    0.9,
                                )
                                .err();
                        }
                    });
                if let Some(error) = failure {
                    return Err(error);
                }
                if let Some(owner)=&self.tram_service.owner {
                    use crate::native_street_lamps::Environment;
                    let env=crate::native_street_lamps_main::Env{world:&mvp.world,stream:self.streaming.as_ref().map(|s|&s.cache),navigation:self.streaming.as_ref().map(|s|&s.navigation)};
                    for v in owner.service.actors().iter().filter(|v|v.pictured){
                        for (i,p) in v.parts.iter().enumerate(){
                            if (p.x-view.point[0]).abs()>=view.radius+30.||(p.y-view.point[1]).abs()>=view.radius+30.{continue;}
                            let Some(ground)=owner.pictures.height(v.id,i).or_else(||env.terrain([p.x,p.y])) else{state.pending+=1;continue;};
                            state.push(Key::Tram(v.id,i as u8),[p.x,p.y],p.angle,[sop_core::trams::SECTION/2.,1.2],ground,3.2)?;
                        }
                    }
                }
                state.pending += self.street_lamps.trams.status.pending;
                let mut failure = None;
                self.street_lamps.visit_shadow_posts(|row, origin, p, z| {
                    if failure.is_none() {
                        failure = state
                            .push(Key::Lamp { row, origin }, p, 0., [0.15, 0.15], z, 6.)
                            .err();
                    }
                });
                if let Some(error) = failure {
                    return Err(error);
                }
                if let Some(stream) = &self.streaming {
                    stream.visit_lamp_shadow_posts(
                        self.scene_epoch,
                        &self.physics,
                        |key, p, z| {
                            if (p[0] - view.point[0]).hypot(p[1] - view.point[1])
                                < view.radius + 0.18
                            {
                                state.push(key, p, 0., [0.18, 0.18], z, 6.)?;
                            }
                            Ok(())
                        },
                    )?;
                }
            }
        }
        state.finish_blocks();
        let render = gpu
            .renderer
            .street_lamp_status()
            .context("Source lamp shadow current light bank")?;
        // Every list of the lamp bank, in the bank's order.
        use sop_render::street_lamps::PoolFamily;
        let mut walked=[0;PoolFamily::ALL.len()];
        for (family,walked) in PoolFamily::ALL.into_iter().zip(&mut walked) {
            let before=state.picks.len();
            match family {
                PoolFamily::Placed => for (row,_,pool) in self.street_lamps.pool_sources(&source.models)?{state.pool(pool,state.lamp(row.id))?;},
                PoolFamily::Vehicles => for (i,pool) in self.street_lamps.vehicles.pools.iter().enumerate(){
                    let owner=self.street_lamps.vehicles.pool_owner(i)?;
                    state.pool(pool,state.owner(Key::Vehicle(owner)))?;
                },
                PoolFamily::Trams => for pool in &self.street_lamps.trams.pools {state.pool(pool,None)?;},
                PoolFamily::Props => for pool in gpu.renderer.prop_light_pools() {state.pool(pool,None)?;},
                PoolFamily::Police => if render.police_spots>0 {
                    let spot=self.police.air_spot.context("Source lamp shadow actual helicopter spot")?;
                    state.pool(&sop_render::street_lamps::police_searchlight_pool(spot)?,None)?;
                },
            }
            *walked=state.picks.len()-before;
        }
        ensure!(walked[0]==self.street_lamps.pools.len(),"Source whole placed/static pool order");
        render.same_pools(walked)?;
        if state.pending > 0 {
            return Ok(());
        }
        gpu.renderer.stage_street_lamp_shadows(
            &source.models,
            state.bank.blocks(),
            &state.picks,
            state.bank.truncated,
            level,self.scene_epoch,&mvp.world.index,
        )?;
        let eye = if !self.photo.active() && self.game.view != sop_core::play::View::Overhead {
            self.camera.map(|c| {
                let dx = c.target[0] - c.eye[0];
                let dy = c.eye[2] - c.target[2];
                {let length=dx.hypot(dy);(c.eye,if length>0.001{[dx/length,dy/length]}else{[0.;2]})}
            })
        } else {
            None
        };
        let roi=eye.filter(|_|active&&level==3&&gpu.renderer.street_lamp_close_available()).map(|(eye,ahead)|[eye[0]+ahead[0]*6.,-eye[2]+ahead[1]*6.]);
        let now=self.launched.elapsed().as_secs_f64()*1000.;
        let chosen=state.close.select(now,roi,self.street_lamps.close_candidates(&source.models)?)?;
        let mut slots=[sop_render::lamp_shadows::close::Slot::default();3];let mut ordinals=[-1;3];let mut rows=[u32::MAX;3];
        if let Some(roi)=roi {
            use crate::native_street_lamps::Environment;
            let env=crate::native_street_lamps_main::Env{world:&mvp.world,stream:self.streaming.as_ref().map(|s|&s.cache),navigation:self.streaming.as_ref().map(|s|&s.navigation)};
            let Some(ground)=env.terrain(roi) else{state.pending+=1;return Ok(());};
            for (i,c) in chosen.into_iter().enumerate(){if let Some((c,weight))=c {slots[i]=sop_render::lamp_shadows::close::aim(c,weight,roi,ground)?;ordinals[i]=c.ordinal as i32;rows[i]=c.row;}}
        }
        let mut input = input.with_shadows(level, eye)?.with_close(slots,roi,ordinals,now,self.scene_epoch,rows)?;
        let tier = self.graphics_settings.inputs().tier;
        let detailed = matches!(tier, Tier::High | Tier::Ultra);
        let indirect = self.local_light.bounce && self.local_light.probe_gi
            && (detailed || tier == Tier::Medium);
        // Auto can keep the previous lamp map across a tier change.
        // Use the effective tier as well as the renderer’s actual map size.
        if !detailed {
            gpu.renderer.release_window_lighting();
        }
        if let Some((eye, _)) = eye {
            if active {
                input.night_lighting(self.local_light.lamps && tier != Tier::Lowest, indirect);
                if detailed && indirect && let Some(light) = self.lighting_state {
                    gpu.renderer.prepare_emissive_voxels(&mut input, &light, self.scene_epoch);
                }
            } else if self.local_light.bounce
                && let (Some(light), Some(stream)) = (self.lighting_state, &self.streaming)
            {
                let facades = stream.cache.residents().filter_map(|r| {
                    let shell = r.payload.as_ref()?.shell.as_ref().ok()?.as_ref()?;
                    Some(shell.close.as_ref().ok()?.as_ref())
                });
                gpu.renderer.prepare_street_bounce(
                    &mut input, eye, &light, (self.scene_epoch, stream.joined()),
                    indirect, facades,
                    |gather| { self.runtime.spawn_blocking(gather); },
                );
            }
        }
        self.street_lamps.input = Some(input);
        state.prepared = true;
        ensure!(
            state.current(self.scene_epoch, &mvp.world.index),
            "Source lamp shadow epoch/map publication"
        );
        Ok(())
    }
}

#[test]
fn live_probe_gi_switch_keeps_the_base_lights_and_expires() {
    let mut light = LocalLight {
        lamps: true, bounce: true, probe_gi: false, local_reflections: false, notice_until: None,
    };
    assert!(light.notice(Lang::En, true).is_none());
    light.toggle_probe_gi();
    assert!(light.probe_gi);
    assert_eq!(light.notice(Lang::En, true).unwrap().text(), "GI on");
    assert_eq!(light.notice(Lang::Cs, true).unwrap().text(), "GI zapnuto");
    assert_eq!(light.notice(Lang::En, false).unwrap().text(), "GI on · inactive here");
    light.notice_until = Some(Instant::now());
    assert!(light.notice(Lang::En, true).is_none());
    assert!(light.probe_gi);
    light.toggle_probe_gi();
    assert!(!light.probe_gi && light.lamps && light.bounce);
    assert_eq!(light.notice(Lang::En, true).unwrap().text(), "GI off");
    light.bounce = false;
    light.toggle_probe_gi();
    assert_eq!(light.notice(Lang::Cs, true).unwrap().text(), "GI zapnuto · zde neaktivní");
}
