//! Player-air application ownership. The common Main clock/Scene/Source tail
//! remains the only dispatcher; this owner retains asset and actual-choice IO
//! credits across pause/GPU recovery, never a second vehicle mover.
use crate::*;
use sop_core::{
    helicopter::{Key, Snapshot},
    network::GraphMemory,
};
use sop_world::streaming::{Cache, TemporaryCpu};
use std::sync::Weak;
#[path = "native_player_air_assets.rs"]
mod air_assets;
#[path = "native_player_air_events.rs"]
pub(super) mod events;
#[cfg(feature = "rapier-physics")]
#[path = "native_player_air_flight.rs"]
mod flight;
#[cfg(feature = "rapier-physics")]
pub(crate) use flight::Request as FlightRequest;

enum Source {
    Police {
        assets: Arc<native_police_assets::Assets>,
        credit: Arc<TemporaryCpu>,
    },
    Player {
        assets: Arc<air_assets::Assets>,
        credit: Arc<TemporaryCpu>,
    },
}
impl Source {
    fn bank(&self) -> &sop_world::models::police_air::PreparedPoliceAir {
        match self {
            Self::Police { assets, .. } => &assets.air,
            Self::Player { assets, .. } => &assets.bank,
        }
    }
    fn body(&self) -> &sop_world::models::police_air::BodySource {
        match self {
            Self::Police { assets, .. } => &assets.air_body,
            Self::Player { assets, .. } => &assets.body,
        }
    }
    fn same_cache<T>(&self, cache: &Cache<T>) -> bool {
        match self {
            Self::Police { credit, .. } | Self::Player { credit, .. } => {
                cache.owns_temporary_cpu(credit)
            }
        }
    }
}
pub(crate) struct Completed {
    scope: Weak<()>,
    serial: u64,
    // Drop the real asset before its escaping worker/retained credit.
    result: Result<(Arc<air_assets::Assets>, TemporaryCpu), String>,
}
#[derive(Clone, Copy)]
enum SeatAction {
    Board,
    Leave(Key),
}

