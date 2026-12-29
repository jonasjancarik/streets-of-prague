//! Retained real eight-class source close pages, additive to the original far bank.
crate::antialiasing::visit::fields!(ReadyNearCityCars; legacy, source; owner,samples=>{if let Some(value)=&mut owner.scene{value.samples=samples;}});
mod filtering;
use crate::{
    CameraUniform, Renderer,
    diagnostics::DrawStats,
    hatch::{HatchMotion, HatchPose},
    source_scene::{SCENE_FORMAT, SourceProfile},
    source_shaders::{self, Family},
};
use anyhow::{Context, Result, ensure};
use sop_core::{Camera, city_identity::CityActorId, vehicle::FourWheelClass};
use sop_world::models::{
    ModelIdentity,
    near_traffic::{NearTrafficVertex, PreparedNearTraffic, Surface},
    traffic::CLASSES,
};
use std::{mem::size_of, ops::Range, sync::Arc};
use wgpu::util::DeviceExt;
pub const MAX_INSTANCES: usize = super::MAX_INSTANCES;
pub const INSTANCE_BYTES: usize = size_of::<HatchPose>();
pub const MAX_GPU_BYTES: u64 = 32 * 1024 * 1024;
/// Same-Cache CPU delta for the existing eight bounded picture vectors, both
/// actual blow upload overlaps and fixed transition/packet copies.
pub const BODY_PICTURE_CPU_BYTES:usize=3*1024*1024+2*super::FAR_IMPACT_BYTES+16*1024;
pub const BODY_PICTURE_PAYLOAD_BYTES:usize=MAX_INSTANCES*8*size_of::<dents::Dents>();
pub const BODY_PICTURE_UPLOAD_BYTES:usize=MAX_INSTANCES*2*size_of::<dents::Dents>();
const _:()=assert!(BODY_PICTURE_PAYLOAD_BYTES+BODY_PICTURE_UPLOAD_BYTES+64*1024<=BODY_PICTURE_CPU_BYTES);
const _:()=assert!(size_of::<ReadyNearCityCars>()+size_of::<crate::formed_sedan::ReadyFormedSedan>()+2*size_of::<crate::hatch::ReadyHatch>()+8*size_of::<dents::Dents>()+4*(size_of::<player::DrivenInstance>()+size_of::<Tagged>())<=64*1024);
// Every consumer of the shared near-car vertex shader uses this pose ABI,
// including ordinary police bodies that retain the legacy wheel path.
pub(crate) fn formed_pose_layout_entries(mode:crate::road_pose::Mode)->Vec<wgpu::BindGroupLayoutEntry>{let mut entries=if mode==crate::road_pose::Mode::Storage{pose_layout_entries(MAX_INSTANCES).to_vec()}else{vec![mode.entry(0,(MAX_INSTANCES*INSTANCE_BYTES)as u64),mode.entry(1,(MAX_INSTANCES*size_of::<crate::hatch::ExternalWheels>())as u64)]};entries.push(mode.entry(2,(MAX_INSTANCES*size_of::<dents::Dents>())as u64));entries}
fn pose_layout_entries(capacity: usize) -> [wgpu::BindGroupLayoutEntry; 2] {
    std::array::from_fn(|binding| wgpu::BindGroupLayoutEntry {
        binding: binding as u32,
        visibility: wgpu::ShaderStages::VERTEX,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: wgpu::BufferSize::new((capacity * if binding == 0 {
                INSTANCE_BYTES
            } else {
                size_of::<crate::hatch::ExternalWheels>()
            }) as u64),
        },
        count: None,
    })
}
pub mod dents;
pub mod drivers;
pub mod player;
pub mod police;
#[derive(Clone, Copy, Debug)]
pub struct NearView {
    pub street: bool,
    pub reach: f32,
    pub cockpit: Option<CityActorId>,
}
/// Shared with bus pictures. Custom overhead adds the exact graphics.ts
/// five-metre steps, only in detailed pictures without a cockpit.
pub fn source_car_reach(reach:f64, detailed:bool, cockpit:bool)->bool {
    [12.,16.,20.,30.,40.,60.].contains(&reach)
        || (detailed && !cockpit && (15. ..=140.).contains(&reach) && reach % 5. == 0.)
}
impl NearView {
    fn validate(self) -> Result<()> {
        ensure!(
            source_car_reach(f64::from(self.reach), self.street, self.cockpit.is_some()),
            "near traffic requires explicit source quality reach"
        );
        ensure!(
            self.cockpit.is_none() || self.street,
            "cockpit requires actual street view"
        );
        Ok(())
    }
}
#[derive(Clone, Copy)]
pub struct WheelPicture {
    pub dents:dents::Dents,
    pub external:Option<sop_core::driving::ExternalMotion>,
    pub steering: f64,
    pub travel: [f64; 4],
    pub doors: [f32; 4],
    pub physical: bool,
}
impl WheelPicture {
    fn validate(&self) -> Result<()> {
        self.dents.validate()?;
        ensure!(
            self.steering.is_finite() && self.travel.iter().all(|v| v.is_finite()),
            "nonfinite actual wheel picture"
        );
        ensure!(
            self.doors
                .iter()
                .all(|v| v.is_finite() && (0. ..=1.1).contains(v)),
            "invalid actual door picture"
        );
        Ok(())
    }
}
#[derive(Clone, Copy)]
pub struct Instance {
    pub id: CityActorId,
    pub class: FourWheelClass,
    pub model: [[f32; 4]; 4],
    pub paint: [f32; 4],
    pub lamps: u32,
    pub position: [f64; 2],
    pub heading: f64,
    pub forward_speed: f64,
    pub occupied: bool,
    pub angular_velocity: f64,
    pub wheel_picture: Option<WheelPicture>,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub candidates: usize,
    pub near: usize,
    pub far: usize,
    pub class_counts: [usize; CLASSES.len()],
}
#[derive(Clone, Copy)]
struct History {
    id: CityActorId,
    class: FourWheelClass,
    near: bool,
    motion: Option<HatchMotion>,
    /// Extras and dirt (`kit.rs`), settled where the car was first seen.
    kit: Option<u32>,
}
/// Only the published logical rows survive a device replacement. Pending
/// poses, staging, model handles and frame sequence belong to the old device.
pub struct MotionHistory(Vec<History>);
impl MotionHistory {
    pub fn bytes(&self) -> usize {
        self.0.capacity() * size_of::<History>() + size_of::<Self>()
    }
}
// The fixed cohort fits alongside the body picture and its upload overlap.
// Expanded cohorts keep their own cache loan until the new owner adopts them.
const _: () = assert!(BODY_PICTURE_PAYLOAD_BYTES + BODY_PICTURE_UPLOAD_BYTES
    + 64 * 1024 + MAX_INSTANCES * size_of::<History>() + size_of::<MotionHistory>()
    <= BODY_PICTURE_CPU_BYTES);
