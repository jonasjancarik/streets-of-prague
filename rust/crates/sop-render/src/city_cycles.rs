//! Actual source two-wheel frames and Core-owned crank packets. No gameplay,
//! rider claims/clocks or detail selection are invented by renderer readiness.
crate::antialiasing::visit::fields!(ReadyCityCycles; legacy, pipelines; owner,samples=>{if let Some(value)=&mut owner.scene{value.samples=samples;}});
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
    source_shaders::{self, Family},
};
use anyhow::{Context, Result, ensure};
use sop_core::{city_identity::CityActorId, two_wheel::Kind};
use sop_world::models::cycles::{Detail, Key, PreparedCycles, PreparedParts, RiddenWheels, SOURCE_SCALE};
use std::{mem::size_of, ops::Range, sync::Arc};
use wgpu::util::DeviceExt;
pub const MAX_INSTANCES: usize = 1024;
/// Old/new retained handles borrow the single existing atlas owner.
pub const ENVIRONMENT_CPU_BYTES:usize=2*size_of::<Option<Arc<()>>>();
/// Existing model matrix and paint/lamp packet; area uses spare lamp bits.
pub const POSE_BYTES:usize=80;
const BODY_KEYS:usize=20;
#[path="street_cycles_descriptor.rs"]
mod street;
const BANK: &[u8;street::BYTES]=include_bytes!("../../../assets/street-cycles-v2.bin");
const DRAW_KEYS:usize=BODY_KEYS*4+8;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum SharedBike {Slapeto,Pedalek}
impl SharedBike {
    pub fn from_system(id:&str)->Option<Self>{
        match id {"rekola"=>Some(Self::Slapeto),"nextbike_tg"=>Some(Self::Pedalek),_=>None}
    }
}
fn draw_span(key:usize)->Range<u32>{
    let (slot,part)=if key<BODY_KEYS {(key,None)}
        else if key<BODY_KEYS*4 {((key-BODY_KEYS)/3,Some((key-BODY_KEYS)%3))}
        else {let id=key-BODY_KEYS*4;(BODY_KEYS+id/4,(id%4).checked_sub(1))};
    let row=street::RANGES[slot];
    part.map_or(row[0]..row[3],|i|row[i]..row[i+1])
}
// Every already-admitted body may own two genuine physical wheel packets.
// This is a subset of the existing instance envelope, not a second actor cap.
const RIDDEN_CAPACITY:usize=MAX_INSTANCES;
const PACKED_CAPACITY:usize=MAX_INSTANCES+2;
#[derive(Clone, Copy)]
pub struct CycleInstance {
    pub registration:u32,
    pub shared: Option<SharedBike>,
    pub stand: Option<f32>,
    pub id: CityActorId,
    pub key: Key,
    pub frame: [[f32; 4]; 4],
    pub paint: [f32; 4],
    pub lamps: u32,
    pub figure_size: f32,
    /// Exact Core cycle::crank_matrices packet, ORIGINAL frame +figure_size.
    /// Required for fitted Bike, absent for every other source layout.
    pub cranks: Option<[[f32; 16]; 4]>,
    pub wheels:Option<sop_core::driving::CycleWheels>,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packed {
    model: [[f32; 4]; 4],
    paint: [f32; 4],
}
const _: () = assert!(size_of::<Packed>() == POSE_BYTES);
#[derive(Clone, Copy)]
struct Tagged {
    key: usize,
    pose: Packed,
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{
        city_identity::CityIds,
        network::{GraphBudget, GraphLimits},
    };
    fn instance(id: CityActorId, key: Key) -> CycleInstance {
        let frame = glam::DMat4::from_translation(glam::dvec3(3., 4., -7.))
            * glam::DMat4::from_rotation_y(0.7);
        CycleInstance {
            registration:123456,shared:None,stand:None,
            id,
            key,
            frame: frame.as_mat4().to_cols_array_2d(),
            paint: [0.2, 0.3, 0.4, 1.],
            lamps: 0,
            figure_size: 1.,
            wheels:None,
            cranks: if key.kind == Kind::Bike && key.detail == Detail::Fitted {
                Some(sop_core::driving::cycle::crank_matrices(frame, 0.37, 1.).unwrap())
            } else {
                None
            },
        }
    }
    #[test]
    fn retained_rows_only_upload_changed_draws() {
        let parts = PreparedParts::prepare().unwrap();
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 16).unwrap();
        let leases: Vec<_> = (0..3).map(|_| ids.allocate().unwrap()).collect();
        let key = Key { kind: Kind::Bike, detail: Detail::Fitted, courier: None };
        let mut input: Vec<_> = leases.iter().map(|l| instance(l.id(), key)).collect();
        let mut f = Frame::new(&parts);
        f.prepare(&input).unwrap();
        assert_eq!(f.changed[0].0, 0..3);
        assert_eq!(f.changed[1].0, 0..12);
        f.prepare(&input).unwrap();
        assert!(f.changed.iter().all(|d| d.0.is_empty()));
        input[1].paint[0] = 0.9;
        f.prepare(&input).unwrap();
        assert_eq!(f.changed[0].0, 1..2);
        assert!(f.changed[1].0.is_empty());
        f.prepare(&input[..1]).unwrap();
        assert!(f.changed.iter().all(|d| d.0.is_empty()));
        f.prepare(&input).unwrap();
        assert_eq!(f.changed[0].0, 1..3);
        assert_eq!(f.changed[1].0, 4..12);
    }
    #[test]
    fn all_actual_layouts_and_core_cranks_pack_without_double_scale() {
        let source = PreparedCycles::prepare().unwrap();
        let parts = PreparedParts::prepare().unwrap();
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 16).unwrap();
        let leases: Vec<_> = (0..16).map(|_| ids.allocate().unwrap()).collect();
        let input: Vec<_> = source
            .meshes()
            .iter()
            .zip(&leases)
            .map(|(m, l)| instance(l.id(), m.key()))
            .collect();
        let mut f = Frame::new(&parts);
        let (s, r) = f.prepare(&input).unwrap();
        assert_eq!((s.frames, s.fitted, s.crank_parts), (16, 8, 16));
        for (k, i) in input.iter().enumerate() {
            assert_eq!(r[k], k as u32..k as u32 + 1);
            let expected = glam::DMat4::from_cols_array_2d(&i.frame.map(|c| c.map(f64::from)))
                * glam::DMat4::from_scale(glam::DVec3::splat(1. / SOURCE_SCALE));
            let mut expected = expected.as_mat4().to_cols_array_2d();
            // The fitted motorbike shader decodes the plate from the spare w.
            if i.key.kind == Kind::Moto && i.key.detail == Detail::Fitted {
                expected[0][3] = i.registration as f32;
            }
            assert_eq!(f.packed[k].model, expected);
        }
        let original: Vec<_> = input.iter().filter_map(|i| i.cranks).flatten().collect();
        for (i, p) in f.cranks.iter().enumerate() {
            assert_eq!(
                glam::Mat4::from_cols_array_2d(&p.model).to_cols_array(),
                original[i]
            );
            assert_eq!(p.paint[..3], parts.crank_colours()[i % 2]);
        }
        let gpu=BANK.len()+24*40+36*4+MAX_INSTANCES*7*80+2*80;
        assert!(gpu < 16*1024*1024,"complete actual source+wheel GPU bank fits unchanged16MiB");
    }
    #[test]
    fn owned_bike_real_split_packet_rotates_two_wheels_and_preserves_frame(){
        let source=PreparedCycles::prepare().unwrap();let parts=PreparedParts::prepare().unwrap();
        let ids=CityIds::new(&GraphBudget::new(GraphLimits::default()),2).unwrap();let lease=ids.allocate().unwrap();
        let mut i=instance(lease.id(),Key{kind:Kind::Bike,courier:None,detail:Detail::Fitted});
        i.wheels=Some(sop_core::driving::CycleWheels{rotation:[0.;2],steering:[0.;2],travel:[0.;2]});
        let mut f=Frame::new(&parts);let(s,r)=f.prepare(&[i]).unwrap();assert_eq!((s.frames,s.wheel_parts),(1,2));
        assert!(r[..BODY_KEYS].iter().all(Range::is_empty));assert_eq!(r[BODY_KEYS+3],0..1);assert_eq!(r[BODY_KEYS+4],1..2);assert_eq!(r[BODY_KEYS+5],2..3);
        let base=glam::Mat4::from_cols_array_2d(&f.packed[0].model);
        for p in &f.packed[1..3]{let m=glam::Mat4::from_cols_array_2d(&p.model);assert!(m.abs_diff_eq(base,1e-6));}
        let before=f.packed[0].model;let w=i.wheels.as_mut().unwrap();w.rotation=[1.2,0.8];w.steering=[0.2,0.];w.travel=[0.01,-0.01];
        f.prepare(&[i]).unwrap();assert_eq!(f.packed[0].model,before);assert_ne!(f.packed[1].model,before);assert_ne!(f.packed[2].model,before);
        for detail in [Detail::Overhead,Detail::Fitted]{let original=source.mesh(Key{kind:Kind::Bike,courier:None,detail});
            assert_eq!((0..3).map(|p|source.bike_part_indices(detail,p).len()).sum::<usize>(),original.indices().len());}
        let bytes=bytemuck::cast_slice::<_,u8>(&f.packed).to_vec();i.wheels.as_mut().unwrap().travel[1]=f64::NAN;
        assert!(f.prepare(&[i]).is_err());assert_eq!(bytemuck::cast_slice::<_,u8>(&f.packed),bytes);
    }
    #[test]
    fn all_genuine_box_variants_keep_two_real_wheels_and_bounded_no_alloc_frames(){
        let source=PreparedCycles::prepare().unwrap();let parts=PreparedParts::prepare().unwrap();
        let wheels=RiddenWheels::prepare(&source).unwrap();assert!(wheels.owns(&source));
        let foreign=PreparedCycles::prepare().unwrap();assert!(!wheels.owns(&foreign));
        let ids=CityIds::new(&GraphBudget::new(GraphLimits::default()),BODY_KEYS).unwrap();let leases:Vec<_>=(0..BODY_KEYS).map(|_|ids.allocate().unwrap()).collect();
        let mut packets:Vec<_>=source.meshes().iter().chain(source.parcel_meshes()).zip(&leases).map(|(m,l)|{let mut p=instance(l.id(),m.key());p.wheels=Some(sop_core::driving::CycleWheels{rotation:[1.2,0.8],steering:[0.2,0.],travel:[0.01,-0.01]});p}).collect();
        for p in &packets{let mesh=source.mesh(p.key);assert_eq!((0..3).map(|i|wheels.indices(p.key,i).unwrap().len()).sum::<usize>(),mesh.indices().len());}
        let mut frame=Frame::new_ridden(&parts,true);let capacity=frame.cpu_bytes();
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for _ in 0..BODY_KEYS{packets.rotate_left(1);let(status,ranges)=frame.prepare(&packets).unwrap();assert_eq!((status.frames,status.wheel_parts),(BODY_KEYS,2*BODY_KEYS));for p in &packets{let k=BODY_KEYS+slot(p.key)*3;assert_eq!(ranges[k].len(),1);assert_eq!(ranges[k+1].len(),1);assert_eq!(ranges[k+2].len(),1);}}
        assert_eq!(crate::city_cars::tests::ALLOCS.replace(None),Some(0));assert_eq!(frame.cpu_bytes(),capacity);
        let upload=street::VERTICES.max(BANK.len()-street::VERTICES);
        assert_eq!(ridden_gpu_bytes(&source,&parts),BANK.len()+24*40+36*4+(MAX_INSTANCES*7+2*RIDDEN_CAPACITY)*80);
        for (i,row) in street::RANGES.iter().enumerate(){
            assert!(row.windows(2).all(|p|p[0]<p[1] && p[0]%3==0));
            let (all,first)=if i<BODY_KEYS{(i,BODY_KEYS+3*i)}else{let base=BODY_KEYS*4+4*(i-BODY_KEYS);(base,base+1)};
            assert_eq!(draw_span(all).len(),(first..first+3).map(|p|draw_span(p).len()).sum::<usize>());
        }
        assert_eq!(street::RANGES.last().unwrap()[3]as usize*4+BANK[..street::VERTICES].len(),BANK.len());
        assert!(Frame::new(&parts).prepare(&packets).is_err());
        // A moving district admitted40 peers plus the actual foreground Bike;
        // its next genuine physical cycle exceeded the obsolete41-wheel split.
        // Exercise42 AND the complete already-admitted1024-instance subset.
        let ids=CityIds::new(&GraphBudget::new(GraphLimits::default()),MAX_INSTANCES).unwrap();
        let leases:Vec<_>=(0..MAX_INSTANCES).map(|_|ids.allocate().unwrap()).collect();
        let full:Vec<_>=leases.iter().enumerate().map(|(n,l)|{let mut p=instance(l.id(),packets[n%BODY_KEYS].key);p.wheels=packets[n%BODY_KEYS].wheels;p}).collect();
        let gpu=ridden_gpu_bytes(&source,&parts);let queue=(MAX_INSTANCES*7+2*RIDDEN_CAPACITY)*POSE_BYTES;
        assert!(2*gpu+upload+queue<16*1024*1024,"same existing current/candidate/upload/Queue payer");
        let cache=sop_world::streaming::Cache::<()>::new(sop_world::streaming::Budget{cpu_bytes:2*RIDDEN_CPU_CAPACITY_BYTES,gpu_bytes:16*1024*1024,..Default::default()}).unwrap();
        let current_cpu=cache.reserve_temporary_cpu(RIDDEN_CPU_CAPACITY_BYTES).unwrap();let current_gpu=cache.reserve_temporary_gpu(gpu).unwrap();
        let candidate_cpu=cache.reserve_temporary_cpu(RIDDEN_CPU_CAPACITY_BYTES).unwrap();let candidate_gpu=cache.reserve_temporary_gpu(gpu).unwrap();let ack=cache.reserve_temporary_gpu(upload+queue).unwrap();
        let mut candidate=Frame::new_ridden(&parts,true);assert!(candidate.cpu_bytes()<=RIDDEN_CPU_CAPACITY_BYTES);let before=candidate.cpu_bytes();
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for count in [42,MAX_INSTANCES,42,MAX_INSTANCES]{let(status,ranges)=candidate.prepare(&full[..count]).unwrap();assert_eq!((status.frames,status.wheel_parts),(count,2*count));assert_eq!(candidate.packed.len(),3*count);assert_eq!(ranges.iter().map(|r|r.len()).sum::<usize>(),3*count);}
        assert_eq!(crate::city_cars::tests::ALLOCS.replace(None),Some(0));assert_eq!(candidate.cpu_bytes(),before);
        let mut overflow=full.clone();overflow.push(full[0]);let retained=bytemuck::cast_slice::<_,u8>(&candidate.packed).to_vec();assert!(candidate.prepare(&overflow).is_err());assert_eq!(bytemuck::cast_slice::<_,u8>(&candidate.packed),retained);
        drop(candidate);drop((candidate_cpu,candidate_gpu));assert_eq!(cache.counts().cpu_bytes,RIDDEN_CPU_CAPACITY_BYTES);assert_eq!(cache.counts().external_gpu_bytes,gpu+upload+queue);
        drop((current_cpu,current_gpu,ack));assert_eq!((cache.counts().cpu_bytes,cache.counts().external_gpu_bytes),(0,0));
        eprintln!("complete admitted cycle subset:42/1024 physical bodies, GPU={} Queue={} current+candidate+upload+Queue={} CPUquote={} frameCPU={}",gpu,queue,2*gpu+upload+queue,RIDDEN_CPU_CAPACITY_BYTES,before);
    }
    #[test]
    fn motorbike_registration_follows_identity_across_detail_changes() {
        let parts = PreparedParts::prepare().unwrap();
        let mut frame=Frame::new(&parts);
        let ids=CityIds::new(&GraphBudget::new(GraphLimits::default()),MAX_INSTANCES).unwrap();
        let lease=ids.allocate().unwrap();
        let mut bike=instance(lease.id(),Key{kind:Kind::Moto,courier:None,detail:Detail::Fitted});
        frame.prepare(&[bike]).unwrap();
        bike.key.detail=Detail::Overhead;
        bike.registration=654321;
        frame.prepare(&[bike]).unwrap();
        bike.key.detail=Detail::Fitted;
        frame.prepare(&[bike]).unwrap();
        assert_eq!(frame.packed[0].model[0][3],123456.);
        frame.prepare(&[]).unwrap();
        frame.prepare(&[bike]).unwrap();
        assert_eq!(frame.packed[0].model[0][3],654321.);
    }
    #[test]
    fn full_capacity_reordered_frames_do_not_allocate_and_invalid_packets_preserve_draw_data() {
        let parts = PreparedParts::prepare().unwrap();
        let mut f = Frame::new(&parts);
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), MAX_INSTANCES).unwrap();
        let leases: Vec<_> = (0..MAX_INSTANCES)
            .map(|_| ids.allocate().unwrap())
            .collect();
        let key = Key {
            kind: Kind::Bike,
            courier: None,
            detail: Detail::Fitted,
        };
        let mut input: Vec<_> = leases.iter().map(|l| instance(l.id(), key)).collect();
        let cap = f.cpu_bytes();
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for _ in 0..32 {
            input.rotate_left(1);
            let (s, r) = f.prepare(&input).unwrap();
            f.status = s;
            f.ranges = r;
        }
        let n = crate::city_cars::tests::ALLOCS.replace(None).unwrap();
        assert_eq!(n, 0);
        assert_eq!(f.cpu_bytes(), cap);
        assert_eq!(f.status.crank_parts, 4096);
        let bytes = bytemuck::cast_slice::<_, u8>(&f.packed).to_vec();
        for invalid in 0..6 {
            let mut bad = input[0];
            match invalid {
                0 => bad.frame[0][0] = f32::NAN,
                1 => bad.frame[0][0] *= 2.,
                2 => bad.cranks = None,
                3 => bad.figure_size = 0.,
                4 => bad.lamps = crate::car_environment::frame::PACKED_LIMIT,
                _ => bad.paint[3] = 0.5,
            };
            assert!(f.prepare(&[bad]).is_err());
        }
        assert!(f.prepare(&[input[0], input[0]]).is_err());
        assert_eq!(bytemuck::cast_slice::<_, u8>(&f.packed), bytes);
        assert_eq!(f.status.frames, MAX_INSTANCES);
        let (s, r) = f.prepare(&[]).unwrap();
        assert_eq!(s.frames, 0);
        assert!(r.iter().all(Range::is_empty));
    }
    #[test]
    fn source_area_preserves_real_lamps_wheel_packets_and_lambert_cranks() {
        let parts=PreparedParts::prepare().unwrap();
        let ids=CityIds::new(&GraphBudget::new(GraphLimits::default()),1).unwrap();
        let lease=ids.allocate().unwrap();
        let mut i=instance(lease.id(),Key{kind:Kind::Bike,courier:None,detail:Detail::Fitted});
        i.wheels=Some(sop_core::driving::CycleWheels{rotation:[1.2,0.8],steering:[0.2,0.],travel:[0.01,-0.01]});
        let mut f=Frame::new(&parts);
        for area in 0..7 {
            i.lamps=crate::car_environment::frame::pack_area(80,area).unwrap();
            let(s,_)=f.prepare(&[i]).unwrap();
            assert_eq!((s.frames,s.wheel_parts,s.crank_parts),(1,2,4));
            for p in &f.packed {assert_eq!(crate::car_environment::frame::unpack_area(p.paint[3] as u32),(80,area));}
            for(p,color)in f.cranks.iter().zip(f.crank_colours){assert_eq!(p.paint,color);}
        }
        let before=bytemuck::cast_slice::<_,u8>(&f.packed).to_vec();
        i.lamps=crate::car_environment::frame::PACKED_LIMIT;
        assert!(f.prepare(&[i]).is_err());
        assert_eq!(bytemuck::cast_slice::<_,u8>(&f.packed),before);
        assert_eq!(POSE_BYTES,80);
        assert_eq!(ENVIRONMENT_CPU_BYTES,16);
    }
    #[test]
    fn both_cycle_and_crank_shaders_validate_for_legacy_and_both_source_profiles() {
        for p in [
            None,
            Some(SourceProfile::BaseLightingNoPost),
            Some(SourceProfile::BaseLightingAtmosphereNoPost),
        ] {
            let cycle = shader(p).unwrap();
            let crank = match p {
                None => crate::city_cars::legacy_shader(),
                Some(SourceProfile::BaseLightingNoPost) => {
                    source_shaders::shader(Family::World).unwrap()
                }
                Some(_) => source_shaders::atmosphere_shader(Family::World).unwrap(),
            };
            for (code, entry) in [(cycle, "vs_cycle"), (crank, "vs_traffic")] {
                let module = wgpu::naga::front::wgsl::parse_str(&code)
                    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
                wgpu::naga::valid::Validator::new(
                    wgpu::naga::valid::ValidationFlags::all(),
                    wgpu::naga::valid::Capabilities::empty(),
                )
                .validate(&module)
                .unwrap();
                assert!(module.entry_points.iter().any(|e| e.name == entry));
            }
        }
        fn compile_send(r: &Renderer, p: &PreparedCycles, parts: &PreparedParts) {
            fn send(_: impl Send) {}
            send(r.prepare_city_cycles(p, parts));
        }
        let _ = compile_send;
    }
}
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Status {
    pub frames: usize,
    pub fitted: usize,
    pub crank_parts: usize,
    pub wheel_parts:usize,
    pub key_counts: [usize; BODY_KEYS],
}
// Compare against the last committed packet in the existing bank. Shorter
// draws need no tail clear. Growing again always writes the new suffix.
#[derive(Default)]
struct ChangedRows(Range<usize>);