#[derive(Default)]
pub(crate) struct State {
    pub owner: Option<Box<native_player_air::State>>,
    source: Option<Source>,
    scope: Option<Arc<()>>,
    serial: u64,
    pending: Option<u64>,
    memory: Option<GraphMemory>,
    pub error: Option<String>,
    wait: Option<&'static str>,
    pub(super) parking_due: bool,
    pub hull_ready: bool,
    // Flight and combat own interaction_needed during a retained step.
    // The voluntary seat action must not replace their streaming request.
    interaction_needed: Option<[f64; 2]>,
    seat_action: Option<SeatAction>,
    seat_support: Option<[f64; 2]>,
    contact_keys: Vec<native_motion::Key>,
    #[cfg(feature = "rapier-physics")]
    contacts_finished: Option<(u64, u64)>,
    pub(super) effects: Option<events::Credit>,
    effects_finished: Option<(u32, u64)>,
    fx_cpu: Option<TemporaryCpu>,
    fx_attempt: Option<sop_render::RendererOwner>,
    rows: [String; 4],
    #[cfg(feature = "rapier-physics")]
    flight: Option<Box<flight::Frame>>,
}
impl State {
    pub(super) fn nearby(
        owner: &native_player_air::State, game: &sop_core::play::Game, world: &impl sop_core::play::Ground,
    ) -> Result<Option<Key>, sop_core::helicopter::Error> {
        use sop_core::play::Ground;
        let walker=&game.walker;
        if walker.flight.is_some() {return Ok(None);}
        let height=game.walker_support.view(world).height(walker.x,walker.y)+walker.z+walker.perch;
        for entry in owner.entries(){
            let state=entry.aircraft.snapshot();
            if (state.point[0]-walker.x).hypot(state.point[1]-walker.y)<4.
                && (state.z-height).abs()<2.5 && sop_core::helicopter::landed(world,state)? {
                return Ok(Some(entry.key));
            }
        }
        Ok(None)
    }
    pub fn current(&self) -> Option<(Key, Snapshot)> {
        let owner = self.owner.as_deref()?;
        let key = owner.occupied()?;
        Some((key, owner.vehicle(key)?.aircraft.snapshot()))
    }
    pub fn player_context(&self)->Option<(Key,[f64;2])>{self.current().map(|(key,s)|(key,s.point))}
    pub fn active(&self) -> bool {
        self.current().is_some()
    }
    pub fn passenger(&self) -> Option<native_funicular_passenger::Passenger> {
        let (key, _) = self.current()?;
        Some(native_funicular_passenger::Passenger::for_active_aircraft(
            self.scope.as_ref()?.clone(),
            key,
        ))
    }
    pub fn target(
        &self,
        world: &impl sop_core::play::Ground,
    ) -> Result<Option<sop_core::police::Target>> {
        let Some((_, s)) = self.current() else {
            return Ok(None);
        };
        let target = sop_core::police::Target {
            point: s.point,
            z: s.z,
            level: 0,
            velocity: s.velocity,
            speed: s.speed(),
            in_car: false,
            air: !sop_core::helicopter::landed(world, s)
                .map_err(|e| anyhow::anyhow!("actual flying police target: {e:?}"))?,
            riding: false,
            armed:false, duty: false,
        };
        target.validate()?;
        Ok(Some(target))
    }
    /// Inspector me is the real aircraft; Source still uses Walker.h unless
    /// inside a car (main.ts inspector.update), so no aircraft yaw is copied.
    pub fn inspector_observer(&self,world:&impl sop_core::play::Ground)->Result<Option<native_police::inspector::AirObserver>>{
        let Some((key,_))=self.current()else{return Ok(None);};
        let target=self.target(world)?.context("actual inspector aircraft target")?;
        Ok(Some(native_police::inspector::AirObserver::new(key,target)?))
    }
    pub fn rows(
        &mut self,
        world: &impl sop_core::play::Ground,
        hp: f64,
        hud: crate::native_passenger_hud::PassengerHud,
    ) -> Option<&[String]> {
        use sop_core::helicopter;
        let (_, s) = self.current()?;
        let landed = helicopter::landed(world, s).ok()?;
        let under = helicopter::surface(world, s.point, s.z).ok()?;
        let height = s.z - under.height;
        hud.flight_gauges(&mut self.rows, s.speed(), hp, height, s.damage);
        hud.flight_prompts(
            &mut self.rows, landed, height < 1. && under.level == helicopter::ROOFTOP,
            s.damage >= 100., !s.wrecked && height >= 2.,
        );
        Some(&self.rows)
    }
    #[cfg(feature = "rapier-physics")]
    pub fn anchor(&self) -> Option<[[f64; 4]; 4]> {
        self.current().map(|(_, s)| {
            glam::DMat4::from_rotation_translation(
                glam::DQuat::from_rotation_y(s.heading),
                glam::DVec3::new(s.point[0], s.z, -s.point[1]),
            )
            .to_cols_array_2d()
        })
    }
    #[cfg(feature = "rapier-physics")]
    pub fn effects_ready(&self,renderer:&Renderer)->bool{renderer.source_particles_ready()}
    pub fn pending(&self) -> bool {
        self.owner.as_ref().is_some_and(|o| o.pending())
            || self.flight_pending()
            || self.effects.is_some()
    }
    pub fn flight_pending(&self) -> bool {
        #[cfg(feature = "rapier-physics")]
        {
            self.flight.is_some()
        }
        #[cfg(not(feature = "rapier-physics"))]
        {
            false
        }
    }
    #[cfg(feature = "rapier-physics")]
    pub fn flight_target(&self) -> Option<[f64; 2]> {
        #[cfg(feature = "rapier-physics")]
        {
            self.flight.as_ref().and_then(|f| f.target())
        }
        #[cfg(not(feature = "rapier-physics"))]
        {
            None
        }
    }
    pub fn demand(&self) -> Option<[f64; 2]> {
        self.interaction_needed.or(self.seat_support).or_else(|| {
            self.owner
                .as_ref()
                .and_then(|o| o.demand())
                .map(|b| [(b[0][0] + b[1][0]) * 0.5, (b[0][1] + b[1][1]) * 0.5])
        })
    }
    pub fn bank(&self) -> Option<&sop_world::models::police_air::PreparedPoliceAir> {
        self.source.as_ref().map(Source::bank)
    }
    pub fn complete(&mut self, done: Completed, stream: Option<&Streaming>) {
        if self.pending != Some(done.serial)
            || !done
                .scope
                .upgrade()
                .zip(self.scope.as_ref())
                .is_some_and(|(a, b)| Arc::ptr_eq(&a, b))
        {
            return;
        }
        self.pending = None;
        match done.result {
            Ok((assets, permit)) => {
                if stream.is_none_or(|s| !s.cache.owns_temporary_cpu(&permit)) {
                    self.wait = Some("aircraft cache owner changed");
                    return;
                }
                self.source = Some(Source::Player {
                    assets,
                    credit: Arc::new(permit),
                });
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }
}
#[cfg(feature = "rapier-physics")]
pub(super) fn contacts(
    state: &mut State,
    physics: &mut native_physics_main::State,
    host: &mut impl native_motion::HostBodies,
    (traffic, parked): (&mut native_traffic::NativeTraffic, Option<&dyn native_motion::RestingBodies>),
    motion: &mut native_motion::NativeMotion,
    world: &impl sop_core::play::Ground,
    scope: (u32, [f64; 2]),
) -> Result<()> {
    use native_motion::Key as CarKey;
    let (epoch, me) = scope;
    let stamp = physics.r2_contacts_stamp()?;
    anyhow::ensure!(
        stamp.0 == u64::from(epoch) && motion.source_frame_stamp().is_some(),
        "actual aircraft Source contact phase"
    );
    if state.contacts_finished == Some(stamp) {
        return Ok(());
    }
    let owner = state
        .owner
        .as_deref_mut()
        .context("actual aircraft Source contact owner")?;
    anyhow::ensure!(
        !owner.pending(),
        "aircraft flight readback precedes contacts"
    );
    for i in 0..owner.entries().len() {
        let entry = &owner.entries()[i];
        let key = entry.key;
        let air = entry.aircraft.snapshot();
        if air.wrecked || (air.point[0] - me[0]).hypot(air.point[1] - me[1]) > 330. {
            continue;
        }
        state.contact_keys.clear();
        traffic
            .frozen_cars_near(air.point, 8., &mut |key| {
                if state.contact_keys.len() == 1025 {
                    return Err(sop_core::network::NetworkError::Limit(
                        "actual aircraft Source car query capacity",
                    ));
                }
                state.contact_keys.push(match key {
                    native_traffic::BodyKey::Foreground => CarKey::Foreground,
                    native_traffic::BodyKey::City(id) => CarKey::City(id),
                });
                Ok(())
            })
            .map_err(|e| anyhow::anyhow!("actual aircraft Source car ordering: {e:?}"))?;
        // Validate every real chosen owner/support before this aircraft's first
        // effect. The shared sparse product was reserved before the sole solve.
        let mut active = 0;
        for index in 0..state.contact_keys.len() {
            let car_key = state.contact_keys[index];
            let body = host.body(car_key);
            let vehicle = match car_key {
                CarKey::City(id) => motion.vehicle(id).or_else(|| traffic.vehicle(id)),
                _ => None,
            };
            // The frozen spatial query includes dormant parking. Check the
            // actual registry pose before excluding a separated pair. Never
            // apply an effect to the frozen snapshot or a second car owner.
            if body.is_none() && vehicle.is_none() && let CarKey::City(id) = car_key
                && traffic.parked_capsule(id).map_err(|e|anyhow::anyhow!("aircraft parking membership: {e:?}"))?.is_some()
            {
                let parked_body = parked.context("aircraft parking registry")?
                    .resting_body(id).map_err(|e|anyhow::anyhow!("aircraft parking owner: {e:?}"))?
                    .context("aircraft current parked car")?;
                let matrix = parked_body.transform.context("aircraft parked car transform")?
                    .render_matrix_f64().to_cols_array_2d();
                anyhow::ensure!(physics.player_air_car_contact(u64::from(epoch), key, Some(id),
                    air, parked_body.car, matrix)?.is_none(), "aircraft contact requires active parked car");
                continue;
            }
            state.contact_keys[active] = car_key;
            active += 1;
            let (car, support) = body
                .map(|b| (b.car, b.support))
                .or_else(|| vehicle.map(|v| (&v.car, &v.support)))
                .context("aircraft chosen full-ID car owner")?;
            let matrix = sop_core::presentation::car_transform(car, support, world)
                .map_err(|e| anyhow::anyhow!("aircraft chosen car support: {e:?}"))?
                .render_matrix_f64()
                .to_cols_array_2d();
            physics.player_air_car_contact(
                u64::from(epoch),
                key,
                match car_key {
                    CarKey::Foreground => None,
                    CarKey::City(id) => Some(id),
                },
                air,
                car,
                matrix,
            )?;
        }
        state.contact_keys.truncate(active);
        for &car_key in &state.contact_keys {
            let hosted = host.body(car_key).is_some();
            let body = host.body(car_key);
            let vehicle = match car_key {
                CarKey::City(id) => motion.vehicle(id).or_else(|| traffic.vehicle(id)),
                _ => None,
            };
            let (car, support) = body
                .map(|b| (b.car, b.support))
                .or_else(|| vehicle.map(|v| (&v.car, &v.support)))
                .context("aircraft current full-ID car owner")?;
            let matrix = sop_core::presentation::car_transform(car, support, world)
                .map_err(|e| anyhow::anyhow!("aircraft current car support: {e:?}"))?
                .render_matrix_f64()
                .to_cols_array_2d();
            let Some(proof) = physics.player_air_car_contact(
                u64::from(epoch),
                key,
                match car_key {
                    CarKey::Foreground => None,
                    CarKey::City(id) => Some(id),
                },
                owner.vehicle(key).unwrap().aircraft.snapshot(),
                car,
                matrix,
            )?
            else {
                continue;
            };
            let hit = proof.closing();
            let car = if hosted {
                host.car_mut(car_key).context("aircraft hosted car")?
            } else {
                let CarKey::City(id) = car_key else {
                    anyhow::bail!("aircraft Original owner absent");
                };
                &mut motion
                    .vehicle_mut(id)
                    .or_else(|| traffic.vehicle_mut(id))
                    .context("aircraft Source car")?
                    .car
            };
            let touch = car.touch_driver();
            physics.apply_player_air_car_contact(proof, car, touch)?;
            owner.impact(key, hit)?;
            if hosted {
                host.refresh_transform(car_key, world)
                    .map_err(|e| anyhow::anyhow!("aircraft hosted readback refresh: {e:?}"))?;
            }
        }
    }
    state.contacts_finished = Some(stamp);
    Ok(())
}
pub(crate) fn listener(state:&State,game:&Game,camera:Option<Camera>,key:u64)->audio::PassingListener{
    native_audio::listener(game, camera, key, state.current().map(|(_,air)| air.point))
}
/// The same Source landed E exit is used by ordinary boarding and arrest.
/// Pure readiness failure retains the actual aircraft and hidden Walker.
pub(crate) fn landed_exit(
    world: &impl sop_core::play::Ground,
    state: Snapshot,
    mut walker: sop_core::player::Walker,
) -> std::result::Result<
    (sop_core::player::Walker, sop_core::support::Support),
    sop_core::helicopter::Error,
> {
    use sop_core::helicopter as air;
    if !air::landed(world, state)? {
        return Err(air::Error::Invalid);
    }
    let surface = air::surface(world, state.point, state.z)?;
    let mut support = sop_core::support::Support::default();
    support.level = Some(surface.level);
    support.height = Some(state.z);
    [walker.x, walker.y] = state.point;
    let left = [-state.heading.sin(), state.heading.cos()];
    let mut exit = None;
    for side in [1., -1.] {
        let p = [
            state.point[0] + left[0] * side * 3.,
            state.point[1] + left[1] * side * 3.,
        ];
        // Match foot_blocked in order. A missing published cell is not
        // evidence that the first door was blocked. A map gap is solid.
        let mut blocked = false;
        for [dx, dy] in [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]] {
            let [x, y] = [p[0] + dx, p[1] + dy];
            if world.outside_coverage(x, y) {
                blocked = true;
                break;
            }
            if !world.ready(x, y) {
                return Err(air::Error::Waiting([x, y]));
            }
            if sop_core::play::Ground::solid(&support.view(world), x, y) {
                blocked = true;
                break;
            }
        }
        if !blocked {
            exit = Some(p);
            break;
        }
    }
    let point = if let Some(p) = exit {
        p
    } else if surface.level != 0 {
        state.point
    } else {
        let mut waiting = None;
        let p = sop_world::placement::nearest_walkable(
            |x, y| {
                let Some(cell) = sop_core::support::untracked_cell(world, x, y) else {
                    waiting = Some([x, y]);
                    anyhow::bail!("chosen aircraft exit support");
                };
                Ok(cell)
            },
            state.point[0] + left[0] * 3.,
            state.point[1] + left[1] * 3.,
            60.,
        );
        match p {
            Ok(p) => p,
            Err(_) => return Err(waiting.map_or(air::Error::Invalid, air::Error::Waiting)),
        }
    };
    if world.outside_coverage(point[0], point[1]) {
        return Err(air::Error::Invalid);
    }
    if !world.ready(point[0], point[1]) {
        return Err(air::Error::Waiting(point));
    }
    [walker.x, walker.y] = point;
    walker.h = state.heading;
    walker.end_flight();
    support.track(world, point[0], point[1]);
    Ok((walker, support))
}
#[cfg(test)]
#[test]
fn landed_fallback_waits_for_deck_without_lifting_the_walker() {
    use sop_core::{helicopter::{Chopper, Error}, play::{Game, Ground}};

    struct Bank(f64);
    impl Ground for Bank {
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
        fn water_at(&self, _: f64, _: f64) -> Option<bool> { Some(false) }
        fn solid(&self, x: f64, y: f64) -> bool {
            // Both tracked side exits fail. The wider fallback footprint
            // crosses a positive bridge mask one metre east of its centre.
            y == -3. || (y == 3. && x == 0.) || (x > 1.7 && y > 3.7)
        }
        fn each_level(&self, x: f64, y: f64, visit: &mut dyn FnMut(i32, f64)) {
            if x > 1.7 && y > 3.7 { visit(1, self.0); }
        }
    }

    // Even when the centre is ready, a cold sample beside the left
    // door must suspend before evaluating the otherwise free right door.
    struct ColdSide;
    impl Ground for ColdSide {
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
        fn water_at(&self, _: f64, _: f64) -> Option<bool> { Some(false) }
        fn solid(&self, _: f64, _: f64) -> bool { false }
        fn ready(&self, x: f64, y: f64) -> bool { x != 0.3 || y != 3. }
    }
    let bank = Bank(7.);
    let aircraft = Chopper::new(&bank, [0., 0.], 0., 0.).unwrap();
    let state = aircraft.snapshot();
    let walker = Game::default().walker;
    assert!(matches!(
        landed_exit(&ColdSide, state, walker.clone()),
        Err(Error::Waiting([0.3, 3.]))
    ));
    assert!(matches!(
        landed_exit(&Bank(f64::NAN), state, walker.clone()),
        Err(Error::Waiting([x, y])) if x > 1.7 && y > 3.7
    ));
    let (placed, support) = landed_exit(&bank, state, walker).unwrap();
    let offset = std::f64::consts::FRAC_1_SQRT_2;
    assert!((placed.x - offset).abs() < 1e-12 && (placed.y - 3. - offset).abs() < 1e-12);
    assert!(!sop_core::play::foot_blocked(&support.view(&bank), placed.x, placed.y));
    assert_eq!(support.level, Some(0));
    assert_eq!(bank.base_cell(placed.x + 1., placed.y), 255);
    assert_eq!(aircraft.snapshot(), state);
}
impl App {
    #[cfg(feature = "rapier-physics")]
    pub(super) fn player_air_anchor(&self) -> Option<[[f64; 4]; 4]> {
        self.player_air.anchor()
    }
    pub(super) fn resume_air_seat(&mut self) -> Result<bool> {
        let Some(request) = self.player_air.seat_action else { return Ok(true) };
        if self.game.paused || self.retained_r2_frame() || self.player_air.pending() {
            return Ok(true);
        }
        self.player_air.seat_action = None;
        self.player_air.seat_support = None;
        let current = self.player_air.current().map(|(key, _)| key);
        let same = match request {
            SeatAction::Leave(key) => current == Some(key),
            SeatAction::Board => current.is_none() && !self.taxi.riding() && !self.metro_trip.active(),
        };
        if same && self.recovery.pending.is_none() {
            self.player_air_interact()?;
        }
        Ok(self.player_air.seat_action.is_none())
    }