#[derive(Clone, Copy)]
struct Tagged {
    id: CityActorId,
    class: usize,
    pose: HatchPose,
    external:crate::hatch::ExternalWheels,
    dents:dents::Dents,
    occupied: bool,
    forward_speed: f64,
}
impl Tagged {
    fn old(&self) -> bool {
        self.pose.shift[3] as u32 >> super::kit::OLD & 1 == 1
    }
}
struct Frame {
    sequence: u64,
    pending: bool,
    history: Vec<History>,
    next_history: Vec<History>,
    ids: Vec<u64>,
    far: Vec<super::Instance>,
    // Pairs of far staging slot and source ordinal. Both are bounded by
    // MAX_CANDIDATES, including the optional last controlled body.
    impacts:Vec<(u16,u16)>,
    tagged: Vec<Tagged>,
    packed: Vec<HatchPose>,
    external:Vec<crate::hatch::ExternalWheels>,
    dents:Vec<dents::Dents>,
    formed: Vec<crate::formed_sedan::Instance>,
    formed_active: bool,
    formed_coupe_active: bool,
    cockpit: Option<CityActorId>,
    ranges: [Range<u32>; CLASSES.len()],
    status: Status,
    camera: Option<CameraUniform>,
    player: Option<CityActorId>,
}
pub(super) struct LogicalCapacity {
    history:Vec<History>,next_history:Vec<History>,ids:Vec<u64>,far:Vec<super::Instance>,impacts:Vec<(u16,u16)>,
}
impl LogicalCapacity {
    pub(super) fn bytes(count:usize)->usize{size_of::<Self>()+count*(2*size_of::<History>()+size_of::<u64>()+size_of::<super::Instance>()+size_of::<(u16,u16)>())}
    pub(super) fn new(count:usize)->Result<Self>{
        fn vector<T>(count:usize)->Result<Vec<T>>{let mut out=Vec::new();out.try_reserve_exact(count)?;ensure!(out.capacity()==count,"logical car CPU reservation");Ok(out)}
        Ok(Self{history:vector(count)?,next_history:vector(count)?,ids:vector(count)?,far:vector(count)?,impacts:vector(count)?})
    }
}
// Only the hysteresis band can change classification based on history.
// Keep the original strict thresholds and full generation lookup there.
pub(super) fn selected_at(distance2: f64, reach: f64, previous: impl FnOnce() -> bool) -> bool {
    let outer = reach * 1.15;
    distance2 < reach * reach || (distance2 < outer * outer && previous())
}
impl Frame {
    fn install_logical(&mut self,mut next:LogicalCapacity)->Result<()>{
        ensure!(next.ids.capacity()>=self.ids.capacity(),"logical car capacity cannot shrink");
        next.ids.extend_from_slice(&self.ids);next.history.extend_from_slice(&self.history);
        next.next_history.extend_from_slice(&self.next_history);next.far.extend_from_slice(&self.far);
        self.ids=next.ids;self.history=next.history;self.next_history=next.next_history;self.far=next.far;self.impacts=next.impacts;Ok(())
    }
    fn preflight_near(&self,camera:Camera,view:NearView,instances:&[Instance],player:Option<&player::DrivenInstance>)->Result<()>{
        self.preflight_selection(camera,view,instances.iter().map(|i|super::capacity::Selection{id:Some(i.id),position:i.position,ordinary:i.paint[3]==1.&&i.lamps&128==0}),player)
    }
    fn preflight_selection(&self,camera:Camera,view:NearView,candidates:impl IntoIterator<Item=super::capacity::Selection>,player:Option<&player::DrivenInstance>)->Result<()>{
        let player_selection=player.map(|p|super::capacity::Selection{id:Some(p.id()),position:p.instance.position,ordinary:p.instance.paint[3]==1.&&p.instance.lamps&128==0});
        let mut selected=0;
        for i in candidates.into_iter().chain(player_selection){
            if !i.ordinary { continue; }
            if let Some(p) = player.filter(|p|i.id==Some(p.id())) {
                selected += usize::from(p.near());
            } else if view.street {
                let d=(i.position[0]-camera.eye[0]).powi(2)+(i.position[1]+camera.eye[2]).powi(2);
                selected += usize::from(selected_at(d, f64::from(view.reach), || {
                    i.id.and_then(|id|self.history_index(id))
                        .is_some_and(|n| self.history[n].near)
                }));
            }
        }
        if selected>MAX_INSTANCES{return Err(super::capacity::NearCapacity{selected}.into());}Ok(())
    }
    fn replaces_body(&self, class: usize, source: bool) -> bool {
        source
            && ((self.formed_active && CLASSES[class] == FourWheelClass::Sedan)
                || (self.formed_coupe_active && CLASSES[class] == FourWheelClass::Coupe))
    }
    fn new() -> Self {
        Self {
            sequence: 0,
            pending: false,
            history: Vec::with_capacity(MAX_INSTANCES),
            next_history: Vec::with_capacity(MAX_INSTANCES),
            ids: Vec::with_capacity(MAX_INSTANCES),
            far: Vec::with_capacity(MAX_INSTANCES),
            impacts:Vec::with_capacity(MAX_INSTANCES),
            tagged: Vec::with_capacity(MAX_INSTANCES),
            packed: Vec::with_capacity(MAX_INSTANCES),
            external:Vec::with_capacity(MAX_INSTANCES),
            dents:Vec::with_capacity(MAX_INSTANCES),
            formed: Vec::new(),
            formed_active: false,
            formed_coupe_active: false,
            cockpit: None,
            ranges: std::array::from_fn(|_| 0..0),
            status: Status::default(),
            camera: None,
            player: None,
        }
    }
    #[cfg(test)]
    fn prepare(
        &mut self,
        camera: Camera,
        view: NearView,
        mounts: &[[f64; 16]; CLASSES.len()],
        instances: &[Instance],
    ) -> Result<(Status, [Range<u32>; CLASSES.len()])> {
        self.prepare_with_player(camera, view, mounts, instances, None, false)
    }
    fn prepare_with_player(
        &mut self,
        camera: Camera,
        view: NearView,
        mounts: &[[f64; 16]; CLASSES.len()],
        instances: &[Instance],
        player: Option<&player::DrivenInstance>,
        collect_formed: bool,
    ) -> Result<(Status, [Range<u32>; CLASSES.len()])> {
        ensure!(instances.len()+usize::from(player.is_some())<=self.ids.capacity(),"near traffic logical input capacity");
        view.validate()?;
        self.preflight_near(camera,view,instances,player)?;
        self.pending = true;
        ensure!(
            self.sequence < u64::MAX,
            "near traffic frame sequence exhausted"
        );
        ensure!(
            camera.eye.iter().all(|v| v.is_finite()),
            "near traffic camera"
        );
        self.ids.clear();
        for i in instances {
            if let Some(picture) = &i.wheel_picture {
                picture.validate()?;
            }
            super::validate_instance(super::Instance {
                class: i.class,
                model: i.model,
                paint: i.paint,
            })?;
            ensure!(
                i.lamps < crate::car_environment::frame::PACKED_LIMIT
                    && i.position.iter().all(|v| v.is_finite() && v.abs() < 1e7)
                    && [i.heading, i.forward_speed, i.angular_velocity]
                        .iter()
                        .all(|v| v.is_finite() && v.abs() < 1e7),
                "near traffic motion/lamps input"
            );
            let model = glam::Mat4::from_cols_array_2d(&i.model);
            for a in 0..3 {
                for b in a..3 {
                    let dot = model.col(a).truncate().dot(model.col(b).truncate());
                    ensure!(
                        (dot - if a == b { 1. } else { 0. }).abs() < 0.001,
                        "near traffic model must be current rigid pose"
                    );
                }
            }
            self.ids.push(i.id.encoded());
        }
        if let Some(p) = player {
            self.ids.push(p.id().encoded());
        }
        self.ids.sort_unstable();
        ensure!(
            self.ids.windows(2).all(|w| w[0] != w[1]),
            "duplicate near traffic identity"
        );
        // Previous drawable counts/history are unchanged until BOTH banks pack.
        self.next_history.clear();
        self.next_history.extend_from_slice(&self.history);
        for history in &mut self.next_history {
            history.near = false;
        }
        self.far.clear();
        self.impacts.clear();
        self.tagged.clear();
        self.formed.clear();
        ensure!(
            !collect_formed || self.formed.capacity() >= MAX_INSTANCES,
            "prepare formed staging cold before near publication"
        );
        let mut status = Status {
            candidates: instances.len() + usize::from(player.is_some()),
            ..Default::default()
        };
        let mut cursor = 0;
        for (ordinal,i) in instances.iter().chain(player.map(|p| &p.instance)).enumerate() {
            let class = super::class_index(i.class)?;
            // Parked rows usually arrive in issuer order. Only reuse a slot
            // on a full identity match. Births, handbacks and recycled IDs
            // can reorder either bank independently during this prepare.
            let prior = if self.history.get(cursor).is_some_and(|h| h.id == i.id) {
                Some(cursor)
            } else {
                self.history_index(i.id)
            };
            let old = prior.map(|n| { cursor = n + 1; self.history[n] });
            if let Some(old) = old {
                ensure!(
                    old.class == i.class,
                    "city identity changed near traffic class"
                );
            }
            let mut h = old.unwrap_or(History {
                id: i.id,
                class: i.class,
                near: false,
                motion: None,
                kit: None,
            });
            let own = *h.kit.get_or_insert_with(|| {
                super::kit::choose(i.class, crate::hatch::registration_number(i.position), i.paint)
            });
            let kit = if i.occupied || i.forward_speed.abs() > 0.25 { super::kit::driven(own) } else { own };
            let driven = player.filter(|p| p.id() == i.id);
            let reach = f64::from(if driven.is_some() {
                view.reach.max(24.)
            } else {
                view.reach
            }) * if h.near { 1.15 } else { 1. };
            let distance2 =
                (i.position[0] - camera.eye[0]).powi(2) + (i.position[1] + camera.eye[2]).powi(2);
            h.near = driven.map_or(view.street && distance2 < reach * reach, |p| p.near());
            if let Some(p) = driven {
                h.motion = p.motion;
            }
            h.near&=i.paint[3]==1.&&i.lamps&128==0;
            if h.near {
                if let Some(p) = driven {
                    self.tagged.push(Tagged {
                        id: i.id,
                        class,
                        pose: {
                            let mut pose = p.pose.context("controlled close pose missing")?;
                            pose.shift[3] = kit as f32;
                            pose
                        },
                        external:p.external,
                        dents:p.input.dents,
                        occupied: i.occupied,
                        forward_speed: i.forward_speed,
                    });
                } else {
                    let motion = if let Some(m) = &mut h.motion {
                        m
                    } else {
                        h.motion = Some(HatchMotion::from_mounts(&mounts[class], i.position)?);
                        h.motion.as_mut().unwrap()
                    };
                    let wheelbase = (mounts[class][0] - mounts[class][8]).abs();
                    let inferred = if i.forward_speed.abs() > 0.25 {
                        (i.angular_velocity * wheelbase / i.forward_speed)
                            .atan()
                            .clamp(-0.55, 0.55)
                    } else {
                        0.
                    };
                    let actual=i.wheel_picture.as_ref().and_then(|p|p.external);
                    let physical = i.wheel_picture.as_ref().is_some_and(|p| p.physical)||actual.is_some();
                    let (steering, travel) = if physical {
                        let picture = i.wheel_picture.as_ref().unwrap();
                        (picture.steering, picture.travel)
                    } else {
                        (inferred, [0.; 4])
                    };
                    let(mut wheels,external)=actual_wheels(motion,actual,i.position,i.heading,steering,travel)?;
                    // Ordinary route traffic has no active Physical/suspension fit.
                    // Positive registration disables that shader branch, as source.
                    if !physical {
                        wheels.roll[3] = wheels.roll[3].abs();
                    }
                    self.tagged.push(Tagged {
                        id: i.id,
                        class,
                        pose: HatchPose {
                            model: i.model,
                            paint: [i.paint[0], i.paint[1], i.paint[2], i.lamps as f32],
                            doors: i.wheel_picture.as_ref().map_or([0.; 4], |p| p.doors),
                            roll: wheels.roll,
                            level: if physical {
                                wheels.level
                            } else {
                                [0., 0., 0., 1.]
                            },
                            shift: {
                                let [x, y, z, _] = if physical { wheels.shift } else { [0.; 4] };
                                [x, y, z, kit as f32]
                            },
                        },
                        external,
                        dents: i.wheel_picture.as_ref().map_or_default(|p|p.dents),
                        occupied: i.occupied,
                        forward_speed: i.forward_speed,
                    });
                }
                status.near += 1;
                status.class_counts[class] += 1;
            } else {
                {
                    let dents=driven.map(|p|&p.input.dents)
                        .or_else(||i.wheel_picture.as_ref().map(|p|&p.dents));
                    if dents.is_some_and(dents::Dents::active){
                        const _:()=assert!(super::MAX_CANDIDATES<=u16::MAX as usize);
                        self.impacts.push((self.far.len() as u16,ordinal as u16));
                    }
                }
                let [r, g, b] = super::kit::far_paint(i.paint, kit);
                self.far.push(super::Instance {
                    class: i.class,
                    model: i.model,
                    paint: [r,g,b,(2048+i.lamps+u32::from(i.paint[3]==2. && i.lamps&128==0)*128) as f32],
                });
                status.far += 1;
            }
            if let Some(n) = prior.filter(|&n| self.next_history.get(n).is_some_and(|v| v.id == h.id)) {
                self.next_history[n] = h;
                continue;
            }
            // Keep at most one generation per issuer slot. A recycled
            // parking lease replaces in place even in a full logical bank.
            // No linear retirement scan or history moves on a handback.
            match self.next_history.binary_search_by_key(&h.id.slot(), |v| v.id.slot()) {
                Ok(n) => self.next_history[n] = h,
                Err(at) => {
                    ensure!(
                        self.next_history.len() < self.next_history.capacity(),
                        "near traffic retained identity budget"
                    );
                    self.next_history.insert(at, h);
                }
            }
        }
        // All insertions above preserve the sorted history invariant.
        debug_assert!(self.next_history.windows(2).all(|p| p[0].id.slot() < p[1].id.slot()));
        // Within a class the older bodies come last, so that each body is one run of rows.
        self.tagged.sort_unstable_by_key(|i| (i.class, i.old()));
        self.packed.clear();
        self.external.clear();
        self.dents.clear();
        let ranges = std::array::from_fn(|class| {
            let start = self.packed.len() as u32;
            for t in &self.tagged {
                if t.class == class {
                    self.packed.push(t.pose);
                    self.external.push(t.external);
                    self.dents.push(t.dents);
                    if collect_formed && CLASSES[class] == FourWheelClass::Sedan {
                        self.formed.push(crate::formed_sedan::Instance {
                            dents:t.dents,
                            id: t.id,
                            pose: t.pose,
                            physical: t.pose.roll[3] < 0.,
                            occupied: t.occupied,
                            forward_speed: t.forward_speed,
                        });
                    }
                }
            }
            start..self.packed.len() as u32
        });
        Ok((status, ranges))
    }
    fn commit(&mut self, status: Status, ranges: [Range<u32>; CLASSES.len()], camera: CameraUniform) {
        self.sequence += 1;
        self.pending = false;
        std::mem::swap(&mut self.history, &mut self.next_history);
        self.status = status;
        self.ranges = ranges;
        self.camera = Some(camera);
    }
    fn history_index(&self, id: CityActorId) -> Option<usize> {
        self.history.binary_search_by_key(&id.slot(), |h| h.id.slot()).ok()
            .filter(|&i| self.history[i].id == id)
    }
    fn retained(&self, id: CityActorId) -> Option<&History> {
        self.history_index(id)
            .map(|n| &self.history[n])
    }

    /// Stopped logical cars can number in the thousands. Both lists are
    /// already sorted at publication. Retained wheel motion alone never
    /// authorizes a light for a missing or recycled body.
    fn light_history(&self, id: CityActorId, class: FourWheelClass) -> Result<Option<&History>> {
        if self.ids.binary_search(&id.encoded()).is_err() {
            return Ok(None);
        }
        let row = self.retained(id).context("current light body history absent")?;
        ensure!(row.class == class, "vehicle light class/identity changed");
        Ok(Some(row))
    }

