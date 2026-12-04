//! Actual Source Crowd serials/current pictures; no new actor/mover/RNG.
use crate::{native_crowd::NativeCrowd, native_crowd_view::CivilianView, native_weather};
use anyhow::{Context, Result, ensure};
use sop_render::{
    Renderer,
    umbrellas::{Instance, Row},
};
use sop_world::{
    MapIndex,
    models::umbrellas as source,
    streaming::{Cache, TemporaryCpu},
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
pub struct State {
    _memory: TemporaryCpu,
    capacity: usize,
    current: Vec<Row>,
    candidate: Vec<Row>,
    ids: Vec<u64>,
    map: Weak<MapIndex>,
    epoch: u32,
    rig_start: u32,
    pub error: Option<String>,
}
impl State {
    pub fn new<T>(cache: &Cache<T>, capacity: usize) -> Result<Self> {
        ensure!(
            capacity > 0 && capacity <= sop_render::umbrellas::MAX_CAPACITY,
            "actual funded umbrella population"
        );
        let bytes = size_of::<Self>()
            + capacity * (2 * size_of::<Row>() + 8)
            + size_of::<MapIndex>()
            + 16
            + 1024;
        let memory = cache
            .reserve_temporary_cpu(bytes)
            .context("actual umbrella retained CPU credit")?;
        let mut current = Vec::new();
        current.try_reserve_exact(capacity)?;
        let mut candidate = Vec::new();
        candidate.try_reserve_exact(capacity)?;
        let mut ids = Vec::new();
        ids.try_reserve_exact(capacity)?;
        ensure!(
            current.capacity() == capacity
                && candidate.capacity() == capacity
                && ids.capacity() == capacity,
            "umbrella exact current/candidate capacities"
        );
        Ok(Self {
            _memory: memory,
            capacity,
            current,
            candidate,
            ids,
            map: Weak::new(),
            epoch: 0,
            rig_start: 0,
            error: None,
        })
    }
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        crowd: &NativeCrowd,
        rig: Option<&CivilianView>,
        weather: &native_weather::State,
        rain: f64,
        life_size: bool,
        epoch: u32,
        map: &Arc<MapIndex>,
        renderer: &Renderer,
    ) -> Result<()> {
        ensure!(
            crowd.umbrella_capacity() <= self.capacity,
            "actual umbrella Crowd room exceeds prepared bank"
        );
        self.candidate.clear();
        self.ids.clear();
        let mut held = None;
        for p in crowd.poses() {
            ensure!(
                self.ids.len() < self.capacity,
                "umbrella exact Source population capacity"
            );
            self.ids.push(p.id.encoded());
            let serial = crowd
                .umbrella_serial(p.id)
                .context("umbrella actual full Crowd source lease absent")?;
            if !eligible(p, serial, rain, weather, life_size)? {
                continue;
            }
            let at = p.transform.origin;
            let matrix =
                if let Some(hand) = rig.map(|r| r.umbrella_hand(p.id)).transpose()?.flatten() {
                    source::gripped(serial, hand, p.h)?
                } else {
                    source::standing(
                        serial,
                        [at[0], at[2], -at[1]],
                        p.h,
                        p.animation.phase,
                        (p.pace / 1.2).min(1.),
                        if life_size { 1. } else { 1.35 },
                    )?
                };
            let instance = Instance {
                matrix: matrix.as_mat4().to_cols_array_2d(),
                colour: source::colour(serial),
            };
            ensure!(
                instance
                    .matrix
                    .iter()
                    .flatten()
                    .chain(instance.colour.iter())
                    .all(|n| n.is_finite()),
                "umbrella actual f32 picture"
            );
            let row = Row {
                id: p.id,
                serial,
                instance,
            };
            if rig.and_then(|r| r.instance()).is_some_and(|r| r.id == p.id) {
                ensure!(held.is_none(), "duplicate actual rig umbrella");
                held = Some(row);
            } else {
                self.candidate.push(row);
            }
        }
        self.ids.sort_unstable();
        ensure!(
            self.ids.windows(2).all(|p| p[0] != p[1]),
            "duplicate actual umbrella Source actor"
        );
        let rig_start = self.candidate.len() as u32;
        if let Some(row) = held {
            self.candidate.push(row);
        }
        ensure!(
            self.candidate.len() <= self.capacity,
            "whole umbrella family capacity"
        );
        renderer.stage_umbrellas(epoch, map, &self.candidate, rig_start)?;
        std::mem::swap(&mut self.current, &mut self.candidate);
        self.rig_start = rig_start;
        self.map = Arc::downgrade(map);
        self.epoch = epoch;
        self.error = None;
        Ok(())
    }
    pub fn clear(&mut self) {
        self.current.clear();
        self.candidate.clear();
        self.ids.clear();
        self.rig_start = 0;
        self.map = Weak::new();
        self.error = None;
    }
    pub fn status(
        &self,
        epoch: u32,
        map: &Arc<MapIndex>,
        eye: Option<[f64; 3]>,
    ) -> serde_json::Value {
        let mut digest = 0xcbf29ce484222325u64;
        for r in &self.current {
            for b in
                r.id.encoded()
                    .to_le_bytes()
                    .into_iter()
                    .chain(r.serial.to_le_bytes())
                    .chain(
                        r.instance
                            .matrix
                            .into_iter()
                            .flatten()
                            .flat_map(f32::to_le_bytes),
                    )
                    .chain(r.instance.colour.into_iter().flat_map(f32::to_le_bytes))
            {
                digest = (digest ^ u64::from(b)).wrapping_mul(0x100000001b3);
            }
        }
        let closest = eye
            .and_then(|eye| {
                self.current.iter().min_by(|a, b| {
                    let distance = |r: &Row| {
                        (f64::from(r.instance.matrix[3][0]) - eye[0])
                            .hypot(f64::from(r.instance.matrix[3][2]) - eye[2])
                    };
                    distance(a).total_cmp(&distance(b))
                })
            })
            .map(|r| {
                let matrix =
                    glam::DMat4::from_cols_array_2d(&r.instance.matrix.map(|c| c.map(f64::from)));
                let canopy = matrix
                    .transform_point3(glam::DVec3::new(0.1, 2.04, 0.))
                    .to_array();
                serde_json::json!({"id":r.id,"serial":r.serial,"canopy":canopy})
            });
        serde_json::json!({"closest":closest,"guide_override_implemented":false,"full_near_avatar_roster":false,"rows_hash":format!("{digest:016x}"),"capacity":self.capacity,"count":self.current.len(),"held_casters":self.current.len()-self.rig_start as usize,"epoch":self.epoch,"current_owner":self.epoch==epoch&&self.map.ptr_eq(&Arc::downgrade(map)),"cpu_bytes":size_of::<Self>()+self.capacity*(2*size_of::<Row>()+8)+size_of::<MapIndex>()+16+1024,"error":self.error,"sample":self.current.iter().take(8).map(|r|serde_json::json!({"id":r.id,"serial":r.serial,"matrix":r.instance.matrix,"colour":r.instance.colour})).collect::<Vec<_>>()})
    }
}
pub fn eligible(
    p: &crate::native_crowd::Pose,
    serial: u64,
    rain: f64,
    weather: &native_weather::State,
    street: bool,
) -> Result<bool> {
    Ok(matches!(
        p.state,
        sop_core::crowd::State::Walk
            | sop_core::crowd::State::Rejoin
            | sop_core::crowd::State::Hold
    ) && source::up(serial, rain)?
        && (!street || !weather.umbrella_sheltered(p.x, p.y, p.transform.origin[2] + 1.8)))
}
pub fn rig_target(
    crowd: &NativeCrowd,
    view: &CivilianView,
    rain: f64,
    weather: &native_weather::State,
    street: bool,
) -> Result<Option<sop_core::city_identity::CityActorId>> {
    let p = crowd.poses().iter().find(|p| {
        p.appearance.group == 1 && p.appearance.person == 0 && view.ready_person_for_umbrella(p)
    });
    let Some(p) = p else {
        return Ok(None);
    };
    let serial = crowd
        .umbrella_serial(p.id)
        .context("actual rig umbrella serial absent")?;
    Ok(eligible(p, serial, rain, weather, street)?.then_some(p.id))
}
impl crate::App {
    pub(super) fn refresh_umbrella_picture(&mut self) -> Result<()> {
        if !self.options.source_atmosphere || !self.options.crowd || self.city_crowd.is_none() {
            if let Some(g) = &self.gpu {
                g.renderer.clear_umbrellas();
            }
            if let Some(s) = &mut self.streaming
                && let Some(u) = &mut s.umbrellas
            {
                u.clear();
            }
            return Ok(());
        }
        let life_size = self.render_life_size();
        let capacity = self.source_crowd_settings().capacity();
        let (Some(stream), Some(crowd), Some(gpu)) =
            (&mut self.streaming, &self.city_crowd, &self.gpu)
        else {
            return Ok(());
        };
        if stream.umbrellas.is_none() {
            stream.umbrellas = Some(State::new(&stream.cache, capacity)?);
        }
        let map = Arc::clone(stream.index());
        let state = stream.umbrellas.as_mut().unwrap();
        let result = state.prepare(
            crowd,
            self.crowd_visuals.as_ref(),
            &self.weather.borrow(),
            self.progress.weather.conditions().rain,
            life_size,
            self.scene_epoch,
            &map,
            &gpu.renderer,
        );
        state.error = result.as_ref().err().map(|e| format!("{e:#}"));
        result
    }
}
