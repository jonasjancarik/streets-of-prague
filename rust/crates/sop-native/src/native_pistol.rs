//! Developer-only Source control. This query has no physical body or contact
//! authority. It reads actual owners and mutates only the selected vehicle.
use crate::{
    native_crowd::NativeCrowd,
    native_fire_sources, native_fires,
    native_motion::{HostBodies, Key, NativeMotion},
    native_parking_registry::Registry,
    native_player_air, native_police,
    native_police_main::Environment,
    native_traffic::NativeTraffic,
    native_tram_service,
};
use anyhow::{Context, Result};
use sop_core::{
    driving::Car,
    network::NetworkError,
    pistol::{self, Assist, Order, Target, Trace},
    play::Ground,
    police::{Crime, Shot},
};

#[derive(Default)]
pub(super) struct Trigger {
    pub armed: bool,
    cool: f64,
    pub pulled: bool,
    pub aim: Option<[f64; 2]>,
    pub last: Option<[f64; 2]>,
}
impl Trigger {
    pub fn new(armed: bool) -> Self {
        Self {
            armed,
            ..Self::default()
        }
    }
    pub fn clear(&mut self) {
        self.aim = None;
        self.pulled = false;
        self.last = None;
    }
    pub fn wants(&self, held: bool, driving: bool) -> bool {
        self.pulled || self.aim.is_some() || held && !driving
    }
    pub fn step(&mut self, dt: f64, held: bool, driving: bool, allowed: bool) -> bool {
        self.cool = (self.cool - dt).max(0.);
        if !self.wants(held, driving) || self.cool > 0. {
            return false;
        }
        self.pulled = false;
        if !allowed || !self.armed {
            return false;
        }
        self.cool = pistol::PACE;
        true
    }
}

