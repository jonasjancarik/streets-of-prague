//! Ordinary host integration: real World/Navigation inputs only, no Page pins,
//! new simulation timer. Source posts use the same qualified placement.
use crate::{
    App,
    native_street_lamps::{Actor, Environment},
    navigation::Navigation,
};
use anyhow::{Context, Result};
use sop_world::bounded::World;
pub(crate) struct Env<'a> {
    pub(crate) world: &'a World,
    pub(crate) stream: Option<&'a sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>>,
    pub(crate) navigation: Option<&'a Navigation>,
}
impl Env<'_> {
    fn world(&self, p: [f64; 2]) -> Option<&World> {
        if let Some(s) = self.stream {
            s.residents()
                .filter_map(|r| r.payload.as_ref())
                .map(|p| p.world.as_ref())
                .find(|w| w.lamp_terrain(p[0], p[1]).is_some())
        } else {
            self.world.lamp_terrain(p[0], p[1]).map(|_| self.world)
        }
    }
}
impl Environment for Env<'_> {
    #[cfg(feature="rapier-physics")]
    fn post_owner(&self,p:[f64;2])->Result<(sop_world::streaming::Ticket,std::sync::Arc<World>,[u8;32])>{
        let cache=self.stream.context("lamp post real cache owner absent")?;let r=cache.residents().find(|r|r.payload.as_ref().is_some_and(|t|t.world.lamp_terrain(p[0],p[1]).is_some())).context("lamp post actual terrain publication pending")?;let tile=r.payload.as_ref().unwrap();Ok((r.ticket,tile.world.clone(),tile.source_digest))
    }
    fn rail(&self, p: [f64; 2]) -> Result<Option<[f64; 3]>> {
        let stream = self
            .stream
            .context("Charles actual resident query pending")?;
        let mut foot = None;
        let mut best = 1.6 * 1.6;
        let mut owned = false;
        for tile in stream.residents().filter_map(|r| r.payload.as_ref()) {
            let b = tile.world.bounds;
            if p[0] < b[0] - 1.6 || p[0] > b[2] + 1.6 || p[1] < b[1] - 1.6 || p[1] > b[3] + 1.6 {
                continue;
            }
            let rails = tile
                .lamp_rails
                .as_ref()
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            let Some(rails) = rails else { continue };
            owned = true;
            if let Some(at) = rails.nearest(&tile.world, tile.source_digest, p)? {
                let d = (at[0] - p[0]).powi(2) + (at[1] - p[1]).powi(2);
                if d < best {
                    best = d;
                    foot = Some(at);
                }
            }
        }
        anyhow::ensure!(owned, "Charles complete actual rail owner pending");
        Ok(foot)
    }
    fn terrain(&self, p: [f64; 2]) -> Option<f64> {
        if let Some(cache) = self.stream {
            cache.residents().filter_map(|r| r.payload.as_ref())
                .find_map(|tile| tile.world.lamp_terrain(p[0], p[1]))
        } else {
            self.world.lamp_terrain(p[0], p[1])
        }
    }
    fn wall_mount(&self,p:[f64;2])->Option<[f64;4]> {
        self.world(p)?.lamp_mount(p[0],p[1])
    }
    fn support(&self,p:[f64;2],level:i32)->Result<Option<f64>> {
        let w=self.world(p).context("lamp level owner pending")?;
        anyhow::ensure!(w.level_grids_ready(),"lamp level grids pending");
        let h=w.raw_level_height(p[0],p[1],level);
        Ok(h.is_finite().then_some(h))
    }
    fn deck(&self, p: [f64; 2]) -> Result<Option<f64>> {
        self.world(p)
            .context("lamp real neighbour/bridge pending")?
            .lamp_deck(p[0], p[1])
    }
    fn facing_roads(&self) -> Option<&sop_core::network::DriveGraph> {
        self.navigation.map(|nav| &nav.drive)
    }
}
impl App {
    /// Keep a genuine producer failure before a later Status/capture refresh
    /// can replace it with a successful or held picture. Ordinary readiness
    /// returns Ok and does not create a scripted fault or diagnostic JSON.
    pub(super) fn refresh_street_lamps(&mut self, dt: f64) {
        let error = self.update_street_lamps(dt).err().map(|e| format!("{e:#}"));
        if self.options.scripted && let Some(message) = error.as_deref() {
            self.scripted_product_fault.record("street lamp view", message);
        }
        self.street_lamps.error = error;
    }
    pub(super) fn update_street_lamps(&mut self, dt: f64) -> Result<()> {
        #[cfg(feature="rapier-physics")] let held_start_preview = self.held_start_preview();
        // Static base, dynamic tail and their shadows are one accepted kit.
        // Replacing only the base would erase the held vehicle-light ranges.
        // Every authenticated Source continuation keeps the preceding complete
        // kit. Its Scene contacts are sealed: replacing the physical post
        // cohort here would create a readiness hold inside that same tail.
        if self.light_picture_held()? {
            // The renderer still owns the preceding complete base and tails.
            // Reuse only an accepted picture from this scene. Quality changes
            // and device replacement invalidate input at their publication sites.
            if self.street_lamps.peer_view(self.scene_epoch, None).view.is_none() {
                self.street_lamps.input = None;
            }
            return Ok(());
        }
        self.street_lamps.input = None;
        #[cfg(feature="rapier-physics")] if !held_start_preview {self.physics.hold_lamp_posts(self.options.stream&&self.options.source_atmosphere&&self.physics.lamp_posts_requested());}
        if !self.options.stream || !self.options.source_atmosphere {
            return Ok(());
        }
        let Some(source) = &self.street_lamp_source else {
            self.street_lamps.input = None;
            return Ok(());
        };
        // Source resolves fromStreet before advancing the view centre.
        // Match the model snapshot already used for this frame's streets.
        let lanterns=self.picture_detail().lanterns(self.graphics_settings.inputs().tier);
        let Some(gpu) = &mut self.gpu else {
            return Ok(());
        };
        if !gpu.renderer.street_lamps_ready() {
            self.street_lamps.input = None;
            return Ok(());
        }
        let Some(camera) = self.camera else {
            return Ok(());
        };
        let mvp = self.mvp.as_ref().context("lamp actual Mvp")?;
        anyhow::ensure!(
            source.survey.owns(&mvp.world.index),
            "lamp actual map owner retired/replaced"
        );
        let metro = self.metro_trip.frame()?;
        let street = !self.photo.active() && self.game.view != sop_core::play::View::Overhead;
        let photo = self.photo.picture().map(|p| [p.x, p.y]);
        let aspect = f64::from(gpu.config.width) / f64::from(gpu.config.height);
        let view = if metro.is_some() && photo.is_none() {
            // Metro's watch camera already applied both train lead and smoothing.
            let point = [camera.target[0], -camera.target[2]];
            self.street_lamps.publish_view(self.scene_epoch,point,camera.eye[1]-camera.target[1],street,camera.fov,aspect)?
        } else if let Some((point,height))=self.overhead_zoom.viewpoint(self.scene_epoch)
        {
            // Photo overrides camPos while Source keeps the actor zoom spring.
            self.street_lamps.publish_view(self.scene_epoch,photo.unwrap_or(point),height,street || photo.is_some(),camera.fov,aspect)?
        } else {
            // Cold preview before the camera spring has an accepted centre.
            let actor = if let Some((_, air)) = self.player_air.current() {
                let [x,y]=air.point;
                let surface=crate::GroundView::new(&mvp.world,self.streaming.as_ref()).ground(x,y);
                Actor {
                    point: air.point,
                    velocity: air.velocity,
                    height: 130. + air.velocity[0].hypot(air.velocity[1])*2.5
                        + (air.z-surface)/self.overhead_zoom.factor(),
                    lead: 0.7,
                }
            } else if self.game.driving {
                let c = &self.game.car;
                Actor {
                    point: [c.x, c.y],
                    velocity: [c.vx, c.vy],
                    height: sop_app::overhead_zoom::car_height(c.speed()),
                    lead: 0.7,
                }
            } else if let Some(owner) = self.tram_service.owner.as_ref().filter(|o| o.active()) {
                // seat() publishes the actual velocity onto Walker for both roles.
                let (height,lead) = if owner.driving() {
                    let actual = owner.ride.actual(&owner.service)
                        .map_err(|e|anyhow::anyhow!("driven tram viewpoint: {e:?}"))?;
                    (120. + actual.speed*3.4,0.7)
                } else {
                    (125. + (owner.ride.scale - 1.) * 12.,0.5)
                };
                let w = &self.game.walker;
                Actor {
                    point: [w.x, w.y],
                    velocity: [w.vx, w.vy],
                    height,
                    lead,
                }
            } else {
                let w = &self.game.walker;
                Actor {
                    point: [w.x, w.y],
                    velocity: [w.vx, w.vy],
                    height: sop_core::camera::WALK_CAMERA_HEIGHT,
                    lead: 0.3,
                }
            };
            self.street_lamps.view(
                self.scene_epoch,
                actor,
                self.overhead_zoom.factor(),
                photo,
                street,
                camera.fov,
                aspect,
                if self.game.paused || self.suspended || self.occluded {
                    0.
                } else {
                    dt
                },
            )?
        };
        let owners = self
            .street_lamps
            .sync_owners(self.streaming.as_ref().map(|s| {
                s.cache
                    .residents()
                    .filter_map(|r| r.payload.as_ref().map(|p| &p.world))
            }))?;
        #[cfg(feature="rapier-physics")] if !held_start_preview && let Some(s)=&self.streaming{self.street_lamps.set_post_down(s.lamp_posts.down(u64::from(self.scene_epoch),&self.physics)?);}
        let env = Env {
            world: &mvp.world,
            stream: self.streaming.as_ref().map(|s|&s.cache),
            navigation: self.streaming.as_ref().map(|s| &s.navigation),
        };
        self.street_lamps.prepare_with_size(
            source,
            &env,
            view,
            self.streaming
                .as_ref()
                .map_or(0, |s| s.navigation.revision()),
            owners,
            self.launched.elapsed().as_secs_f64() * 1000.,
            lanterns,
            self.lighting_state
                .context("lamp Source dark missing")?
                .dark,
            self.progress.clock.t,
            gpu.renderer.shadow_map_sizes().context("lamp actual map owner")?[1],
            self.streaming.as_ref().map_or(0, |s| s.wire_lamp_revision()),
            self.streaming.iter().flat_map(|s| s.wire_lamp_heads()),
        )?;
        #[cfg(feature="rapier-physics")]
        if !held_start_preview && let Some(stream)=&mut self.streaming {
            let env=Env{world:&mvp.world,stream:Some(&stream.cache),navigation:Some(&stream.navigation)};
            let walker=(!self.game.driving&&self.game.boarding.play.is_none()&&self.game.walker_support.level.unwrap_or(0)==0&&self.game.walker.flight.is_none()&&!self.tram_service.active()&&!self.bus_service.active()&&!(self.funicular.active()||self.ferries.active()||self.boats.active())&&!self.metro_trip.active()).then_some([self.game.walker.x,self.game.walker.y]);
            let result=stream.lamp_posts.update(u64::from(self.scene_epoch),&stream.cache,&self.street_lamps,source,&env,&mut self.physics,&mut gpu.renderer,walker);
            self.physics.hold_lamp_posts(result.is_err()||!self.physics.post_sources_initialized(u64::from(self.scene_epoch))?);
            let error = result.as_ref().err().map(|e| format!("{e:#}"));
            if let Some(reason) = error.as_deref()
                && stream.lamp_posts.error.as_deref() != Some(reason)
            {
                tracing::debug!(target:"sop_native::tram_lookout", reason, clock=self.progress.clock.t,
                    capacity=self.physics.lamp_post_capacity(), "lamp post admission held");
            }
            stream.lamp_posts.error = error;
            if result.is_err(){stream.lamp_posts.refresh(u64::from(self.scene_epoch),source,&self.physics,&mut gpu.renderer)?;}
        }
        Ok(())
    }
    /// Publish the static base only in the same late composition as its actual
    /// vehicle/tram tails and caster packet. Early refresh (including Status)
    /// must not erase the preceding complete GPU kit between real pictures.
    fn upload_street_lamp_base(&mut self) -> Result<()> {
        let (Some(source),Some(input),Some(gpu))=(self.street_lamp_source.as_ref(),self.street_lamps.input,self.gpu.as_mut())else{return Ok(());};
        if self.street_lamps.error.is_some()||!gpu.renderer.street_lamps_ready(){return Ok(());}
        let uploaded=gpu.renderer.update_street_lamps(
            &source.models,
            &self.street_lamps.models,
            self.street_lamps.counts,
            &self.street_lamps.pools,
            &self.street_lamps.glows,
            &self.street_lamps.cables,
            &self.street_lamps.banners,
            input,
            self.street_lamps.status.gathers,
        );
        #[cfg(feature="rapier-physics")] if uploaded.is_err(){self.physics.hold_lamp_posts(true);}
        uploaded?;
        Ok(())
    }
    pub(super) fn street_lamp_packet(
        &self,
        packet: sop_render::source_scene::SourceFramePacket,
    ) -> Result<sop_render::source_scene::SourceFramePacket> {
        if let Some(input) = self
            .street_lamps
            .input
            .filter(|_| self.street_lamps.error.is_none())
        {
            packet.with_street_lamps(input)
        } else {
            Ok(packet)
        }
    }
    pub(super) fn street_lamp_status(&self) -> serde_json::Value {
        #[cfg(feature="rapier-physics")] let post_physics=self.options.stream&&self.options.source_atmosphere&&self.physics.lamp_posts_requested();
        #[cfg(not(feature="rapier-physics"))] let post_physics=false;
        #[cfg(feature="rapier-physics")] let posts=self.streaming.as_ref().map(|s|s.lamp_posts.status());
        #[cfg(not(feature="rapier-physics"))] let posts:Option<serde_json::Value>=None;
        serde_json::json!({"requested":self.options.stream&&self.options.source_atmosphere,"frame_input_ready":self.street_lamps.input.is_some(),"source_ready":self.street_lamp_source.is_some(),"source_error":self.street_lamp_error,"source_bytes":self.street_lamp_source.as_ref().map_or(0,|s|s.retained_bytes()),"survey_lit_peak_bytes":self.street_lamp_source.as_ref().map_or(0,|s|s.survey_lit_peak_bytes),"survey_lit_retained_bytes":self.street_lamp_source.as_ref().map_or(0,|s|s.survey.retained_bytes()+s.lit.as_ref().map_or(0,|l|l.retained_bytes())),"models_hash":sop_world::models::street_lamps::Prepared::encoded_sha256(),"survey_sha256":self.street_lamp_source.as_ref().map(|s|s.survey.source_hash()),"charles_query_sha256":self.streaming.as_ref().map(|s|sop_world::street_lamps::rails::canonical_hash(s.index())),"charles_queries":self.streaming.as_ref().map(|s|s.cache.residents().filter_map(|r|r.payload.as_ref()).filter(|p|sop_world::street_lamps::rails::requested(&p.world)).map(|p|serde_json::json!({"tile":[p.world.tiles[0].metadata.i,p.world.tiles[0].metadata.j],"source_digest":p.source_digest,"ready":p.lamp_rails.as_ref().is_ok_and(|r|r.as_ref().is_some_and(|q|q.owns(&p.world,p.source_digest))),"error":p.lamp_rails.as_ref().err(),"bytes":p.lamp_rails.as_ref().ok().and_then(Option::as_ref).map_or(0,|q|q.retained_bytes()),"rails":p.lamp_rails.as_ref().ok().and_then(Option::as_ref).map_or(0,|q|q.rails().len())})).collect::<Vec<_>>()),"view":self.street_lamps.view,"placement":self.street_lamps.status,"nearest":self.street_lamps.samples(),"view_error":self.street_lamps.error,"vehicles":self.street_lamps.vehicles.status,"vehicle_samples":self.street_lamps.vehicles.samples(),"gpu_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.street_lamps_ready()),"gpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.street_lamp_gpu_bytes()),"shared_map_bytes":self.gpu.as_ref().and_then(|g|g.renderer.shadow_map_sizes()).map(|sizes|sop_render::shadow_quality::lamp_texture_bytes(sizes[1])),"render":self.gpu.as_ref().and_then(|g|g.renderer.street_lamp_status()),"shadow_level":self.lamp_shadow_level(),"shadow_blocks":self.lamp_shadows.as_ref().map(|s|s.status()),"generated_fill":self.street_lamp_source.as_ref().is_some_and(|s|s.lit_error.is_none()),"generated":self.street_lamps.generated.status,"cables":self.street_lamps.cable_state.status,"cable_samples":self.street_lamps.cable_state.samples(),"generated_samples":self.street_lamps.generated_samples(),"generated_error":self.street_lamp_source.as_ref().and_then(|s|s.lit_error.as_ref()),"lit_source":self.street_lamp_source.as_ref().and_then(|s|s.lit.as_ref()).map(|l|serde_json::json!({"segments":l.segments(),"references":l.references(),"bytes":l.retained_bytes(),"preparation":l.preparation_bytes(),"sha256":l.source_hash()})),"dynamic_headlights":true,"dynamic_tram_lights":true,"tram_lights":self.street_lamps.trams.status,"tram_light_samples":self.street_lamps.trams.samples(),"post_physics":post_physics,"posts":posts,"light_fx":self.light_fx_status(),"post_actor_gpu_bytes":sop_render::street_lamps::POST_GPU_BYTES,"post_actor_upload_peak_bytes":sop_render::street_lamps::POST_PEAK_BYTES,"post_actor_cpu_bytes":sop_render::street_lamps::POST_CPU_BYTES,"banners":self.gpu.as_ref().and_then(|g|g.renderer.street_banner_status())})
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "Actual car, source support and picture identity remain explicit"
)]
fn light_body(
    env: &Env<'_>,
    state: &mut crate::native_vehicle_lights::State,
    key: crate::native_vehicle_lights::Key,
    car: &sop_core::driving::Car,
    support: &sop_core::support::Support,
    mode: crate::native_vehicle_lights::Mode,
    transform: sop_core::presentation::Transform,
    mount: Option<sop_world::models::headlights::Mount>,
    fitted: bool,
    picture: Option<sop_core::presentation::Transform>,
) -> Result<()> {
    use sop_core::play::Ground;
    let Some(w) = env.world([car.x, car.y]) else {
        state.pending();
        return Ok(());
    };
    let Some(below) = w.lamp_terrain(car.x, car.y) else {
        state.pending();
        return Ok(());
    };
    // Tracked Source support and its actual selected layer must both be ready.
    // SupportView's general ground fallback must not manufacture a bridge light.
    let Some(level) = support.level else {
        state.pending();
        return Ok(());
    };
    if !support.height.is_some_and(f64::is_finite)
        || !(if level == sop_core::support::ROOFTOP {
            w.rooftop_owned(car.x, car.y)
        } else {
            w.raw_level_height(car.x, car.y, level)
        })
        .is_finite()
    {
        state.pending();
        return Ok(());
    }
    let ground = support.view(w).height(car.x, car.y);
    if !ground.is_finite() {
        state.pending();
        return Ok(());
    }
    let body = crate::native_vehicle_lights::Body::from_car(
        key, car, mode, ground, below, transform, mount, fitted,
    )?;
    state.push(picture.map_or(body, |pose| body.at_picture(pose)))?;
    Ok(())
}
impl App {
    /// Keep the whole light/spray/shadow picture during an authenticated partial
    /// Source continuation. In particular spray must not resolve retained light IDs
    /// against a roster that has already retired/refilled some of those cars.
    pub(super) fn refresh_vehicle_light_picture(&mut self) -> Result<()> {
        let held=self.light_picture_held()?;
        // A consumer can hold an already-read-back R2 step before the Source
        // tail publishes its city poses. Compose from the last accepted light/
        // shade roster until that tail commits, rather than joining old poses
        // to mutable cars from the incomplete step. Other preparation keeps
        // running, including the aircraft picture needed to release that hold.
        #[cfg(feature="rapier-physics")]
        let held=held||self.r2_prefix.is_some_and(|p|p.epoch==self.scene_epoch);
        if held {self.refresh_held_spray_picture()?;return self.refresh_light_fx_picture();}
        let light_base = crate::native_cpu_phase("light_base");
        self.upload_street_lamp_base()?;
        self.begin_light_fx_picture()?;
        drop(light_base);
        let light_gather = crate::native_cpu_phase("light_gather");
        self.update_vehicle_lights()?;
        drop(light_gather);
        let light_spray = crate::native_cpu_phase("light_spray");
        self.refresh_spray_picture()?;
        drop(light_spray);
        let light_shadow = crate::native_cpu_phase("light_shadow");
        self.update_lamp_shadows()?;
        drop(light_shadow);
        let _light_fx = crate::native_cpu_phase("light_fx");
        self.accept_light_fx_picture()
    }
    /// Late current-picture composition. View spring/static gather still runs
    /// exactly once in refresh; this has no timer or gameplay/RNG mutation.
    pub(super) fn update_vehicle_lights(&mut self) -> Result<()> {
        use crate::native_vehicle_lights::{Key, Mode};
        if !self.options.stream || !self.options.source_atmosphere {
            return Ok(());
        }
        // Source lightOpt.streetView follows the lens even with Custom models from above.
        let street = self.render_detail();
        let player_picture = self.player_picture_pose();
        let peers=self.street_lamps.peer_view(self.scene_epoch,self.source_cutaway_picture().cut_option());
        let Some(source) = self.street_lamp_source.as_ref() else {
            return Ok(());
        };
        let Some(view) = self
            .street_lamps
            .view
            .filter(|_| self.street_lamps.input.is_some() && self.street_lamps.error.is_none())
        else {
            return Ok(());
        };
        let Some(gpu) = self
            .gpu
            .as_mut()
            .filter(|g| g.renderer.street_lamps_ready())
        else {
            return Ok(());
        };
        if !gpu.renderer.street_lamp_vehicle_base_ready(&source.models)? {
            self.street_lamps.input = None;
            return Ok(());
        }
        let mvp = self
            .mvp
            .as_ref()
            .context("headlight actual model owner absent")?;
        let models = mvp
            .traffic_bodies
            .as_ref()
            .context("headlight actual CoreCar source metadata absent")?;
        let env = Env {
            world: &mvp.world,
            stream: self.streaming.as_ref().map(|s| &s.cache),
            navigation: None,
        };
        // Controlled service vehicles have dedicated renderer pages and no
        // ordinary city body row. Match the same page after a seat transfer.
        let city_picture = |id: sop_core::city_identity::CityActorId, c: &sop_core::driving::Car,
                            class: sop_core::vehicle::FourWheelClass| -> Result<_> {
            use sop_core::vehicle::FourWheelClass as Class;
            let r = &gpu.renderer;
            Ok(match class {
                Class::Bus | Class::Minibus => {
                    let Some(owner) = self.bus_service.owner.as_ref()
                        .filter(|o| r.buses_ready(&o.assets.models) && r.bus_body_model(id.encoded()).is_some())
                    else { return Ok(None); };
                    Some((false, Some(crate::native_vehicle_lights::bus_mount(&owner.assets.models, class)?)))
                }
                Class::Police => r.police_optics(id)?,
                Class::Ambulance if crate::native_medical::source_body(id,c) =>
                    r.ambulance_light_picture(id)?.then(|| self.medical.assets.as_ref()
                        .map(|a| (false, Some(a.body.headlamp())))).flatten(),
                Class::Fire if crate::native_fire::source_body(id,c) =>
                    r.fire_engine_light_picture(id)?.then(|| self.fire.assets.as_ref()
                        .map(|a| (false, Some(a.body.headlamp())))).flatten(),
                _ if class.heavy_road() => r.heavy_road_draw_dents(id.encoded()).is_some().then_some((false,None)),
                _ if r.source_hatch_id() == Some(id) =>
                    Some((true, mvp.formed_hatch.as_ref().map(|h| sop_world::models::headlights::Mount::fitted(h.fittings.headlamp)).transpose()?)),
                _ if r.near_city_cars_ready() => r.city_light_picture(id, class)?,
                _ => r.city_cars_ready().then_some((false, None)),
            })
        };
        let lights = &mut self.street_lamps.vehicles;
        lights.begin_source(self.scene_epoch);
        let near = |car: &sop_core::driving::Car| {
            (car.x - view.point[0]).abs() < view.radius + 2.
                && (car.y - view.point[1]).abs() < view.radius + 2.
        };
        if self.player_vehicle.original_present() {
            let (car, support) = self
                .player_vehicle
                .body(&self.game, crate::native_motion::Key::Foreground)
                .context("original headlight body absent")?;
            if near(car) || self.game.driving && self.player_vehicle.city_id().is_none() {
                if let (Some(b), Some(formed)) =
                    (self.foreground_bodies.as_ref(), mvp.formed_hatch.as_ref())
                {
                    if b.frame.actors[1].visible {
                        if let Some(mount) = gpu.renderer.original_hatch_light_mount(formed)? {
                            light_body(
                                &env,
                                lights,
                                Key::Original,
                                car,
                                support,
                                if self.game.driving && self.player_vehicle.city_id().is_none() {
                                    Mode::Driven
                                } else {
                                    Mode::Loose
                                },
                                b.frame.actors[1].transform,
                                Some(mount),
                                true,
                                player_picture.filter(|_| self.player_vehicle.city_id().is_none()),
                            )?;
                        } else {
                            lights.pending()
                        }
                    }
                } else {
                    lights.pending()
                }
            }
        }
        if let Some(id) = self.player_vehicle.city_id() {
            if let Some(b) = self.foreground_bodies.as_ref() {
                let c = &self.game.car;
                if c.two_wheel().is_some() {
                    let picture = gpu.renderer.cycle_light_picture(id)?;
                    if let Some(cycle) = b.cycle.filter(|_| picture) {
                        light_body(
                            &env,
                            lights,
                            Key::City(id),
                            c,
                            &self.game.car_support,
                            if self.game.driving {
                                Mode::Driven
                            } else {
                                Mode::Loose
                            },
                            cycle.frame,
                            None,
                            false,
                            None,
                        )?;
                    } else {
                        lights.pending()
                    }
                } else {
                    let class = c.four_wheel().context("controlled four-wheel light body")?.class;
                    let transform = b.city_four_wheel.filter(|b| b.id == id).map(|p| p.transform)
                        .or(b.controlled)
                        .or_else(|| if self.game.driving { None } else {
                            self.player_vehicle.retained_transform(crate::native_motion::Key::City(id))
                        });
                    if let (Some(pose), Some((fitted, mount))) = (transform, city_picture(id, c, class)?) {
                        light_body(&env, lights, Key::City(id), c, &self.game.car_support,
                            if self.game.driving { Mode::Driven } else { Mode::Loose },
                            pose, mount.or_else(|| models.headlamp_body(c.body_key())), fitted, player_picture)?;
                    } else {
                        lights.pending()
                    }
                }
            } else {
                lights.pending()
            }
        }
        if let (Some(traffic), Some((motion, bridge))) = (&self.city_traffic, &self.city_motion) {
            for p in bridge.merged_poses(traffic) {
                if self.player_vehicle.city_id() == Some(p.id)
                    || gpu.renderer.source_hatch_id()!=Some(p.id) && !peers.pose(p) {
                    continue;
                }
                let vehicle = motion
                    .vehicle(p.id)
                    .or_else(|| traffic.vehicle(p.id))
                    .context("headlight same city body absent")?;
                let c = &vehicle.car;
                if !near(c) {
                    continue;
                }
                if [c.x, c.y, c.h] != [p.x, p.y, p.h] {
                    lights.pending();
                    continue;
                }
                let picture = city_picture(p.id, c, p.class)?;
                if let Some((fitted, overridden)) = picture {
                    light_body(
                        &env,
                        lights,
                        Key::City(p.id),
                        c,
                        &vehicle.support,
                        if p.loose { Mode::Loose } else { Mode::Driven },
                        p.transform,
                        overridden.or_else(|| models.headlamp_body(c.body_key())),
                        fitted,
                        self.traffic_picture_motion.picture(p, traffic),
                    )?;
                } else {
                    lights.pending()
                }
            }
            for p in bridge.merged_cycle_poses(traffic) {
                if self.player_vehicle.city_id() == Some(p.id) || !peers.includes([p.x,p.y],p.height) {
                    continue;
                }
                let vehicle = motion
                    .vehicle(p.id)
                    .or_else(|| traffic.vehicle(p.id))
                    .context("headlight same cycle body absent")?;
                let c = &vehicle.car;
                if !near(c) {
                    continue;
                }
                if !gpu.renderer.cycle_light_picture(p.id)? || [c.x, c.y, c.h] != [p.x, p.y, p.h] {
                    lights.pending();
                    continue;
                }
                light_body(
                    &env,
                    lights,
                    Key::City(p.id),
                    c,
                    &vehicle.support,
                    if p.loose { Mode::Loose } else { Mode::Driven },
                    p.transform,
                    None,
                    false,
                    self.cycle_visuals.as_ref().and_then(|view| view.cycle_picture(p.id)),
                )?;
            }
        }
        if let Some(police) = self.police.owner.as_ref() {
            for chase in police.cars() {
                let v = &chase.vehicle;
                let c = &v.car;
                if !near(c) || !peers.vehicle(v) {
                    continue;
                }
                let Some((fitted,mount))=gpu.renderer.police_optics(v.id())? else {
                    lights.pending();
                    continue;
                };
                light_body(
                    &env,
                    lights,
                    Key::City(v.id()),
                    c,
                    &v.support,
                    if chase.driven() { Mode::Driven } else { Mode::Loose },
                    chase.transform,
                    mount.or_else(||models.headlamp_body(c.body_key())),
                    fitted,
                    None,
                )?;
            }
        }
        if let Some(medical) = self.medical.owner.as_ref() {
            for rig in medical.rigs() {
                let v = &rig.vehicle;
                let c = &v.car;
                if !near(c) || !peers.vehicle(v) { continue; }
                if !gpu.renderer.ambulance_light_picture(v.id())? {
                    lights.pending();
                    continue;
                }
                light_body(&env, lights, Key::City(v.id()), c, &v.support,
                    if rig.driven() { Mode::Driven } else { Mode::Loose },
                    rig.transform, Some(medical.assets().body.headlamp()), false, None)?;
            }
        }
        if let Some(fire)=self.fire.owner.as_ref(){
            for rig in fire.rigs(){let v=&rig.vehicle;let c=&v.car;
                if !near(c)||!peers.vehicle(v){continue;}
                if !gpu.renderer.fire_engine_light_picture(v.id())?{lights.pending();continue;}
                light_body(&env,lights,Key::City(v.id()),c,&v.support,
                    if rig.driven(){Mode::Driven}else{Mode::Loose},rig.transform,Some(fire.assets().body.headlamp()),false,None)?;
            }
        }
        let on = self
            .lighting_state
            .context("actual headlight sky frame unavailable")?
            .dark;
        // End the physical-body borrows, then append dormant Source rows in
        // the SAME accepted shade traversal before any lamp-grid publication.
        {let _shades = crate::native_cpu_phase("light_shades"); self.gather_car_shades()?;}
        let source=self.street_lamp_source.as_ref().context("accepted lamp model owner")?;
        let lights=&mut self.street_lamps.vehicles;
        let env = Env {
            world: &self.mvp.as_ref().context("headlight terrain owner absent")?.world,
            stream: self.streaming.as_ref().map(|s| &s.cache),
            navigation: None,
        };
        lights.finish_at(on, street, self.street_lamps.pools.len(), self.street_lamps.glows.len(),
            |_, point| env.terrain(point))?;
        // Source main.ts builds each service list in order, appending its
        // controlled car last. Keep this order even at the shared lamp cap.
        if on>0.005 {
            use crate::native_vehicle_lights::Bar;
            let own=self.player_vehicle.city_id().filter(|_|self.game.driving)
                .and_then(|id|crate::native_vehicle_lights::own_bar(&self.game.car).map(|bar|(id.encoded(),bar)));
            let time=self.weather.borrow().time;
            let placed=self.street_lamps.pools.len();
            let mut add=|id,bar|lights.spill(id,bar,time,placed,|point|env.terrain(point));
            if let Some(owner)=self.police.owner.as_ref(){
                for chase in owner.cars().iter().filter(|c|!c.calm&&!c.wrecked){
                    add(chase.vehicle.id().encoded(),Bar::Police)?;
                }
            }
            if let Some((id,Bar::Police))=own{add(id,Bar::Police)?;}
            if let Some(owner)=self.fire.owner.as_ref(){
                for rig in owner.rigs().iter().filter(|r|!r.policy.wrecked){
                    add(rig.vehicle.id().encoded(),Bar::Fire)?;
                }
            }
            if let Some((id,Bar::Fire))=own{add(id,Bar::Fire)?;}
            if let Some(owner)=self.medical.owner.as_ref(){
                for rig in owner.rigs().iter().filter(|r|!r.policy.wrecked){
                    add(rig.vehicle.id().encoded(),Bar::Ambulance)?;
                }
            }
            if let Some((id,Bar::Ambulance))=own{add(id,Bar::Ambulance)?;}
            if let Some(owner)=self.refuse.owner.as_ref(){
                for id in owner.lit_ids(){add(id,Bar::Refuse)?;}
            }
        }
        self.gpu.as_mut().context("accepted lamp device")?.renderer
            .append_vehicle_lights(&source.models, &lights.pools, &lights.glows)?;
        let eye = self.camera.filter(|_| street && !self.photo.active()).map(|camera| camera.eye);
        let _tram = crate::native_cpu_phase("light_tram");
        self.update_tram_lights(eye)
    }
}

