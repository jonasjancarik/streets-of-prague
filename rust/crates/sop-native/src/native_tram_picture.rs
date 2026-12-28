//! Source trams.sync/TramStreetView retained picture state. Rail movement stays
//! in Core Service; terrain is queried only from actual ready World support.
use anyhow::{Result, ensure};
use sop_core::{
    network::{GraphBudget, GraphMemory},
    play::Ground,
    support::Support,
    trams::{Kind, MAX_TRAMS, STEP, Service, TramId},
};
use sop_render::{
    Renderer,
    tram_service::{Instance, MAX_INSTANCES, Surface},
};
use sop_world::models::{ModelIdentity, tram_service::PreparedTrams};
use std::mem::size_of;
#[derive(Clone)]
struct Retained {
    id: TramId,
    support: [Support; 3],
    detailed: bool,
    opening: f64,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Missing {
    pub tram: TramId,
    pub at: [f64; 2],
}
pub struct Pictures {
    owner: ModelIdentity,
    routes: Vec<usize>,
    retained: Vec<Retained>,
    staged: Vec<Retained>,
    rows: Vec<Instance>,
    missing: Option<Missing>,
    published: u64,
    _memory: GraphMemory,
}
fn kind(k: Kind) -> usize {
    match k {
        Kind::T15 => 0,
        Kind::T3 => 1,
        Kind::T14 => 2,
        Kind::Kt8 => 3,
        Kind::T52 => 4,
    }
}
impl Pictures {
    pub(crate) fn published(&self) -> u64 { self.published }
    pub fn new(
        source: &PreparedTrams,
        lines: &[std::sync::Arc<sop_core::trams::Line>],
        budget: &GraphBudget,
    ) -> Result<Self> {
        ensure!(
            source.metadata.kinds.iter().enumerate().all(|(index, k)| k
                .sections
                .iter()
                .map(|s| 2 + s.displays.len() + usize::from(s.numbers.is_some()))
                .sum::<usize>()
                + 2
                + if index == kind(Kind::T15) { 3 } else { 0 }
                <= 32),
            "tram retained per-kind pose bound"
        );
        let memory = budget.reserve_memory(
            size_of::<Self>()
                + MAX_TRAMS * 2 * size_of::<Retained>()
                + MAX_INSTANCES * size_of::<Instance>()
                + lines.len() * size_of::<usize>(),
        )?;
        // Raw-route identity is retained, even when two routes share a reference.
        // Reusing the canonical art bank requires every actual semantic label.
        let mut routes = Vec::with_capacity(lines.len());
        for line in lines {
            let route = source
                .metadata
                .labels
                .iter()
                .position(|label| {
                    label.reference == line.reference
                        && label.from == line.from
                        && label.to == line.to
                        && label.colour == line.colour
                })
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "actual tram route has no canonical destination labels: {} {} -> {}",
                        line.reference,
                        line.from,
                        line.to
                    )
                })?;
            routes.push(route);
        }
        Ok(Self {
            owner: source.identity(),
            routes,
            retained: Vec::with_capacity(MAX_TRAMS),
            staged: Vec::with_capacity(MAX_TRAMS),
            rows: Vec::with_capacity(MAX_INSTANCES),
            missing: None,
            published: 0,
            _memory: memory,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + (self.retained.capacity() + self.staged.capacity()) * size_of::<Retained>()
            + self.rows.capacity() * size_of::<Instance>()
            + self.routes.capacity() * size_of::<usize>()
    }
    pub fn missing(&self) -> Option<Missing> {
        self.missing
    }
    pub fn support(&self,id:TramId,part:usize)->Option<Support>{self.retained.iter().find(|r|r.id==id).and_then(|r|r.support.get(part)).cloned()}
    pub fn height(&self, id: TramId, part: usize) -> Option<f64> {
        self.retained
            .iter()
            .find(|r| r.id == id)?
            .support
            .get(part)?
            .height
    }
    pub fn level(&self, id: TramId, part: usize) -> Option<i32> {
        self.retained
            .iter()
            .find(|r| r.id == id)?
            .support
            .get(part)?
            .level
    }
    pub fn owns(&self, source: &PreparedTrams) -> bool {
        self.owner.same_asset(&source.identity())
    }
    /// One retained geometry update, Source rendering dt (not another world clock).
    /// Missing real terrain retains the prior complete packet and refuses boarding
    /// for that stale actor through its actual `pictured` flag.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        renderer: &mut Renderer,
        source: &PreparedTrams,
        service: &mut Service,
        world: &impl Ground,
        centre: [f64;2],
        radius: f64,
        detail: bool,
        reach: f64,
        dt: f64,
        clock: f64,
    ) -> Result<bool> {
        ensure!(
            self.owns(source) && self.published < u64::MAX,
            "tram picture source/sequence"
        );
        renderer.trams_admission(source)?;
        ensure!(
            centre
                .into_iter()
                .chain([radius, reach, dt])
                .all(f64::is_finite)
                && radius >= 0.
                && reach > 0.
                && (0. ..=0.25).contains(&dt),
            "tram picture input"
        );
        self.rows.clear();
        self.staged.clear();
        self.missing = None;
        for v in service.actors() {
            let line = service.line_for(v);
            let p = v.parts[1];
            let distance = (p.x - centre[0]).hypot(p.y - centre[1]);
            if distance >= radius {
                continue;
            }
            let k = kind(v.kind);
            let model = &source.metadata.kinds[k];
            let old = self.retained.iter().find(|r| r.id == v.id);
            let mut row = old.cloned().unwrap_or_else(|| Retained {
                id: v.id,
                support: std::array::from_fn(|_| Support::default()),
                detailed: false,
                opening: 0.,
            });
            let detailed = detail
                && distance
                    < if row.detailed {
                        68. * reach
                    } else {
                        57. * reach
                    };
            let doors=v.manual.as_ref().map_or(v.dwell>0.,|d|d.doors);
            row.opening = if !row.detailed && detailed {
                if doors { 1. } else { 0. }
            } else {
                (row.opening + if doors { dt * 1.25 } else { -dt * 1.25 }).clamp(0., 1.)
            };
            row.detailed = detailed;
            let destination = usize::from(!v.scheduled()||line.headsign(service.front(v)) == line.to);
            for (part, spec) in model.sections.iter().enumerate() {
                let c = v.station + model.length / 2. - spec.front - spec.length / 2.;
                let a = service.path_at(v,c + spec.pivot);
                let b = service.path_at(v,c - spec.pivot);
                let xy = [(a.x + b.x) / 2., (a.y + b.y) / 2.];
                let support_index =
                    (((c - v.station) / STEP).round() as i32 + 1).clamp(0, 2) as usize;
                for at in [xy, [a.x, a.y], [b.x, b.y]] {
                    if !world.ready(at[0], at[1]) {
                        self.missing = Some(Missing { tram: v.id, at });
                        break;
                    }
                }
                if self.missing.is_some() {
                    break;
                }
                let s = &mut row.support[support_index];
                s.track_tram(world, xy[0], xy[1]);
                let hf = s.sample(world,a.x,a.y);
                let hb = s.sample(world,b.x,b.y);
                ensure!(
                    [hf, hb].into_iter().all(f64::is_finite),
                    "tram actual bogie height unavailable"
                );
                // Source Euler YZX: horizontal heading followed by actual bogie pitch.
                let heading = (a.y - b.y).atan2(a.x - b.x);
                let pitch = (hf - hb).atan2(2. * spec.pivot);
                let rigid =
                    glam::DMat4::from_translation(glam::dvec3(xy[0], (hf + hb) / 2., -xy[1]))
                        * glam::DMat4::from_rotation_y(heading)
                        * glam::DMat4::from_rotation_z(pitch);
                let instruments = v.manual.as_ref().and_then(|d|d.t15.map(|ctl| {
                    let warning=d.duty.as_ref().is_some_and(|run|run.warning>0.);
                    let flags = u32::from(d.doors) | (u32::from(warning)<<1)
                        | (u32::from(ctl.emergency)<<2) | (u32::from(ctl.adhesion_limited)<<3)
                        | (u32::from(ctl.mechanical_n>0. || v.speed==0.)<<4)
                        | (u32::from(d.duty.is_some())<<5) | (u32::from(d.locked)<<6)
                        | (u32::from(d.duty.as_ref().map_or(0, |r| r.obstructed))<<7)
                        | (((ctl.brightness+3) as u32)<<13)
                        | (u32::from(ctl.emergency_latched)<<16)
                        | (u32::from(ctl.pressed)<<17)
                        | (u32::from(ctl.panel.night)<<22)
                        | (u32::from(ctl.panel.lamp_test>0.)<<23);
                    let mirrors=ctl.panel.mirrors.into_iter().flatten().enumerate()
                        .fold(0u32,|bits,(i,x)|bits|(((x+8) as u32)<<(5*i)));
                    let settings=u32::from(ctl.panel.limit)
                        | (u32::from(ctl.panel.right)<<7)
                        | (u32::from(ctl.panel.automatic)<<8)
                        | d.duty.as_ref().map_or(0,|r|(u32::from(r.released)<<9)
                            | (u32::from(r.automatic)<<15));
                    [(v.speed*3.6) as f32,ctl.handle as f32,flags as f32,clock.rem_euclid(86400.) as f32,settings as f32,mirrors as f32]
                })).unwrap_or_default();
                // Each 15T section has a forward and aft portal. During
                // closure the simulation clock owns the six leaf positions.
                let [forward_door, aft_door] = v.manual.as_ref().and_then(|d| d.duty.as_ref())
                    .filter(|r| r.closing > 0. && part < 3)
                    .map(|r| [r.strokes[2*part]/0.8, r.strokes[2*part+1]/0.8])
                    .unwrap_or_else(|| {
                        let mask=v.manual.as_ref().and_then(|d|d.duty.as_ref()).map_or(0,|r|r.released);
                        std::array::from_fn(|i|if mask==0 || mask&(1<<(2*part+i))!=0 {row.opening} else {0.})
                    });
                let mut push = |draw, surface, matrix: glam::DMat4| -> Result<()> {
                    ensure!(
                        self.rows.len() < MAX_INSTANCES,
                        "tram actual pose bank full"
                    );
                    self.rows.push(Instance {
                        id: v.id.0,
                        route: self.routes[v.line],
                        kind: k,
                        part,
                        draw,
                        surface,
                        model: matrix.to_cols_array_2d(),
                        opening: forward_door as f32,
                        aft_opening: aft_door as f32,
                        instruments: if surface==Surface::Cab {instruments} else {[0.;6]},
                        destination,
                    });
                    Ok(())
                };
                if detailed {
                    push(spec.body, Surface::Body, rigid)?;
                    if part == 0 && v.rider
                        && let Some(control) = v.manual.as_ref().and_then(|d| d.t15)
                        && let Some(seat) = spec.driver
                    {
                        use sop_render::tram_service::cab;
                        use glam::{DMat4, dvec3};
                        let eye = rigid * DMat4::from_translation(dvec3(seat[0]+0.1, seat[1]+0.78, seat[2]));
                        push(cab::DESK, Surface::Cab, eye)?;
                        push(cab::LEVER, Surface::Cab, eye * DMat4::from_translation(cab::PIVOT.into())
                            * DMat4::from_rotation_z(-0.48 * control.handle))?;
                        push(cab::GRIP, Surface::Cab, eye * DMat4::from_translation(cab::PIVOT.into())
                            * DMat4::from_rotation_z(-0.48 * control.handle))?;
                    }
                    push(spec.glass, Surface::Glass, rigid)?;
                    for d in &spec.displays {
                        push(*d, Surface::Display, rigid)?
                    }
                    if let Some(d) = spec.numbers {
                        push(d, Surface::Fleet, rigid)?
                    }
                    if part == 0 && !(v.manual.is_some()&&v.rider)
                        && let Some(seat) = spec.driver
                    {
                        push(
                            source.metadata.driver_draws[(v.id.0 % 2) as usize],
                            Surface::Driver,
                            rigid * glam::DMat4::from_translation(seat.into()),
                        )?;
                    }
                } else {
                    push(spec.compact, Surface::Compact, rigid)?;
                }
                if part == 0 && !detail {
                    let angle = if heading.cos() < 0. {
                        std::f64::consts::PI
                    } else {
                        0.
                    };
                    push(
                        source.metadata.roof_draw,
                        Surface::Roof,
                        rigid
                            * glam::DMat4::from_translation(glam::dvec3(
                                model.sign[0],
                                model.sign[1],
                                0.,
                            ))
                            * glam::DMat4::from_rotation_y(angle),
                    )?;
                }
            }
            if self.missing.is_some() {
                break;
            }
            self.staged.push(row);
        }
        if let Some(missing) = self.missing {
            if let Some(v) = service.actor_mut(missing.tram) {
                v.pictured = false;
            }
            return Ok(false);
        }
        renderer.update_trams(source, &self.rows)?;
        let mut ids = [TramId(0); MAX_TRAMS];
        let count = service.actors().len();
        for (i, v) in service.actors().iter().enumerate() {
            ids[i] = v.id;
        }
        for id in &ids[..count] {
            service.actor_mut(*id).unwrap().pictured = self.staged.iter().any(|r| r.id == *id);
        }
        std::mem::swap(&mut self.retained, &mut self.staged);
        self.published += 1;
        Ok(true)
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"actual_source_tram_parts","published":self.published,"route_bindings":self.routes,"pictured":self.retained.len(),"instances":self.rows.len(),"missing":self.missing,"cpu_bytes":self.retained_bytes()})
    }
}