impl ChangedRows {
    fn store(&mut self, data: &mut Vec<Packed>, index: usize, row: Packed) {
        if let Some(old) = data.get_mut(index) {
            if bytemuck::bytes_of(old) == bytemuck::bytes_of(&row) { return; }
            *old = row;
        } else {
            debug_assert_eq!(index, data.len());
            data.push(row);
        }
        if self.0.is_empty() { self.0 = index..index + 1; }
        else {
            self.0.start = self.0.start.min(index);
            self.0.end = self.0.end.max(index + 1);
        }
    }
}

struct Frame {
    changed: [ChangedRows; 2],
    wheel_capacity:usize,
    crank_colours: [[f32; 4]; 4],
    ids: Vec<u64>,
    plates:Vec<(u64,u32)>,
    next_plates:Vec<(u64,u32)>,
    tagged: Vec<Tagged>,
    packed: Vec<Packed>,
    cranks: Vec<Packed>,
    ranges: [Range<u32>; DRAW_KEYS],
    status: Status,
}
fn slot(key:Key)->usize{key.picture_slot()}
pub(crate) fn affine(matrix: [[f32; 4]; 4]) -> Result<glam::Mat4> {
    let m = glam::Mat4::from_cols_array_2d(&matrix);
    ensure!(
        m.is_finite()
            && matrix[0][3] == 0.
            && matrix[1][3] == 0.
            && matrix[2][3] == 0.
            && matrix[3][3] == 1.
            && m.determinant().is_finite()
            && m.determinant() > 1e-14,
        "invalid source cycle affine transform"
    );
    Ok(m)
}
impl Frame {
    #[cfg(test)]
    fn new(parts: &PreparedParts) -> Self {Self::new_ridden(parts,false)}
    fn new_ridden(parts:&PreparedParts,ridden:bool)->Self{
        let wheel_capacity=if ridden{RIDDEN_CAPACITY}else{1};
        let packed_capacity=if ridden{MAX_INSTANCES+2*RIDDEN_CAPACITY}else{PACKED_CAPACITY};
        Self {
            changed: Default::default(),
            wheel_capacity,
            crank_colours: std::array::from_fn(|i| {
                let c = parts.crank_colours()[i % 2];
                [c[0], c[1], c[2], 1.]
            }),
            ids: Vec::with_capacity(MAX_INSTANCES),
            plates:Vec::with_capacity(MAX_INSTANCES),next_plates:Vec::with_capacity(MAX_INSTANCES),
            tagged: Vec::with_capacity(packed_capacity),
            packed: Vec::with_capacity(packed_capacity),
            cranks: Vec::with_capacity(MAX_INSTANCES * 6),
            ranges: std::array::from_fn(|_| 0..0),
            status: Status::default(),
        }
    }
    fn prepare(&mut self, instances: &[CycleInstance]) -> Result<(Status, [Range<u32>; DRAW_KEYS])> {
        ensure!(instances.len() <= MAX_INSTANCES, "cycle frame capacity");
        ensure!(instances.iter().filter(|i|i.wheels.is_some()).count()<=self.wheel_capacity,"physical Bike wheel capacity");
        self.ids.clear();
        for i in instances {
            let m = affine(i.frame)?;
            for a in 0..3 {
                for b in a..3 {
                    ensure!(
                        (m.col(a).truncate().dot(m.col(b).truncate())
                            - if a == b { 1. } else { 0. })
                        .abs()
                            < 0.001,
                        "cycle packet must supply original rigid frame"
                    );
                }
            }
            ensure!(
                i.paint[..3]
                    .iter()
                    .all(|v| v.is_finite() && (0.0..=1.).contains(v))
                    && matches!(i.paint[3],1.|2.)
                    && i.lamps < crate::car_environment::frame::PACKED_LIMIT
                    && i.figure_size.is_finite()
                    && i.figure_size > 0.
                    && f64::from(i.figure_size) <= SOURCE_SCALE + 1e-6,
                "invalid cycle paint/size/lamp inputs"
            );
            if let Some(w)=i.wheels{
                ensure!(self.wheel_capacity>1||(i.key.kind==Kind::Bike&&i.key.courier.is_none()),"external wheels require authenticated cycle variant");
                ensure!(w.rotation.into_iter().chain(w.steering).chain(w.travel).all(f64::is_finite)&&w.steering.into_iter().all(|v|v.abs()<=std::f64::consts::FRAC_PI_2)&&w.travel.into_iter().all(|v|v.abs()<=0.1),"invalid actual Bike wheel readback");
            }
            if let Some(lean)=i.stand {
                ensure!(lean.is_finite() && lean.abs()<std::f32::consts::FRAC_PI_2 && i.key.detail==Detail::Fitted,"parked stand");
            }
            if i.shared.is_some(){ensure!(i.key.kind==Kind::Bike,"shared bicycle model");}
            let moving = i.key.kind == Kind::Bike && i.key.detail == Detail::Fitted;
            ensure!(
                i.cranks.is_some() == moving,
                "source fitted Bike requires real moving-crank packet only"
            );
            if let Some(parts) = i.cranks {
                for m in parts {
                    affine(glam::Mat4::from_cols_array(&m).to_cols_array_2d())?;
                }
            }
            self.ids.push(i.id.encoded());
        }
        self.ids.sort_unstable();
        ensure!(
            self.ids.windows(2).all(|p| p[0] != p[1]),
            "duplicate cycle identity"
        );
        self.next_plates.clear();
        for i in instances.iter().filter(|i|i.key.kind==Kind::Moto){
            let id=i.id.encoded();
            let old=self.plates.binary_search_by_key(&id,|x|x.0).ok().map(|k|self.plates[k].1);
            if let Some(plate)=old.or((i.key.detail==Detail::Fitted).then_some(i.registration)){
                ensure!((100000..=999999).contains(&plate),"invalid cycle registration");
                self.next_plates.push((id,plate));
            }
        }
        self.next_plates.sort_unstable_by_key(|x|x.0);
        std::mem::swap(&mut self.plates,&mut self.next_plates);
        self.tagged.clear();
        // All fallible validation precedes changes to retained GPU mirrors.
        self.changed = Default::default();
        let mut crank_count = 0;
        let mut crank = |row| {
            self.changed[1].store(&mut self.cranks, crank_count, row);
            crank_count += 1;
        };
        let mut status = Status {
            frames: instances.len(),
            ..Default::default()
        };
        for i in instances {
            let key = slot(i.key);
            let shared=i.shared.filter(|_|i.key.detail==Detail::Fitted)
                .map(|s|BODY_KEYS*4+usize::from(s==SharedBike::Pedalek)*4);
            let scale = (f64::from(i.figure_size) / SOURCE_SCALE).min(1.);
            let mut model = (glam::DMat4::from_cols_array_2d(&i.frame.map(|c| c.map(f64::from)))
                * glam::DMat4::from_scale(glam::DVec3::splat(scale)))
            .as_mat4()
            .to_cols_array_2d();
            // The first affine column has a spare w. Restore zero before
            // transforming vertices, including in the shared shadow shader.
            if i.key.kind==Kind::Moto && i.key.detail==Detail::Fitted {
                let k=self.plates.binary_search_by_key(&i.id.encoded(),|x|x.0).unwrap();
                model[0][3]=self.plates[k].1 as f32;
            }
            let paint=[i.paint[0],i.paint[1],i.paint[2],i.lamps as f32];
            if let Some(w)=i.wheels{
                let base=shared.map_or(BODY_KEYS+key*3,|start|start+1);
                self.tagged.push(Tagged{key:base,pose:Packed{model,paint}});
                let frame=glam::DMat4::from_cols_array_2d(&i.frame.map(|c|c.map(f64::from)));
                for n in 0..2{
                    // Source vertices are in1.35 units; all suspension/spin
                    // inputs remain life-size until this final presentation fit.
                    let g=sop_world::models::cycles::wheel_geometry(i.key.kind);
                    let centre=glam::dvec3(if n==0{g.front}else{g.rear},g.radius,0.);
                    let wheel=frame*glam::DMat4::from_scale(glam::DVec3::splat(f64::from(i.figure_size)))
                        *glam::DMat4::from_translation(centre+glam::dvec3(0.,w.travel[n],0.))
                        *glam::DMat4::from_rotation_y(w.steering[n])
                        *glam::DMat4::from_rotation_z(-w.rotation[n])
                        *glam::DMat4::from_translation(-centre)
                        *glam::DMat4::from_scale(glam::DVec3::splat(1./SOURCE_SCALE));
                    self.tagged.push(Tagged{key:base+1+n,pose:Packed{model:wheel.as_mat4().to_cols_array_2d(),paint}});
                }
                status.wheel_parts+=2;
            }else{self.tagged.push(Tagged{key:shared.unwrap_or(key),pose:Packed{model,paint}});}
            status.key_counts[key] += 1;
            status.fitted += usize::from(i.key.detail == Detail::Fitted);
            if let Some(matrices) = i.cranks {
                for (matrix, paint) in matrices.into_iter().zip(self.crank_colours) {
                    crank(Packed {
                        model: glam::Mat4::from_cols_array(&matrix).to_cols_array_2d(),
                        paint,
                    });
                }
            }
            if let Some(lean)=i.stand {
                let moto=i.key.kind==Kind::Moto;
                let (x,z,foot_z,width)=if moto {(-0.22,-0.131,-0.31,0.025)}else{(-0.145,-0.047,-0.215,0.016)};
                let lean=f64::from(lean);
                let foot_y=0.009-foot_z*lean.tan();
                use glam::{DVec3,DMat4,DQuat,dvec3};
                let arm=dvec3(-0.087,foot_y-0.31,foot_z-z);
                let size=f64::from(i.figure_size);
                let frame=DMat4::from_cols_array_2d(&i.frame.map(|c|c.map(f64::from)));
                let strut=DMat4::from_scale_rotation_translation(
                    dvec3(width,arm.length(),width)*size,DQuat::from_rotation_arc(DVec3::Y,arm.normalize()),
                    dvec3(x-0.0435,(0.31+foot_y)*0.5,(z+foot_z)*0.5)*size);
                let foot=DMat4::from_scale_rotation_translation(
                    dvec3(0.05,0.018,0.035)*size,DQuat::from_rotation_x(lean),dvec3(x-0.087,foot_y,foot_z)*size);
                for (m,paint) in [strut,foot].into_iter().zip(self.crank_colours){
                    crank(Packed{model:(frame*m).as_mat4().to_cols_array_2d(),paint});
                }
            }
        }
        self.cranks.truncate(crank_count);
        status.crank_parts = crank_count;

        // Count once, then scatter in source order. The old implementation
        // sorted the whole packet and scanned it once for each of 88 keys.
        let mut cursors = [0usize; DRAW_KEYS];
        for t in &self.tagged { cursors[t.key] += 1; }
        let mut total = 0;
        let ranges = std::array::from_fn(|key| {
            let start = total;
            total += cursors[key];
            cursors[key] = start;
            start as u32..total as u32
        });
        let old = self.packed.len();
        self.packed.resize(total, Packed { model: [[0.; 4]; 4], paint: [0.; 4] });
        if old < total { self.changed[0].0 = old..total; }
        for t in &self.tagged {
            let cursor = &mut cursors[t.key];
            self.changed[0].store(&mut self.packed, *cursor, t.pose);
            *cursor += 1;
        }
        Ok((status, ranges))
    }
    fn cpu_bytes(&self) -> usize {
        size_of::<Self>()
            + self.ids.capacity() * 8
            + (self.plates.capacity()+self.next_plates.capacity()) * size_of::<(u64,u32)>()
            + self.tagged.capacity() * size_of::<Tagged>()
            + (self.packed.capacity() + self.cranks.capacity()) * 80
    }
}
/// Same current Native vehicle profile as near four-wheel cars, specialized to
/// cycle hinge data. Source profiles borrow the existing registration atlas.
pub fn shader(profile: Option<SourceProfile>) -> Result<String> {
    let mut code = match profile {
        None => include_str!("../../../shaders/hatch.wgsl").to_owned(),
        Some(SourceProfile::BaseLightingNoPost) => source_shaders::shader(Family::Hatch)?,
        Some(SourceProfile::BaseLightingAtmosphereNoPost) => {
            source_shaders::atmosphere_shader(Family::Hatch)?
        }
    };
    let start = code
        .find("struct Hatch")
        .context("cycle vehicle shader moved")?;
    let end = code
        .find("struct Output")
        .context("cycle vehicle output moved")?;
    code.replace_range(
        start..end,
        "@group(0) @binding(0) var<uniform> camera:Camera;\n",
    );
    let begin = code
        .find("@vertex fn vs_main")
        .context("cycle vehicle vertex moved")?;
    let lighting = if profile.is_some() {
        "lighting"
    } else {
        "light"
    };
    let end = code
        .find(&format!("fn {lighting}(in:Output"))
        .context("cycle lighting moved")?;
    let depth = if profile == Some(SourceProfile::BaseLightingAtmosphereNoPost) {
        "out.view_depth=out.clip.w;"
    } else {
        ""
    };
    let vertex = format!(
        r#"fn cycle_normal(m:mat4x4<f32>,n:vec3<f32>)->vec3<f32>{{let a=m[0].xyz;let b=m[1].xyz;let c=m[2].xyz;let bc=cross(b,c);return (bc*n.x+cross(c,a)*n.y+cross(a,b)*n.z)/dot(a,bc);}}
@vertex fn vs_cycle(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) color:vec3<f32>,@location(3) painted:f32,@location(4) m0:vec4<f32>,@location(5) m1:vec4<f32>,@location(6) m2:vec4<f32>,@location(7) m3:vec4<f32>,@location(8) paint:vec4<f32>)->Output{{
 let model=mat4x4<f32>(vec4(m0.xyz,0.),m1,m2,m3);var out:Output;let own=f32(u32(floor(painted))%16u);let lamp=floor(own*.5+.01);out.color=color*mix(vec3(1.),paint.rgb,own-2.*lamp);out.lit=0.;
 if(lamp>.5){{let flags=u32(paint.w);let tail=f32((flags/32u)%4u);out.lit=select(select(tail*.45,1.5,tail>1.5),f32((flags/16u)%2u),lamp<2.5);if((flags/u32(exp2(lamp-1.)))%2u>0u){{out.lit=-1.;out.color=vec3(.05,.05,.055);}}}}
 let brightness=dot(color,vec3(.3,.59,.11));let glazed=brightness<.04&&color.b>color.r*1.25;out.coat=select(1.,mix(.08,1.,smoothstep(.035,.17,brightness)),own==0.&&!glazed);if painted>=16. && painted<32.{{out.coat=.08;}}out.plate=vec2(-1.);
 if painted>=32. && m0.w>0.{{let glyph=u32(painted)/16u-2u;let slot=f32(glyph/4u);
 let digit=select(f32(u32(floor(m0.w/pow(10.,min(5.,6.-slot))))%10u),10.,slot==1.);
 out.plate=vec2((digit+.02+.96*f32(glyph%2u))/16.,.02+.96*f32((glyph/2u)%2u));}}
 if (u32(paint.w)&128u)!=0u{{let baked=color*mix(vec3(1.),paint.rgb,select(0.,1.,own==1.));let g=.02+.05*(baked.r+baked.g+baked.b)/3.;out.color=vec3(g,g,g*1.05);out.lit=-2.;out.coat=mix(.08,1.,smoothstep(.035,.17,g));}}
 let world=model*vec4(position,1.);out.world=world.xyz;out.normal=cycle_normal(model,normal);out.clip=camera.view_projection*world;{depth}return out;
}}
"#
    );
    code.replace_range(begin..end, &vertex);
    let begin = code.find("@fragment fn fs_opaque").unwrap();
    let end = code.find("@fragment fn fs_glazing").unwrap();
    let value = format!("vec4({lighting}(in,front,plate_color,in.coat),1.)");
    let samples=if profile.is_some(){
        "let uv=vec2(in.plate.x,1.-in.plate.y);let dx=dpdx(uv);let dy=dpdy(uv);if(in.plate.x>=0.){plate_color=textureSampleGrad(registration,registration_sampler,uv,dx,dy).rgb;}"
    }else{""};
    let value = if profile == Some(SourceProfile::BaseLightingAtmosphereNoPost) {
        format!("source_apply_fog({value},in.view_depth)")
    } else {
        value
    };
    code.replace_range(begin..end,&format!("@fragment fn fs_opaque(in:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{{var plate_color=vec3(1.);{samples}return {value};}}\n"));
    if profile.is_some(){code.insert_str(0,"@group(1) @binding(0) var registration:texture_2d<f32>;\n@group(1) @binding(1) var registration_sampler:sampler;\n");code=crate::car_environment::hatch_family(&code,"paint.w")?;}
    Ok(code)
}
struct Mesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}
struct Scene {
    token: Arc<()>,
    profile: SourceProfile,
    samples: u32,
}
pub struct ReadyCityCycles {
    environment:Option<Arc<()>>,
    external_bike:bool,
    ridden_wheels:Option<Arc<RiddenWheels>>,
    source: PreparedCycles,
    renderer: Arc<()>,
    generation: u64,
    scene: Option<Scene>,
    geometry: Mesh,
    crank: Mesh,
    frames: wgpu::Buffer,
    cranks: wgpu::Buffer,
    legacy: [crate::sun_shadows::Pipeline; 2],
    pipelines: Option<[crate::sun_shadows::Pipeline; 2]>,
    plates:Option<(wgpu::Texture,wgpu::BindGroup)>,
    empty: wgpu::BindGroup,
    _empty_layout: wgpu::BindGroupLayout,
    frame: Frame,
}
/// Exact retained typed vector/handle ceiling for the existing ridden bank.
/// Source Arcs are charged once by the prepared-asset owner.
pub const RIDDEN_CPU_CAPACITY_BYTES:usize=size_of::<ReadyCityCycles>()+MAX_INSTANCES*(8+2*size_of::<(u64,u32)>())+(MAX_INSTANCES+2*RIDDEN_CAPACITY)*(size_of::<Tagged>()+size_of::<Packed>())+MAX_INSTANCES*6*size_of::<Packed>();
pub fn ridden_gpu_bytes(_source:&PreparedCycles,parts:&PreparedParts)->usize{
    BANK.len()+parts.crank_vertices().len()*40+parts.crank_indices().len()*4+(MAX_INSTANCES*7+2*RIDDEN_CAPACITY)*POSE_BYTES
}
impl ReadyCityCycles {
    /// Maximum one publication's mutable Queue payload; geometry/images are immutable.
    pub(crate) fn queue_bytes(&self)->u64{self.frames.size()+self.cranks.size()}
    pub fn owns(&self, s: &PreparedCycles) -> bool {
        std::ptr::eq(self.source.meshes(), s.meshes())
    }
    pub fn buffer_bytes(&self) -> u64 {
        self.frames.size()
            + self.cranks.size()
            + self.crank.vertices.size()
            + self.crank.indices.size()
            + self.geometry.vertices.size() + self.geometry.indices.size()
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>() - size_of::<Frame>()
            + self.frame.cpu_bytes()

    }
    fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner) && self.generation == r.source_generation,
            "cycle renderer/generation mismatch"
        );
        if let Some((texture,_))=&self.plates{ensure!(r.hatch.as_ref().is_some_and(|h|h.registration_resources().0==texture),"cycle registration atlas replaced");}
        if let Some(owner)=&self.environment{ensure!(Arc::ptr_eq(owner,&r.car_environment()?.token),"cycle car environment owner replaced");}
        match (&self.scene, &r.source_scene) {
            (Some(a), Some(b)) => {
                r.check_source_owner(b)?;
                ensure!(
                    Arc::ptr_eq(&a.token, b.city_token())
                        && a.profile == b.profile()
                        && a.samples == b.sample_count(),
                    "cycle scene/profile owner mismatch"
                );
            }
            (None, None) => {}
            _ => anyhow::bail!("cycle source profile changed; prepare again"),
        };
        Ok(())
    }
    pub(crate) fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        source: bool,
        environment:Option<&'a wgpu::BindGroup>,
    ) {
        if self.frame.status.frames == 0 {
            return;
        }
        let pipelines = if source {
            self.pipelines.as_ref().unwrap()
        } else {
            &self.legacy
        };
        if source {
            p.set_bind_group(1, &self.plates.as_ref().expect("checked cycle atlas").1, &[]);
            p.set_bind_group(2, environment.expect("checked cycle environment"), &[]);
        }
        p.set_pipeline(&pipelines[0]);
        p.set_vertex_buffer(1, self.frames.slice(..));
        let m=&self.geometry;
        p.set_vertex_buffer(0,m.vertices.slice(..));
        p.set_index_buffer(m.indices.slice(..),wgpu::IndexFormat::Uint32);
        for (key,range) in self.frame.ranges.iter().enumerate() {
            if range.is_empty() {
                continue;
            }
            let span=draw_span(key);
            p.draw_indexed(span.clone(),0,range.clone());
            stats.actor_draws += 1;
            stats.city_cycle_draws += 1;
            if (BODY_KEYS..BODY_KEYS*4).contains(&key)&&!(key-BODY_KEYS).is_multiple_of(3)||key>=BODY_KEYS*4&&key%4>=2{stats.cycle_wheel_draws+=1;stats.cycle_wheel_instances+=u64::from(range.end-range.start);}
            stats.triangles += u64::from(span.end-span.start) * u64::from(range.end - range.start) / 3;
        }
        if source{p.set_bind_group(1,&self.empty,&[]);p.set_bind_group(2,&self.empty,&[]);}
        self.draw_cranks(p, stats, &pipelines[1]);
        stats.city_cycle_instances += self.frame.status.frames as u64;
    }

    // cycleCranks.ts owns a MIRROR_LAYER mesh outside CarPool.allMeshes().
    // Only its Lambert recipe is eligible while capturing a car probe.
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn probe_cranks(&self) -> Option<[&crate::antialiasing::Pipeline; 1]> {
        self.pipelines.as_ref().map(|p| [p[1].aa()])
    }

    pub(crate) fn draw_cranks<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        pipeline: &'a wgpu::RenderPipeline,
    ) {
        if self.frame.status.crank_parts > 0 {
            p.set_pipeline(pipeline);
            p.set_vertex_buffer(0, self.crank.vertices.slice(..));
            p.set_vertex_buffer(1, self.cranks.slice(..));
            p.set_index_buffer(self.crank.indices.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(
                0..self.crank.count,
                0,
                0..self.frame.status.crank_parts as u32,
            );
            stats.actor_draws += 1;
            stats.cycle_crank_draws += 1;
            stats.triangles +=
                u64::from(self.crank.count) * self.frame.status.crank_parts as u64 / 3;
        }
        stats.cycle_crank_instances += self.frame.status.crank_parts as u64;
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        source: bool,
        environment:Option<&'a wgpu::BindGroup>,
    ) {
        if self.frame.status.frames == 0 {
            return;
        }
        let pipelines = if source {
            self.pipelines.as_ref().unwrap()
        } else {
            &self.legacy
        };
        if source {
            p.set_bind_group(1, &self.plates.as_ref().expect("checked cycle atlas").1, &[]);
            p.set_bind_group(2, environment.expect("checked cycle environment"), &[]);
        }
        p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(&pipelines[0]));
        p.set_vertex_buffer(1, self.frames.slice(..));
        let m=&self.geometry;
        p.set_vertex_buffer(0,m.vertices.slice(..));
        p.set_index_buffer(m.indices.slice(..),wgpu::IndexFormat::Uint32);
        for (key,range) in self.frame.ranges.iter().enumerate() {
            if range.is_empty() {
                continue;
            }
            let span=draw_span(key);
            p.draw_indexed(span.clone(),0,range.clone());
            stats.actor_draws += 1;
            stats.city_cycle_draws += 1;
            if (BODY_KEYS..BODY_KEYS*4).contains(&key)&&!(key-BODY_KEYS).is_multiple_of(3)||key>=BODY_KEYS*4&&key%4>=2{stats.cycle_wheel_draws+=1;stats.cycle_wheel_instances+=u64::from(range.end-range.start);}
            stats.triangles += u64::from(span.end-span.start) * u64::from(range.end - range.start) / 3;
        }
        if source{p.set_bind_group(1,&self.empty,&[]);p.set_bind_group(2,&self.empty,&[]);}
        if self.frame.status.crank_parts > 0 {
            p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(&pipelines[1]));
            p.set_vertex_buffer(0, self.crank.vertices.slice(..));
            p.set_vertex_buffer(1, self.cranks.slice(..));
            p.set_index_buffer(self.crank.indices.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(
                0..self.crank.count,
                0,
                0..self.frame.status.crank_parts as u32,
            );
            stats.actor_draws += 1;
            stats.cycle_crank_draws += 1;
            stats.triangles +=
                u64::from(self.crank.count) * self.frame.status.crank_parts as u64 / 3;
        }
        stats.city_cycle_instances += self.frame.status.frames as u64;
        stats.cycle_crank_instances += self.frame.status.crank_parts as u64;
    }
}
fn pipeline(
    r: &Renderer,
    code: &str,
    empty: &wgpu::BindGroupLayout,
    shared: Option<&wgpu::BindGroupLayout>,
    environment:Option<&wgpu::BindGroupLayout>,
    samples: u32,
    crank: bool,
) -> crate::sun_shadows::Pipeline {
    let mut groups = vec![Some(&r.camera_layout)];
    if let Some(s) = shared {
        groups.extend([Some(empty), Some(environment.unwrap_or(empty)), Some(s)]);
    }
    let layout = r
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("retained source cycle layouts"),
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
    let module = r.create_car_shader(wgpu::ShaderModuleDescriptor {
        label: Some("source cycle/crank material"),
        source: wgpu::ShaderSource::Wgsl(code.into()),
    });
    crate::sun_shadows::Pipeline::new(&r.device,&wgpu::RenderPipelineDescriptor {
            label: Some("retained cycle actual source family"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(if crank { "vs_traffic" } else { "vs_cycle" }),
                compilation_options: Default::default(),
                buffers: &crate::city_cars::vertex_layouts().map(Some),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(if crank {
                    "fs_traffic"
                } else {
                    "fs_opaque"
                }),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: if shared.is_some() {
                        SCENE_FORMAT
                    } else {
                        r.format
                    },
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: if crank { Some(wgpu::Face::Back) } else { None },
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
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
        })
}
impl Renderer {
    pub async fn prepare_city_cycles(&self,source:&PreparedCycles,parts:&PreparedParts)->Result<ReadyCityCycles>{self.prepare_city_cycles_with_bike(source,parts,false).await}
    pub async fn prepare_city_cycles_with_bike(
        &self,
        source: &PreparedCycles,
        parts: &PreparedParts,
        external_bike:bool,
    ) -> Result<ReadyCityCycles> {
        self.prepare_city_cycles_with_ridden(source,parts,external_bike,None).await
    }
    pub async fn prepare_city_cycles_with_ridden(&self,source:&PreparedCycles,parts:&PreparedParts,external_bike:bool,ridden:Option<&Arc<RiddenWheels>>)->Result<ReadyCityCycles>{
        ensure!(ridden.is_none_or(|r|external_bike&&r.owns(source)),"foreign physical Bike wheel source");
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let l = self.device.limits();
        ensure!(
            l.max_vertex_buffers >= 2
                && l.max_vertex_attributes >= 9
                && l.max_vertex_buffer_array_stride >= 80
                && l.max_buffer_size >= (MAX_INSTANCES * 6 * 80) as u64,
            "cycle instance/vertex limits"
        );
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
                .context("cycle lighting missing")?;
            Some(
                if s.profile == SourceProfile::BaseLightingAtmosphereNoPost {
                    &self
                        .shared_atmosphere
                        .as_ref()
                        .context("cycle atmosphere missing")?
                        .layout
                } else {
                    light.layout()
                },
            )
        } else {
            None
        };
        ensure!(scene.is_none()||l.max_inter_stage_shader_variables>crate::source_wear::ORIGINAL_LOCATION,"cycle Source environment varying limit");
        let environment=scene.as_ref().map(|_|self.car_environment()).transpose()?;
        let code = shader(None)?;
        let source_code = scene
            .as_ref()
            .map(|s| shader(Some(s.profile)))
            .transpose()?;
        let crank_source = scene
            .as_ref()
            .map(|s| {
                if s.profile == SourceProfile::BaseLightingAtmosphereNoPost {
                    source_shaders::atmosphere_shader(Family::World)
                } else {
                    source_shaders::shader(Family::World)
                }
            })
            .transpose()?;
        ensure!(BANK.len() as u64<=l.max_buffer_size,"cycle static streams");
        // Adapt the exact shared source unit box to the shared 40B traffic
        // stream once, cold. Colours belong to the source instance attribute.
        let box_vertices = parts
            .crank_vertices()
            .map(|v| sop_world::models::cycles::Vertex {
                position: v.position,
                normal: v.normal,
                color: [1.; 3],
                painted: 1.,
            });
        let payload=BANK.len()+box_vertices.len()*40+parts.crank_indices().len()*4+MAX_INSTANCES*7*80;
        let extra=if external_bike{2*if ridden.is_some(){RIDDEN_CAPACITY}else{1}*80}else{0};
        let upload=street::VERTICES.max(BANK.len()-street::VERTICES);
        let current=self.retained_city_cycle_buffer_bytes() as usize;
        ensure!(current+payload+extra+upload <= 16 * 1024 * 1024, "cycle current/replacement/upload budget");
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mesh = |vertices: &[sop_world::models::cycles::Vertex], indices: &[u32]| Mesh {
            vertices: self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("actual source cycle vertices"),
                    contents: bytemuck::cast_slice(vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
            indices: self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("actual source cycle triangles"),
                    contents: bytemuck::cast_slice(indices),
                    usage: wgpu::BufferUsages::INDEX,
                }),
            count: indices.len() as u32,
        };
        let geometry=Mesh{
            vertices:self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor{
                label:Some("Source bike, moped and shared frame vertices"),contents:&BANK[..street::VERTICES],usage:wgpu::BufferUsages::VERTEX}),
            indices:self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor{
                label:Some("Source frame and hinge ranges"),contents:&BANK[street::VERTICES..],usage:wgpu::BufferUsages::INDEX}),
            count:((BANK.len()-street::VERTICES)/4)as u32,
        };
        let crank = mesh(&box_vertices, parts.crank_indices());
        let buffer = |count, label| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (count * 80) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let frames = buffer(if external_bike{MAX_INSTANCES+2*if ridden.is_some(){RIDDEN_CAPACITY}else{1}}else{MAX_INSTANCES}, "retained cycle frames");
        let cranks = buffer(MAX_INSTANCES * 6, "retained source crank parts");
        let empty_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("cycle unused slots"),
                entries: &[],
            });
        let empty = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cycle unused slots"),
            layout: &empty_layout,
            entries: &[],
        });
        let atlas_layout=self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{
            label:Some("motorbike registration layout"),entries:&crate::city_cars::near::police::registration_layout_entries(),
        });
        let plates=if scene.is_some(){
            let (texture,sampler,_)=self.hatch.as_ref().context("missing cycle registration owner")?.registration_resources();
            let view=texture.create_view(&Default::default());
            let group=self.device.create_bind_group(&wgpu::BindGroupDescriptor{
                label:Some("motorbike registration atlas"),layout:&atlas_layout,entries:&[
                    wgpu::BindGroupEntry{binding:0,resource:wgpu::BindingResource::TextureView(&view)},
                    wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::Sampler(sampler)},
                ],
            });
            Some((texture.clone(),group))
        }else{None};
        // Body and crank are independent. Keep both legacy and Source banks
        // complete and retain the original body-first draw order.
        use crate::antialiasing::street_variants;
        let (legacy, legacy_worker) = street_variants::prepare(self, |slot| {
            if slot == 0 {
                pipeline(self, &code, &empty_layout, None, None, 1, false)
            } else {
                pipeline(self, &crate::city_cars::legacy_shader(), &empty_layout, None, None, 1, true)
            }
        }, street_variants::pop);
        let (pipelines, source_worker) = if let Some(code) = source_code {
            let crank = crank_source.unwrap();
            let samples = scene.as_ref().unwrap().samples;
            let (bank, worker) = street_variants::prepare(self, |slot| {
                if slot == 0 {
                    pipeline(self, &code, &atlas_layout, shared, environment.map(|e| &e.layout), samples, false)
                } else {
                    pipeline(self, &crank, &empty_layout, shared, None, samples, true)
                }
            }, street_variants::pop);
            (Some(bank), worker)
        } else {
            (None, Vec::new())
        };
        let validation = validation.pop();
        let oom = oom.pop();
        let submission = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(std::time::Duration::from_secs(30)),
        })?;
        let validation = validation.await;
        let oom = oom.await;
        for result in [legacy_worker, source_worker].into_iter().flatten() {
            result.await?;
        }
        if let Some(e) = validation.or(oom) {
            anyhow::bail!("complete cycle GPU preparation: {e}");
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let ready = ReadyCityCycles {
            environment:environment.map(|e|e.token.clone()),
            external_bike,
            ridden_wheels:ridden.cloned(),
            source: source.clone(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene,
            geometry,
            crank,
            frames,
            cranks,
            legacy,
            pipelines,
            empty,
            plates,
            _empty_layout: empty_layout,
            frame: Frame::new_ridden(parts,ridden.is_some()),
        };
        ensure!(
            ready.buffer_bytes()==(payload+extra)as u64,
            "actual unique cycle buffers match prepaid resident quote"
        );
        ensure!(
            ready.buffer_bytes() <= 16 * 1024 * 1024,
            "cycle GPU bank budget"
        );
        ready.check(self)?;
        Ok(ready)
    }
    pub fn install_city_cycles(
        &mut self,
        ready: ReadyCityCycles,
        source: &PreparedCycles,
    ) -> Result<()> {
        ready.check(self)?;
        ensure!(ready.owns(source), "cycle model owner mismatch");
        self.city_cycles = Some(ready);
        Ok(())
    }
    pub fn update_city_cycles(&mut self, instances: &[CycleInstance]) -> Result<()> {
        self.city_cycles
            .as_ref()
            .context("cycles not prepared")?
            .check(self)?;
        let bank = self.city_cycles.as_mut().unwrap();
        ensure!(bank.external_bike||instances.iter().all(|i|i.wheels.is_none()),"actual Bike wheel bank unavailable");
        ensure!(bank.ridden_wheels.is_some()||instances.iter().all(|i|i.wheels.is_none()||i.key.courier.is_none()),"actual courier Bike wheel bank unavailable");
        let (status, ranges) = bank.frame.prepare(instances)?;
        for ((buffer, data), dirty) in [
            (&bank.frames, bank.frame.packed.as_slice()),
            (&bank.cranks, bank.frame.cranks.as_slice()),
        ].into_iter().zip(&bank.frame.changed) {
            let data = &data[dirty.0.clone()];
            if !data.is_empty() {
                let offset = (dirty.0.start * POSE_BYTES) as u64;
                self.queue.write_buffer(buffer, offset, bytemuck::cast_slice(data));
                if self.profiling {
                    let mut u = self.uploads.lock().unwrap();
                    u.0 += (data.len() * 80) as u64;
                    u.1 += 1;
                }
            }
        }
        bank.frame.status = status;
        bank.frame.ranges = ranges;
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Cycles, instances.iter().map(|i| {
            let h = if i.key.courier.is_some() { 1.95 * i.figure_size } else { 1.25 };
            crate::dlss_nr::Actor::new(i.id.encoded(), 0, i.frame, [[-1.12, 0.025, -0.36], [1.12, h, 0.36]])
        }));
        Ok(())
    }
    pub fn city_two_wheel_wheels_ready(&self,source:&PreparedCycles,kind:Kind)->bool{
        if kind==Kind::Bike{return self.city_bike_wheels_ready(source);}
        self.city_cycles.as_ref().is_some_and(|c|c.ridden_wheels.as_ref().is_some_and(|r|r.owns(source)&&[Detail::Overhead,Detail::Fitted].into_iter().all(|detail|(0..3).all(|p|r.indices(Key{kind,courier:None,detail},p).is_some())))&&c.owns(source)&&c.check(self).is_ok())
    }
    pub fn city_ridden_wheels_ready(&self,source:&PreparedCycles)->bool{self.city_cycles.as_ref().is_some_and(|c|c.ridden_wheels.as_ref().is_some_and(|w|w.owns(source))&&c.owns(source)&&c.check(self).is_ok())}
    pub fn city_bike_wheels_ready(&self,source:&PreparedCycles)->bool{self.city_cycles.as_ref().is_some_and(|c|c.external_bike&&c.owns(source)&&c.check(self).is_ok())}
    /// A ready model bank alone does not prove this body is in the accepted picture.
    pub fn cycle_light_picture(&self, id: CityActorId) -> Result<bool> {
        let Some(bank) = &self.city_cycles else { return Ok(false) };
        bank.check(self)?;
        Ok(bank.frame.ids.binary_search(&id.encoded()).is_ok())
    }
    pub fn city_cycles_ready(&self) -> bool {
        self.city_cycles
            .as_ref()
            .is_some_and(|c| c.check(self).is_ok())
    }
    pub fn city_cycle_status(&self) -> Option<Status> {
        self.city_cycles.as_ref().map(|c| c.frame.status)
    }
    pub fn city_cycle_environment_ready(&self)->bool{
        self.city_cycles.as_ref().is_some_and(|c|c.environment.is_some()&&c.pipelines.is_some()&&c.check(self).is_ok())
    }
    pub fn retained_city_cycle_buffer_bytes(&self) -> u64 {
        self.city_cycles
            .as_ref()
            .map_or(0, ReadyCityCycles::buffer_bytes)
    }
    /// Staging/handles only. PreparedCycles arrays share one Arc with host and
    /// are charged once to that CPU asset, never copied by this readiness.
    pub fn retained_city_cycle_cpu_bytes(&self) -> usize {
        self.city_cycles
            .as_ref()
            .map_or(0, ReadyCityCycles::retained_cpu_bytes)
    }
    pub(crate) fn check_city_cycles_source(&self) -> Result<()> {
        if let Some(c) = &self.city_cycles
            && c.frame.status.frames > 0
        {
            c.check(self)?;
            ensure!(c.pipelines.is_some(), "cycle source profile not prepared");
        }
        Ok(())
    }
}