impl App {
    fn update_tram_lights(&mut self, street_eye: Option<[f64; 3]>) -> Result<()> {
        let Some(source) = self.street_lamp_source.as_ref() else {
            return Ok(());
        };
        let Some(view) = self
            .street_lamps
            .view
            .filter(|_| self.street_lamps.input.is_some() && self.street_lamps.error.is_none())
        else {
            return Ok(());
        };
        let Some(gpu) = self
            .gpu
            .as_mut()
            .filter(|g| g.renderer.street_lamps_ready())
        else {
            return Ok(());
        };
        let base = gpu
            .renderer
            .street_lamp_status()
            .context("tram current light base")?;
        let on = self
            .lighting_state
            .context("actual tram light sky frame")?
            .dark;
        let lights = &mut self.street_lamps.trams;lights.shadow_level=self.options.lamp_shadows.unwrap_or(self.graphics_settings.inputs().cars);
        lights.begin(
            on,
            [view.point[0], view.point[1], view.radius],
            [base.pools, base.glows],
        )?;
        if let Some(owner) = self.tram_service.owner.as_ref() {
            let mvp = self.mvp.as_ref().context("tram actual World owner")?;
            let (cache,mut light_fx)=self.streaming.as_mut().map_or((None,None),|s|(Some(&s.cache),s.light_fx.as_deref_mut()));
            let env = Env {world:&mvp.world,stream:cache,navigation:None};
            for v in owner.service.actors().iter().filter(|v| v.pictured) {
                if self.tram_service.gpu_error.is_some() || owner.pictures.missing().is_some() {
                    lights.pending();
                    continue;
                }
                let Some(picture) = gpu.renderer.tram_light_picture(&owner.models, v.id.0)? else {
                    lights.pending();
                    continue;
                };
                let mut ground = [f64::NAN; 3];
                for (i, p) in v.parts.iter().enumerate() {
                    ground[i] = match owner.pictures.height(v.id, i) {
                        Some(h) => h,
                        None => env.terrain([p.x, p.y]).unwrap_or(f64::NAN),
                    };
                }
                if !ground.into_iter().all(f64::is_finite) {
                    lights.pending();
                    continue;
                }
                let mut body = crate::native_tram_lights::Body {
                    id: v.id,
                    parts: v.parts,
                    ground,
                    below: [f64::NAN; 5],
                    picture,
                };
                for (i, p) in body.pool_origins().into_iter().enumerate() {
                    body.below[i] = env.terrain(p).unwrap_or(f64::NAN);
                }
                if !body.below.into_iter().all(f64::is_finite) {
                    lights.pending();
                    continue;
                }
                if let Some(fx)=light_fx.as_deref_mut(){lights.push_with_light_fx(body,&mut |e|fx.tram(e))?;}else{lights.push(body)?;}
            }
        }
        gpu.renderer.append_tram_lights(&source.models,&lights.pools,&lights.glows)?;
        gpu.renderer.wire_headlights(street_eye, on, &self.street_lamps.vehicles.pools, &lights.pools);
        gpu.renderer.append_prop_lights(&source.models)?;
        gpu.renderer.append_police_searchlight(&source.models,self.police.air_spot)
    }
}

