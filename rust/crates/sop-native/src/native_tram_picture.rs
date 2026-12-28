//! Source trams.sync/TramStreetView retained picture state. Rail movement stays
//! in Core Service; terrain is queried only from actual ready World support.
use anyhow::{Context, Result, ensure};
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
/// The blade draw has its own pose row. The desk uses this word for the
/// LCD camera number, while the blade carries its phase and glass history.
fn windscreen(s: &sop_core::trams::t15::Wiper) -> f32 {
    let history = ((s.phase * 1023.).round() as u32)
        | (u32::from(s.swept) << 10)
        | (((s.parked_for * 10.).round() as u32) << 11)
        | (((s.spray * 100.).round() as u32) << 17);
    debug_assert!(history < 1<<24);
    history as f32
}

/// The fixed equipment row is shared with the wiper mechanism. Its
/// unused speed/effort and route fields drive the APEX and auxiliary rack.
fn equipment_word(p:&sop_core::trams::t15::Panel,stop:u32,destination:usize)->f32{
    let e=&p.equipment;
    let bits=(stop&63) | ((destination as u32)<<6)
        | (u32::from(e.enabled)<<7)
        | ((e.mode as u32)<<8)
        | (u32::from(e.fan)<<10)
        | (u32::from(e.vents)<<12)
        | (u32::from(e.recirculate)<<14)
        | ((e.target().clamp(0.,31.) as u32)<<15)
        | (u32::from(if p.startup.pending_off {3}else{e.in_salon(p.supply)})<<20)
        | (u32::from(e.backup_lamps)<<22)
        | (u32::from(e.collector_up)<<23);
    debug_assert!(bits < 1<<24);
    bits as f32
}

/// The fixed rack and APEX only need the low supply bits of the auxiliary
/// word. Store a local minute plus one (zero means no diagram), followed
/// by three legs of 1–4 minutes and a "repeat this name" bit for each.
fn running_card(supply:f32, timing:Option<sop_core::trams::manual::Timing>) -> f32 {
    let mut bits=supply as u32 & 3;
    if let Some(t)=timing {
        bits|=(u32::from(t.departure_minute)+1)<<2;
        for (i,leg) in t.following().into_iter().enumerate() {
            if let Some(leg)=leg {
                debug_assert!((1..=4).contains(&leg.minutes));
                let step=u32::from(leg.minutes-1) | (u32::from(leg.same_name)<<2);
                bits|=step<<(13+i*3);
            }
        }
    }
    debug_assert!(bits < 1<<22);
    bits as f32
}

