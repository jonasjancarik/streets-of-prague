//! Source LightFx consumes only the same accepted lamp/car/tram/spot picture.
//! Retained packets are visual inputs, not actor leases or a blocker registry.
use crate::{App, native_lamp_shadows, native_vehicle_lights::Key};
use anyhow::{Context, Result, ensure};
use sop_render::light_fx::{self, Emitter, Packet};
use sop_world::{
    MapIndex,
    streaming::{Cache, TemporaryCpu},
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
pub struct State {
    memory: TemporaryCpu,
    current: Packet,
    next: Packet,
    trams: Vec<Emitter>,
    map: Weak<MapIndex>,
    epoch: u32,
    accepted: bool,
    pub pending: bool,
    pub error: Option<String>,
    sequence: u64,
}
pub const CPU_BYTES: usize = size_of::<State>()
    + 2 * light_fx::PACKET_HEAP_BYTES
    + light_fx::BEAMS * size_of::<Emitter>()
    + size_of::<MapIndex>()
    + 16;
impl State {
    fn new<T>(cache: &Cache<T>) -> Result<Self> {
        let memory = cache
            .reserve_temporary_cpu(CPU_BYTES)
            .context("Source LightFx accepted packet CPU credit")?;
        let current = Packet::new()?;
        let next = Packet::new()?;
        let mut trams = Vec::new();
        trams.try_reserve_exact(light_fx::BEAMS)?;
        ensure!(
            trams.capacity() == light_fx::BEAMS,
            "Source LightFx exact tram callback capacity"
        );
        Ok(Self {
            memory,
            current,
            next,
            trams,
            map: Weak::new(),
            epoch: 0,
            accepted: false,
            pending: true,
            error: None,
            sequence: 0,
        })
    }
    #[cfg(feature = "rapier-physics")]
    pub(super) fn paid_by<T>(&self,cache:&Cache<T>)->bool {cache.owns_temporary_cpu(&self.memory)}
    pub(super) fn can_rebind(&self,map:&Arc<MapIndex>,old:u32,next:u32)->bool {
        old.checked_add(1)==Some(next)&&(!self.accepted
            ||self.epoch==old&&self.map.ptr_eq(&Arc::downgrade(map)))
    }
    pub(super) fn rebind(&mut self,map:&Arc<MapIndex>,old:u32,next:u32)->Result<()> {
        ensure!(self.can_rebind(map,old,next),"actual retained LightFx stopped namespace");
        if self.accepted { self.epoch=next; }
        Ok(())
    }
    pub(crate) fn tram(&mut self, e: Emitter) -> Result<()> {
        if self.trams.len() < light_fx::BEAMS {
            self.trams.push(e);
        } else {
            self.next.source_truncated += 1;
        }
        Ok(())
    }
    fn begin(&mut self, map: &Arc<MapIndex>, epoch: u32) {
        let weak = Arc::downgrade(map);
        if self.epoch != epoch || !self.map.ptr_eq(&weak) {
            self.current.clear();
            self.accepted = false;
            self.map = weak;
            self.epoch = epoch;
        }
        self.next.clear();
        self.trams.clear();
        self.pending = true;
        self.error = None;
    }
}
fn encoded(key: Key) -> u64 {
    match key {
        Key::Original => 2,
        Key::City(id) => id.encoded(),
    }
}
impl App {
    pub(super) fn begin_light_fx_picture(&mut self) -> Result<()> {
        if !self.options.stream || !self.options.source_atmosphere {
            return Ok(());
        }
        let stream = self
            .streaming
            .as_mut()
            .context("Source LightFx actual Cache absent")?;
        if stream
            .light_fx
            .as_ref()
            .is_some_and(|s| !stream.cache.owns_temporary_cpu(&s.memory))
        {
            stream.light_fx = None;
        }
        if stream.light_fx.is_none() {
            stream.light_fx = Some(Box::new(State::new(&stream.cache)?));
        }
        let map = Arc::clone(stream.index());
        stream
            .light_fx
            .as_mut()
            .unwrap()
            .begin(&map, self.scene_epoch);
        Ok(())
    }
    pub(super) fn accept_light_fx_picture(&mut self) -> Result<()> {
        let enabled = self.graphics_settings.inputs().lights;
        let Some(stream) = self.streaming.as_mut() else {
            return Ok(());
        };
        let map = Arc::clone(stream.index());
        let (Some(state), Some(source), Some(shadows)) = (
            stream.light_fx.as_mut(),
            self.street_lamp_source.as_ref(),
            self.lamp_shadows.as_ref(),
        ) else {
            return Ok(());
        };
        ensure!(
            stream.cache.owns_temporary_cpu(&state.memory)
                && state.epoch == self.scene_epoch
                && state.map.ptr_eq(&Arc::downgrade(&map)),
            "Source LightFx current paid map"
        );
        if !shadows.prepared
            || !shadows.current(self.scene_epoch, &map)
            || self.street_lamps.vehicles.status.pending > 0
            || self.street_lamps.trams.status.pending > 0
        {
            state.pending = true;
            return self.refresh_light_fx_picture();
        }
        let head = sop_world::models::headlights::colours()[0];
        self.street_lamps
            .vehicles
            .visit_light_fx(|key, roof, mount, two, broken, active| {
                if let Some(ordinal) = shadows.owner(native_lamp_shadows::Key::Vehicle(key)) {
                    ensure!(
                        shadows.vehicle_at(ordinal as usize) == Some(key),
                        "Source LightFx same-grid car identity"
                    );
                    state.next.roof(roof)?;
                }
                if !active {
                    return Ok(());
                }
                let broken = if two { 0 } else { broken };
                let a = roof.heading;
                let (fx, fy) = (a.cos(), a.sin());
                let along = mount.map_or(roof.size[0] / 2. - 0.05, |m| m.forward);
                let across = mount.map_or(roof.size[1] / 2. - 0.3, |m| m.across);
                let height = mount.map_or(0.75, |m| m.height);
                for side in if two { &[0.][..] } else { &[-1., 1.][..] } {
                    if broken & if *side > 0. { 1 } else { 2 } != 0 {
                        continue;
                    }
                    let at = [
                        roof.point[0] + fx * along - fy * side * across,
                        roof.point[1] + fy * along + fx * side * across,
                        roof.ground + height,
                    ];
                    let length = if two { 11. } else { 16. };
                    let reach = shadows.bank.beam_reach(
                        at,
                        [fx, fy],
                        length,
                        shadows.owner(native_lamp_shadows::Key::Vehicle(key)),
                    )?;
                    state.next.emitter(
                        Emitter {
                            at,
                            direction: [fx, fy],
                            length,
                            width: if two { 1.3 } else { 1.9 },
                            colour: [head[0], head[1], head[2], 1.],
                            dip: 0.04,
                            reach,
                            owner: encoded(key),
                        },
                        false,
                    )?;
                }
                Ok(())
            })?;
        for emitter in &state.trams {
            let mut e = *emitter;
            e.reach = shadows.bank.beam_reach(e.at, e.direction, e.length, None)?;
            state.next.emitter(e, false)?;
        }
        for lamp in self.street_lamps.light_fx_lamps(&source.models)? {
            state.next.lamp(lamp)?;
        }
        if let (Some(spot), Some(view)) = (self.police.air_spot, self.street_lamps.view)
            && (spot.target[0] - view.point[0]).abs() <= view.radius + 9.
            && (spot.target[1] - view.point[1]).abs() <= view.radius + 9.
        {
                let dx = spot.target[0] - spot.origin[0];
                let dy = spot.target[1] - spot.origin[1];
                let run = dx.hypot(dy);
                let run = if run == 0. { 1. } else { run };
                let up = (spot.origin[2] - spot.target[2]).max(1.);
                let length = run.hypot(up);
                let linear = |x: f64| {
                    if x <= 0.04045 {
                        (x / 12.92) as f32
                    } else {
                        ((x + 0.055) / 1.055).powf(2.4) as f32
                    }
                };
                state.next.emitter(
                    Emitter {
                        at: spot.origin,
                        direction: [dx / run, dy / run],
                        length,
                        width: 9.,
                        colour: [1., linear(243. / 255.), linear(214. / 255.), 1.2],
                        dip: up.atan2(run),
                        reach: length,
                        owner: 0,
                    },
                    true,
                )?;
        }
        let sequence = state
            .sequence
            .checked_add(1)
            .context("Source LightFx accepted sequence")?;
        state.next.finish();
        let camera = self.camera.context("Source LightFx actual camera")?;
        let gpu = self.gpu.as_ref().context("Source LightFx actual device")?;
        let sky = self
            .sky_state
            .as_ref()
            .context("Source LightFx actual sky")?;
        gpu.renderer.stage_light_fx(&map,self.scene_epoch,&state.next,light_fx::Input{camera,extent:[gpu.config.width,gpu.config.height],on:sky.lighting.dark,murk:sky.atmosphere.murk,enabled})?;
        std::mem::swap(&mut state.current, &mut state.next);
        state.accepted = true;
        state.pending = false;
        state.sequence = sequence;
        Ok(())
    }
    pub(super) fn refresh_light_fx_picture(&mut self) -> Result<()> {
        self.stage_light_fx_request(self.graphics_settings.inputs().lights)
    }
    pub(super) fn stage_light_fx_request(&self, lights: bool) -> Result<()> {
        let Some(stream) = self.streaming.as_ref() else {
            return Ok(());
        };
        let (Some(state), Some(gpu), Some(camera), Some(sky)) = (
            stream.light_fx.as_ref(),
            self.gpu.as_ref(),
            self.camera,
            self.sky_state.as_ref(),
        ) else {
            return Ok(());
        };
        // After a jump to another place the lights are still the old scene's for a frame.
        if state.epoch != self.scene_epoch {
            gpu.renderer.clear_light_fx_scene();
            return Ok(());
        }
        if !state.accepted {
            return Ok(());
        }
        ensure!(
            stream.cache.owns_temporary_cpu(&state.memory)
                && state.map.ptr_eq(&Arc::downgrade(stream.index())),
            "Source LightFx retained paid owner"
        );
        gpu.renderer.stage_light_fx(stream.index(),self.scene_epoch,&state.current,light_fx::Input{camera,extent:[gpu.config.width,gpu.config.height],on:sky.lighting.dark,murk:sky.atmosphere.murk,enabled:lights})
    }
    pub(super) fn light_fx_edit_available(&self) -> bool {
        self.shadow_edit_available()
            && self.streaming.as_ref().is_some_and(|stream| {
                stream.light_fx.as_ref().is_some_and(|s|s.accepted&&!s.pending&&s.error.is_none()
                    &&s.epoch==self.scene_epoch&&s.map.ptr_eq(&Arc::downgrade(stream.index()))
                    &&stream.cache.owns_temporary_cpu(&s.memory))
            })
            && self
                .gpu
                .as_ref()
                .is_some_and(|g| g.renderer.light_fx_ready())
    }
    pub(super) fn light_fx_status(&self) -> serde_json::Value {
        serde_json::json!({"requested":self.options.stream&&self.options.source_atmosphere,"ready":self.light_fx_edit_available(),"enabled":self.graphics_settings.inputs().lights,"cpu_allowance_bytes":CPU_BYTES,"renderer_cpu_allowance_bytes":light_fx::CPU_ALLOWANCE_BYTES,"state":self.streaming.as_ref().and_then(|stream|stream.light_fx.as_ref()).map(|s|serde_json::json!({"epoch":s.epoch,"accepted":s.accepted,"pending":s.pending,"sequence":s.sequence,"source_beam_truncated":s.current.source_truncated,"lamps":s.current.lamps.len(),"roofs":s.current.roofs.len(),"cpu_credit":s.memory.bytes(),"error":s.error})),"renderer":self.gpu.as_ref().and_then(|g|g.renderer.light_fx_status()),"audio":"Source LightFx has no audio event"})
    }
}
