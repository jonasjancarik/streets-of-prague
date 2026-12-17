//! Session-only equivalents of the Source dev.ts controls. Nothing here
//! changes pose, physical ownership, collision damage, or simulation time.
use crate::{App, native_statistics::Event};
use sop_app::persistence::preferences::Lang;
use winit::keyboard::KeyCode;

impl App {
    pub(super) fn developer_key(&mut self, key: KeyCode) -> bool {
        if self.mist_key(key) || self.driving_key(key) || self.picture_key(key) { return true; }
        let vehicle = cfg!(feature = "rapier-physics") && matches!(key, KeyCode::F2 | KeyCode::F3);
        if !vehicle && !matches!(key, KeyCode::F6 | KeyCode::F7 | KeyCode::F8) {
            return false;
        }
        // Never change a damage decision between admission and publication.
        if self.game.paused
            || self.city_continuation.is_some()
            || self.recovery.pending.is_some()
            || self.recovery.state.wasted_t > 0.
            || self.progress.health.dead()
        {
            return true;
        }
        #[cfg(feature = "rapier-physics")]
        if vehicle {
            self.vehicle_key(key);
            return true;
        }
        let (event, en, cs) = match key {
            KeyCode::F6 => {
                // testkit.set({health:100}) leaves the flash and quiet timers alone.
                self.progress.health.resume_value(100.);
                (
                    Event::DeveloperHeal,
                    "Health restored",
                    "Zdrav\u{ed} obnoveno",
                )
            }
            KeyCode::F7 => {
                self.recovery.unhurt = !self.recovery.unhurt;
                if self.recovery.unhurt {
                    (
                        Event::DeveloperUnhurt,
                        "Invincibility on",
                        "Nesmrtelnost zapnuta",
                    )
                } else {
                    (
                        Event::DeveloperUnhurt,
                        "Invincibility off",
                        "Nesmrtelnost vypnuta",
                    )
                }
            }
            KeyCode::F8 if self.keyboard_keys.contains(&KeyCode::ShiftLeft)
                || self.keyboard_keys.contains(&KeyCode::ShiftRight) => {
                self.indicator_glows = !self.indicator_glows;
                let cs = self.pause_menu.status().language == Lang::Cs;
                self.ticket_notice.show(match (cs, self.indicator_glows) {
                    (false, true) => "Indicator glows on",
                    (false, false) => "Indicator glows off",
                    (true, true) => "Z\u{e1}\u{159}e blinkr\u{16f} zapnuta",
                    (true, false) => "Z\u{e1}\u{159}e blinkr\u{16f} vypnuta",
                });
                return true;
            }
            KeyCode::F8 => {
                self.options.heading_up = !self.options.heading_up;
                if self.options.heading_up {
                    (
                        Event::DeveloperHeading,
                        "Heading up",
                        "Sm\u{11b}r j\u{ed}zdy nahoru",
                    )
                } else {
                    (Event::DeveloperHeading, "North up", "Sever nahoru")
                }
            }
            _ => return false,
        };
        self.statistics.did(event);
        self.ticket_notice
            .show(if self.pause_menu.status().language == Lang::Cs {
                cs
            } else {
                en
            });
        true
    }
}

#[cfg(feature = "rapier-physics")]
impl App {
    fn vehicle_key(&mut self, key: KeyCode) {
        use sop_core::traffic::developer::MENU;
        let cs = self.pause_menu.status().language == Lang::Cs;
        if key == KeyCode::F2 {
            self.developer_vehicle = (self.developer_vehicle + 1) % MENU.len();
            let name = MENU[self.developer_vehicle];
            self.ticket_notice.show(&format!("F3  {name}"));
            return;
        }
        self.statistics.did(Event::DeveloperVehicle);
        let text = match self.place_vehicle(MENU[self.developer_vehicle]) {
            Ok(Some(_)) if cs => "Vozidlo je na ulici. Nastupte u dve\u{159}\u{ed}.",
            Ok(Some(_)) => "Vehicle placed. Approach the door to enter.",
            Ok(None) if cs => "Nen\u{ed} tu voln\u{e9} m\u{ed}sto.",
            Ok(None) => "No clear ground for a vehicle here.",
            Err(error) => {
                tracing::warn!(%error,"developer vehicle placement refused");
                if cs {
                    "Zkuste to znovu p\u{11b}\u{161}ky na ulici."
                } else {
                    "Try again on foot in a ready street."
                }
            }
        };
        self.ticket_notice.show(text);
    }