    fn publish_formed(&mut self, sedan: bool, coupe: bool, street: bool) {
        self.formed_active = sedan && !self.formed.is_empty();
        self.formed_coupe_active = coupe && street && !self.ranges[4].is_empty();
    }
    fn clear_formed_coupe(&mut self) {
        self.formed_coupe_active = false;
    }
    fn clear_draws(&mut self) {
        self.formed_active = false;
        self.formed_coupe_active = false;
        self.formed.clear();
        self.cockpit = None;
        self.pending = false;
        self.status = Status::default();
        self.ranges = std::array::from_fn(|_| 0..0);
        self.camera = None;
        self.player = None;
        for h in &mut self.history {
            h.near = false;
        }
    }
    /// Called only when the host publishes a genuinely new actor namespace.
    /// A far-only update in the same scene keeps its visual history instead.
    fn reset_scene(&mut self) {
        self.clear_draws();
        self.formed_coupe_active = false;
        self.history.clear();
        self.next_history.clear();
        self.ids.clear();
        self.far.clear();
        self.impacts.clear();
        self.tagged.clear();
        self.packed.clear();
        self.external.clear();
        self.dents.clear();
    }
    fn cpu_bytes(&self) -> usize {
        size_of::<Self>()
            + (self.history.capacity() + self.next_history.capacity()) * size_of::<History>()
            + self.ids.capacity() * 8
            + self.far.capacity() * size_of::<super::Instance>() + self.impacts.capacity()*size_of::<(u16,u16)>()
            + self.tagged.capacity() * size_of::<Tagged>()
            + self.packed.capacity() * INSTANCE_BYTES
            + self.external.capacity()*size_of::<crate::hatch::ExternalWheels>()
            + self.dents.capacity()*size_of::<dents::Dents>()
            + self.formed.capacity() * size_of::<crate::formed_sedan::Instance>()
    }
}
fn actual_wheels(motion:&mut HatchMotion,external:Option<sop_core::driving::ExternalMotion>,position:[f64;2],heading:f64,steering:f64,travel:[f64;4])->Result<(crate::hatch::HatchWheels,crate::hatch::ExternalWheels)>{
    if let Some(e)=external{
        let wheels=motion.external(position,steering,e.wheel_rotation[0])?;
        let offset=motion.external_offset().unwrap();
        let actual=crate::hatch::ExternalWheels::from_readback(e.wheel_rotation.map(|r|r-offset),travel,e.wheel_steering)?;
        Ok((wheels,actual))
    }else{Ok((motion.update(position,heading,steering,travel)?,Default::default()))}
}
pub(super) fn replace(s: &mut String, old: &str, new: &str) -> Result<()> {
    ensure!(
        s.matches(old).count() == 1,
        "near car shader contract moved: {old}"
    );
    *s = s.replacen(old, new, 1);
    Ok(())
}
pub fn shader(profile: Option<SourceProfile>) -> Result<String> {
    let mut s = street_finish(chassis_shader(profile)?)?;
    super::kit::shader(&mut s, profile.is_some())?;
    Ok(s)
}
/// Apply the same material pass to the dedicated player hatch and traffic.
pub(crate) fn street_finish(mut s: String) -> Result<String> {
    // Keep the original local tyre coordinates through roll, steer and dents.
    // The fractional material tags are constant across each formed triangle.
    crate::car_environment::output_field(&mut s, "@location(8) street:vec4<f32>")?;
    replace(
        &mut s,
        "var out:Output;",
        "var out:Output;out.street=vec4(position.xy,normal.x,round(fract(painted)*16.));",
    )?;
    replace(
        &mut s,
        "p=axle+bent+roll_wheel",
        "if hinge.z>= -1. {out.street=vec4((position-axle)/axle.y,-1.);}\n  p=axle+bent+roll_wheel",
    )?;
    replace(
        &mut s,
        "var plate_color=vec3(1.);",
        "var plate_color=vec3(1.);let surface=street_opaque(in);",
    )?;
    replace(
        &mut s,
        "in,front,plate_color,in.coat",
        "surface,front,plate_color,surface.coat",
    )?;
    let glazing = "fn fs_glazing(in:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{";
    replace(&mut s, glazing, &format!("{glazing}let glass=street_glazing(in);"))?;
    replace(&mut s, "in,front,vec3(1.),1.", "in,front,glass.rgb,1.")?;
    replace(&mut s, "select(.7,1.,in.lit< -1.5)", "glass.a")?;
    let finish = include_str!("near/finish.wgsl");
    if !s.contains("wear_local=position;") {
        s.push_str(finish);
        return Ok(s);
    }
    // Lit profiles know the unmoved local position, so each substance can have its
    // own grain, wear and roughness. `along` turns local relief into the world.
    crate::car_environment::output_field(&mut s, "@location(9) @interpolate(flat) along:vec2<f32>")?;
    replace(&mut s, "out.wear_original=color;", "out.wear_original=color;out.along=normalize(car.model[0].xz);")?;
    replace(&mut s, "+coat*car_coat(", "+street_sheen(n,v,cloud)+coat*car_coat(")?;
    s.push_str(&finish.replace("fn street_opaque(", "fn street_shape("));
    s.push_str(include_str!("near/materials.wgsl"));
    Ok(s)
}
/// The formed coupe has a separate fragment shader and its own material codes.
pub(crate) fn chassis_shader(profile: Option<SourceProfile>) -> Result<String> {
    let mut s=shader_without_dents(profile)?;
    s.push_str(dents::WGSL);
    replace(&mut s,"var p=position;var n=normal;var out:Output;","var p=position;var n=normal;var out:Output;\n if hinge.z>=0. {n=dent_normal(p,n,instance);p+=dent_move(p,instance);}")?;
    replace(&mut s,"p=axle+roll_wheel", "n=dent_normal(axle,n,instance);let bent=dent_wheel(axle,instance);\n  p=axle+bent+roll_wheel")?;
    // Source profiles: car.ts carCoat with the car's kind of area (paint.w).
    if profile.is_some() {
        s = crate::car_environment::hatch_family(&s, "car.paint.w")?;
    }
    Ok(s)
}
fn shader_without_dents(profile: Option<SourceProfile>) -> Result<String> {
    let mut s = match profile {
        None => include_str!("../../../../shaders/hatch.wgsl").to_owned(),
        Some(SourceProfile::BaseLightingNoPost) => source_shaders::shader(Family::Hatch)?,
        Some(SourceProfile::BaseLightingAtmosphereNoPost) => {
            source_shaders::atmosphere_shader(Family::Hatch)?
        }
    };
    s=crate::hatch::external_wheel_shader(&s)?;
    replace(&mut s,"@group(1) @binding(3) var<uniform> external_wheels:ExternalWheels;","@group(1) @binding(1) var<storage,read> actual_wheels_bank:array<ExternalWheels>;")?;
    s=s.replace("external_wheels.values","actual_wheels.values");
    replace(
        &mut s,
        "@group(1) @binding(0) var<uniform> car:Hatch;",
        "@group(1) @binding(0) var<storage,read> cars:array<Hatch>;",
    )?;
    replace(
        &mut s,
        "@group(1) @binding(1) var registration",
        "@group(2) @binding(0) var registration",
    )?;
    replace(
        &mut s,
        "@group(1) @binding(2) var registration_sampler",
        "@group(2) @binding(1) var registration_sampler",
    )?;
    replace(
        &mut s,
        "fn swing(p:vec2<f32>, tag:f32)",
        "fn swing(p:vec2<f32>, tag:f32, doors:vec4<f32>)",
    )?;
    s = s.replace("car.doors.", "doors.");
    replace(
        &mut s,
        "fn roll_wheel(p:vec3<f32>,hinge:vec3<f32>)",
        "fn roll_wheel(p:vec3<f32>,hinge:vec3<f32>,roll:vec4<f32>,actual_wheels:ExternalWheels)",
    )?;
    let start = s.find("fn roll_wheel").unwrap();
    let end = s.find("fn wheel_level").unwrap();
    let chunk = s[start..end].replace("car.roll.", "roll.");
    s.replace_range(start..end, &chunk);
    replace(
        &mut s,
        "fn wheel_level(p:vec3<f32>)->vec3<f32> {return p+2.*cross(car.level.xyz,cross(car.level.xyz,p)+car.level.w*p);}",
        "fn wheel_level(p:vec3<f32>,level:vec4<f32>)->vec3<f32> {return p+2.*cross(level.xyz,cross(level.xyz,p)+level.w*p);}",
    )?;
    replace(
        &mut s,
        "@location(6) painted:f32)->Output {",
        "@location(6) painted:f32,@builtin(instance_index) instance:u32)->Output {\n let car=cars[instance]; let actual_wheels=actual_wheels_bank[instance];",
    )?;
    s = s
        .replace(
            "roll_wheel(p-axle,hinge)",
            "roll_wheel(p-axle,hinge,car.roll,actual_wheels)",
        )
        .replace("roll_wheel(n,hinge)", "roll_wheel(n,hinge,car.roll,actual_wheels)")
        .replace("wheel_level(p-pivot)", "wheel_level(p-pivot,car.level)")
        .replace("wheel_level(n)", "wheel_level(n,car.level)");
    s = s
        .replace(
            "swing(p.xz-hinge.xy,hinge.z)",
            "swing(p.xz-hinge.xy,hinge.z,car.doors)",
        )
        .replace("swing(n.xz,hinge.z)", "swing(n.xz,hinge.z,car.doors)");
    Ok(s)
}
pub fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTR: [wgpu::VertexAttribute; 5] =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,5=>Float32x3,6=>Float32];
    wgpu::VertexBufferLayout {
        array_stride: 52,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTR,
    }
}
fn validate_dent_limits(l:&wgpu::Limits)->Result<()> {
    let rows=(MAX_INSTANCES*size_of::<dents::Dents>())as u64;
    ensure!(l.max_storage_buffers_per_shader_stage>=3 && l.max_storage_buffer_binding_size>=rows && l.max_buffer_size>=rows,"near Hatch Source blow storage limits");Ok(())
}
pub fn validate_limits(l: &wgpu::Limits) -> Result<()> {
    validate_limits_mode(l,crate::road_pose::Mode::Storage)
}
pub(crate) fn validate_limits_mode(l:&wgpu::Limits,mode:crate::road_pose::Mode)->Result<()>{
    ensure!(
        (mode==crate::road_pose::Mode::UintTexture||l.max_storage_buffers_per_shader_stage >= 2
            && l.max_storage_buffer_binding_size >= (MAX_INSTANCES * INSTANCE_BYTES) as u64
            && l.max_buffer_size >= (MAX_INSTANCES * INSTANCE_BYTES) as u64)
            && l.max_vertex_attributes >= 7
            && l.max_vertex_buffers >= 1
            && l.max_vertex_buffer_array_stride >= 52
            && l.max_bind_groups >= 3
            && l.max_sampled_textures_per_shader_stage >= 2
            && l.max_samplers_per_shader_stage >= 2
            && l.max_inter_stage_shader_variables
                > crate::source_wear::ORIGINAL_LOCATION,
        "near car storage/vertex limits"
    );
    Ok(())
}
struct Body {
    fitted:Option<sop_world::models::headlights::Mount>,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    opaque: Range<u32>,
    glazing: Range<u32>,
    /// The end of `opaque`: all that a car with its own formed body takes from here.
    kit: Range<u32>,
    /// Metal and glass of the older body some cars of the class wear.
    old: Option<[Range<u32>; 2]>,
}
impl Body {
    fn range(&self, glazing: bool, replaced: bool) -> Range<u32> {
        match (glazing, replaced) {
            (false, false) => self.opaque.clone(),
            (false, true) => self.kit.clone(),
            (true, false) => self.glazing.clone(),
            (true, true) => 0..0,
        }
    }
}
struct Scene {
    token: Arc<()>,
    profile: SourceProfile,
    samples: u32,
}
pub struct ReadyNearCityCars {
    token: Arc<()>,
    cabins: [Vec<f64>; CLASSES.len()],
    owner: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Option<Scene>,
    bodies: Vec<Body>,
    mounts: [[f64; 16]; CLASSES.len()],
    instances: crate::road_pose::Bank,
    external:crate::road_pose::Bank,
    dents:crate::road_pose::Bank,
    pose_layout: wgpu::BindGroupLayout,
    bind: wgpu::BindGroup,
    material: wgpu::BindGroup,
    registration: wgpu::Texture,
    registration_bytes: u64,
    legacy: [crate::sun_shadows::Pipeline; 2],
    source: Option<[crate::sun_shadows::Pipeline; 2]>,
    frame: Frame,
    /// The car environment whose views the material group embeds.
    environment: Arc<()>,
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) probe_sampling:Option<Arc<crate::car_probe::Sampling>>,
}
impl ReadyNearCityCars {
    pub(super) fn model_identity(&self)->&ModelIdentity{&self.owner}
    pub(super) fn preflight_selection(&self,camera:Camera,view:NearView,candidates:impl IntoIterator<Item=super::capacity::Selection>,player:Option<&player::DrivenInstance>)->Result<()>{
        self.frame.preflight_selection(camera,view,candidates,player)
    }
    pub(super) fn logical_capacity(&self)->usize{self.frame.ids.capacity()}
    pub(super) fn logical_retained_cpu_bytes(&self)->usize{
        (self.frame.history.capacity()+self.frame.next_history.capacity())*size_of::<History>()
            +self.frame.ids.capacity()*size_of::<u64>()+self.frame.far.capacity()*size_of::<super::Instance>()+self.frame.impacts.capacity()*size_of::<(u16,u16)>()
    }
    pub(super) fn install_logical(&mut self,next:LogicalCapacity)->Result<()>{self.frame.install_logical(next)}
    /// Maximum one publication's mutable Queue payload; geometry/images are immutable.
    pub(crate) fn queue_bytes(&self)->u64{self.instances.buffer_bytes()+self.instances.texture_bytes()+self.external.buffer_bytes()+self.external.texture_bytes()+self.dents.buffer_bytes()+self.dents.texture_bytes()}
    /// Read-only shared pose resources for an additional complete source body.
    /// The caller must retain/check `token()` and use the published class range.
    pub(crate) fn formed_pose_resources(
        &self,
    ) -> (&wgpu::BindGroupLayout, &wgpu::BindGroup, &[Range<u32>; CLASSES.len()]) {
        (&self.pose_layout, &self.bind, &self.frame.ranges)
    }
    pub(crate) fn cockpit_id(&self) -> Option<CityActorId> {
        self.frame.cockpit
    }
    pub(crate) fn cockpit_row(&self,class:FourWheelClass)->Option<u32>{self.frame.cockpit.and_then(|id|self.frame.tagged.iter().position(|t|t.id==id&&CLASSES[t.class]==class)).map(|n|n as u32)}
    pub(crate) fn cockpit_near_body(&self)->bool {self.frame.cockpit.is_some_and(|id|self.frame.tagged.iter().any(|t|t.id==id&&CLASSES[t.class]!=FourWheelClass::Sedan))}
    pub(crate) fn cockpit_proven(&self, id: CityActorId) -> bool {
        self.frame.cockpit == Some(id)
            && self.frame.player == Some(id)
            && (self.frame.formed_active || self.cockpit_near_body())
            && self.frame.status.near > 0
    }
    pub(crate) fn token(&self) -> &Arc<()> {
        &self.token
    }
    pub(crate) fn enable_formed(&mut self) -> Result<()> {
        self.frame.formed.clear();
        self.frame.formed.try_reserve_exact(MAX_INSTANCES)?;
        Ok(())
    }
    pub(crate) fn clear_formed(&mut self) {
        self.frame.formed_active = false;
        self.frame.formed.clear();
        self.frame.cockpit = None;
    }
    pub(crate) fn formed_coupe_active(&self) -> bool {
        self.frame.formed_coupe_active
    }
    pub(crate) fn clear_formed_coupe(&mut self) {
        self.frame.clear_formed_coupe();
    }
    pub(crate) fn clear_draws(&mut self) {
        self.frame.clear_draws();
    }
    pub fn owns(&self, s: &PreparedNearTraffic) -> bool {
        s.owns(&self.owner)
    }
    pub fn buffer_bytes(&self) -> u64 {
        self.instances.buffer_bytes()+self.external.buffer_bytes()+self.dents.buffer_bytes()
            + self
                .bodies
                .iter()
                .map(|b| b.vertices.size() + b.indices.size())
                .sum::<u64>()
    }
    pub fn pose_texture_bytes(&self)->u64{self.instances.texture_bytes()+self.external.texture_bytes()+self.dents.texture_bytes()}
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>() - size_of::<Frame>()
            + self.frame.cpu_bytes()
            + self.bodies.capacity() * size_of::<Body>()
            + self.cabins.iter().map(|c| c.capacity() * 8).sum::<usize>()
    }
    pub(crate) fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner) && self.generation == r.source_generation,
            "near car renderer/generation mismatch"
        );
        match (&self.scene, &r.source_scene) {
            (Some(ours), Some(scene)) => {
                r.check_source_owner(scene)?;
                ensure!(
                    Arc::ptr_eq(&ours.token, scene.city_token())
                        && ours.profile == scene.profile()
                        && ours.samples == scene.sample_count(),
                    "near car source profile/scene mismatch"
                );
            }
            (None, None) => {}
            _ => anyhow::bail!("near car profile changed; prepare bank again"),
        }
        let hatch = r
            .hatch
            .as_ref()
            .context("near car registration atlas owner removed")?;
        ensure!(
            hatch.registration_resources().0 == &self.registration,
            "near car registration atlas replaced"
        );
        ensure!(
            Arc::ptr_eq(&r.car_environment()?.token, &self.environment),
            "near car environment replaced"
        );
        Ok(())
    }
    /// Each body with its indices and the rows that wear it.
    fn runs(&self, source: bool, glazing: bool) -> impl Iterator<Item = (&Body, Range<u32>, Range<u32>)> {
        self.bodies.iter().zip(&self.frame.ranges).enumerate().flat_map(move |(class, (b, rows))| {
            let main = b.range(glazing, self.frame.replaces_body(class, source));
            let old = b.old.as_ref().map_or(0..0, |o| o[usize::from(glazing)].clone());
            // Rows follow `tagged`, which is sorted by class and then by age.
            let turn = if old.is_empty() {
                rows.end
            } else {
                (self.frame.tagged.partition_point(|t| (t.class, t.old()) < (class, true)) as u32).clamp(rows.start, rows.end)
            };
            [(b, main, rows.start..turn), (b, old, turn..rows.end)]
        }).filter(|(_, range, rows)| !range.is_empty() && !rows.is_empty())
    }
    pub(crate) fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        s: &mut DrawStats,
        source: bool,
        glazing: bool,
    ) {
        if self.frame.status.near == 0 {
            return;
        }
        let pipeline = if source {
            &self.source.as_ref().unwrap()[usize::from(glazing)]
        } else {
            &self.legacy[usize::from(glazing)]
        };
        p.set_pipeline(pipeline);
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, &self.material, &[]);
        for (b, range, instances) in self.runs(source, glazing) {
            let instances = &instances;
            p.set_vertex_buffer(0, b.vertices.slice(..));
            p.set_index_buffer(b.indices.slice(..), wgpu::IndexFormat::Uint32);
            // Hide only the actual occupied ordinary body glazing in Eye; retain the
            // cabin and every other actor, without another binding or draw bank.
            let own=glazing.then_some(self.frame.cockpit).flatten().and_then(|id|self.frame.tagged.iter().position(|t|t.id==id&&CLASSES[t.class]!=FourWheelClass::Sedan)).map(|n|n as u32).filter(|n|instances.contains(n));
            let spans=glazing_spans(instances.clone(),own);
            for span in spans {if span.is_empty(){continue;}
                p.draw_indexed(range.clone(),0,span.clone());s.actor_draws+=1;s.near_city_car_draws+=1;
                s.triangles+=u64::from(range.end-range.start)*u64::from(span.end-span.start)/3;
            }
        }
        if !glazing {
            s.near_city_car_instances += self.frame.status.near as u64;
        }
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        s: &mut DrawStats,
        source: bool,
        glazing: bool,
    ) {
        if self.frame.status.near == 0 {
            return;
        }
        let pipeline = if source {
            &self.source.as_ref().unwrap()[usize::from(glazing)]
        } else {
            &self.legacy[usize::from(glazing)]
        };
        p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(pipeline));
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, &self.material, &[]);
        for (b, range, instances) in self.runs(source, glazing) {
            let instances = &instances;
            p.set_vertex_buffer(0, b.vertices.slice(..));
            p.set_index_buffer(b.indices.slice(..), wgpu::IndexFormat::Uint32);
            // Hide only the actual occupied ordinary body glazing in Eye; retain the
            // cabin and every other actor, without another binding or draw bank.
                        let spans=glazing_spans(instances.clone(),None);
            for span in spans {if span.is_empty(){continue;}
                p.draw_indexed(range.clone(),0,span.clone());s.actor_draws+=1;s.near_city_car_draws+=1;
                s.triangles+=u64::from(range.end-range.start)*u64::from(span.end-span.start)/3;
            }
        }
        if !glazing {
            s.near_city_car_instances += self.frame.status.near as u64;
        }
    }
}
pub(crate) fn glazing_spans(instances:Range<u32>,own:Option<u32>)->[Range<u32>;2]{own.filter(|n|instances.contains(n)).map_or([instances.clone(),0..0],|n|[instances.start..n,n+1..instances.end])}
// Modules and layouts are set up on the owner. Compile both pairs on
// the same bounded queue, with one shadow cache per lighting layout.
fn fleet<T: wgpu::WasmNotSendSync, F: Fn(usize) -> T + wgpu::WasmNotSync>(
    r: &Renderer,
    legacy: F,
    scene: Option<F>,
) -> ([T; 2], Option<[T; 2]>, Vec<impl Future<Output = Result<()>> + use<T, F>>) {
    use crate::antialiasing::street_variants;
    if let Some(scene) = scene {
        let ([a, b, c, d], checks) = street_variants::prepare(
            r,
            |i| if i < 2 { legacy(i) } else { scene(i - 2) },
            street_variants::pop,
        );
        ([a, b], Some([c, d]), checks)
    } else {
        let (passes, checks) = street_variants::prepare(r, legacy, street_variants::pop);
        (passes, None, checks)
    }
}

