//! CPU-only source fixtures. Actual adapter/pipeline/readback and eye/TPV views
//! are separate integrated acceptance; this never requests a GPU.
use serde_json::Value;
use sop_render::{CameraUniform, hatch::*};
use sop_world::models::{HatchFittings, Model};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static ALLOCATIONS:Cell<Option<usize>>=const {Cell::new(None)};}
struct Counted;
fn allocation() {
    let _ = ALLOCATIONS.try_with(|n| {
        if let Some(v) = n.get() {
            n.set(Some(v + 1));
        }
    });
}
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        allocation();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Counted = Counted;
fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../tests/fixtures/hatch-gpu.json")).unwrap()
}
fn numbers<const N: usize>(v: &Value) -> [f64; N] {
    std::array::from_fn(|i| v[i].as_f64().unwrap())
}
fn inputs<const N: usize>(sample: &Value, key: &str) -> [f64; N] {
    std::array::from_fn(|i| {
        f64::from_bits(
            u64::from_str_radix(sample["input_bits"][key][i].as_str().unwrap(), 16).unwrap(),
        )
    })
}
fn fittings(f: &Value) -> HatchFittings {
    HatchFittings {
        pivots: [[0.; 3]; 4],
        wheel_mounts: numbers(&f["mounts"]),
        cabin_layout: vec![],
        headlamp: [0.; 3],
    }
}
fn identity() -> [[f32; 4]; 4] {
    [
        [1., 0., 0., 0.],
        [0., 1., 0., 0.],
        [0., 0., 1., 0.],
        [0., 0., 0., 1.],
    ]
}
fn prepared() -> sop_world::models::PreparedHatch {
    let root = std::env::var_os("SOP_NATIVE_PUBLIC_ROOT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    Model::prepare_formed_hatch(
        &std::fs::read(root.join("cars.glb")).unwrap(),
        &std::fs::read(root.join("hatch-street.glb")).unwrap(),
    )
    .unwrap()
}
#[test]
fn compact_packets_match_actual_car_pool_physical_statements() {
    let f = fixture();
    let fit = fittings(&f);
    let rows = f["samples"].as_array().unwrap();
    for samples in rows.as_chunks::<4>().0 {
        let mut motion = HatchMotion::new(&fit, inputs(&samples[0], "origin")).unwrap();
        for sample in samples {
            let wheels = motion
                .update(
                    inputs(sample, "position"),
                    inputs::<1>(sample, "heading")[0],
                    inputs::<1>(sample, "steering")[0],
                    inputs(sample, "travel"),
                )
                .unwrap();
            for (field, got) in [
                ("roll", wheels.roll),
                ("level", wheels.level),
                ("shift", wheels.shift),
            ] {
                let want = numbers::<4>(&sample[field]).map(|x| x as f32);
                assert_eq!(got, want, "{field}: {sample}");
            }
            assert_eq!(motion.registration(), -wheels.roll[3] as u32);
            let p = HatchPose::new(
                identity(),
                HatchAppearance::from_hex("#a03f3f", 0).unwrap(),
                [0., 1.1, 0.3, 0.8],
                wheels,
            )
            .unwrap();
            p.validate().unwrap();
            assert_eq!(bytemuck::bytes_of(&p).len(), 144);
        }
    }
    for color in f["paint"].as_array().unwrap() {
        let got = HatchAppearance::from_hex(color["hex"].as_str().unwrap(), 127).unwrap();
        for (got, want) in got.linear.into_iter().zip(numbers::<3>(&color["linear"])) {
            assert!((got as f64 - want).abs() < 3e-8);
        }
    }
    assert!(HatchAppearance::from_hex("#aa1234", 128).is_err());
    assert!(HatchAppearance::from_hex("bad", 0).is_err());
    let mut motion = HatchMotion::new(&fit, [0., 0.]).unwrap();
    assert!(motion.update([1., 0.], 0., f64::NAN, [0.; 4]).is_err());
    let wheels = motion.update([0., 0.], 0., 0., [0.; 4]).unwrap();
    assert_eq!(wheels.roll, [1., 0., 0., -100000.]);
    let mut pose = HatchPose::new(
        identity(),
        HatchAppearance::from_hex("#a03f3f", 0).unwrap(),
        [0.; 4],
        wheels,
    )
    .unwrap();
    pose.level = [0.; 4];
    assert!(pose.validate().is_err());
    pose.level = [0., 0., 0., 1.];
    pose.paint[3] = 0.5;
    assert!(pose.validate().is_err());
    pose.paint[3] = 0.;
    pose.roll[3] = 0.;
    assert!(pose.validate().is_err());
}
#[test]
fn complete_preparation_has_qualified_streams_owner_and_exact_gpu_payload() {
    let mut a = prepared();
    let b = prepared();
    let owner = a.model.identity();
    assert!(a.model.owns(&owner));
    assert!(!b.model.owns(&owner));
    let layouts = vertex_layouts();
    assert_eq!([layouts[0].array_stride, layouts[1].array_stride], [68, 16]);
    assert_eq!(
        layouts[1]
            .attributes
            .iter()
            .map(|a| (a.shader_location, a.offset))
            .collect::<Vec<_>>(),
        [(5, 0), (6, 12)]
    );
    let buffers = a.model.vertices.len() * 68
        + a.markers.len() * 16
        + a.model.indices.len() * 4
        + std::mem::size_of::<HatchPose>();
    assert_eq!(buffers, 3_027_420);
    let chain = registration_chain(512).unwrap();
    assert_eq!(chain.bytes(), 174_780);
    assert_eq!(buffers + chain.bytes(), 3_202_200);
    assert!(registration_chain(511).is_err());
    a.markers[0].painted = 16.;
    assert!(a.validate().is_err());
    a.markers[0].painted = -1.;
    assert!(a.validate().is_err());
    a.markers[0].painted = 0.5;
    assert!(a.validate().is_err());
}
#[test]
fn source_registration_rgba_and_sampler_are_retained_without_font_dependency() {
    let f: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/registration-atlas.json"
    ))
    .unwrap();
    let chain = registration_chain(512).unwrap();
    assert_eq!(chain.levels.len(), 10);
    let base = &chain.levels[0];
    assert_eq!((base.width, base.height), (512, 64));
    assert!(
        base.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255),
        "source white background is opaque"
    );
    for cell in 0..16 {
        let ink = (0..64)
            .flat_map(|y| (0..32).map(move |x| (y * 512 + cell * 32 + x) * 4))
            .filter(|&i| base.rgba[i] != 255 || base.rgba[i + 1] != 255 || base.rgba[i + 2] != 255)
            .count();
        assert_eq!(
            ink,
            f["cells"][cell].as_u64().unwrap() as usize,
            "source glyph cell{cell}"
        );
    }
    let s = registration_sampler();
    assert_eq!(s.anisotropy_clamp, 4);
    assert_eq!(s.address_mode_u, wgpu::AddressMode::ClampToEdge);
    assert_eq!(s.address_mode_v, wgpu::AddressMode::ClampToEdge);
    assert_eq!(s.min_filter, wgpu::FilterMode::Linear);
    assert_eq!(s.mag_filter, wgpu::FilterMode::Linear);
    assert_eq!(s.mipmap_filter, wgpu::MipmapFilterMode::Linear);
    assert!(f["font_available"].as_bool().unwrap());
    assert_eq!(f["texture"]["flip_y"], true);
}
#[test]
fn source_materials_and_shader_layout_validate_without_device() {
    use wgpu::naga::{self, TypeInner};
    let source = include_str!("../../../shaders/hatch.wgsl");
    let module = naga::front::wgsl::parse_str(source).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    for (name, size, offsets) in [
        ("Camera", 80, vec![0, 64]),
        ("Hatch", 144, vec![0, 64, 80, 96, 112, 128]),
    ] {
        let (_, ty) = module
            .types
            .iter()
            .find(|(_, ty)| ty.name.as_deref() == Some(name))
            .unwrap();
        let TypeInner::Struct { members, span } = &ty.inner else {
            panic!("uniform")
        };
        assert_eq!(*span, size);
        assert_eq!(
            members.iter().map(|m| m.offset).collect::<Vec<_>>(),
            offsets
        );
    }
    assert_eq!(std::mem::size_of::<CameraUniform>(), 80);
    assert_eq!(std::mem::size_of::<HatchPose>(), 144);
    assert_eq!(std::mem::offset_of!(HatchPose, shift), 128);
    let f = fixture();
    let opaque = &f["materials"]["opaque"];
    let glass = &f["materials"]["glazing"];
    for m in [opaque, glass] {
        assert_eq!(m["side"], 2);
        assert_eq!(m["depth_test"], true);
        assert_eq!(m["depth_func"], 3);
        assert_eq!(m["specular"], serde_json::json!([0.22, 0.22, 0.22]));
        assert_eq!(m["shininess"], 45);
    }
    assert_eq!(opaque["transparent"], false);
    assert_eq!(opaque["depth_write"], true);
    assert_eq!(glass["transparent"], true);
    assert_eq!(glass["opacity"], 0.7);
    assert_eq!(glass["depth_write"], false);
    assert_eq!(glass["single_pass"], true);
    let camera = sop_core::Camera {
        eye: [1., 2., 3.],
        target: [0., 0., 0.],
        up: [0., 1., 0.],
        fov: 60.,
        near: 0.1,
    };
    let packet = CameraUniform::new(camera, 1.5);
    assert_eq!(packet.eye, [1., 2., 3., 1.]);
    assert_eq!(packet.view_projection, camera.matrix(1.5));
}
#[test]
fn praha_cockpit_projection_keeps_authored_paint_ahead_of_its_backing() {
    // Actual accepted owned-Hatch Eye frame, ~4.2km from the map origin. The
    // complete Source mesh has 6.5–7.2mm between these painted/backing faces.
    // Per-vertex world rounding reversed their order, exposing jagged black
    // backing. This is a geometry-order regression, not a pixel identity gate.
    let hatch = prepared();
    let body = sop_core::presentation::Transform {
        origin: [-4191.708153033386, 2248.026153440402, 12.440028852583385],
        axes: [
            [-0.00010741917835321857, -0.9998634769651114, -0.01652319255951185],
            [0.9998796862887336, 0.000148905129812138, -0.015510988827490961],
            [0.015511331608355093, -0.016522870770568333, 0.9997431636841708],
        ],
    };
    let camera = sop_core::Camera {
        eye: [-4191.268344763919, 13.713846414493958, -2248.045061245049],
        target: [-4191.290996102942, 12.158848952104906, -2238.166727893273],
        up: [0.015511331608355093, 0.9997431636841708, 0.016522870770568333],
        fov: 55., near: 0.055,
    };
    // Explicit f32 multiply/add models one valid ordinary shader evaluation;
    // native GPU compilation/visual acceptance remains a separate check.
    let mv = |m: [[f32;4];4], p: [f32;4]| -> [f32;4] {
        std::array::from_fn(|r| (0..4).fold(0., |sum,c| sum + m[c][r]*p[c]))
    };
    let vp = camera.matrix(1.5);
    let model = body.render_matrix();
    let composed = std::array::from_fn(|c| mv(vp, model[c]));
    let (projection, view) = camera.matrices(1.5);
    let exact = projection * view * body.render_matrix_f64();
    let depth = |points: [[f64;4];3], pixel: [f64;2]| {
        let p = points.map(|v| [v[0]/v[3]*480.+480., 320.-v[1]/v[3]*320., v[2]/v[3]]);
        let [a,b,c] = p; let [x,y] = pixel.map(|v| v+0.5);
        let den=(b[1]-c[1])*(a[0]-c[0])+(c[0]-b[0])*(a[1]-c[1]);
        let u=((b[1]-c[1])*(x-c[0])+(c[0]-b[0])*(y-c[1]))/den;
        let v=((c[1]-a[1])*(x-c[0])+(a[0]-c[0])*(y-c[1]))/den;
        assert!(u>=0.&&v>=0.&&u+v<=1., "actual probe no longer crosses both Source layers");
        u*a[2]+v*b[2]+(1.-u-v)*c[2]
    };
    for (paint, backing, pixel) in [(6370,21251,[550.,500.]),(6366,21247,[600.,500.])] {
        let faces = [paint,backing].map(|face| {
            std::array::from_fn::<_,3,_>(|i| {
                let id=hatch.model.indices[face*3+i] as usize;
                assert_eq!(hatch.markers[id].painted,if face==paint{1.}else{0.});
                let p=hatch.model.vertices[id].position;[p[0],p[1],p[2],1.]
            })
        });
        let reference=faces.map(|face|depth(face.map(|p|(exact*glam::DVec4::from_array(p.map(f64::from))).to_array()),pixel));
        let old=faces.map(|face|depth(face.map(|p|mv(vp,mv(model,p)).map(f64::from)),pixel));
        let stable=faces.map(|face|depth(face.map(|p|mv(composed,p).map(f64::from)),pixel));
        assert!(reference[0]<reference[1],"authoritative Source paint/backing order changed");
        assert!(old[0]>old[1],"captured far-origin regression is no longer reproduced");
        assert!(stable[0]<stable[1],"painted Source surface lost its depth ordering");
    }
    let source=include_str!("../../../shaders/hatch.wgsl");
    assert!(source.contains("out.clip=(camera.view_projection*car.model)*vec4(p,1.);"));
    assert!(source.contains("out.world=world.xyz;out.normal=(car.model*vec4(n,0.)).xyz;"));
    use wgpu::naga::{self,back::glsl};
    let module=naga::front::wgsl::parse_str(source).unwrap();
    let info=naga::valid::Validator::new(naga::valid::ValidationFlags::all(),naga::valid::Capabilities::empty()).validate(&module).unwrap();
    for entry in &module.entry_points {
        let options=glsl::Options{version:glsl::Version::Embedded{version:310,is_webgl:false},..Default::default()};
        let pipeline=glsl::PipelineOptions{shader_stage:entry.stage,entry_point:entry.name.clone(),multiview:None};
        glsl::Writer::new(&mut String::new(),&module,&info,&options,&pipeline,Default::default()).unwrap().write().unwrap();
    }
}
#[test]
fn first_and_repeated_motion_pose_owner_checks_allocate_nothing() {
    let a = prepared();
    let owner = a.model.identity();
    let paint = HatchAppearance::from_hex("#a03f3f", 48).unwrap();
    ALLOCATIONS.with(|n| n.set(Some(0)));
    let mut motion = HatchMotion::new(&a.fittings, [-1.25, 2.5]).unwrap();
    for i in 0..2048 {
        let k = if i % 2 == 0 { i } else { 2048 - i };
        let wheels = motion
            .update([k as f64 * 0.01, 2.5], 0.3, 0.4, [0.02, -0.01, 0.03, -0.02])
            .unwrap();
        let p = HatchPose::new(identity(), paint, [0., 1.1, 0.4, 0.], wheels).unwrap();
        p.validate().unwrap();
        assert!(a.model.owns(&owner));
        std::hint::black_box(bytemuck::bytes_of(&p));
    }
    let count = ALLOCATIONS.with(|n| n.replace(None).unwrap());
    assert_eq!(count, 0);
}
#[test]
fn complete_source_wheel_position_normal_oracle_matches_compact_inputs() {
    // Software evaluation of the published math, not GPU execution. Together
    // with the raw oracle it gives integrated GPU readback an independent target.
    let a = prepared();
    let f = fixture();
    let bytes = sop_world::unpack(include_bytes!(
        "../../../tests/fixtures/hatch-gpu-vertices.bin.gz"
    ))
    .unwrap();
    assert_eq!(&bytes[..4], b"HGP1");
    let mut offset = 4;
    let read_u32 = |offset: &mut usize| {
        let n = u32::from_le_bytes(bytes[*offset..*offset + 4].try_into().unwrap());
        *offset += 4;
        n
    };
    let cases = read_u32(&mut offset);
    let count = read_u32(&mut offset) as usize;
    assert_eq!(count, a.model.vertices.len());
    assert_eq!(cases, 5);
    for _ in 0..cases {
        let id = read_u32(&mut offset) as usize;
        let row = &f["samples"][id];
        let roll = numbers::<4>(&row["roll"]);
        let q = numbers::<4>(&row["level"]);
        let shift = numbers::<4>(&row["shift"]);
        for (i, (v, m)) in a.model.vertices.iter().zip(&a.markers).enumerate() {
            let mut p = v.position.map(f64::from);
            let mut n = v.normal.map(f64::from);
            let [hx, hy, hz] = m.hinge.map(f64::from);
            if hz < 0. {
                let spin = |p: [f64; 3]| {
                    let [x, y, z] = p;
                    let (x, y) = if hz < -1. {
                        (x, y)
                    } else {
                        (roll[0] * x - roll[1] * y, roll[1] * x + roll[0] * y)
                    };
                    let steer = roll[2] - 2. * ((roll[2] + 1.) * 0.5).floor();
                    let c = (1. - steer * steer).max(0.).sqrt();
                    if hx > 0. {
                        [c * x + steer * z, y, -steer * x + c * z]
                    } else {
                        [x, y, z]
                    }
                };
                let axle = [hx, -hz - if hz < -1. { 2. } else { 0. }, hy];
                let s = spin(std::array::from_fn(|j| p[j] - axle[j]));
                p = std::array::from_fn(|j| s[j] + axle[j]);
                n = spin(n);
                p[1] += (-hx * hy).signum() * 0.0025 * ((roll[2] + 1.) * 0.5).floor();
                let cross = |a: [f64; 3], b: [f64; 3]| {
                    [
                        a[1] * b[2] - a[2] * b[1],
                        a[2] * b[0] - a[0] * b[2],
                        a[0] * b[1] - a[1] * b[0],
                    ]
                };
                let rotate = |p: [f64; 3]| {
                    let xyz = [q[0], q[1], q[2]];
                    let c = cross(xyz, p);
                    let inner = std::array::from_fn(|j| c[j] + q[3] * p[j]);
                    let c = cross(xyz, inner);
                    std::array::from_fn(|j| p[j] + 2. * c[j])
                };
                if roll[3] < 0. {
                    let pivot = [0., ROLL_CENTRE as f64, 0.];
                    let t = rotate(std::array::from_fn(|j| p[j] - pivot[j]));
                    p = std::array::from_fn(|j| pivot[j] + t[j] + shift[j]);
                    n = rotate(n);
                }
            }
            for (j, got) in p.into_iter().chain(n).enumerate() {
                let want = f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
                offset += 4;
                assert!(
                    (got - want as f64).abs() < 3e-5,
                    "pose{id} vertex{i} component{j}: {got} != {want}"
                );
            }
        }
    }
    assert_eq!(offset, bytes.len());
}