    pub(super) fn player_air_interact(&mut self) -> Result<bool> {
        use sop_core::helicopter as air;
        if !self.options.player_helicopters
            || self.game.paused
            || self.game.driving
            || self.game.boarding.active()
            || self.police.active()
            || self.tram_service.active()
            || self.bus_service.active()
            || self.funicular.active()
            || self.ferries.active()
            || self.boats.active()
            || self.progress.health.dead()
            || self.recovery.state.frozen > 0.
        {
            return Ok(false);
        }
        let request = self.player_air.current().map_or(SeatAction::Board, |(key, _)| SeatAction::Leave(key));
        if self.player_air.seat_action.is_some() {
            return Ok(true);
        }
        if self.player_air.pending() || self.retained_r2_frame() {
            if matches!(request, SeatAction::Leave(_)) {
                self.player_air.seat_action = Some(request);
                return Ok(true);
            }
            return Ok(self.player_air.pending());
        }
        let Some(owner) = self.player_air.owner.as_deref_mut() else {
            return Ok(false);
        };
        let world = GroundView::new(
            &self.mvp.as_ref().context("aircraft boarding world")?.world,
            self.streaming.as_ref(),
        );
        let query=(||->Result<Option<(Option<Key>,sop_core::player::Walker,sop_core::support::Support)>,air::Error>{
            let mut walker=self.game.walker.clone();let mut support=self.game.walker_support.clone();
            if let Some(key)=owner.occupied(){
                let state=owner.vehicle(key).ok_or(air::Error::Stale)?.aircraft.snapshot();
                if !air::landed(&world,state)?{
                    if !state.wrecked&&air::clearance(&world,state)? >=2.{walker.jump_from_helicopter(&world,&mut support,state)?;return Ok(Some((None,walker,support)));}
                    return Ok(None);
                }
                (walker,support)=landed_exit(&world,state,walker)?;
                return Ok(Some((None,walker,support)));
            }
            Ok(State::nearby(owner,&self.game,&world)?.map(|key|(Some(key),walker,support)))
        })();
        match query {
            Ok(Some((occupied, walker, support))) => {
                let source = self
                    .player_air
                    .source
                    .as_ref()
                    .context("actual aircraft boarding assets")?;
                if self.gpu.as_ref().is_none_or(|g| {
                    !g.renderer
                        .police_air_ready(source.bank(), owner.entries().len().max(1))
                        || !g.renderer.source_particles_ready()
                }) {
                    self.player_air.seat_action = Some(request);
                    return Ok(true);
                }
                owner.set_occupied(occupied)?;
                if occupied.is_some() { self.statistics.did(crate::native_statistics::Event::Air); }
                self.game.walker = walker;
                self.game.walker_support = support;
                self.player_air.interaction_needed = None;
                self.input.jump = false;
                self.native_follow
                    .reset()
                    .map_err(|e| anyhow::anyhow!("aircraft camera attachment: {e:?}"))?;
                // Source eyeH and forward clearance survive boarding and exit.
                Ok(true)
            }
            Ok(None) => Ok(owner.occupied().is_some()),
            Err(air::Error::Waiting(point)) => {
                self.player_air.seat_action = Some(request);
                self.player_air.seat_support = Some(point);
                Ok(true)
            }
            Err(error) => anyhow::bail!("actual Source aircraft E: {error:?}"),
        }
    }
    pub(super) fn refresh_aircraft_view(&mut self) -> Result<()> {
        if !self.options.fire_brigade
            && let (Some(_bank), Some(particles), Some(gpu), Some(sky)) = (
                self.player_air.bank(),
                &mut self.fire.particles,
                &mut self.gpu,
                &self.sky_state,
            )
            && gpu.renderer.source_particles_ready()
        {
            gpu.renderer
                .update_source_particles(particles.packets(sky.atmosphere.tint,sky.lighting.exposure,gpu.config.height)?)?;
        }

        let detail = self.render_models();
        let quality=self.model_quality();
        let Some(near) = self.camera.map(|c|self.model_eye(c)) else {
            return Ok(());
        };
        let source = self
            .police
            .assets
            .as_ref()
            .map(|a| &a.air)
            .or_else(|| self.player_air.source.as_ref().map(Source::bank));
        let (Some(source), Some(gpu)) = (source, &mut self.gpu) else {
            return Ok(());
        };
        let police = self
            .police
            .owner
            .as_ref()
            .and_then(|o| o.air())
            .map_or(0, |a| a.entries().len());
        let player = self
            .player_air
            .owner
            .as_ref()
            .map_or(0, |a| a.entries().len());
        let count = police
            .checked_add(player)
            .context("shared aircraft draw count")?;
        if !gpu.renderer.police_air_ready(source, count.max(1)) {
            return Ok(());
        }
        anyhow::ensure!(
            count <= self.police.air_capacity,
            "charged shared aircraft picture capacity"
        );
        self.police.air_inputs.clear();
        if let Some(air) = self.police.owner.as_mut().and_then(|o| o.air_mut()) {
            for entry in air.entries_mut() {
                let state = entry.aircraft.snapshot();
                let distance = (near[0] - state.point[0]).powi(2)
                    + (near[1] - state.z).powi(2)
                    + (near[2] + state.point[1]).powi(2);
                entry.detailed = detail && quality.few_near(entry.detailed,distance,60.);
                self.police.air_inputs.push(
                    sop_render::police_air::Instance {
                        key: (u64::from(entry.key.epoch) << 32) | u64::from(entry.key.serial),
                        state,
                        street: entry.detailed,
                    }
                    .into(),
                );
            }
        }
        if let Some(owner) = &mut self.player_air.owner {
            for entry in owner.entries_mut() {
                let state = entry.aircraft.snapshot();
                let distance = (near[0] - state.point[0]).powi(2)
                    + (near[1] - state.z).powi(2)
                    + (near[2] + state.point[1]).powi(2);
                entry.detailed = detail && !state.wrecked && quality.few_near(entry.detailed,distance,60.);
                self.police
                    .air_inputs
                    .push(sop_render::police_air::AircraftInstance {
                        key: sop_render::police_air::Key::player(entry.key),
                        pose: sop_render::police_air::Pose::player(state),
                        street: entry.detailed,
                    });
            }
        }
        gpu.renderer
            .update_aircraft(source, &self.police.air_inputs)?;
        Ok(())
    }
    pub(super) fn prepare_player_air(&mut self) {
        if !self.options.player_helicopters {
            return;
        }
        let (Some(stream), Some(mvp)) = (&self.streaming, &self.mvp) else {
            return;
        };
        if self.player_air.memory.is_none() {
            let bytes = std::mem::size_of::<State>()
                + 4 * std::mem::size_of::<usize>()
                + 1025 * std::mem::size_of::<native_motion::Key>()
                + 4 * (128 + 2 * std::mem::size_of::<usize>());
            let Ok(memory) = stream.navigation.drive.budget().reserve_memory(bytes) else {
                self.player_air.wait = Some("aircraft coordinator credit");
                return;
            };
            let mut keys = Vec::new();
            if let Err(error) = keys.try_reserve_exact(1025) {
                self.player_air.error = Some(format!("aircraft Source key scratch: {error}"));
                return;
            }
            if keys.capacity() != 1025 {
                self.player_air.error = Some("actual aircraft Source key scratch capacity".into());
                return;
            }
            let mut rows = std::array::from_fn(|_| String::new());
            for row in &mut rows {
                if let Err(error) = row.try_reserve_exact(128) {
                    self.player_air.error = Some(format!("aircraft HUD credit: {error}"));
                    return;
                }
            }
            self.player_air.contact_keys = keys;
            self.player_air.rows = rows;
            self.player_air.memory = Some(memory);
            self.player_air.scope = Some(Arc::new(()));
        }
        if self
            .player_air
            .source
            .as_ref()
            .is_some_and(|s| !s.same_cache(&stream.cache))
        {
            self.player_air.source = None;
            self.player_air.hull_ready = false;
        }
        if self.player_air.source.is_none() {
            if self.options.police {
                let Some((assets, credit)) = self.police.shared_air_assets() else {
                    self.player_air.wait = Some("actual shared Police air assets");
                    return;
                };
                if !stream.cache.owns_temporary_cpu(&credit) {
                    return;
                }
                self.player_air.source = Some(Source::Police { assets, credit });
            } else if self.player_air.pending.is_none() && self.player_air.error.is_none() {
                let Some(permit) = stream
                    .cache
                    .reserve_temporary_cpu(air_assets::Assets::staging_bytes())
                else {
                    self.player_air.wait = Some("aircraft asset worker credit");
                    return;
                };
                let Some(serial) = self.player_air.serial.checked_add(1) else {
                    self.player_air.error = Some("aircraft asset sequence exhausted".into());
                    return;
                };
                self.player_air.serial = serial;
                self.player_air.pending = Some(serial);
                let scope = Arc::downgrade(self.player_air.scope.as_ref().unwrap());
                let source = self.options.assets.clone();
                let proxy = self.proxy.clone();
                let handle = self.runtime.handle().clone();
                self.runtime.spawn_blocking(move || {
                    let result = (|| -> Result<_> {
                        let mut permit = permit;
                        let assets = handle.block_on(async {
                            let source = crate::assets::Assets::new(&source)?;
                            air_assets::Assets::prepare(&source).await
                        })?;
                        permit.shrink_to(assets.retained_bytes())?;
                        Ok((assets, permit))
                    })()
                    .map_err(|e| format!("{e:#}"));
                    let _ = proxy.send_event(Event::PlayerAirAssetsReady(Completed {
                        scope,
                        serial,
                        result,
                    }));
                });
                return;
            } else {
                return;
            }
        }
        let source = self.player_air.source.as_ref().unwrap();
        match self
            .physics
            .prepare_player_air_body(&stream.cache, source.bank(), source.body())
        {
            Ok(true) => self.player_air.hull_ready = true,
            Ok(false) => {
                self.player_air.wait = Some("actual aircraft Scene/hull preparing");
                return;
            }
            Err(error) => {
                self.player_air.error = Some(format!("{error:#}"));
                return;
            }
        }
        if !self.options.fire_brigade {
            let Some(gpu) = &mut self.gpu else {
                return;
            };
            if self
                .player_air
                .fx_cpu
                .as_ref()
                .is_some_and(|p| !stream.cache.owns_temporary_cpu(p))
            {
                self.player_air.fx_cpu = None;
                self.player_air.fx_attempt = None;
            }
            if !gpu.renderer.source_particles_ready() {
                if self
                    .player_air
                    .fx_attempt
                    .as_ref()
                    .is_some_and(|o| o.current(&gpu.renderer))
                {
                    return;
                }
                // The old retained upload remains charged through recovery. A
                // fresh permit backs every allocation until synchronous install.
                let Some(mut credit) = stream.cache.reserve_temporary_cpu(2 * 1024 * 1024) else {
                    self.player_air.wait = Some("aircraft shared effect upload credit");
                    return;
                };
                self.player_air.fx_attempt = Some(gpu.renderer.owner_stamp());
                let result = self.runtime.block_on(async {
                    let _phase = crate::native_cpu_phase("prepare_player_air_gpu");
                    let ready = gpu.renderer.prepare_source_particles().await?;
                    gpu.renderer.install_source_particles(ready)
                });
                if let Err(error) = result {
                    self.player_air.error = Some(format!("aircraft shared effects: {error:#}"));
                    return;
                }
                let actual = gpu.renderer.fire_particle_status().map_or(0, |p| p.cpu);
                if let Err(error) = credit.shrink_to(actual + 4096) {
                    self.player_air.error =
                        Some(format!("aircraft retained effect credit: {error:#}"));
                    return;
                }
                self.player_air.fx_cpu = Some(credit);
            }
        }
        if self
            .player_air
            .owner
            .as_ref()
            .is_none_or(|o| !o.owns(self.scene_epoch, stream.index()))
        {
            if self.player_air.pending() {
                self.player_air.error =
                    Some("aircraft Source epoch changed during held credit".into());
                return;
            }
            match native_player_air::State::new(
                self.scene_epoch,
                stream.index(),
                stream.navigation.drive.budget(),
            ) {
                Ok(owner) => self.player_air.owner = Some(Box::new(owner)),
                Err(error) => {
                    self.player_air.wait = Some("aircraft logical owner credit");
                    if !error.chain().any(|e| {
                        matches!(
                            e.downcast_ref::<sop_core::network::NetworkError>(),
                            Some(sop_core::network::NetworkError::Limit(_))
                        )
                    }) {
                        self.player_air.error = Some(format!("{error:#}"));
                    }
                    return;
                }
            }
        }
        if self.player_air.pending() {
            return;
        }
        if !self.player_air.parking_due || self.game.paused
            || self.visibility.hidden() || self.menu_loading || self.startup_pending()
        {
            return;
        }
        let Some(camera) = self.camera else {
            return;
        };
        let Some(window) = &self.window else {
            return;
        };
        let size = window.inner_size();
        let radius = match self.overhead_zoom.offscreen_radius(
            camera.fov,
            f64::from(size.width.max(1)) / f64::from(size.height.max(1)),
        ) {
            Ok(r) => r,
            Err(e) => {
                self.player_air.error = Some(format!("{e:#}"));
                return;
            }
        };
        let world = GroundView::new(&mvp.world, Some(stream));
        let (centre,radius)=self.street_lamps.city_view(self.scene_epoch,camera,radius);
        let result = self.player_air.owner.as_mut().unwrap().park(
            &world,
            |p| {
                stream
                    .coverage
                    .at(p)
                    .and_then(|t| stream.cache.resident(t))
                    .is_some_and(|r| r.payload.is_some())
            },
            |p| (p[0] - centre[0]).hypot(p[1] - centre[1]) > radius,
            |key| self.physics.retire_player_air(key),
        );
        // A missing pad region or pending physical retirement retains this
        // request. Ordinary redraws never schedule another sweep.
        self.player_air.parking_due = matches!(result, Ok(false));
        match result {
            Ok(true) => self.player_air.wait = None,
            Ok(false) => self.player_air.wait = Some("actual aircraft pad support preparing"),
            Err(e) => self.player_air.error = Some(format!("{e:#}")),
        }
    }
    pub(super) fn player_air_status(&self) -> serde_json::Value {
        let q=self.graphics_settings.inputs().street;
        serde_json::json!({"source_detail_policy":{"few_reach":q.few_reach,"enter_m":60.*q.few_reach,"keep_m":60.*q.few_reach*1.15},"requested":self.options.player_helicopters,"initialized":self.player_air.owner.is_some(),"assets_ready":self.player_air.source.is_some(),"loading":self.player_air.pending.is_some(),"hull_ready":self.player_air.hull_ready,"error":self.player_air.error,"wait":self.player_air.wait,"seat_waiting":self.player_air.seat_action.is_some(),"active":self.player_air.current().map(|(key,state)|serde_json::json!({"key":key,"state":state})),"demand":self.player_air.demand(),"entries":self.player_air.owner.as_ref().map(|o|o.entries().iter().map(|e|serde_json::json!({"key":e.key,"state":e.aircraft.snapshot(),"detailed":e.detailed})).collect::<Vec<_>>())})
    }
}