fn pipelines<'a>(
    r: &'a Renderer,
    code: String,
    pose: &wgpu::BindGroupLayout,
    material: &wgpu::BindGroupLayout,
    shared: Option<&wgpu::BindGroupLayout>,
    samples: u32,
) -> impl Fn(usize) -> crate::sun_shadows::Pipeline + use<'a> {
    let mut groups = vec![Some(&r.camera_layout), Some(pose), Some(material)];
    if let Some(s) = shared {
        groups.push(Some(s));
    }
    let layout = r
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("source near car shared instance/atlas"),
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
    let shader = r.create_car_shader(wgpu::ShaderModuleDescriptor {
        label: Some("source near traffic instanced hatch material"),
        source: wgpu::ShaderSource::Wgsl(code.into()),
    });
    let scene = shared.is_some();
    let body_depth = std::sync::OnceLock::new();
    move |slot| {
        let glass = slot == 1;
        crate::sun_shadows::Pipeline::vehicle(&r.device,&wgpu::RenderPipelineDescriptor {
                label: Some("retained actual near ordinary car"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(vertex_layout())],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(if glass { "fs_glazing" } else { "fs_opaque" }),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: if scene {
                            SCENE_FORMAT
                        } else {
                            r.format
                        },
                        blend: glass.then_some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(!glass),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            }, Some(&body_depth))
    }
}
impl Renderer {
    pub fn take_retiring_city_motion(&mut self) -> Option<MotionHistory> {
        let frame = &mut self.near_city_cars.as_mut()?.frame;
        (!frame.history.is_empty()).then(|| MotionHistory(std::mem::take(&mut frame.history)))
    }
    pub fn recover_city_motion(&mut self, saved: &MotionHistory) -> Result<()> {
        let frame = &mut self.near_city_cars.as_mut().context("missing recovered near car bank")?.frame;
        ensure!(frame.sequence == 0 && !frame.pending && frame.history.is_empty(),
            "recovered city motion requires an unused frame");
        ensure!(saved.0.len() <= frame.history.capacity() && saved.0.len() <= frame.next_history.capacity(),
            "recovered city motion exceeds paid logical capacity");
        frame.history.extend_from_slice(&saved.0);
        Ok(())
    }
    /// Discard actor-ID and picture history at a committed scene replacement.
    /// Model buffers and all prepaid vector capacities stay resident. Do not
    /// call during candidate preparation/cancellation or same-scene recovery.
    pub fn reset_city_car_scene(&mut self) {
        #[cfg(windows)]
        self.nr_reset_scene();
        #[cfg(not(target_arch="wasm32"))]
        self.reset_car_probe();
        self.clear_car_shade();
        self.clear_light_fx_scene();
        if let Some(near) = &mut self.near_city_cars {
            near.frame.reset_scene();
        }
        if let Some(far) = &mut self.city_cars {
            far.frame.scratch.clear();
            far.frame.packed.clear();
            far.frame.ranges = std::array::from_fn(|_| std::array::from_fn(|_| 0..0));
            far.frame.shadow_ranges = std::array::from_fn(|_| std::array::from_fn(|_| 0..0));
            far.frame.camera = None;
            far.frame.status = super::Status::default();
        }
        if let Some(drivers) = &mut self.near_city_drivers {
            drivers.clear_draws();
        }
        self.clear_formed_sedan_draws();
        self.clear_formed_coupe_draws();
    }
    pub async fn prepare_near_city_cars(
        &self,
        s: &PreparedNearTraffic,
    ) -> Result<ReadyNearCityCars> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let mode=crate::road_pose::Mode::for_renderer(self);
        validate_limits_mode(&self.device.limits(),mode)?;
        if mode==crate::road_pose::Mode::Storage{validate_dent_limits(&self.device.limits())?;}
        ensure!(
            self.city_cars.is_some() && s.bodies().len() == CLASSES.len(),
            "near car original far bank/all classes required"
        );
        ensure!(
            (s.bytes() + MAX_INSTANCES * (INSTANCE_BYTES+size_of::<crate::hatch::ExternalWheels>()+size_of::<dents::Dents>())) as u64 <= MAX_GPU_BYTES,
            "near car GPU byte budget"
        );
        for b in s.bodies() {
            ensure!(
                b.vertices.len() * size_of::<NearTrafficVertex>()
                    <= self.device.limits().max_buffer_size as usize
                    && b.indices.len() * 4 <= self.device.limits().max_buffer_size as usize,
                "near car individual GPU buffer limit"
            );
        }
        let scene = self.source_scene.as_ref().map(|s| Scene {
            token: s.city_token().clone(),
            profile: s.profile(),
            samples: s.sample_count(),
        });
        if let Some(s) = &self.source_scene {
            self.check_source_owner(s)?;
        }
        let shared = if let Some(s) = &scene {
            let light = self
                .shared_lighting
                .as_ref()
                .context("near car shared light missing")?;
            Some(
                if s.profile == SourceProfile::BaseLightingAtmosphereNoPost {
                    &self
                        .shared_atmosphere
                        .as_ref()
                        .context("near car atmosphere missing")?
                        .layout
                } else {
                    light.layout()
                },
            )
        } else {
            None
        };
        let hatch = self
            .hatch
            .as_ref()
            .context("near car actual registration atlas not prepared")?;
        let (texture, sampler, registration_bytes) = hatch.registration_resources();
        let legacy_code = crate::road_pose::near(shader(None)?,mode)?;
        let source_code = scene
            .as_ref()
            .map(|s| crate::road_pose::near(shader(Some(s.profile))?,mode))
            .transpose()?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let pose_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("near traffic shared source pose storage"),
                entries: &formed_pose_layout_entries(mode),
            });
        let material_layout =
            self.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("near traffic shared existing registration atlas"),
                    entries: &self.car_environment()?.material_layout_entries(&[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                    ]),
                });
        let environment = self.car_environment()?;
        let instances=crate::road_pose::Bank::new(&self.device,"near actual source poses",(MAX_INSTANCES*INSTANCE_BYTES)as u64,mode)?;
        let external=crate::road_pose::Bank::new(&self.device,"near actual four-wheel readback",(MAX_INSTANCES*size_of::<crate::hatch::ExternalWheels>())as u64,mode)?;
        let dents=crate::road_pose::Bank::new(&self.device,"near actual blow rows",(MAX_INSTANCES*size_of::<dents::Dents>())as u64,mode)?;

        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("one near traffic pose binding"),
            layout: &pose_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: instances.binding(),
            },wgpu::BindGroupEntry{binding:1,resource:external.binding()},wgpu::BindGroupEntry{binding:2,resource:dents.binding()}],
        });
        let view = texture.create_view(&Default::default());

        let material = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("one near traffic plate + car environment binding"),
            layout: &material_layout,
            entries: &environment.binding_entries(&[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ]),
        });
        let bodies = s
            .bodies()
            .iter()
            .enumerate()
            .map(|(slot,b)| Body {
                fitted:s.fitted(slot),
                vertices: self
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("actual source near class vertices"),
                        contents: bytemuck::cast_slice(&b.vertices),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
                indices: self
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("actual source near class indices"),
                        contents: bytemuck::cast_slice(&b.indices),
                        usage: wgpu::BufferUsages::INDEX,
                    }),
                opaque: b
                    .draws
                    .iter()
                    .find(|d| d.surface == Surface::Opaque)
                    .unwrap()
                    .indices
                    .clone(),
                glazing: b
                    .draws
                    .iter()
                    .find(|d| d.surface == Surface::Glazing)
                    .unwrap()
                    .indices
                    .clone(),
                kit: b.kit.clone(),
                old: b.old.clone(),
            })
            .collect();
        let (legacy, source, body_workers) = fleet(
            self,
            pipelines(self, legacy_code, &pose_layout, &material_layout, None, 1),
            source_code.map(|code| pipelines(
                self, code, &pose_layout, &material_layout, shared, scene.as_ref().unwrap().samples,
            )),
        );
        let validation = validation.pop();
        let oom = oom.pop();
        let submission = self.queue.submit([]);
        crate::gpu_ready::wait(&self.device, &self.queue, submission,
            &self.device_loss, &self.lighting_owner, std::time::Duration::from_secs(30),
            "Source complete traffic bank acknowledgement").await?;
        let validation = validation.await;
        let oom = oom.await;
        for checked in body_workers {
            checked.await?;
        }
        if let Some(e) = validation.or(oom) {
            anyhow::bail!("near traffic complete GPU preparation: {e}");
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let ready = ReadyNearCityCars {
            token: Arc::new(()),
            cabins: std::array::from_fn(|i| s.get(CLASSES[i]).unwrap().cabin_layout.clone()),
            owner: s.identity(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene,
            bodies,
            mounts: std::array::from_fn(|i| s.get(CLASSES[i]).unwrap().wheel_mounts),
            instances,
            external,
            dents,
            pose_layout,
            bind,
            material,
            registration: texture.clone(),
            registration_bytes,
            legacy,
            source,
            frame: Frame::new(),
            environment: environment.token.clone(),
            #[cfg(not(target_arch="wasm32"))]
            probe_sampling:environment.probe_sampling(),
        };
        ready.check(self)?;
        Ok(ready)
    }
    pub fn install_near_city_cars(
        &mut self,
        ready: ReadyNearCityCars,
        s: &PreparedNearTraffic,
    ) -> Result<()> {
        ready.check(self)?;
        ensure!(ready.owns(s), "near traffic model owner mismatch");
        self.clear_formed_sedan();
        self.clear_formed_coupe();
        self.original_hatch_cockpit = false;
        self.near_city_cars = Some(ready);
        Ok(())
    }
    pub fn near_city_cars_owns(&self,source:&PreparedNearTraffic)->bool{self.near_city_cars.as_ref().is_some_and(|c|c.owns(source)&&c.check(self).is_ok())}
    pub fn near_city_cars_ready(&self) -> bool {
        self.near_city_cars
            .as_ref()
            .is_some_and(|c| c.check(self).is_ok())
    }
    /// Actual current accepted cohort/LOD, including formed-family identity.
    /// A retained old wheel history is NOT sufficient to authorize a light.
    /// Readonly: the committed near/far city body frame publishes this exact
    /// City ID, and its row sits at exactly `model` (Source CarPool.matrixOf).
    /// Far rows carry no identity; the id must still be in the committed ids.
    pub fn near_city_body_drawn(&self, id: CityActorId, model: [[f32; 4]; 4]) -> Result<bool> {
        let Some(n) = &self.near_city_cars else {
            return Ok(false);
        };
        n.check(self)?;
        let f = &n.frame;
        Ok(!f.pending
            && f.ids.binary_search(&id.encoded()).is_ok()
            && (f.tagged.iter().any(|t| t.id == id && t.pose.model == model)
                || f.far.iter().any(|i| i.model == model)))
    }
    pub fn city_light_picture(
        &self,
        id: CityActorId,
        class: FourWheelClass,
    ) -> Result<Option<(bool, Option<sop_world::models::headlights::Mount>)>> {
        let Some(n) = &self.near_city_cars else {
            return Ok(None);
        };
        n.check(self)?;
        let Some(h) = n.frame.light_history(id, class)? else {
            return Ok(None);
        };
        if h.near && class == FourWheelClass::Sedan && n.frame.formed_active {
            let f = self
                .formed_sedan
                .as_ref()
                .context("current formed light body missing")?;
            f.check(self)?;
            return Ok(Some((true, Some(f.headlamp()?))));
        }
        if h.near && class == FourWheelClass::Coupe && n.frame.formed_coupe_active {
            let f = self
                .formed_coupe
                .as_ref()
                .context("current formed Coupe light body missing")?;
            f.check(self)?;
            return Ok(Some((
                true,
                Some(sop_world::models::headlights::Mount::fitted(
                    f.source.provenance.headlamp,
                )?),
            )));
        }
        if h.near && let Some(mount)=n.bodies[super::class_index(class)?].fitted {
            return Ok(Some((true,Some(mount))));
        }
        Ok(Some((false, None)))
    }
    pub fn near_city_car_status(&self) -> Option<Status> {
        self.near_city_cars.as_ref().map(|c| c.frame.status)
    }
    pub fn retained_near_city_car_buffer_bytes(&self) -> u64 {
        self.near_city_cars
            .as_ref()
            .map_or(0, ReadyNearCityCars::buffer_bytes)
    }
    /// Shared source atlas is already charged to foreground while it owns it.
    pub fn retained_near_city_car_texture_bytes(&self) -> u64 {
        self.near_city_cars.as_ref().map_or(0, |c| {
            c.pose_texture_bytes()+if self
                .hatch
                .as_ref()
                .is_some_and(|h| h.registration_resources().0 == &c.registration)
            {
                0
            } else {
                c.registration_bytes
            }
        })
    }
    pub fn retained_near_city_car_pose_texture_bytes(&self)->u64{self.near_city_cars.as_ref().map_or(0,|c|c.pose_texture_bytes())}
    pub fn retained_near_city_car_cpu_bytes(&self) -> usize {
        self.near_city_cars
            .as_ref()
            .map_or(0, ReadyNearCityCars::retained_cpu_bytes)
    }
    pub fn update_city_cars_with_near(
        &mut self,
        camera: Camera,
        aspect: f32,
        view: NearView,
        instances: &[Instance],
    ) -> Result<()> {
        self.update_city_cars_with_player(camera, aspect, view, instances, None)
    }
    pub fn update_city_cars_with_player(
        &mut self,
        camera: Camera,
        aspect: f32,
        view: NearView,
        instances: &[Instance],
        player: Option<&player::DrivenInstance>,
    ) -> Result<()> {
        ensure!(
            self.formed_sedan.is_none() && self.formed_coupe.is_none(),
            "installed formed family requires explicit actual batch weather"
        );
        self.update_city_cars_batch(camera, aspect, view, instances, player, None)
            .map(|_| ())
    }
    pub fn update_city_cars_with_player_and_weather(
        &mut self,
        camera: Camera,
        aspect: f32,
        view: NearView,
        instances: &[Instance],
        player: Option<&player::DrivenInstance>,
        weather: crate::formed_sedan::Weather,
    ) -> Result<Status> {
        self.update_city_cars_batch(camera, aspect, view, instances, player, Some(weather))
    }
    fn update_city_cars_batch(
        &mut self,
        camera: Camera,
        aspect: f32,
        view: NearView,
        instances: &[Instance],
        player: Option<&player::DrivenInstance>,
        weather: Option<crate::formed_sedan::Weather>,
    ) -> Result<Status> {
        self.near_city_cars
            .as_ref()
            .context("near traffic not prepared")?
            .check(self)?;
        if view.cockpit.is_some() {
            ensure!(
                !self.original_hatch_cockpit,
                "simultaneous original/city cockpit selection"
            );
            ensure!(
                self.formed_sedan.is_some() || player.is_some_and(|p|p.input.class.ordinary()&&p.input.class!=FourWheelClass::Sedan),
                "Sedan cockpit requires its actual formed family"
            );
            player
                .context("city cockpit requires actual controlled packet")?
                .check_cockpit(view)?;
        }
        let formed_frame = if let Some(installed) = &self.formed_sedan {
            installed.check(self)?;
            let w = weather.context("formed actual weather missing")?;
            Some(crate::formed_sedan::Frame::new(
                camera,
                aspect,
                w.wet(),
                w.snow(),
            )?)
        } else {
            None
        };
        let coupe_frame = if let Some(installed) = &self.formed_coupe {
            let frame = crate::formed_coupe::Frame::new(
                camera,
                aspect,
                weather.context("formed Coupe actual weather missing")?,
                1.,
            )?;
            installed
                .ready
                .prepare_frame(self, &installed.source, &frame)?;
            Some(frame)
        } else {
            None
        };
        let near = self.near_city_cars.as_mut().unwrap();
        if let Some(p) = player {
            ensure!(
                p.owner.same_asset(&near.owner),
                "controlled body model replaced"
            );
            let uniform = CameraUniform::new(camera, aspect);
            ensure!(
                uniform.view_projection == p.camera.view_projection
                    && uniform.eye == p.camera.eye
                    && p.view.street == view.street
                    && p.view.reach == view.reach
                    && p.view.cockpit == view.cockpit,
                "controlled packet camera/view mismatch"
            );
        }
        let far = self
            .city_cars
            .as_mut()
            .context("far traffic not prepared")?;
        let (status, ranges) = near.frame.prepare_with_player(
            camera,
            view,
            &near.mounts,
            instances,
            player,
            formed_frame.is_some(),
        )?;
        let staged = far.frame.stage(camera, aspect, &far.bounds, near.frame.far.iter().copied())?;
        if let Some(installed) = &mut self.formed_sedan {
            installed
                .ready
                .stage_instances_with_cockpit(&near.frame.formed, view.cockpit.filter(|_|player.is_some_and(|p|p.input.class==FourWheelClass::Sedan)))?;
        }
        self.device_loss.check_owner(&self.lighting_owner)?;
        // Every old/far/new cohort is complete before the first GPU write.
        let near_calls=near.instances.write(&self.queue,bytemuck::cast_slice(&near.frame.packed))
            +near.external.write(&self.queue,bytemuck::cast_slice(&near.frame.external))
            +near.dents.write(&self.queue,bytemuck::cast_slice(&near.frame.dents));
        let impact_bytes=far.impacts.publish(&self.queue,&mut far.frame.scratch,
            near.frame.impacts.iter().map(|&(slot,ordinal)|{
                let dents=if let Some(row)=instances.get(usize::from(ordinal)){
                    &row.wheel_picture.as_ref().expect("selected far body").dents
                }else{&player.expect("selected far player").input.dents};
                (usize::from(slot),dents)
            }));
        let far_bytes = far.frame.upload(&staged,&self.queue,&far.instances);
        let super::Staged {camera:cam, status:far_status, ranges:far_ranges,..}=staged;
        let formed_calls=if let (Some(installed), Some(frame)) = (&mut self.formed_sedan, formed_frame) {
            installed.ready.publish(&self.queue, frame)
        }else{0};
        let coupe_upload =
            if let (Some(installed), Some(frame)) = (&mut self.formed_coupe, coupe_frame) {
                installed.ready.publish(&self.queue, &frame)
            } else {
                0
            };
        if self.profiling {
            let mut u = self.uploads.lock().unwrap();
            u.0 += (near.frame.packed.len() * (INSTANCE_BYTES+size_of::<crate::hatch::ExternalWheels>()+size_of::<dents::Dents>())
                ) as u64 + far_bytes + impact_bytes;
            u.1 +=
                near_calls + u64::from(far_bytes>0)+u64::from(impact_bytes>0);
            if formed_frame.is_some() {
                u.0 += (near.frame.formed.len() * crate::formed_sedan::POSE_BYTES) as u64 + 16;
                u.1 += formed_calls;
            }
            u.0 += coupe_upload;
            u.1 += u64::from(coupe_upload > 0);
        }
        near.frame.commit(status, ranges, cam);
        near.frame.player = player.map(|p| p.id());
        near.frame.cockpit = view.cockpit;
        near.frame
            .publish_formed(formed_frame.is_some(), coupe_frame.is_some(), view.street);
        if let Some(drivers) = &mut self.near_city_drivers {
            drivers.clear_draws();
        }
        far.frame.camera = Some(cam);
        far.frame.status = far_status;
        far.frame.ranges = far_ranges;
        #[cfg(windows)]
        if self.dlss_nr.is_some() {
            let bounds = far.bounds;
            self.nr_actors(crate::dlss_nr::Group::Traffic,
                instances.iter().chain(player.map(|p| &p.instance)).filter_map(|i| {
                    let mut b = bounds[super::class_index(i.class).ok()?];
                    b[0][1] = b[0][1].max(0.025);
                    Some(crate::dlss_nr::Actor::new(i.id.encoded(), 0, i.model, b))
                }));
        }
        Ok(status)
    }
    pub(crate) fn check_near_city_cars_source(&self, camera: &CameraUniform) -> Result<()> {
        if let Some(c) = &self.near_city_cars {
            if c.frame.status.near == 0 {
                return Ok(());
            }
            c.check(self)?;
            ensure!(c.source.is_some(), "near traffic source bank not prepared");
            if c.frame.status.near > 0 {
                ensure!(
                    c.frame.camera.is_some_and(
                        |a| a.view_projection == camera.view_projection && a.eye == camera.eye
                    ),
                    "near traffic camera differs from packed frame"
                );
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    #[ignore = "requires DX12"]
    fn dx12_fleet_keeps_shadow_and_samples_local_to_each_pair() {
        use crate::test_device::{dx12, ready};
        let r = dx12();
        let validation = r.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = r.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None, entries: &[],
        });
        let make = |scene: bool| super::pipelines(
            &r,
            "@vertex fn vs_main(@location(0) p:vec3<f32>)->@builtin(position) vec4<f32>{return vec4(p,1.);}
             @fragment fn fs_opaque()->@location(0) vec4<f32>{return vec4(1.);}
             @fragment fn fs_glazing()->@location(0) vec4<f32>{return vec4(0.5);}".into(),
            &layout, &layout, scene.then_some(&layout), if scene { 4 } else { 1 },
        );
        for enabled in [false, true] {
            let (legacy, scene, checks) = super::fleet(&r, make(false), enabled.then(|| make(true)));
            for check in checks { ready(check).unwrap(); }
            assert_eq!(legacy[0].depth_ref(), legacy[1].depth_ref());
            assert!(legacy.iter().all(|p| p.aa().samples() == 1));
            assert_eq!(scene.is_some(), enabled);
            if let Some(pair) = scene {
                assert!(pair.iter().all(|p| p.aa().samples() == 4));
                assert_eq!(pair[0].depth_ref(), pair[1].depth_ref());
                assert_ne!(pair[0].depth_ref(), legacy[0].depth_ref());
            }
        }
        assert!(ready(validation.pop()).is_none());
    }

    #[test]
    fn preflight_reads_history_only_between_the_two_strict_lod_edges() {
        for reach in [0., 12., 24., 70.] {
            let outer = reach * 1.15_f64;
            for d in [0., reach*reach, outer*outer, (outer*outer).next_down(), f64::INFINITY, f64::NAN] {
                for near in [false,true] {
                    let threshold = if near { outer } else { reach };
                    let mut read = false;
                    assert_eq!(selected_at(d, reach, || { read=true; near }), d < threshold*threshold);
                    assert_eq!(read, d >= reach*reach && d < outer*outer);
                }
            }
        }
    }

    #[test]
    fn overhead_selection_keeps_source_steps_and_cockpit_constraints(){
        for reach in [15.,25.,65.,140.] {
            assert!(source_car_reach(reach,true,false));
            assert!(!source_car_reach(reach,false,false));
            assert!(!source_car_reach(reach,true,true));
        }
        for reach in [0.,10.,14.,62.5,145.,f64::NAN] {
            assert!(!source_car_reach(reach,true,false));
        }
    }

    #[test]
    fn interleaved_parking_reuse_keeps_other_histories_and_rejects_stale_lights() {
        let ids = CityIds::new_with_parked_pool(&GraphBudget::new(GraphLimits::default()), 1024, 0, 4).unwrap();
        let parked = ids.parked_pool().unwrap();
        let mut leases = (0..4).map(|_| parked.allocate().unwrap()).collect::<Vec<_>>();
        let mut frame = Frame::new();
        let view = NearView { street: true, reach: 30., cockpit: None };
        let row = |id| instance(id, CLASSES[0], 1.);
        commit(&mut frame, &leases.iter().map(|l| row(l.id())).collect::<Vec<_>>(), view);
        let survivor = leases[3].id();
        let registration = frame.retained(survivor).unwrap().motion.unwrap().registration();
        for index in [1, 0, 2, 0, 1] {
            let removed = leases.remove(index);
            let old = removed.id();
            drop(removed);
            let fresh = parked.allocate().unwrap();
            let id = fresh.id();
            assert_eq!(id.slot(), old.slot());
            assert!(id.generation() > old.generation());
            assert!(frame.retained(id).is_none());
            leases.insert(index, fresh);
            let rows = [3, 1, 2, 0].map(|n| row(leases[n].id()));
            commit(&mut frame, &rows, view);
            assert_eq!(frame.history.len(), 4);
            assert!(frame.retained(old).is_none());
            assert!(frame.light_history(old, CLASSES[0]).unwrap().is_none());
            for car in rows {
                assert_eq!(frame.light_history(car.id, car.class).unwrap().unwrap().id, car.id);
            }
            assert_eq!(frame.retained(survivor).unwrap().motion.unwrap().registration(), registration);
        }
    }

    #[test]
    fn full_parked_census_keeps_far_shadow_rows_and_holds_dense_near_before_mutation() {
        let count = MAX_INSTANCES * 2;
        let ids = CityIds::new_with_parked_pool(&GraphBudget::new(GraphLimits::default()), 1024, 0, count).unwrap();
        let parked = ids.parked_pool().unwrap();
        let leases: Vec<_> = (0..count).map(|_| parked.allocate().unwrap()).collect();
        assert!(leases.last().unwrap().id().slot() > 1024);
        let mut input: Vec<_> = leases.iter().enumerate().map(|(i,l)|
            instance(l.id(),FourWheelClass::Hatch,if i<2 {i as f64+1.} else {10000.+i as f64})).collect();
        let mut frame=Frame::new();
        frame.install_logical(LogicalCapacity::new(count).unwrap()).unwrap();
        let view=NearView{street:true,reach:12.,cockpit:None};
        let (status,ranges)=frame.prepare(camera(),view,&mounts(),&input).unwrap();
        assert_eq!((status.candidates,status.near,status.far),(count,2,count-2));
        frame.commit(status,ranges,CameraUniform::new(camera(),1.));
        let accepted_sequence=frame.sequence;
        for (i, row) in input.iter().enumerate().rev() {
            let h = frame.light_history(row.id, FourWheelClass::Hatch).unwrap().unwrap();
            assert_eq!(h.id, row.id);
            assert_eq!(h.near, i < 2);
            assert!(frame.light_history(row.id, FourWheelClass::Suv).is_err());
        }
        let accepted_ids:Vec<_>=frame.history.iter().map(|h|h.id).collect();
        frame.install_logical(LogicalCapacity::new(count+1024).unwrap()).unwrap();
        assert_eq!(frame.sequence,accepted_sequence);
        assert_eq!(frame.history.iter().map(|h|h.id).collect::<Vec<_>>(),accepted_ids);
        assert_eq!(frame.status.near,2);

        // These are actual retained far rows, even outside the primary camera.
        // Both sun and river consumers retain the complete class span.
        let mut far=super::super::Frame::new();
        far.scratch=Vec::with_capacity(count);
        far.packed=Vec::with_capacity(count);
        let bounds=[[[-2.,-1.,-1.],[2.,1.,1.]]; CLASSES.len()];
        let (_,status,_)=far.prepare(camera(),1.,&bounds,frame.far.iter().copied()).unwrap();
        assert_eq!(status.candidates,count-2);
        assert_eq!(status.culled,count-2);
        assert_eq!(far.packed.len(),count-2);
        assert_eq!(far.shadow_ranges.iter().flatten().map(|r|r.len()).sum::<usize>(),count-2);

        for row in &mut input {
            row.position=[1.,0.];
            row.model=glam::Mat4::from_translation(glam::vec3(1.,0.,0.)).to_cols_array_2d();
        }
        let error=frame.prepare(camera(),view,&mounts(),&input).unwrap_err();
        assert_eq!(error.downcast_ref::<super::super::capacity::NearCapacity>().unwrap().selected,count);
        assert!(!frame.pending);
        assert_eq!(frame.sequence,accepted_sequence);
        assert_eq!((frame.status.near,frame.status.far),(2,count-2));
        assert_eq!(frame.history.iter().map(|h|h.id).collect::<Vec<_>>(),accepted_ids);

        // Ordinary overhead visibility can retry the same untouched cohort.
        let top=NearView{street:false,..view};
        let (status,ranges)=frame.prepare(camera(),top,&mounts(),&input).unwrap();
        assert_eq!((status.candidates,status.near,status.far),(count,0,count));
        frame.commit(status,ranges,CameraUniform::new(camera(),1.));
        input[1]=input[0];
        let error=frame.prepare(camera(),top,&mounts(),&input).unwrap_err();
        assert!(error.to_string().contains("duplicate near traffic identity"));
    }

    #[test]
    fn actual_controlled_glazing_keeps_all_peer_rows_and_refuses_outside_range(){
        use super::glazing_spans;
        assert_eq!(glazing_spans(3..8,Some(5)),[3..5,6..8]);
        assert_eq!(glazing_spans(3..4,Some(3)),[3..3,4..4]);
        assert_eq!(glazing_spans(3..8,Some(2)),[3..8,0..0]);
        assert_eq!(glazing_spans(3..8,None),[3..8,0..0]);
    }

    use super::*;
    use sop_core::{
        city_identity::CityIds,
        network::{GraphBudget, GraphLimits},
    };
    fn camera() -> Camera {
        Camera {
            eye: [0., 2., 8.],
            target: [0., 1., 0.],
            up: [0., 1., 0.],
            fov: 60.,
            near: 0.1,
        }
    }
    fn mounts() -> [[f64; 16]; CLASSES.len()] {
        [[
            1.15, 0.31, -0.73, 0.21, 1.15, 0.31, 0.73, 0.21, -1.27, 0.31, -0.73, 0.21, -1.27, 0.31,
            0.73, 0.21,
        ]; CLASSES.len()]
    }
    fn instance(id: CityActorId, class: FourWheelClass, x: f64) -> Instance {
        Instance {
            id,
            class,
            model: glam::Mat4::from_translation(glam::vec3(x as f32, 0., 0.)).to_cols_array_2d(),
            paint: [0.3, 0.4, 0.5, 1.],
            lamps: 64,
            position: [x, 0.],
            heading: 0.,
            forward_speed: 4.,
            occupied: true,
            angular_velocity: 0.1,
            wheel_picture: None,
        }
    }
    #[test]
    fn far_page_keeps_bent_geometry_even_when_charred_after_lod_change(){
        let ids=CityIds::new(&GraphBudget::new(GraphLimits::default()),3).unwrap();
        let leases:Vec<_>=(0..3).map(|_|ids.allocate().unwrap()).collect();
        let mut rows:Vec<_>=leases.iter().enumerate().map(|(i,l)|instance(l.id(),FourWheelClass::Hatch,1.+i as f64)).collect();
        let mut car=sop_core::driving::Car::from_profile(
            sop_core::vehicle::profile(FourWheelClass::Hatch,None).unwrap(),0.,0.,0.).unwrap();
        let mut dents=sop_core::damage::DentState::default();
        dents.dent(3.9,1.75,1.95,0.5,2.,None).unwrap();
        car.restore_dents(dents).unwrap();
        let picture=WheelPicture{dents:dents::Dents::from_car(&car),external:None,
            steering:0.,travel:[0.;4],doors:[0.;4],physical:false};
        rows[1].wheel_picture=Some(picture);
        rows[2].wheel_picture=Some(picture);
        rows[1].lamps=3*256+16+32+1;
        rows[2].lamps|=128;
        let mut f=Frame::new();
        let street=NearView{street:true,reach:30.,cockpit:None};
        commit(&mut f,&rows,street);
        assert_eq!(f.impacts,[(0,2)]);
        // The older bodies of a class come last, so find the bent car by its identity.
        let row=|f:&Frame,id|f.tagged.iter().position(|t|t.id==id).unwrap();
        let bent=row(&f,leases[1].id());
        assert_ne!(bent,1,"this case must really reorder the rows");
        assert_eq!(f.packed[bent].model,rows[1].model);
        assert_eq!(f.dents[bent],picture.dents);
        assert_eq!(f.dents[row(&f,leases[0].id())],dents::Dents::default());
        // The burnt-out car always wears the far body, so `impacts` carries its dents.
        assert_eq!((f.tagged.len(),f.far.len()),(2,1));
        assert_eq!(f.far[0].model,rows[2].model);
        commit(&mut f,&rows,NearView{street:false,..street});
        assert_eq!(f.impacts,[(1,1),(2,2)]);
        assert_eq!(f.far.iter().map(|i|i.paint[3]).collect::<Vec<_>>(),[2112.,2865.,2240.]);
        rows.swap(1,0);
        commit(&mut f,&rows,NearView{street:false,..street});
        assert_eq!(f.impacts,[(0,0),(2,2)]);
        commit(&mut f,&rows,street);
        assert_eq!(f.impacts,[(0,2)]);
        assert_eq!(f.dents[row(&f,leases[1].id())],picture.dents);
    }
    #[test]
    fn formed_coupe_and_sedan_readiness_are_independent_without_pose_copies_or_holes() {
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 3).unwrap();
        let leases: Vec<_> = (0..3).map(|_| ids.allocate().unwrap()).collect();
        let mut input = [
            instance(leases[0].id(), FourWheelClass::Sedan, 1.),
            instance(leases[1].id(), FourWheelClass::Coupe, 2.),
            instance(leases[2].id(), FourWheelClass::Hatch, 3.),
        ];
        let view = NearView {
            cockpit: None,
            street: true,
            reach: 12.,
        };
        let mut frame = Frame::new();
        frame.formed.reserve_exact(MAX_INSTANCES);
        let (s, r) = frame
            .prepare_with_player(camera(), view, &mounts(), &input, None, true)
            .unwrap();
        assert_eq!(
            frame.formed.len(),
            1,
            "only Sedan has its existing extra control packet"
        );
        let coupe_pose = frame.packed[r[4].start as usize];
        let plate = coupe_pose.roll[3];
        frame.commit(s, r, CameraUniform::new(camera(), 1.));
        frame.publish_formed(true, false, true);
        assert!(frame.replaces_body(1, true));
        assert!(
            !frame.replaces_body(4, true),
            "unready Coupe uses full original near body"
        );
        frame.publish_formed(true, true, true);
        assert!(frame.replaces_body(1, true) && frame.replaces_body(4, true));
        assert!(!frame.replaces_body(0, true) && !frame.replaces_body(4, false));
        assert_eq!(
            bytemuck::bytes_of(&coupe_pose),
            bytemuck::bytes_of(&frame.packed[frame.ranges[4].start as usize])
        );
        frame.clear_formed_coupe();
        assert!(
            frame.formed_active && !frame.formed_coupe_active,
            "Coupe clear cannot retire Sedan"
        );
        frame.publish_formed(false, true, true);
        assert!(!frame.replaces_body(1, true) && frame.replaces_body(4, true));
        let old_ranges = frame.ranges.clone();
        let bad = [input[0], input[0]];
        assert!(
            frame
                .prepare_with_player(camera(), view, &mounts(), &bad, None, false)
                .is_err()
        );
        assert!(frame.formed_coupe_active);
        assert_eq!(frame.ranges, old_ranges);
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for _ in 0..32 {
            let (s, r) = frame
                .prepare_with_player(camera(), view, &mounts(), &input, None, true)
                .unwrap();
            frame.commit(s, r, CameraUniform::new(camera(), 1.));
            frame.publish_formed(true, true, true);
        }
        assert_eq!(crate::city_cars::tests::ALLOCS.replace(None), Some(0));
        input[1].position[0] = 100.;
        input[1].model = glam::Mat4::from_translation(glam::vec3(100., 0., 0.)).to_cols_array_2d();
        let (s, r) = frame
            .prepare_with_player(camera(), view, &mounts(), &input, None, true)
            .unwrap();
        frame.commit(s, r, CameraUniform::new(camera(), 1.));
        frame.publish_formed(true, true, true);
        assert!(frame.formed_active && !frame.formed_coupe_active);
        assert_eq!(frame.status.far, 1);
        assert!(frame.ranges[4].is_empty());
        input[1] = instance(leases[1].id(), FourWheelClass::Coupe, 2.);
        let (s, r) = frame
            .prepare_with_player(camera(), view, &mounts(), &input, None, true)
            .unwrap();
        assert_eq!(frame.packed[r[4].start as usize].roll[3], plate);
        frame.commit(s, r, CameraUniform::new(camera(), 1.));
        frame.publish_formed(true, true, true);
        let top = NearView {
            street: false,
            ..view
        };
        let (s, r) = frame
            .prepare_with_player(camera(), top, &mounts(), &input, None, true)
            .unwrap();
        frame.commit(s, r, CameraUniform::new(camera(), 1.));
        frame.publish_formed(true, true, false);
        assert!(!frame.formed_active && !frame.formed_coupe_active);
        assert_eq!(frame.status.far, 3);
        frame.clear_draws();
        assert_eq!(frame.status.near, 0);
        assert!(frame.ranges.iter().all(|r| r.is_empty()));
        assert!(frame.camera.is_none());
    }
    #[test]
    fn every_near_sedan_uses_same_actual_pose_and_survives_empty_far_fallback() {
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 3).unwrap();
        let leases: Vec<_> = (0..3).map(|_| ids.allocate().unwrap()).collect();
        let mut input = [
            instance(leases[0].id(), FourWheelClass::Sedan, 1.),
            instance(leases[1].id(), FourWheelClass::Sedan, 2.),
            instance(leases[2].id(), FourWheelClass::Hatch, 3.),
        ];
        input[0].occupied = false;
        input[0].forward_speed = 0.;
        input[1].occupied = true;
        input[1].forward_speed = 8.;
        let view = NearView {
            cockpit: None,
            street: true,
            reach: 12.,
        };
        let mut frame = Frame::new();
        frame.formed.reserve_exact(MAX_INSTANCES);
        let (s, r) = frame
            .prepare_with_player(camera(), view, &mounts(), &input, None, true)
            .unwrap();
        assert_eq!(s.near, 3);
        assert_eq!(frame.formed.len(), 2);
        assert!(!frame.formed[0].occupied);
        assert!(frame.formed[1].occupied);
        assert_eq!(frame.formed[1].forward_speed, 8.);
        for (f, p) in frame
            .formed
            .iter()
            .zip(&frame.packed[r[1].start as usize..r[1].end as usize])
        {
            assert_eq!(bytemuck::bytes_of(&f.pose), bytemuck::bytes_of(p));
        }
        let plate = frame.formed[0].pose.roll[3];
        frame.commit(s, r, CameraUniform::new(camera(), 1.));
        frame.formed_active = true;
        assert!(frame.replaces_body(1, true));
        assert!(!frame.replaces_body(0, true));
        assert!(!frame.replaces_body(1, false));
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for i in 0..32 {
            input[0].occupied = i % 2 == 0;
            let (s, r) = frame
                .prepare_with_player(camera(), view, &mounts(), &input, None, true)
                .unwrap();
            assert_eq!(frame.formed[0].pose.roll[3], plate);
            frame.commit(s, r, CameraUniform::new(camera(), 1.));
        }
        assert_eq!(crate::city_cars::tests::ALLOCS.replace(None), Some(0));
        input[0].position[0] = 100.;
        input[1].position[0] = 100.;
        let (s, r) = frame
            .prepare_with_player(camera(), view, &mounts(), &input, None, true)
            .unwrap();
        assert_eq!(s.far, 2);
        assert!(frame.formed.is_empty());
        frame.commit(s, r, CameraUniform::new(camera(), 1.));
        frame.formed_active = false;
        let old_sequence = frame.sequence;
        let old_status = frame.status;
        assert!(
            frame
                .prepare_with_player(camera(), view, &mounts(), &[input[2], input[2]], None, true)
                .is_err()
        );
        assert_eq!(frame.sequence, old_sequence);
        assert_eq!(frame.status.near, old_status.near);
        let (s, r) = frame
            .prepare_with_player(
                camera(),
                NearView {
                    cockpit: None,
                    street: false,
                    reach: 12.,
                },
                &mounts(),
                &input,
                None,
                true,
            )
            .unwrap();
        assert_eq!(s.near, 0);
        assert!(frame.formed.is_empty());
        frame.commit(s, r, CameraUniform::new(camera(), 1.));
        assert!(!frame.replaces_body(1, true));
    }
    fn commit(frame: &mut Frame, instances: &[Instance], view: NearView) {
        let (s, r) = frame.prepare(camera(), view, &mounts(), instances).unwrap();
        frame.commit(s, r, CameraUniform::new(camera(), 1.5));
    }
    #[test]
    fn actual_returned_picture_dispatches_physical_motion_and_doors_without_changing_ai() {
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 1).unwrap();
        let lease = ids.allocate().unwrap();
        let mut car = instance(lease.id(), FourWheelClass::Sedan, 1.);
        let view = NearView {
            cockpit: None,
            street: true,
            reach: 30.,
        };
        let mut old = Frame::new();
        let mut actual = Frame::new();
        commit(&mut old, &[car], view);
        let mut picture = WheelPicture {
            dents:Default::default(),external:None,
            steering: -0.3,
            travel: [0.03, 0., 0.01, -0.01],
            doors: [0.; 4],
            physical: false,
        };
        car.wheel_picture = Some(picture);
        commit(&mut actual, &[car], view);
        assert_eq!(
            bytemuck::bytes_of(&old.packed[0]),
            bytemuck::bytes_of(&actual.packed[0]),
            "nonphysical source traffic retains inferred steering and neutral travel"
        );
        picture.physical = true;
        picture.doors[0] = 0.6;
        car.wheel_picture = Some(picture);
        commit(&mut actual, &[car], view);
        let expected = HatchMotion::from_mounts(&mounts()[1], car.position)
            .unwrap()
            .update(car.position, car.heading, picture.steering, picture.travel)
            .unwrap();
        assert_eq!(actual.packed[0].doors, picture.doors);
        assert!(actual.packed[0].roll[3] < 0.);
        assert_eq!(actual.packed[0].roll[2], expected.roll[2]);
        assert_eq!(actual.packed[0].level, expected.level);
        assert_eq!(actual.packed[0].shift[..3], expected.shift[..3]);
        let previous = bytemuck::bytes_of(&actual.packed[0]).to_vec();
        let mut bad = picture;
        bad.travel[0] = f64::INFINITY;
        car.wheel_picture = Some(bad);
        assert!(actual.prepare(camera(), view, &mounts(), &[car]).is_err());
        assert_eq!(bytemuck::bytes_of(&actual.packed[0]), previous);
        car.wheel_picture = Some(picture);
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for n in 0..32 {
            picture.doors[0] = 0.6 - n as f32 * 0.01;
            car.wheel_picture = Some(picture);
            commit(&mut actual, &[car], view);
        }
        let allocations = crate::city_cars::tests::ALLOCS.replace(None);
        assert_eq!(allocations, Some(0));
    }
    #[test]
    fn external_four_wheel_picture_keeps_phase_and_rigid_body_through_loose_updates(){
        let ids=CityIds::new(&GraphBudget::new(GraphLimits::default()),1).unwrap();let lease=ids.allocate().unwrap();
        let mut car=instance(lease.id(),FourWheelClass::Van,1.);
        let external=sop_core::driving::ExternalMotion {wheel_count:4,owner:2,sequence:1,linear_velocity:[0.;3],angular_velocity:[0.;3],wheel_rotation:[1.,2.,3.,4.],wheel_steering:[0.1,0.2,0.,0.],wheel_contact:[true;4],suspension_length:[0.2;4],up:1.,sleeping:false};
        car.wheel_picture=Some(WheelPicture{dents:Default::default(),external:Some(external),steering:0.1,travel:[0.01,0.02,0.03,0.04],doors:[0.2,0.,0.,0.],physical:false});
        let view=NearView{cockpit:None,street:true,reach:30.};let mut frame=Frame::new();commit(&mut frame,&[car],view);
        let actual=frame.external[0];let registration=frame.packed[0].roll[3];
        assert_eq!(frame.packed[0].level,[0.,0.,0.,1.]);assert_eq!(frame.packed[0].shift[..3],[0.;3]);
        assert_eq!(actual.values[0],[0.,0.01,0.1,1.]);assert_ne!(actual.values[0][0],actual.values[1][0]);
        car.position[0]+=2.;car.model[3][0]+=2.;commit(&mut frame,&[car],view);
        assert_eq!(frame.external[0],actual,"no second distance-integrated external wheel clock");
        assert_eq!(frame.packed[0].roll[3],registration);assert_eq!(frame.packed[0].doors,[0.2,0.,0.,0.]);
    }
    #[test]
    fn source_lod_hysteresis_overhead_and_uninitialized_physical_are_explicit() {
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 2).unwrap();
        let a = ids.allocate().unwrap();
        let b = ids.allocate().unwrap();
        let mut f = Frame::new();
        let view = NearView {
            cockpit: None,
            street: true,
            reach: 30.,
        };
        let mut car = instance(a.id(), CLASSES[0], 29.);
        car.position[1] = -8.;
        commit(&mut f, &[car], view);
        assert_eq!(f.status.near, 1);
        car.position[0] = 33.;
        commit(&mut f, &[car], view);
        assert_eq!(f.status.near, 1);
        let p = f.packed[0];
        assert!(p.roll[3] >= 100000. && p.roll[3] <= 999999.);
        assert_eq!(p.level, [0., 0., 0., 1.]);
        assert_eq!(p.shift[..3], [0.; 3]);
        // The kit is settled where the car was first seen, less what only a parked one shows.
        let kit = super::super::kit::driven(super::super::kit::choose(CLASSES[0], crate::hatch::registration_number([29., -8.]), car.paint));
        assert_eq!(p.shift[3], kit as f32);
        assert_eq!(p.doors, [0.; 4]);
        assert!(p.roll[2] > 0.);
        car.position[0] = 35.;
        let mut other = instance(b.id(), CLASSES[1], 31.);
        other.position[1] = -8.;
        commit(&mut f, &[car, other], view);
        assert_eq!((f.status.near, f.far.len()), (0, 2));
        car.position[0] = 1.;
        commit(
            &mut f,
            &[car],
            NearView {
                cockpit: None,
                street: false,
                reach: 30.,
            },
        );
        assert_eq!((f.status.near, f.far.len()), (0, 1));
    }
    #[test]
    fn full_capacity_reordering_and_repeated_updates_allocate_nothing() {
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), MAX_INSTANCES).unwrap();
        let leases: Vec<_> = (0..MAX_INSTANCES)
            .map(|_| ids.allocate().unwrap())
            .collect();
        let mut input: Vec<_> = leases
            .iter()
            .enumerate()
            .map(|(i, l)| instance(l.id(), CLASSES[i % CLASSES.len()], (i % 20) as f64 * 0.5))
            .collect();
        let mut f = Frame::new();
        let bytes = f.cpu_bytes();
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for _ in 0..32 {
            input.rotate_left(1);
            commit(
                &mut f,
                &input,
                NearView {
                    cockpit: None,
                    street: true,
                    reach: 30.,
                },
            );
        }
        let allocations = crate::city_cars::tests::ALLOCS.replace(None).unwrap();
        assert_eq!(allocations, 0);
        assert_eq!(f.status.near, MAX_INSTANCES);
        assert_eq!(f.packed.len(), MAX_INSTANCES);
        assert_eq!(f.cpu_bytes(), bytes);
        // The current twelve classes do not divide the pose bank evenly.
        for (class, range) in CLASSES.iter().zip(&f.ranges) {
            let expected = input.iter().filter(|car| car.class == *class).count();
            assert_eq!(range.len(), expected, "near range for {class:?}");
        }
        println!(
            "near pose stride={} bank={} CPUstage={} (staticgeometrychargedonce)",
            INSTANCE_BYTES,
            MAX_INSTANCES * INSTANCE_BYTES,
            f.cpu_bytes()
        );
    }
    #[test]
    fn source_visual_registration_survives_missing_pose_and_bad_updates_preserve_publication() {
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 1).unwrap();
        let a = ids.allocate().unwrap();
        let mut f = Frame::new();
        let view = NearView {
            cockpit: None,
            street: true,
            reach: 30.,
        };
        let mut car = instance(a.id(), CLASSES[0], 1.);
        commit(&mut f, &[car], view);
        let plate = f.packed[0].roll[3];
        commit(&mut f, &[], view);
        assert!(f.retained(car.id).is_some());
        assert!(f.light_history(car.id, CLASSES[0]).unwrap().is_none());
        car.position[0] = 2.;
        commit(&mut f, &[car], view);
        assert_eq!(f.packed[0].roll[3], plate);
        let status = f.status;
        let old_history = f.history[0].motion.unwrap().registration();
        let old_ranges = f.ranges.clone();
        let mut invalid = car;
        invalid.lamps = crate::car_environment::frame::PACKED_LIMIT;
        assert!(f.prepare(camera(), view, &mounts(), &[invalid]).is_err());
        assert!(f.prepare(camera(), view, &mounts(), &[car, car]).is_err());
        let mut wrong = car;
        wrong.class = FourWheelClass::Suv;
        assert!(f.prepare(camera(), view, &mounts(), &[wrong]).is_err());
        // A later far-bank camera error cannot publish near counts/history.
        let mut bad = camera();
        bad.target = bad.eye;
        let _ = f.prepare(bad, view, &mounts(), &[car]).unwrap();
        assert!(
            super::super::Frame::new()
                .prepare(bad, 1.5, &[[[-1.; 3], [1.; 3]]; CLASSES.len()], f.far.iter().copied())
                .is_err()
        );
        assert_eq!(f.status.near, status.near);
        assert_eq!(f.ranges, old_ranges);
        assert_eq!(f.history[0].motion.unwrap().registration(), old_history);
        // A new namespace may reuse the exact same full ID for another class.
        // Clear only at commit: the strict same-scene class check above remains.
        let bytes = f.cpu_bytes();
        let fresh_ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 1).unwrap();
        let fresh = fresh_ids.allocate().unwrap();
        assert_eq!(fresh.id(), car.id);
        f.reset_scene();
        wrong.id = fresh.id();
        commit(&mut f, &[wrong], view);
        assert_eq!(f.history[0].class, FourWheelClass::Suv);
        assert_eq!(f.cpu_bytes(), bytes);
        drop(a);
        let b = ids.allocate().unwrap();
        car.id = b.id();
        car.position[0] = 7.;
        commit(&mut f, &[car], view);
        assert_eq!(f.history.len(), 1);
        assert!(f.light_history(fresh.id(), FourWheelClass::Suv).unwrap().is_none());
        assert!(f.light_history(b.id(), CLASSES[0]).unwrap().is_some());
        assert_ne!(f.packed[0].roll[3], plate);
    }
    #[test]
    fn all_source_variants_layout_and_cold_future_validate_without_device() {
        for profile in [
            None,
            Some(SourceProfile::BaseLightingNoPost),
            Some(SourceProfile::BaseLightingAtmosphereNoPost),
        ] {
            let code = shader(profile).unwrap();
            let module = wgpu::naga::front::wgsl::parse_str(&code).unwrap();
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap();
            let (_, t) = module
                .types
                .iter()
                .find(|(_, t)| t.name.as_deref() == Some("Hatch"))
                .unwrap();
            let wgpu::naga::TypeInner::Struct { span, .. } = t.inner else {
                panic!()
            };
            assert_eq!(span as usize, INSTANCE_BYTES);
            assert!(code.contains("var<storage,read> cars:array<Hatch>"));
            assert!(code.contains("let car=cars[instance]"));
            assert!(!code.contains("var<uniform> car:Hatch"));
            for (entry, finish) in [
                ("fs_opaque", "street_opaque"),
                ("fs_glazing", "street_glazing"),
            ] {
                let fragment = module.entry_points.iter().find(|e| e.name == entry).unwrap();
                assert!(fragment.function.body.iter().any(|statement| matches!(
                    statement,
                    wgpu::naga::Statement::Call { function, .. }
                        if module.functions[*function].name.as_deref() == Some(finish)
                )), "{entry} must shade the authored finish");
            }
        }
        validate_limits(&wgpu::Limits::default()).unwrap();
        validate_dent_limits(&wgpu::Limits::default()).unwrap();
        assert!(validate_dent_limits(&wgpu::Limits{max_storage_buffers_per_shader_stage:2,..Default::default()}).is_err());
        assert!(validate_dent_limits(&wgpu::Limits{max_storage_buffer_binding_size:(MAX_INSTANCES*size_of::<dents::Dents>())as u64-1,..Default::default()}).is_err());
        assert!(
            validate_limits(&wgpu::Limits {
                max_storage_buffers_per_shader_stage: 0,
                ..Default::default()
            })
            .is_err()
        );
        assert_eq!(vertex_layout().array_stride, 52);
        assert_eq!(INSTANCE_BYTES, 144);
        fn compile_send(r: &Renderer, s: &PreparedNearTraffic) {
            fn send(_: impl Send) {}
            send(r.prepare_near_city_cars(s));
        }
        let _ = compile_send;
    }
}