#[cfg(test)]
mod reset_view_tests {
    use super::*;
    use crate::native_street_lamps;
    use sop_world::{AssetSource,MapIndex,streaming::TileId,tile_job::TileBytes,tile_sources::TileSources};
    use std::{path::PathBuf,sync::Arc,future::Future,task::{Context as TaskContext,Poll,Waker}};
    struct Files(PathBuf);
    impl AssetSource for Files {
        async fn read(&self,p:&str)->Result<Vec<u8>>{Ok(std::fs::read(self.0.join(p))?)}
        async fn read_optional(&self,p:&str)->Result<Option<Vec<u8>>>{match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
    }
    fn ready<T>(f:impl Future<Output=T>)->T{let mut f=std::pin::pin!(f);match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())){Poll::Ready(v)=>v,Poll::Pending=>panic!("synchronous local Source read suspended")}}
    #[test]
    fn actual_reset_lamp_reference_uses_new_praha_world_at_zero_dt_and_32_updates()->Result<()> {
        let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
        let files=Files(public.join("data/praha_now"));let raw_index=ready(files.read("index.json"))?;
        let index=Arc::new(MapIndex::decode(&raw_index)?);let sources=Arc::new(ready(TileSources::fetch(&files))?);
        let prepare=|tile|ready(TileBytes::fetch(&files,&index,tile))?.with_source_ground().with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49).build_with_sources(index.clone(),Some(sources.clone()));
        let packet=prepare(TileId(69,51))?;let world=packet.world.clone();
        let mut cache=sop_world::streaming::Cache::new(sop_world::streaming::Budget{cpu_bytes:512*1024*1024,..Default::default()})?;
        cache.reconcile([sop_world::streaming::Demand{tile:TileId(69,51),priority:0,required:true,cpu_required:true,gpu_requested:true}])?;
        let ticket=cache.requests()[0];let bytes=packet.cpu_budget_bytes;assert!(cache.finish(ticket,Ok((packet,bytes))));
        let env=Env{world:&world,stream:Some(&cache),navigation:None};
        let source=native_street_lamps::Placement::decode(ready(files.read("lamps.bin.gz"))?,Ok(Some(ready(files.read("lit.bin.gz"))?)),index.clone())?;
        assert!(source.lit_error.is_none()&&source.lit.is_some());
        let old=native_street_lamps::Actor{point:[-3913.10089437618,2053.5202318775378],velocity:[0.;2],height:112.4622357028481,lead:0.3};
        let mut game=sop_core::play::Game::default();game.walker.x=old.point[0];game.walker.y=old.point[1];
        let mut lamps=native_street_lamps::State::for_profile(false)?;
        assert!(lamps.prepare_parking_recipes(&source,&env,&cache,std::iter::once(&world))?);
        let mut original_posts = Vec::new();
        lamps.visit_pristine_parking_posts(&source,&world,|p|original_posts.push((p.point,p.radius)))?;
        for _ in 0..3 {
            assert!(lamps.prepare_parking_recipes(&source,&env,&cache,std::iter::once(&world))?);
            let mut repeated = Vec::new();
            lamps.visit_pristine_parking_posts(&source,&world,|p|repeated.push((p.point,p.radius)))?;
            assert_eq!(original_posts,repeated);
        }
        let mut pristine=0;lamps.visit_pristine_parking_posts(&source,&world,&mut |_|pristine+=1)?;assert!(pristine>0);
        assert!(lamps.visit_parking_posts(&source,2,&world,&mut |_|{}).is_err(),"cold camera cannot mint a live Source placement epoch");
        // First real cold publication permits live recipes BEFORE the first view.
        lamps.parking_live_epoch(2);
        let mut accepted=Vec::new();lamps.visit_parking_posts(&source,2,&world,&mut |p:sop_world::parking_inputs::producer::Post|accepted.push((p.point,p.radius)))?;assert!(accepted.len()>0);
        let previous=lamps.view(2,old,1.,None,true,55.,1.5,0.)?;
        #[cfg(feature="rapier-physics")]
        {
            let row=source.survey.rows().iter().find(|r|[0,2,3].contains(&r.kind)&&accepted.iter().any(|(point,_)|*point==r.point)).expect("actual accepted surveyed parking pole");
            let mut down=[None;32];down[0]=Some(crate::native_lamp_post_source::Origin::Survey{row:row.id});lamps.set_post_down(down);
            let before_down=accepted.len();accepted.clear();lamps.visit_parking_posts(&source,2,&world,&mut|p:sop_world::parking_inputs::producer::Post|accepted.push((p.point,p.radius)))?;assert!(accepted.len()<before_down,"the genuine surveyed down mask filters its actual placement");
        }
        lamps.parking_player_epoch(2,old.point,&game)?;let held=lamps.view(2,old,1.,None,true,55.,1.5,0.)?;assert_eq!(previous.point,held.point);assert_eq!(previous.height,held.height);
        // The stopped picture still owns its view until acknowledgement.
        // On relocation no consumer may query that view in the new scene.
        game.reset();let at=native_street_lamps::player_point(&game);assert_eq!(at,[2.7,-184.]);
        assert_eq!(lamps.view.unwrap().point,old.point);
        lamps.parking_player_epoch(3,old.point,&game)?;
        assert!(lamps.view.is_none());
        assert!(lamps.models_above(3).is_none());
        assert!(lamps.peer_view(3,None).view.is_none());
        let mut before_view=Vec::new();lamps.visit_parking_posts(&source,3,&world,&mut |p:sop_world::parking_inputs::producer::Post|before_view.push((p.point,p.radius)))?;assert_eq!(before_view,accepted);
        assert!(lamps.visit_parking_posts(&source,2,&world,&mut |_|{}).is_err());
        let foreign_world=prepare(TileId(70,51))?.world;assert!(lamps.visit_parking_posts(&source,3,&foreign_world,&mut |_|{}).is_err());
        let foreign_index=Arc::new(MapIndex::decode(&raw_index)?);
        let foreign_source=native_street_lamps::Placement::decode(ready(files.read("lamps.bin.gz"))?,Ok(Some(ready(files.read("lit.bin.gz"))?)),foreign_index.clone())?;
        assert!(foreign_source.survey.owns(&foreign_index),"the wrong map is genuinely live, not expired");
        assert!(lamps.visit_parking_posts(&foreign_source,3,&world,&mut |_|{}).is_err());
        assert!(lamps.prepare_parking_recipes(&foreign_source,&env,&cache,std::iter::once(&world)).is_err(),"foreign input cannot replace accepted recipe owners");
        lamps.visit_parking_posts(&source,3,&world,&mut |_|{})?;
        assert!(env.terrain(old.point).is_none(),"old reference53_60 has no retained World");
        let actor=native_street_lamps::Actor{point:at,velocity:[0.;2],height:100.,lead:0.3};
        for n in 0..=32{let v=lamps.view(3,actor,1.,None,true,55.,1.5,if n==0{0.}else{1./60.})?;assert_eq!(v.point,at);assert!(env.terrain(v.point).is_some_and(f64::is_finite));let mut after=Vec::new();lamps.visit_parking_posts(&source,3,&world,&mut|p:sop_world::parking_inputs::producer::Post|after.push((p.point,p.radius)))?;assert_eq!(after,before_view,"camera update cannot replace authenticated surveyed/generated/down placement");}
        let held=lamps.view.unwrap();lamps.parking_player_epoch(4,at,&game)?;let same=lamps.view(4,actor,1.,None,true,55.,1.5,0.)?;assert_eq!(same.point,held.point);assert_eq!(same.height,held.height);lamps.visit_parking_posts(&source,4,&world,&mut |_|{})?;
        Ok(())
    }
}
