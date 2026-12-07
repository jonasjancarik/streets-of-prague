//! Actual cold traffic constructor cursor and complete live support interest.
use super::*;
use sop_app::road_motion::NativeMotion;
use sop_core::{
    Camera,
    play::{Game, Ground},
};
impl City {
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual Source initial frame and borrowed ready donors use one retained constructor cursor"
    )]
    pub fn boot(
        &mut self,
        game: &mut Game,
        owner:&mut crate::van::Owner,
        scene:Option<&sop_physics::Scene>,
        world: &impl Ground,
        mvp: &sop_app::mvp::Mvp,
        assets: &assets::Assets,
        roads: &crate::van::Assets,
        camera: Camera,
        radius: f64,
        clock: f64,
        wardrobe: sop_core::crowd::Wardrobe,
        random: &mut SessionRandom,
        field:&sop_world::ambience_spatial::FootfallMap,
        renderer:&sop_render::Renderer,
    ) -> Result<bool> {
        if self.arrival.ready {
            return Ok(true);
        }
        ensure!(
            !self.held && self.pending.is_none(),
            "cold traffic outside a sealed Source step"
        );
        // Names/pictures and the simple bank were paid for the same room.
        ensure!(
            assets.start_population().people() == self.population.people(),
            "actual Source picture bank and Crowd room"
        );
        // A cold worker may retire optional render pages between constructor
        // resumptions. The complete actor/cursor union already requests genuine
        // CPU ground donors in Source::plan. Wait for those donors BEFORE any
        // constructor/RNG work: track_support/extract must never see a retired
        // page, nor may a retry replay part of the retained initial batch.
        for agent in self.runtime.traffic.agents() {
            let car = &agent.vehicle().car;
            match sop_core::play::native_car::readiness(car, world, 0.) {
                Ok(()) => {}
                Err(sop_core::play::native_car::Error::Unready) => {
                    self.wait = Some("actual_source_initial_actor_support");
                    return Ok(false);
                }
                Err(error) => anyhow::bail!("actual initial actor support: {error:?}"),
            }
            if !shared::traffic_footprint_ready(world, car) {
                self.wait = Some("actual_source_initial_actor_support");
                return Ok(false);
            }
        }
        if self.roads.missing_radius(&self.coverage,self.stock.metadata_target(self.at),380.)?.is_some() {
            self.wait = Some("actual_source_streets");
            return Ok(false);
        }
        if mvp.world.index.area=="praha"&&self.buses.is_none(){self.wait=Some("actual_source_scheduled_bus_catalogue");return Ok(false);}
        self.crowd
            .sync_graph(&self.roads.walk, self.roads.revision())?;
        self.arrival.begin(random)?;
        if !people::construct(&mut self.arrival,&mut self.crowd,&self.roads,&self.coverage,self.at,world,wardrobe,&mut|p|assets.person(mvp,p))?{
            self.wait=Some(if self.arrival.ground_wait(){"actual_source_people_constructor_ground"}else{"actual_source_people_constructors"});return Ok(false);
        }
        if !self.stock.prepare(&mut self.roads,&self.coverage,game,owner,world,&self.ids,self.arrival.random(),scene,roads,mvp)?{self.wait=Some("actual_source_startup_stock_support");return Ok(false);}
        self.at=if game.driving{[game.car.x,game.car.y]}else{[game.walker.x,game.walker.y]};
        let camera=if self.stock.has_new_picture(){game.camera(world,0.)}else{camera};
        let edges = self.roads.candidates(&self.coverage, self.at)?;
        let mut offscreen = |x: f64, y: f64| (x - camera.eye[0]).hypot(y + camera.eye[2]) > radius;
        let mut frame = shared::Frame {
            game,
            dt: 0.,
            clock,
            // The same accepted factor as every later ordinary/retained step;
            // edits are refused until this initial cursor has committed.
            density: shared::Density {
                graphics: self.population.traffic(),
                country: 1.,
                quiet: false,
            },
            edges: shared::Candidates::Ready(&edges.values),
            offscreen: &mut offscreen,
            profile: shared::Profile::NativeKnownActors,
        };
        let admission = shared::VehicleAdmission {
            wardrobe,
            spare_ejections: self.crowd.shared_rider_admission(
                false,
                false,
                self.runtime.traffic.mounted_riders(),
            ),
        };
        self.runtime.traffic.set_signal_time(clock)?;
        let done = self.runtime.initialize(
            &self.roads.drive,
            world,
            &mut frame,
            self.arrival.random(),
            admission,
            &mut |need| assets.supports(mvp, need, roads),
            &mut |b| world.ready_region(b),
        )?;
        if !done{self.wait=Some("actual_source_initial_cursor");return Ok(false);}
        if let Some(bus)=self.buses.as_mut()&&!bus.initial(&mut self.runtime.traffic,&mut self.roads,&self.coverage,world,renderer,self.at,camera,radius,&mut||self.arrival.random().draw())?{self.wait=Some("actual_source_scheduled_bus_initial");return Ok(false);}
        if !people::scatter(&mut self.crowd,&self.roads,&self.coverage,field,self.at,world,camera,radius,wardrobe,false,&mut||self.arrival.random().draw(),&mut|p|assets.person(mvp,p))?{
            self.wait=Some("actual_source_people_initial_scatter");return Ok(false);
        }
        self.arrival.commit(random)?;
        self.wait=None;Ok(true)
    }
    pub fn regions<'a>(
        &'a self,
        motion: &'a NativeMotion,
    ) -> impl Iterator<Item = Result<[[f64; 2]; 2]>> + 'a {
        super::ridden::sources(&self.runtime.traffic,motion,self.wanted.police().map(|p|&*p.owner))
            .map(|c| {
                let car = &c.vehicle.car;
                // SAME canonical current/swept Source support, independent of view.
                sop_core::play::native_car::readiness_region(car, 1. / 60.)
                    .map_err(|e| anyhow::anyhow!("actual actor support region: {e:?}"))
            })
            .chain(
                self.crowd
                    .contact_people()
                    .filter(|(_, p, _)| p.support.height.is_some()&&self.coverage.at([p.x, p.y]).is_some())
                    .map(|(_, p, _)| {
                        let dx = p.vx / 60.;
                        let dy = p.vy / 60.;
                        Ok([
                            [p.x.min(p.x + dx) - 8., p.y.min(p.y + dy) - 8.],
                            [p.x.max(p.x + dx) + 8., p.y.max(p.y + dy) + 8.],
                        ])
                    }),
            )
            .chain(self.buses.as_ref().into_iter().flat_map(|b|b.regions()))
            .chain(self.runtime.support_region().map(Ok))
            .chain(self.crowd.source_support_region().map(Ok))
            // Retained constructor World cohort until every constructor exists.
            .chain(self.arrival.constructor_regions().map(Ok))
            .chain(self.people_support.map(Ok))
            .chain(self.stock.support.map(Ok))
            .chain(self.plan.support.map(|s| Ok(s.region)))
            .chain(self.contacts.support_region().map(Ok))
            .chain(self.take.support_region().map(Ok))
            .chain(self.cycle_take.support_region().map(Ok))
            .chain(self.wanted.police().and_then(|p|p.take_support).map(Ok))
            .chain(self.wanted.police().and_then(|p|p.inspector.as_deref()).and_then(|i|i.core.person.as_ref()).map(|p|Ok([[p.point[0]-8.,p.point[1]-8.],[p.point[0]+8.,p.point[1]+8.]])))
            .chain(self.witness_support.map(Ok))
            .chain(self.player_exit_support.map(Ok))
            .chain(self.wanted.police().into_iter().flat_map(|p|p.owner.support_regions()).map(|r|r.map_err(Into::into)))
            .chain(self.wanted.police().into_iter().flat_map(|p|p.signals.source_ground_regions()).map(Ok))
            .chain(self.wanted.police().and_then(|p|p.arrest.demand()).map(|p|Ok([[p[0]-380.,p[1]-380.],[p[0]+380.,p[1]+380.]])))
    }
    pub fn police_scene_regions(&self)->impl Iterator<Item=Result<[[f64;2];2]>>+'_ {
        self.runtime.traffic.police_birth_region().transpose().into_iter().map(|r|r.map_err(Into::into))
            .chain(self.wanted.police().into_iter().flat_map(|p|p.owner.birth_regions()).map(|r|r.map_err(Into::into)))
    }
    pub fn finish_tail(&mut self, index: &std::sync::Arc<sop_world::MapIndex>) -> Result<()> {
        ensure!(
            self.pending.is_none(),
            "actual Traffic Population still owns Source tail"
        );
        self.control = None;
        self.police_prefix=false;self.police_frozen=false;
        self.held = false;
        self.thaw(index)
    }
}
