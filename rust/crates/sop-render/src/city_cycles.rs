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
const DRAW_KEYS:usize=BODY_KEYS*4;
// Every already-admitted body may own two genuine physical wheel packets.
// This is a subset of the existing instance envelope, not a second actor cap.
const RIDDEN_CAPACITY:usize=MAX_INSTANCES;
const PACKED_CAPACITY:usize=MAX_INSTANCES+2;
#[derive(Clone, Copy)]
pub struct CycleInstance {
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
            assert_eq!(f.packed[k].model, expected.as_mat4().to_cols_array_2d());
        }
        let original: Vec<_> = input.iter().filter_map(|i| i.cranks).flatten().collect();
        for (i, p) in f.cranks.iter().enumerate() {
            assert_eq!(
                glam::Mat4::from_cols_array_2d(&p.model).to_cols_array(),
                original[i]
            );
            assert_eq!(p.paint[..3], parts.crank_colours()[i % 2]);
        }
        let gpu = source
            .meshes()
            .iter().chain(source.parcel_meshes())
            .map(|m| m.vertices().len() * 40 + m.indices().len() * 4)
            .sum::<usize>()
            + 24 * 40
            + 36 * 4
            + MAX_INSTANCES * 5 * 80
            + 2*80
            + [Detail::Overhead,Detail::Fitted].into_iter().map(|detail|(0..3).map(|p|source.bike_part_indices(detail,p).len()*4).sum::<usize>()).sum::<usize>();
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
        let baseline=source.meshes().iter().chain(source.parcel_meshes()).map(|m|m.vertices().len()*40+m.indices().len()*4).sum::<usize>()+24*40+36*4+MAX_INSTANCES*5*80;
        let split=source.meshes().iter().chain(source.parcel_meshes()).map(|m|m.indices().len()*4).sum::<usize>()+2*RIDDEN_CAPACITY*80;
        let removed_duplicates=source.meshes().iter().chain(source.parcel_meshes()).map(|m|3*m.vertices().len()*40).sum::<usize>();
        assert_eq!(removed_duplicates,7_613_760,"same20 authentic keys; only repeated immutable vertex allocations removed");
        assert_eq!(ridden_gpu_bytes(&source,&parts),baseline+split,"complete retained base vertices, all part indices and pose banks");
        let upload=source.meshes().iter().chain(source.parcel_meshes()).map(|m|(m.vertices().len()*40).max(m.indices().len()*4)).max().unwrap();
        eprintln!("actual20page ridden GPU current={} upload={} total={} partitionCPU={} frameCPU={}",baseline+split,upload,baseline+split+upload,wheels.retained_bytes(),frame.cpu_bytes());assert!(baseline+split+upload<16*1024*1024);
        assert!(Frame::new(&parts).prepare(&packets).is_err());
        // A moving district admitted40 peers plus the actual foreground Bike;
        // its next genuine physical cycle exceeded the obsolete41-wheel split.
        // Exercise42 AND the complete already-admitted1024-instance subset.
        let ids=CityIds::new(&GraphBudget::new(GraphLimits::default()),MAX_INSTANCES).unwrap();
        let leases:Vec<_>=(0..MAX_INSTANCES).map(|_|ids.allocate().unwrap()).collect();
        let full:Vec<_>=leases.iter().enumerate().map(|(n,l)|{let mut p=instance(l.id(),packets[n%BODY_KEYS].key);p.wheels=packets[n%BODY_KEYS].wheels;p}).collect();
        let gpu=ridden_gpu_bytes(&source,&parts);let queue=(MAX_INSTANCES*5+2*RIDDEN_CAPACITY)*POSE_BYTES;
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
struct Frame {
    wheel_capacity:usize,
    crank_colours: [[f32; 4]; 4],
    ids: Vec<u64>,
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
            wheel_capacity,
            crank_colours: std::array::from_fn(|i| {
                let c = parts.crank_colours()[i % 2];
                [c[0], c[1], c[2], 1.]
            }),
            ids: Vec::with_capacity(MAX_INSTANCES),
            tagged: Vec::with_capacity(packed_capacity),
            packed: Vec::with_capacity(packed_capacity),
            cranks: Vec::with_capacity(MAX_INSTANCES * 4),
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
        self.tagged.clear();
        self.cranks.clear();
        let mut status = Status {
            frames: instances.len(),
            ..Default::default()
        };
        for i in instances {
            let key = slot(i.key);
            let scale = (f64::from(i.figure_size) / SOURCE_SCALE).min(1.);
            let model = (glam::DMat4::from_cols_array_2d(&i.frame.map(|c| c.map(f64::from)))
                * glam::DMat4::from_scale(glam::DVec3::splat(scale)))
            .as_mat4()
            .to_cols_array_2d();
            let paint=[i.paint[0],i.paint[1],i.paint[2],i.lamps as f32];
            if let Some(w)=i.wheels{
                let base=BODY_KEYS+slot(i.key)*3;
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
            }else{self.tagged.push(Tagged{key,pose:Packed{model,paint}});}
            status.key_counts[key] += 1;
            status.fitted += usize::from(i.key.detail == Detail::Fitted);
            if let Some(matrices) = i.cranks {
                for (matrix, paint) in matrices.into_iter().zip(self.crank_colours) {
                    self.cranks.push(Packed {
                        model: glam::Mat4::from_cols_array(&matrix).to_cols_array_2d(),
                        paint,
                    });
                }
            }
        }
        status.crank_parts = self.cranks.len();
        self.tagged.sort_unstable_by_key(|v| v.key);
        self.packed.clear();
        let ranges = std::array::from_fn(|key| {
            // Same genuine body pages as the prepared mesh bank, plus three
            // split parts per admitted wheel page (including Parcel pages).
            if key>=BODY_KEYS+3*if self.wheel_capacity>1{BODY_KEYS}else{2}{return 0..0;}
            let start = self.packed.len() as u32;
            for t in &self.tagged {
                if t.key == key {
                    self.packed.push(t.pose);
                }
            }
            start..self.packed.len() as u32
        });
        Ok((status, ranges))
    }
    fn cpu_bytes(&self) -> usize {
        size_of::<Self>()
            + self.ids.capacity() * 8
            + self.tagged.capacity() * size_of::<Tagged>()
            + (self.packed.capacity() + self.cranks.capacity()) * 80
    }
}
/// Same current Native vehicle profile as near four-wheel cars, specialized to
/// genuine unhinged/unplated cycle attributes. No dummy plate/environment texture.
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
 let model=mat4x4<f32>(m0,m1,m2,m3);var out:Output;let own=f32(u32(floor(painted))%16u);let lamp=floor(own*.5+.01);out.color=color*mix(vec3(1.),paint.rgb,own-2.*lamp);out.lit=0.;
 if(lamp>.5){{let flags=u32(paint.w);let tail=f32((flags/32u)%4u);out.lit=select(select(tail*.45,1.5,tail>1.5),f32((flags/16u)%2u),lamp<2.5);if((flags/u32(exp2(lamp-1.)))%2u>0u){{out.lit=-1.;out.color=vec3(.05,.05,.055);}}}}
 let brightness=dot(color,vec3(.3,.59,.11));let glazed=brightness<.04&&color.b>color.r*1.25;out.coat=select(1.,mix(.08,1.,smoothstep(.035,.17,brightness)),own==0.&&!glazed);out.plate=vec2(-1.);
 if (u32(paint.w)&128u)!=0u{{let baked=color*mix(vec3(1.),paint.rgb,select(0.,1.,own==1.));let g=.02+.05*(baked.r+baked.g+baked.b)/3.;out.color=vec3(g,g,g*1.05);out.lit=-2.;out.coat=mix(.08,1.,smoothstep(.035,.17,g));}}
 let world=model*vec4(position,1.);out.world=world.xyz;out.normal=cycle_normal(model,normal);out.clip=camera.view_projection*world;{depth}return out;
}}
"#
    );
    code.replace_range(begin..end, &vertex);
    let begin = code.find("@fragment fn fs_opaque").unwrap();
    let end = code.find("@fragment fn fs_glazing").unwrap();
    let value = format!("vec4({lighting}(in,front,vec3(1.),in.coat),1.)");
    let value = if profile == Some(SourceProfile::BaseLightingAtmosphereNoPost) {
        format!("source_apply_fog({value},in.view_depth)")
    } else {
        value
    };
    code.replace_range(begin..end,&format!("@fragment fn fs_opaque(in:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{{return {value};}}\n"));
    if profile.is_some(){code=crate::car_environment::hatch_family(&code,"paint.w")?;}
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
    meshes: Vec<Mesh>,
    crank: Mesh,
    frames: wgpu::Buffer,
    cranks: wgpu::Buffer,
    legacy: [crate::sun_shadows::Pipeline; 2],
    pipelines: Option<[crate::sun_shadows::Pipeline; 2]>,
    empty: wgpu::BindGroup,
    _empty_layout: wgpu::BindGroupLayout,
    frame: Frame,
}
/// Exact retained typed vector/handle ceiling for the existing ridden bank.
/// Source Arcs are charged once by the prepared-asset owner.
pub const RIDDEN_CPU_CAPACITY_BYTES:usize=size_of::<ReadyCityCycles>()+MAX_INSTANCES*8+(MAX_INSTANCES+2*RIDDEN_CAPACITY)*(size_of::<Tagged>()+size_of::<Packed>())+MAX_INSTANCES*4*size_of::<Packed>()+DRAW_KEYS*size_of::<Mesh>();
pub fn ridden_gpu_bytes(source:&PreparedCycles,parts:&PreparedParts)->usize{
    source.meshes().iter().chain(source.parcel_meshes()).map(|m|m.vertices().len()*40+2*m.indices().len()*4).sum::<usize>()+parts.crank_vertices().len()*40+parts.crank_indices().len()*4+(MAX_INSTANCES*5+2*RIDDEN_CAPACITY)*POSE_BYTES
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
            // Every split draw aliases its own key's immutable base vertex
            // buffer. Count each allocation once, retaining ALL part indices.
            + self.meshes.iter().take(BODY_KEYS).map(|m|m.vertices.size()).sum::<u64>()
            + self.meshes.iter().map(|m|m.indices.size()).sum::<u64>()
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>() - size_of::<Frame>()
            + self.frame.cpu_bytes()
            + self.meshes.capacity() * size_of::<Mesh>()
    }
    fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner) && self.generation == r.source_generation,
            "cycle renderer/generation mismatch"
        );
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
            p.set_bind_group(1, &self.empty, &[]);
            p.set_bind_group(2, environment.expect("checked cycle environment"), &[]);
        }
        p.set_pipeline(&pipelines[0]);
        p.set_vertex_buffer(1, self.frames.slice(..));
        for (key,(m, range)) in self.meshes.iter().zip(&self.frame.ranges).enumerate() {
            if range.is_empty() {
                continue;
            }
            p.set_vertex_buffer(0, m.vertices.slice(..));
            p.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(0..m.count, 0, range.clone());
            stats.actor_draws += 1;
            stats.city_cycle_draws += 1;
            if key>=BODY_KEYS&&!(key-BODY_KEYS).is_multiple_of(3){stats.cycle_wheel_draws+=1;stats.cycle_wheel_instances+=u64::from(range.end-range.start);}
            stats.triangles += u64::from(m.count) * u64::from(range.end - range.start) / 3;
        }
        if source{p.set_bind_group(2,&self.empty,&[]);}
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
            p.set_bind_group(1, &self.empty, &[]);
            p.set_bind_group(2, environment.expect("checked cycle environment"), &[]);
        }
        p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(&pipelines[0]));
        p.set_vertex_buffer(1, self.frames.slice(..));
        for (key,(m, range)) in self.meshes.iter().zip(&self.frame.ranges).enumerate() {
            if range.is_empty() {
                continue;
            }
            p.set_vertex_buffer(0, m.vertices.slice(..));
            p.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(0..m.count, 0, range.clone());
            stats.actor_draws += 1;
            stats.city_cycle_draws += 1;
            if key>=BODY_KEYS&&!(key-BODY_KEYS).is_multiple_of(3){stats.cycle_wheel_draws+=1;stats.cycle_wheel_instances+=u64::from(range.end-range.start);}
            stats.triangles += u64::from(m.count) * u64::from(range.end - range.start) / 3;
        }
        if source{p.set_bind_group(2,&self.empty,&[]);}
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
                && l.max_buffer_size >= (MAX_INSTANCES * 4 * 80) as u64,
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
        for m in source.meshes().iter().chain(source.parcel_meshes()) {
            ensure!(
                m.vertices().len() * 40 <= l.max_buffer_size as usize
                    && m.indices().len() * 4 <= l.max_buffer_size as usize,
                "cycle static stream limit"
            );
        }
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
        let payload = source
            .meshes()
            .iter().chain(source.parcel_meshes())
            .map(|m| m.vertices().len() * 40 + m.indices().len() * 4)
            .sum::<usize>()
            + box_vertices.len() * 40
            + parts.crank_indices().len() * 4
            + MAX_INSTANCES * 5 * 80;
        let extra=if external_bike{source.meshes().iter().chain(source.parcel_meshes()).take(if ridden.is_some(){BODY_KEYS}else{2}).map(|m|m.indices().len()*4).sum::<usize>()+2*if ridden.is_some(){RIDDEN_CAPACITY}else{1}*80}else{0};
        // The current bank and the largest mapped/upload resource coexist.
        // Budget that overlap before creating any new GPU buffer.
        let upload=source.meshes().iter().chain(source.parcel_meshes()).map(|m|(m.vertices().len()*40).max(m.indices().len()*4)).max().unwrap_or(0);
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
        let mut meshes=Vec::with_capacity(DRAW_KEYS);
        for m in source.meshes().iter().chain(source.parcel_meshes()){meshes.push(mesh(m.vertices(),m.indices()));}
        ensure!(meshes.len()==BODY_KEYS,"complete immutable cycle-key base buffers");
        if external_bike{for (slot,m) in source.meshes().iter().chain(source.parcel_meshes()).take(if ridden.is_some(){BODY_KEYS}else{2}).enumerate(){
            // Same genuine key and unchanged attribute bits. These VERTEX-only
            // buffers are never morph/CopyDst writers; only instance matrices
            // and the independent part indices differ between these draws.
            ensure!(meshes[slot].vertices.usage()==wgpu::BufferUsages::VERTEX,"immutable cycle-key vertices have no morph/CopyDst writer");
            let vertices=meshes[slot].vertices.clone();let key=m.key();
            for p in 0..3{
                let indices=if let Some(r)=ridden{r.indices(key,p).context("actual Bike variant partition absent")?}else{source.bike_part_indices(key.detail,p)};
                let indices_buffer=self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("actual source cycle split triangles"),contents:bytemuck::cast_slice(indices),usage:wgpu::BufferUsages::INDEX});
                meshes.push(Mesh{vertices:vertices.clone(),indices:indices_buffer,count:indices.len()as u32});
                ensure!(meshes.last().unwrap().vertices==meshes[slot].vertices,"same immutable cycle-key GPU vertex owner");
            }
        }}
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
        let cranks = buffer(MAX_INSTANCES * 4, "retained source crank parts");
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
                    pipeline(self, &code, &empty_layout, shared, environment.map(|e| &e.layout), samples, false)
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
            meshes,
            crank,
            frames,
            cranks,
            legacy,
            pipelines,
            empty,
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
        for (buffer, data) in [
            (&bank.frames, bank.frame.packed.as_slice()),
            (&bank.cranks, bank.frame.cranks.as_slice()),
        ] {
            if !data.is_empty() {
                self.queue
                    .write_buffer(buffer, 0, bytemuck::cast_slice(data));
                if self.profiling {
                    let mut u = self.uploads.lock().unwrap();
                    u.0 += (data.len() * 80) as u64;
                    u.1 += 1;
                }
            }
        }
        bank.frame.status = status;
        bank.frame.ranges = ranges;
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