// Physical promotion and return can split the loose array among several
// owners. Compare authenticated insertion positions without copying the city.
fn visit<H: HostBodies>(
    host: &native_police::Bodies<'_, H>,
    traffic: &NativeTraffic,
    motion: &NativeMotion,
    parked: Option<&Registry>,
    epoch: u32,
    mut offer: impl FnMut(Key, &Car, Order),
) -> Result<(), NetworkError> {
    let skip = host.game().driving.then(|| host.controlled_key());
    let scope = traffic.police_ids().source_loose_scope()?;
    let mut loose = |key, c: &Car| -> Result<(), NetworkError> {
        if Some(key) != skip {
            if let Some(i) = scope.position(c.source_loose())? {
                offer(key, c, Order::Loose(i))
            } else if key == Key::Foreground {
                offer(key, c, Order::Loose(0))
            }
        }
        Ok(())
    };
    for key in host.keys().into_iter().flatten() {
        if let Some(b) = host.body(key) {
            loose(key, b.car)?
        }
    }
    for l in motion.loose() {
        let v = l.vehicle();
        loose(Key::City(v.id()), &v.car)?;
    }
    if let Some(p) = parked {
        p.visit_source_members(traffic.police_ids(), u64::from(epoch), &mut |v, _| {
            loose(Key::City(v.id()), v.car())
        })?;
    }
    for (i, a) in traffic.agents().iter().enumerate() {
        let v = a.vehicle();
        offer(Key::City(v.id()), &v.car, Order::Traffic(i));
    }
    if let Some(p) = host.police.as_deref() {
        for (i, a) in p.cars().iter().enumerate() {
            offer(Key::City(a.vehicle.id()), &a.vehicle.car, Order::Police(i));
        }
    }
    if let Some(f) = host.fire.as_deref() {
        for (i, a) in f.rigs().iter().enumerate() {
            offer(Key::City(a.vehicle.id()), &a.vehicle.car, Order::Fire(i));
        }
    }
    if let Some(m) = host.medical.as_deref() {
        for (i, a) in m.rigs().iter().enumerate() {
            offer(Key::City(a.vehicle.id()), &a.vehicle.car, Order::Medical(i));
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn shoot<H: HostBodies>(
    trigger: &mut Trigger,
    host: &mut native_police::Bodies<'_, H>,
    traffic: &mut NativeTraffic,
    motion: &mut NativeMotion,
    mut parked: Option<&mut Registry>,
    epoch: u32,
    env: &Environment<'_, '_>,
    trams: Option<&native_tram_service::State>,
    air: Option<&mut native_player_air::State>,
    fires: &mut native_fires::State,
    crowd: &mut NativeCrowd,
    dim: f64,
    random: &mut impl FnMut() -> f64,
    sound: impl FnOnce(),
    statistics: &mut crate::native_statistics::Statistics,
) -> Result<()> {
    let game = host.game();
    let driving = game.driving;
    let roof = !driving && game.walker_support.level == Some(sop_core::support::ROOFTOP);
    let ([x, y], facing, off, height) = if driving {
        let c = &game.car;
        let size = c.dimensions();
        ([c.x, c.y], c.h, size.width / 2. + 0.2, size.height * 0.8)
    } else {
        let w = &game.walker;
        ([w.x, w.y], w.h, 0.5, 1.3)
    };
    let base = game.active_ground(env.world).height(x, y);
    let h = if let Some([a, b]) = trigger.aim.or(trigger.last) {
        (b - y).atan2(a - x)
    } else {
        let mut assist = Assist::new([x, y], facing);
        visit(
            host,
            traffic,
            motion,
            parked.as_deref(),
            epoch,
            |_, c, o| assist.offer(c, o),
        )?;
        assist.heading()
    };
    let (dy, dx) = h.sin_cos();
    let z = base + height;
    let from = [x + off * dx, y + off * dy, z];
    let mut ray = Trace::new(from, [dx, dy], |[a, b]| {
        env.world.outside_coverage(a, b)
            || if roof {
                env.world.rooftop_at(a, b) > z
            } else {
                env.world.grid_at(a, b) == 255
            }
    });
    visit(
        host,
        traffic,
        motion,
        parked.as_deref(),
        epoch,
        |key, c, o| ray.car(key, c, o),
    )?;
    if let Some(t) = trams {
        for v in t.service.actors() {
            let p = v.parts[1];
            if (p.x - x).hypot(p.y - y) > 80. {
                continue;
            }
            for p in &v.parts {
                for d in native_tram_service::ALONG {
                    ray.tram([p.x + p.angle.cos() * d, p.y + p.angle.sin() * d]);
                }
            }
        }
    }
    if let Some(a) = air.as_deref() {
        for e in a.entries() {
            let c = e.aircraft.snapshot();
            if !c.wrecked {
                ray.helicopter(e.key, c.point, c.z)
            }
        }
    }
    let end = ray.end();
    let to = [
        end[0],
        end[1],
        match ray.target() {
            Some(Target::Car(_, _, height)) => base + height * 0.6,
            _ => z - 0.2,
        },
    ];
    if !driving {
        host.game_mut().walker.h = h;
    }
    let police = host
        .police
        .as_deref_mut()
        .context("developer shot police owner")?;
    police.tracers.fire(Shot {
        from,
        to,
        hit: false,
    })?;
    sound();
    let origin = [from[0], from[1]];
    crowd.fire_scare(origin, 45., random)?;
    crowd.fire_scare(end, 12., random)?;
    police.crime(
        Crime::Gunfire,
        origin,
        None,
        env,
        traffic,
        motion,
        crowd,
        &env.stream.navigation,
        &env.stream.coverage,
        dim,
        random,
    )?;
    statistics.did(crate::native_statistics::Event::Fired);
    match ray.target() {
        Some(Target::Helicopter(key)) => air
            .context("developer shot aircraft owner")?
            .hit(key, pistol::DAMAGE)?,
        Some(Target::Car(key, order, _)) => {
            let city = match key {
                Key::City(id) => Some(id),
                _ => None,
            };
            let source = native_fire_sources::source_key(key);
            let mut body = if let Some(b) = host.body(key) {
                native_fire_sources::Sources::checked_body(source, b.car, b.support)?
            } else if let Some(v) =
                city.and_then(|id| motion.vehicle(id).or_else(|| traffic.vehicle(id)))
            {
                native_fire_sources::Sources::checked_body(source, &v.car, &v.support)?
            } else {
                let b = city
                    .and_then(|id| parked.as_deref()?.mission_body(id))
                    .context("developer shot parked lease")?;
                native_fire_sources::Sources::checked_body(source, b.car, b.support)?
            };
            let car = host
                .car_mut(key)
                .or_else(|| motion.vehicle_mut(city?).map(|v| &mut v.car))
                .or_else(|| traffic.vehicle_mut(city?).map(|v| &mut v.car))
                .or_else(|| parked.as_mut()?.mission_car_mut(city?))
                .context("developer shot live target")?;
            car.shot_at(end);
            let cop = car.logical_key() == "police" || matches!(order, Order::Police(_));
            body.state.damage = car.damage;
            fires.blame(source)?;
            fires.check(body)?;
            if cop {
                host.police
                    .as_deref_mut()
                    .context("developer shot patrol owner")?
                    .crime(
                        Crime::HitCop,
                        body.point,
                        city,
                        env,
                        traffic,
                        motion,
                        crowd,
                        &env.stream.navigation,
                        &env.stream.coverage,
                        dim,
                        random,
                    )?;
            }
        }
        _ => {}
    }
    trigger.last = None;
    Ok(())
}

fn plane(
    camera: sop_core::Camera,
    [w, h]: [u32; 2],
    [x, y]: [f64; 2],
    floor: f64,
) -> Option<[f64; 2]> {
    if w == 0 || h == 0 {
        return None;
    }
    let (projection, view) = camera.matrices(w as f32 / h as f32);
    let at = (projection * view)
        .inverse()
        .project_point3(glam::DVec3::new(
            2. * x / f64::from(w) - 1.,
            1. - 2. * y / f64::from(h),
            0.5,
        ));
    let eye = glam::DVec3::from(camera.eye);
    let d = at - eye;
    let t = (floor - eye.y) / d.y;
    let p = eye + t * d;
    (t >= 0. && p.is_finite()).then_some([p.x, -p.z])
}

impl crate::App {
    pub(super) fn toggle_developer_pistol(&mut self) {
        let on = !self.pistol.armed;
        self.pistol.clear();
        self.pistol.armed = on;
        let stored = self.audio_preferences.set_developer_pistol(on)
            == crate::native_audio_preferences::Persistence::Stored;
        self.statistics
            .did(crate::native_statistics::Event::DeveloperPistol);
        let cs = self.pause_menu.status().language == sop_app::persistence::preferences::Lang::Cs;
        self.ticket_notice.show(match (cs, on, stored) {
            (true, true, true) => "Pistole zapnuta (F)",
            (true, false, true) => "Pistole vypnuta",
            (true, true, false) => "Pistole zapnuta (F, jen nyn\u{ed})",
            (true, false, false) => "Pistole vypnuta (jen nyn\u{ed})",
            (false, true, true) => "Pistol on (F)",
            (false, false, true) => "Pistol off",
            (false, true, false) => "Pistol on (F, this session only)",
            (false, false, false) => "Pistol off (this session only)",
        });
    }
    pub(super) fn pistol_pointer(&mut self, event: &winit::event::WindowEvent) {
        use winit::event::{ElementState, MouseButton, WindowEvent as W};
        let press = match event {
            W::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Released,
                ..
            } => {
                self.pistol.aim = None;
                return;
            }
            W::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Pressed,
                ..
            } => true,
            W::CursorMoved { .. } if self.pistol.aim.is_some() && !self.desktop.grabbed => false,
            _ => return,
        };
        if self.game.paused
            || self.pointer_panel() != crate::native_pointer::Panel::None
            || self.navigation_map.active()
            || self.controls_help.is_open()
            || self.suspended
            || self.occluded
        {
            return;
        }
        let (Some(w), Some(camera), Some(mvp)) = (&self.window, self.camera, &self.mvp) else {
            return;
        };
        let size = w.inner_size();
        let cursor = if self.desktop.grabbed {
            [f64::from(size.width) * 0.5, f64::from(size.height) * 0.5]
        } else if let W::CursorMoved { position, .. } = event {
            [position.x, position.y]
        } else if self.cursor_over_game() {
            let Some(pos) = self.pointer.map_position() else {
                return;
            };
            pos
        } else {
            return;
        };
        let world = crate::GroundView::new(&mvp.world, self.streaming.as_ref());
        let (x, y) = if self.game.driving {
            (self.game.car.x, self.game.car.y)
        } else {
            (self.game.walker.x, self.game.walker.y)
        };
        let target = plane(
            camera,
            [size.width, size.height],
            cursor,
            self.game.active_ground(&world).height(x, y) + 1.,
        );
        if press {
            self.pistol.last = target;
            self.pistol.pulled = target.is_some();
            self.pistol.aim = target;
        } else if target.is_some() {
            self.pistol.aim = target;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_click_survives_cooldown_without_repeating() {
        let mut input = Trigger::new(true);
        assert!(input.step(0.01, true, false, true));
        input.pulled = true;
        assert!(!input.step(0.1, false, false, true));
        assert!(input.step(0.17, false, false, true));
        assert!(!input.step(0.3, true, true, true));
        input.pulled = true;
        assert!(!input.step(0.1, false, false, false));
        assert!(!input.step(0.1, false, false, true));
    }
    #[test]
    fn camera_plane_uses_north_positive_and_rejects_behind() {
        let c = sop_core::Camera {
            eye: [0., 8., 0.],
            target: [0., 0., -8.],
            up: [0., 1., 0.],
            fov: 60.,
            near: 0.1,
        };
        let p = plane(c, [800, 600], [400., 300.], 1.).unwrap();
        assert!(p[0].abs() < 1e-10 && (p[1] - 7.).abs() < 1e-10);
        assert!(plane(c, [800, 600], [400., 300.], 10.).is_none());
    }
}