    pub(super) fn place_vehicle(
        &mut self,
        name: &str,
    ) -> anyhow::Result<Option<sop_core::city_identity::CityActorId>> {
        use crate::{
            GroundView,
            native_mission_fetch::PlacementQueries,
            native_mission_posts::{Placement, Street},
        };
        use anyhow::{Context, anyhow, ensure};
        use sop_core::{
            play::{Ground, native_car},
            support::Support,
            traffic::{CityVehicle, developer},
        };
        ensure!(
            self.ordinary_vehicles()
                && !self.startup_pending()
                && !self.menu_loading
                && !self.retained_r2_frame()
                && self.r2_prefix.is_none()
                && !self.game.driving
                && !self.game.boarding.active()
                && self.game.walker.flight.is_none()
                && self.game.walker_support.level != Some(sop_core::support::ROOFTOP)
                && !self.taxi.busy()
                && !self.tram_service.active()
                && !self.funicular.active()
                && !self.metro_trip.active()
                && !self.boats.active(),
            "requires an idle physical foot frame"
        );
        let renderer = &self.gpu.as_ref().context("vehicle renderer")?.renderer;
        let ready = match name {
            "truck" => self.heavy_roads_ready(),
            "bike" | "moto" => self.cycle_resources_ready() && self.cycle_contacts.is_some(),
            "police" => {
                self.options.police
                    && self.police.owner.is_some()
                    && self
                        .police
                        .assets
                        .as_ref()
                        .is_some_and(|a| renderer.police_cars_ready(&a.bodies))
            }
            "bus" | "minibus" => self
                .bus_service
                .owner
                .as_ref()
                .is_some_and(|b| renderer.buses_ready(&b.assets.models)),
            _ => self.near_traffic_source.is_some(),
        };
        ensure!(
            self.options.rapier_r2 && ready,
            "vehicle body or physical owner unavailable"
        );
        let stream = self.streaming.as_ref().context("vehicle stream")?;
        let world = GroundView::new(
            &self.mvp.as_ref().context("vehicle world")?.world,
            Some(stream),
        );
        let ids = self.city_ids.as_ref().context("vehicle identity owner")?;
        let (motion, _) = self.city_motion.as_mut().context("vehicle motion")?;
        motion
            .source_loose_room()
            .map_err(|e| anyhow!("vehicle capacity {e:?}"))?;
        let permit = CityVehicle::reserve_source_loose(stream.navigation.drive.budget(), ids)?;
        let epoch = u64::from(self.scene_epoch);
        let placement = Placement::new(
            &self.physics,
            &stream.cache,
            self.scene_epoch,
            |bounds, visit| {
                Street {
                    epoch: self.scene_epoch,
                    stream,
                    physics: &self.physics,
                    lamps: &self.street_lamps,
                    source: self
                        .parking
                        .placement
                        .as_ref()
                        .map(|p| p.source.as_ref())
                        .or_else(|| {
                            self.street_lamp_source
                                .as_ref()
                                .map(|s| s.placement.as_ref())
                        }),
                    signals: self.signal_head_placement.as_ref(),
                    stops: self.stop_placement.platforms(
                        self.departures.prepared.as_ref(),
                        &self.stop_waiting,
                        self.tram_service.owner.as_ref(),
                    )?,
                }
                .visit(bounds, visit)
            },
        );
        let mut random = self.random;
        let walker = &self.game.walker;
        let candidate = developer::search::<anyhow::Error>(
            name,
            [walker.x, walker.y],
            walker.h,
            &mut || random.draw(),
            |car| {
                for [x, y] in car.world_samples() {
                    if world
                        .placement_cell(x, y)
                        .context("vehicle grid preparing")?
                        != 0
                    {
                        return Ok(false);
                    }
                }
                if crate::native_traffic::birth_outside_map(&world, car)? {
                    return Ok(false);
                }
                let region = native_car::readiness_region(car, 0.)
                    .map_err(|e| anyhow!("vehicle footprint {e:?}"))?;
                ensure!(
                    world.ready_region(region)
                        && native_car::ready(car, &world, 0.05)
                        && placement
                            .region(epoch, region)
                            .map_err(|e| anyhow!("vehicle street {e:?}"))?,
                    "vehicle street preparing"
                );
                let mut support = Support::default();
                support.track(&world, car.x, car.y);
                let transform = sop_core::presentation::car_transform(car, &support, &world)
                    .map_err(|e| anyhow!("vehicle support {e:?}"))?;
                placement
                    .clear(epoch, car, transform.render_matrix_f64().to_cols_array_2d())
                    .map_err(|e| anyhow!("vehicle posts {e:?}"))
            },
        )?;
        let Some(candidate) = candidate else {
            self.random = random;
            return Ok(None);
        };
        let mut support = Support::default();
        support.track(&world, candidate.car().x, candidate.car().y);
        let vehicle = candidate.publish(permit, support)?;
        let id = vehicle.id();
        motion
            .insert_source_loose(vehicle, ids, &world)
            .map_err(|e| anyhow!("vehicle publication {:?}", e.error))?;
        self.random = random;
        Ok(Some(id))
    }
}

