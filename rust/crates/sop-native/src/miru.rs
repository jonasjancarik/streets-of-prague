//! Modal native station. The surface walker stays at the entrance while
//! underground, so the existing trip, fare and return logic retain ownership.
mod draw;
mod layout;
mod mesh;
use crate::App;
use anyhow::Result;
use glam::Vec2;
use layout::{BOTTOM, EXITS, Layout};
use sop_core::play::Ground;
use std::{collections::HashSet, time::Instant};
use winit::{
    event::{ElementState, WindowEvent},
    keyboard::{KeyCode as K, PhysicalKey},
};

pub struct Station {
    layout: Layout,
    draw: draw::Draw,
    view: draw::View,
    keys: HashSet<K>,
    exits: [[f64; 2]; 4],
    station: usize,
}
impl Station {
    pub(super) fn status(&self) -> serde_json::Value {
        serde_json::json!({"position":self.view.p.to_array(),"exit":self.exit().map(|i|i+1),"platform":self.platform(),"overhead":self.view.top})
    }
    pub(super) fn scripted(&mut self, dt: f32, input: &crate::Controls) {
        let motion = if let Some(a) = input.aim {
            Vec2::from_angle(a.h as f32) * a.mag as f32
        } else {
            Vec2::new(-input.steer as f32, input.throttle as f32).clamp_length_max(1.)
        };
        self.advance(dt, motion, input.run);
    }
    fn tick(&mut self, dt: f32) {
        let v = &mut self.view;
        let key = |k| self.keys.contains(&k) as u8 as f32;
        v.yaw += (key(K::ArrowLeft) - key(K::ArrowRight)) * dt * 2.;
        v.pitch = (v.pitch + (key(K::ArrowUp) - key(K::ArrowDown)) * dt * 1.5).clamp(-1.35, 1.35);
        let forward = Vec2::from_angle(v.yaw);
        let motion = forward * (key(K::KeyW) - key(K::KeyS))
            + forward.perp() * (key(K::KeyA) - key(K::KeyD));
        let run = self.keys.contains(&K::ShiftLeft);
        self.advance(dt, motion.normalize_or_zero(), run);
    }
    fn advance(&mut self, dt: f32, motion: Vec2, run: bool) {
        let v = &mut self.view;
        let mut d = motion * if run { 5.9 } else { 2.9 };
        if v.p.x > 186. && v.p.x < 261. && v.p.y.abs() < 4.5 && v.p.z > BOTTOM {
            d.x += if v.p.y > 1.5 { -0.65 } else { 0.65 };
        }
        self.layout.walk(&mut v.p, d * dt);
        v.time += dt;
    }
    fn exit(&self) -> Option<usize> {
        EXITS
            .iter()
            .position(|(a, _, _)| a.distance(self.view.p.truncate()) < 1.6)
    }
    fn platform(&self) -> bool {
        self.view.p.z <= BOTTOM + 0.01 && self.view.p.y.abs() > 4.5
    }
}
impl App {
    pub(super) fn enter_miru(&mut self, station: usize) -> bool {
        let (Some(metro), Some(gpu)) = (&self.metro, &self.gpu) else {
            return false;
        };
        let cat = &metro.prepared().catalogue;
        let s = &cat.stations()[station];
        if s.name != "Náměstí Míru" || s.entrances.len() != 4 {
            return false;
        }
        // PID identifiers are stripped from metro.json. West to east: E2,E3,E1,E4.
        let mut pts: Vec<_> = s
            .entrances
            .clone()
            .map(|i| cat.entrances()[i].point)
            .collect();
        pts.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let exits = [pts[2], pts[0], pts[1], pts[3]];
        let w = &self.game.walker;
        let i = exits
            .iter()
            .enumerate()
            .min_by_key(|(_, p)| ((p[0] - w.x).hypot(p[1] - w.y) * 100.) as u32)
            .unwrap()
            .0;
        let layout = Layout::new();
        let r = layout.0[i];
        let view = draw::View {
            p: r.at(r.len - 0.8, 0.),
            yaw: (-r.dir).to_angle(),
            pitch: -0.42,
            top: matches!(self.game.view, sop_core::play::View::Overhead),
            time: 0.,
        };
        let draw = draw::Draw::new(
            &gpu.renderer.device,
            gpu.config.format,
            mesh::Mesh::station(&layout),
        );
        self.miru = Some(Station {
            layout,
            draw,
            view,
            keys: Default::default(),
            exits,
            station,
        });
        self.pistol.clear();
        self.keys.clear();
        self.keyboard_keys.clear();
        self.pad.suspend();
        self.street_touch.cancel();
        self.input = Default::default();
        true
    }
    pub(super) fn miru_action(&mut self) -> Result<bool> {
        let Some(s) = self.miru.as_ref() else {
            return Ok(false);
        };
        if s.platform() {
            let station = s.station;
            if !self.metro_trip_ready() {
                return Ok(false);
            }
            self.open_metro_trip(station)?;
            self.miru = None;
            return Ok(true);
        }
        let Some(i) = s.exit() else { return Ok(false) };
        let [x, y] = s.exits[i];
        let Some(mvp) = &self.mvp else {
            return Ok(false);
        };
        let world = crate::GroundView::new(&mvp.world, self.streaming.as_ref());
        // A marker can sit right against a wall. Stay on the same street level.
        for r in [0., 0.6, 1.2, 1.8] {
            for j in 0..8 {
                let (dy, dx) = (j as f64 * std::f64::consts::FRAC_PI_4).sin_cos();
                let (x, y) = (x + dx * r, y + dy * r);
                if !world.ready(x, y) {
                    continue;
                }
                let mut support = sop_core::support::Support::default();
                support.track(&world, x, y);
                if support.level.unwrap_or(0) != 0 || support.view(&world).solid(x, y) {
                    continue;
                }
                self.game.walker.x = x;
                self.game.walker.y = y;
                self.game.walker_support = support;
                self.game.camera.fresh = true;
                self.miru = None;
                return Ok(true);
            }
        }
        Ok(false)
    }
    pub(super) fn miru_event(&mut self, event: &WindowEvent) -> Result<bool> {
        let Some(s) = self.miru.as_mut() else {
            return Ok(false);
        };
        match event {
            WindowEvent::Focused(false) => {
                s.keys.clear();
                return Ok(false);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(k) = event.physical_key {
                    if event.state == ElementState::Released {
                        s.keys.remove(&k);
                    } else if !event.repeat {
                        match k {
                            K::Escape => self.miru = None,
                            K::KeyV => s.view.top = !s.view.top,
                            K::KeyE => {
                                self.miru_action()?;
                            }
                            _ => {
                                s.keys.insert(k);
                            }
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = now.duration_since(self.last_frame).as_secs_f32().min(0.08);
                self.last_frame = now;
                if self.input_focused && !self.options.scripted {
                    s.tick(dt);
                }
                if let Some(w) = &self.window {
                    let action = if s.platform() {
                        "E  Vybrat spoj"
                    } else if s.exit().is_some() {
                        "E  Na ulici"
                    } else {
                        "WASD  Chůze"
                    };
                    w.set_title(&format!(
                        "Náměstí Míru   |   {action}   |   V  Pohled   |   Esc  Zpět"
                    ));
                }
                if let Some(g) = &mut self.gpu {
                    let _ = g.renderer.device.poll(wgpu::PollType::Poll);
                    if let Some(frame) = g.surface.acquire_loading()? {
                        s.draw.render(
                            &g.renderer.device,
                            &g.renderer.queue,
                            &frame.texture.create_view(&Default::default()),
                            [g.config.width, g.config.height],
                            &s.view,
                        );
                        g.renderer.queue.present(frame);
                        g.surface.presented()?;
                    }
                }
            }
            WindowEvent::MouseInput { .. }
            | WindowEvent::MouseWheel { .. }
            | WindowEvent::CursorMoved { .. } => {}
            _ => return Ok(false),
        }
        Ok(true)
    }
    pub(super) fn miru_look(&mut self, (x, y): (f64, f64)) -> bool {
        let Some(s) = self.miru.as_mut() else {
            return false;
        };
        if self.input_focused && !s.view.top {
            s.view.yaw -= x as f32 * 0.0025;
            s.view.pitch = (s.view.pitch - y as f32 * 0.0025).clamp(-1.35, 1.35);
        }
        true
    }
}
#[cfg(test)]
mod tests;