/// Cab pose rows use integer fields exactly representable in f32 (24 bits).
/// These match cab_motion/cab_finish in sop-render's instruments.wgsl. Clock,
/// SI motion, door animations and the timetable all come from this same frame.
fn desk_readings(v:&sop_core::trams::Actor,line:&sop_core::trams::Line,front:f64,clock:f64)->[f32;8]{
    let Some(d)=v.manual.as_ref() else {return [0.;8]};
    let Some(ctl)=d.t15.as_ref() else {return [0.;8]};
    let run=d.duty.as_ref();
    let panel=&ctl.panel;
    use sop_core::trams::t15::BatteryKey;
    use sop_render::tram_service::cab::Button;
    let (pressed,pressure)=match panel.startup.key {
        BatteryKey::On => (Button::BatteryOn as u8+1, 1.),
        BatteryKey::Off => (Button::BatteryOff as u8+1, 1.),
        BatteryKey::Released => (ctl.pressed,ctl.key_pressure()),
    };
    let warning=run.is_some_and(|r|r.warning>0. || r.closing>0. || r.caution!=0);
    let released=run.map_or(if d.doors {63}else{0},|r|u32::from(r.open_mask()));
    let flags = u32::from(released!=0) | (u32::from(warning)<<1)
        | (u32::from(ctl.emergency)<<2) | (u32::from(ctl.adhesion_limited)<<3)
        | (u32::from(ctl.mechanical_n>0. || v.speed==0.)<<4)
        | (u32::from(run.is_some())<<5) | (u32::from(d.locked || panel.interlocked())<<6)
        | (u32::from(run.map_or(0,|r|r.obstructed | if clock.fract()<0.5 {r.caution} else {0}))<<7)
        | (((ctl.brightness+3) as u32)<<13)
        | (u32::from(ctl.emergency_latched)<<16)
        | (u32::from(pressed)<<17);
    let settings=u32::from(panel.limit)
        | (u32::from(panel.night)<<6)
        | (u32::from(panel.right)<<7)
        | (u32::from(panel.automatic)<<8)
        | (released<<9)
        | (u32::from(run.is_some_and(|r|r.automatic && r.demand))<<15)
        | (u32::from(panel.lamp_test>0.)<<16)
        | (((panel.lamp_level+3) as u32)<<17)
        | (u32::from(ctl.rescue_latched)<<20)
        | (u32::from(panel.cabin)<<21)
        | (u32::from(panel.announcement>0.)<<23);
    let lamp=if panel.flash>0. {sop_core::trams::t15::Exterior::Dipped} else {panel.exterior};
    let signals=lamp as u32
        | (u32::from(panel.full_beam())<<2)
        | (u32::from(panel.fog)<<3)
        | (u32::from(panel.turn<0)<<4)
        | (u32::from(panel.turn>0)<<5)
        | (u32::from(panel.hazards)<<6)
        | (u32::from(panel.sweep.mode)<<7)
        | (u32::from(panel.sweep.washes>0)<<9)
        | ((u32::from(u8::from(panel.page))&3)<<10)
        | (((panel.shade*255.).round() as u32)<<12)
        | (u32::from(ctl.rail_stage())<<20)
        | (u32::from(ctl.ema.is_some_and(|map|matches!(map.intervention,
            sop_core::trams::t15::Intervention::Dynamic | sop_core::trams::t15::Intervention::Holding)))<<22)
        | (u32::from(panel.camera_auto!=0)<<23);
    let stop=run.map_or(37,|_|sop_render::tram_service::cab::stop_index(&line.halts[v.halt].name));
    let limit=if ctl.map_online() {
        (line.consist_limit(front)*3.6).round().clamp(0.,63.) as u32
    }else{0};
    let readout=panel.small_readout();
    // The stationary saloon sheet uses the two project-specific counters
    // for measured saloon and cab temperatures. Keep the APEX stop bits.
    use sop_core::trams::t15::Page;
    let extra=if panel.starting() {
        // Only the main LCD consumes this countdown. The APEX is still dark.
        stop|((panel.startup.boot_s.ceil() as u32)<<12)
    }else if panel.page==Page::Salon {
        let temp=|v:f32| ((v*10.).round().clamp(0.,511.)) as u32;
        stop|(temp(panel.equipment.salon_c)<<6)|(temp(panel.equipment.cabin_c)<<15)
    }else if panel.page==Page::Drive || (panel.page==Page::Gauges && panel.drives.isolated()!=0) {
        // In reduced drive the normal trip window shows isolated axles.
        // The dot-key pages retain their own readouts.
        stop|(limit<<6)|(u32::from(panel.drives.isolated())<<12)
            |(u32::from(panel.drives.selected())<<20)
    }else{stop|(limit<<6)|(readout<<12)};
    // The cab shader and the picking planes read this same quantised stroke.
    let motion=sop_render::tram_service::cab::motion(v.speed,f64::from(ctl.effort),pressure) as u32;
    let aux=panel.supply as u32
        | (u32::from(panel.heaters[0]>0.)<<2)
        | (u32::from(panel.heaters[1]>0.)<<3)
        | (u32::from(panel.heaters[2]>0.)<<4)
        | (u32::from(panel.footrest)<<5)
        | (((panel.cab_stroke*255.).round() as u32)<<8)
        | (u32::from(panel.volume)<<16)
        | (u32::from(panel.volume_left>0.)<<18)
        | (u32::from(panel.help)<<19)
        | (u32::from(panel.point)<<20)
        | (u32::from(run.is_some_and(|r|r.demand))<<22)
        | (u32::from(panel.cab_open)<<23);
    debug_assert!([motion,aux,flags,settings,signals,extra].iter().all(|v|*v<(1<<24)));
    [motion as f32,aux as f32,flags as f32,clock.rem_euclid(86400.) as f32,
     settings as f32,panel.camera_lcd as f32,signals as f32,extra as f32]
}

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
            let instruments=desk_readings(v,line,service.front(v),clock);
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
                // Each 15T section has a forward and aft portal. During
                // closure the simulation clock owns the six leaf positions.
                let [forward_door, aft_door] = v.manual.as_ref().and_then(|d| d.duty.as_ref())
                    .filter(|_|part<3)
                    .map(|r|std::array::from_fn(|i|{
                        let travel=r.strokes[2*part+i]/0.8;
                        if r.closing>0. {travel} else {travel.min(row.opening)}
                    }))
                    .unwrap_or([row.opening;2]);
                let mut push = |draw, surface, matrix: glam::DMat4| -> Result<()> {
                    ensure!(
                        self.rows.len() < MAX_INSTANCES,
                        "tram actual pose bank full"
                    );
                    let [opening,aft_opening]=if surface==Surface::Cab {
                        // Only the driver has a cab picture. Its three rows do
                        // not animate street door leaves, so retain four precise
                        // motor positions in those slots without a new upload.
                        use sop_render::tram_service::cab::{LEVER,WIPER};
                        let p=&v.manual.as_ref().and_then(|d|d.t15.as_ref())
                            .context("15T cab controls")?.panel;
                        if draw==WIPER {
                            [p.sweep.position(),p.chair.arm()]
                        } else {
                            p.equipment.mirror.trim[usize::from(draw==LEVER)]
                                .map(|x| (x+8.)/16.)
                        }
                    } else {[forward_door as f32,aft_door as f32]};
                    self.rows.push(Instance {
                        id: v.id.0,
                        route: self.routes[v.line],
                        kind: k,
                        part,
                        draw,
                        surface,
                        model: matrix.to_cols_array_2d(),
                        opening,
                        aft_opening,
                        cab_indications: if surface==Surface::Cab {
                            v.manual.as_ref().and_then(|d| d.t15.as_ref()).map_or(0, |ctl| {
                                let p=&ctl.panel;
                                u32::from(p.sand.percent())
                                    | (u32::from(p.sand.active)<<7)
                                    | (u32::from(p.vigilance.warning())<<8)
                                    | (u32::from(p.vigilance.tripped)<<9)
                                    | (u32::from(p.rescue_cutout)<<10)
                                    | (u32::from(p.terminal)<<11)
                                    | (u32::from(p.equipment.reboot>0. || p.starting())<<13)
                                    | (u32::from(!p.equipment.powered())<<14)
                                    | (u32::from(p.drives.hp_enabled())<<15)
                                    | ((u32::from(u8::from(p.page))>>2)<<16)
                                    // The saloon page uses these two bits for heating mode.
                                    // The gauges show AUTO1/2/3 or Kvad on the seventh key.
                                    | (if p.page==sop_core::trams::t15::Page::Salon {
                                        u32::from(p.equipment.in_salon(p.supply))
                                    }else{u32::from(p.camera_auto.saturating_sub(1))}<<18)
                                    | (u32::from(if p.page==sop_core::trams::t15::Page::Gauges {
                                        p.drives.isolated()!=0
                                    }else{p.equipment.salon_auto})<<20)
                                    | (match draw {
                                        sop_render::tram_service::cab::DESK=>u32::from(p.electrical.meters()),
                                        // Only the desk reads the meter byte. Pass the
                                        // load to the saloon draw on the controller.
                                        sop_render::tram_service::cab::LEVER=>ctl.load.aboard() as u32,
                                        // The fixed rack uses this byte for its off-hook
                                        // travel and the flashing passenger station digit.
                                        sop_render::tram_service::cab::WIPER=>u32::from(p.intercom.picture(p.lamp_test>0.)),
                                        _=>0,
                                    }<<21)
                            })
                        }else{0},
                        instruments: if draw==sop_render::tram_service::cab::WIPER {
                            let mut blade = instruments;
                            if let Some(c)=v.manual.as_ref().and_then(|d|d.t15.as_ref()) {
                                let timing=v.manual.as_ref().and_then(|d|d.duty.as_ref()).and_then(|r|r.timing);
                                blade[1]=running_card(instruments[1],timing);
                                // APEX clock seconds and DORIS state share one exact float.
                                blade[3]=(clock.rem_euclid(86400.) as u32 | c.panel.radio.code()<<17) as f32;
                                blade[5]=windscreen(&c.panel.sweep);
                                let e=&c.panel.equipment;
                                blade[6]=(((e.collector*511.).round() as u32)
                                    | (((e.mist*255.).round() as u32)<<9)
                                    | (u32::from(c.panel.chair.setting())<<17)) as f32;
                                let to=timing.map_or(destination,|t|usize::from(t.outbound()));
                                blade[7]=equipment_word(&c.panel,instruments[7] as u32,to);
                            }
                            blade
                        }else if draw==sop_render::tram_service::cab::LEVER {
                            // The renderer uses the same programme for the two
                            // overhead monitors and the active feeds on the LCD.
                            let mut lever = instruments;
                            if let Some(d)=v.manual.as_ref() && let Some(c)=d.t15.as_ref() {
                                let [l,r]=c.panel.camera_pair(v.speed*3.6,d.doors||d.locked);
                                let tuning=c.panel.page==sop_core::trams::t15::Page::Camera;
                                let water=(c.panel.equipment.mirror.water*63.).round() as u32;
                                lever[5]=(u32::from(l)|(u32::from(r)<<4)|(u32::from(c.panel.camera_auto)<<8)
                                    |(u32::from(c.panel.monitor_level)<<11)|(u32::from(tuning)<<14)
                                    |(water<<15)) as f32;
                                // Extra desk readouts accompany the monitor controls.
                                // The moving handle has neither a display nor a route.
                                lever[7]=f32::from(c.panel.counter_word());
                            }
                            lever
                        }else if surface==Surface::Cab {instruments} else {[0.;8]},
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
                        let desk = rigid * glam::DMat4::from_translation(cab::view::datum(seat));
                        push(cab::DESK, Surface::Cab, desk)?;
                        push(cab::LEVER, Surface::Cab, desk * cab::lever(control.grip_position(v.speed),control.panel.tilt))?;
                        push(cab::WIPER, Surface::Cab, desk)?;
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