#[cfg(feature = "rapier-physics")]
use crate::native_player_vehicle::ControlPhase;
#[cfg(feature = "rapier-physics")]
use sop_core::{city_identity::CityActorId, driving::Controls, play::Game};

/// Physical equivalent of the optional testkit.push request. Never set
/// velocity. Only the exact new lease can consume it, once, on first entry.
#[cfg(feature = "rapier-physics")]
pub(super) struct LaunchDrive {
    epoch: u32,
    id: CityActorId,
    target: f64,
    entered: bool,
    elapsed: f64,
    best: f64,
    stalled: f64,
}

#[cfg(feature = "rapier-physics")]
impl LaunchDrive {
    pub(super) fn new(epoch: u32, id: CityActorId, kmh: f64) -> Self {
        Self {
            epoch,
            id,
            target: kmh / 3.6,
            entered: false,
            elapsed: 0.,
            best: 0.,
            stalled: 0.,
        }
    }
}

#[cfg(feature = "rapier-physics")]
pub(super) fn launch_input(
    slot: &mut Option<LaunchDrive>,
    epoch: u32,
    id: Option<CityActorId>,
    phase: Option<ControlPhase>,
    game: &Game,
    input: Controls,
    dt: f64,
) -> Controls {
    let Some(request) = slot.as_mut() else {
        return input;
    };
    request.elapsed += dt;
    if request.epoch != epoch
        || request.elapsed > 30.
        || id.is_some_and(|id| id != request.id)
        || (id.is_none() && (request.entered || game.driving))
        || phase == Some(ControlPhase::Exiting)
    {
        *slot = None;
        return input;
    }
    if id.is_none() {
        return input;
    }
    request.entered = true;
    if input.throttle != 0.
        || input.steer != 0.
        || input.handbrake
        || input.aim.is_some()
        || input.run
        || input.jump
        || input.cap.is_some()
        || game.car.burnt == Some(true)
        || game.car.overturned()
    {
        *slot = None;
        return input;
    }
    if phase != Some(ControlPhase::Seated) || !game.driving || game.boarding.active() {
        return input;
    }
    let c = &game.car;
    let sign = request.target.signum();
    let speed = sign * (c.vx * c.h.cos() + c.vy * c.h.sin());
    if speed > request.best + 0.1 {
        request.stalled = 0.;
        request.best = speed;
    } else {
        request.stalled += dt;
    }
    let left = request.target.abs() - speed;
    if left <= 0.05 || request.stalled > 1.5 {
        *slot = None;
        return input;
    }
    Controls {
        throttle: sign * (left * 0.65).clamp(0.1, 1.),
        ..input
    }
}
