#[allow(dead_code)] // Same cold acknowledgement used by the included mip producer.
#[path = "../src/gpu_ready.rs"]
mod gpu_ready;
#[path = "../src/building_stone_frame.rs"]
mod building_stone_frame;
use sop_render::sky_textures;
use sop_world::Vertex;
#[path = "../examples/support/stone_backend.rs"]
mod backend;
#[path = "../src/building_plaster_base.rs"]
#[allow(dead_code)]
mod building_plaster_base;
#[path = "../src/building_plaster_mips.rs"]
#[allow(dead_code)]
mod building_plaster_mips;
#[path = "../src/building_stone_material.rs"]
#[allow(dead_code)]
mod building_stone_material;
#[path = "../../sop-world/src/building_stone.rs"]
#[allow(dead_code)]
mod building_stone_world;
#[path = "../src/canonical_hash.rs"]
#[allow(dead_code)]
mod canonical_hash;
#[path = "../examples/support/stone_compare.rs"]
#[allow(dead_code)]
mod compare;
#[path = "../src/device_loss.rs"]
#[allow(dead_code)]
mod device_loss;
#[path = "../examples/support/stone_frame.rs"]
#[allow(dead_code)]
mod frame;
#[path = "../src/building_stone_gpu.rs"]
#[allow(dead_code)]
mod gpu;
#[path = "../examples/support/stone_reference.rs"]
#[allow(dead_code)]
mod reference;
#[path = "../examples/support/stone_sampler_reference.rs"]
#[allow(dead_code)]
mod sampler_reference;
use building_stone_frame::{HOT_BYTES, StoneTransforms, TRANSFORM_BYTES};
const WGSL: &str = include_str!("../../../shaders/building_stone_gpu.wgsl");
#[test]
fn backend_control_is_explicit_diagnostic_only_and_rejects_actual_fallback() {
    use backend::ProbeBackend as B;
    assert_eq!(B::parse(None).unwrap(), B::Vulkan);
    assert_eq!(
        B::parse(Some("vulkan")).unwrap().backends(),
        wgpu::Backends::VULKAN
    );
    let d = B::parse(Some("dx12")).unwrap();
    assert_eq!(d.name(), "dx12");
    assert_eq!(d.backends(), wgpu::Backends::DX12);
    d.require_actual(wgpu::Backend::Dx12).unwrap();
    assert!(d.require_actual(wgpu::Backend::Vulkan).is_err());
    assert!(d.require_actual(wgpu::Backend::Gl).is_err());
    assert!(B::Vulkan.require_actual(wgpu::Backend::Dx12).is_err());
    for bad in ["DX12", "all", "gl", ""] {
        assert!(B::parse(Some(bad)).is_err());
    }
    assert_eq!(
        backend::panic_message(&"exact adapter failure"),
        "exact adapter failure"
    );
    assert_eq!(
        backend::panic_message(&"exact DLL failure".to_owned()),
        "exact DLL failure"
    );
    assert!(backend::panic_message(&42u32).contains("non-text"));
    for sampler in [false, true] {
        let s = d.scope(Some(wgpu::Backend::Dx12), sampler);
        assert_eq!(s["requested_backend"], "dx12");
        assert_eq!(s["actual_backend"], "Dx12");
        assert_eq!(
            s["workload"],
            if sampler {
                "sampler63"
            } else {
                "frozen130_native_recreated"
            }
        );
        for key in [
            "other_backends_qualified",
            "production_backend_selected",
            "vulkan_failures_waived",
            "frozen_gates_changed",
        ] {
            assert_eq!(s[key], false);
        }
    }
}
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static COUNT:Cell<Option<usize>>=const{Cell::new(None)};}
struct Alloc;
fn count() {
    let _ = COUNT.try_with(|c| {
        if let Some(n) = c.get() {
            c.set(Some(n + 1));
        }
    });
}
unsafe impl GlobalAlloc for Alloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            count();
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            count();
        }
        p
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            count();
        }
        q
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Alloc = Alloc;
#[allow(dead_code, clippy::too_many_arguments)]
fn retained_futures_are_send(
    adapter: &wgpu::Adapter,
    d: &wgpu::Device,
    q: &wgpu::Queue,
    owner: &std::sync::Arc<()>,
    loss: &device_loss::DeviceLossState,
    bank: &sop_render::sky_admission::CanonicalSkyTextures,
    frame: &gpu::SharedFrame,
    shared: &gpu::ReadyShared,
    kit: &gpu::ReadyStone,
    plaster: building_plaster_mips::ReadyPlaster,
    walls: Vec<building_stone_world::PreparedFacade>,
    t: &StoneTransforms,
    f: &building_stone_material::StoneFrame,
) {
    fn send(_: impl Send) {}
    send(gpu::ReadyShared::prepare(
        adapter, d, q, owner, loss, bank, frame,
    ));
    send(gpu::sampler_probe::Probe::prepare(
        adapter, d, q, owner, loss, kit, shared,
    ));
    send(gpu::ReadyStone::prepare(
        adapter, d, q, owner, loss, shared, plaster, walls, t, f,
    ));
}
#[test]
fn output_shader_and_retained_hot_packet_are_allocation_free() {
    let shader = format!(
        "{}\n{}",
        sop_render::grade::WGSL,
        include_str!("../examples/support/stone_output.wgsl")
    );
    let m = wgpu::naga::front::wgsl::parse_str(&shader).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&m)
    .unwrap();
    let r = reference::Reference::load().unwrap();
    let t = r.transforms(&r.jobs().unwrap()[0]).unwrap();
    COUNT.set(Some(0));
    for _ in 0..4096 {
        std::hint::black_box(t).validate().unwrap();
        std::hint::black_box(t.hot_bytes());
        std::hint::black_box(building_stone_material::StoneFrame::new([0.; 4], 0.5, true).unwrap());
    }
    let allocations = COUNT.replace(None).unwrap();
    assert_eq!(allocations, 0);
}
#[test]
fn captured_source_frames_and_frozen_comparisons_are_complete() {
    let r = reference::Reference::load().unwrap();
    for j in r.jobs().unwrap() {
        frame::frame(&r, j).unwrap();
        let raw = r.raw(j).unwrap();
        let kind = j["capture"]["kind"].as_str().unwrap();
        assert_eq!(
            compare::raw(kind, &raw, &raw, &r.data["gates"]).unwrap()["pass"],
            true
        );
    }
    let mut raw = vec![0u8; 131072];
    let original = raw.clone();
    raw[0..2].copy_from_slice(&1u16.to_le_bytes());
    assert_eq!(
        compare::raw("hdr", &original, &raw, &r.data["gates"]).unwrap()["pass"],
        false
    );
    assert_eq!(compare::half(0x3c00), 1.);
    assert_eq!(compare::half(0x8000).to_bits(), (-0f64).to_bits());
}
#[test]
fn literal_source_derivative_header_and_all_entries_validate() {
    let m = wgpu::naga::front::wgsl::parse_str(WGSL).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&m)
    .unwrap();
    assert_eq!(m.entry_points.len(), 10);
    assert!(WGSL.contains("diagnostic(off, derivative_uniformity)"));
    assert!(WGSL.find("cut(input.world);let f").is_some());
    let (_, t) = m
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some("StoneTransforms"))
        .unwrap();
    let wgpu::naga::TypeInner::Struct { members, span } = &t.inner else {
        panic!()
    };
    assert_eq!(*span, 320);
    assert_eq!(
        members.iter().map(|m| m.offset).collect::<Vec<_>>(),
        [0, 64, 128, 144, 160, 224, 272]
    );
}
#[test]
fn footprint_derivatives_pin_the_actual_reference_compiler_choice() {
    use wgpu::naga::{DerivativeAxis, DerivativeControl, Expression};
    let candidate = wgpu::naga::front::wgsl::parse_str(WGSL).unwrap();
    let width = candidate
        .functions
        .iter()
        .find(|(_, f)| f.name.as_deref() == Some("width_at"))
        .unwrap()
        .1;
    let derivatives = width
        .expressions
        .iter()
        .filter_map(|(_, e)| {
            if let Expression::Derivative { axis, ctrl, .. } = e {
                Some((*axis, *ctrl))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(
        derivatives,
        [
            (DerivativeAxis::X, DerivativeControl::Coarse),
            (DerivativeAxis::Y, DerivativeControl::Coarse)
        ]
    );
    assert!(!WGSL.contains("dpdx(f)"));
    assert!(!WGSL.contains("dpdy(f)"));
    // The frozen Three source requests plain derivatives after facade unpacking.
    // Pinned Dawn/DXC's default-to-coarse lowering, documented alongside the
    // probe, is why the Native Vulkan implementation must be explicit here.
    let r = reference::Reference::load().unwrap();
    let job = r
        .jobs()
        .unwrap()
        .iter()
        .find(|j| j["capture"]["kind"] == "plaster_uv_footprint")
        .unwrap();
    let text = r.program(&job["capture"], "fragmentShader").unwrap();
    assert!(text.contains("let nodeConst0 = vec4<f32>"));
    assert!(text.contains("dpdx( nodeConst0 ).xy"));
    assert!(text.contains("- dpdy( nodeConst0 ).xy"));
    let source = wgpu::naga::front::wgsl::parse_str(text).unwrap();
    let controls = source.entry_points[0]
        .function
        .expressions
        .iter()
        .filter_map(|(_, e)| {
            if let Expression::Derivative { ctrl, .. } = e {
                Some(*ctrl)
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(controls, [DerivativeControl::None, DerivativeControl::None]);
    // This checkpoint deliberately keeps implicit texture LOD behavior separate.
    assert!(WGSL.contains("return textureSample(plaster,plaster_sampler,plaster_uv(f,d));"));
}
#[test]
fn separate_sampler_probe_preserves_all_explicit_controls_and_implicit_baseline() {
    use wgpu::naga::{DerivativeControl, Expression, SampleLevel};
    let code = format!("{}\n{}", WGSL, gpu::sampler_probe::WGSL);
    let m = wgpu::naga::front::wgsl::parse_str(&code).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&m)
    .unwrap();
    for (name, control) in [
        ("sampler_default_grad", DerivativeControl::None),
        ("sampler_coarse_grad", DerivativeControl::Coarse),
        ("sampler_fine_grad", DerivativeControl::Fine),
    ] {
        let f = &m
            .entry_points
            .iter()
            .find(|e| e.name == name)
            .unwrap()
            .function;
        let controls = f
            .expressions
            .iter()
            .filter_map(|(_, e)| {
                if let Expression::Derivative { ctrl, .. } = e {
                    Some(*ctrl)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(controls, [control, control]);
    }
    for name in ["sampler_default", "sampler_coarse", "sampler_fine"] {
        let f = &m
            .entry_points
            .iter()
            .find(|e| e.name == name)
            .unwrap()
            .function;
        assert!(f.expressions.iter().any(|(_, e)| matches!(
            e,
            Expression::ImageSample {
                level: SampleLevel::Gradient { .. },
                ..
            }
        )));
    }
    assert!(WGSL.contains("return textureSample(plaster,plaster_sampler,plaster_uv(f,d));"));
    let r = reference::Reference::load().unwrap();
    assert_eq!(sampler_reference::expected(&r).unwrap().len(), 63);
    let source = r
        .jobs()
        .unwrap()
        .iter()
        .find(|j| j["capture"]["kind"] == "plaster")
        .unwrap();
    sampler_reference::require_operation(
        "sampler_implicit",
        r.program(&source["capture"], "fragmentShader").unwrap(),
    )
    .unwrap();
    sampler_reference::require_sampler(&source["capture"], &r.data["report"]).unwrap();
    let mut changed = source["capture"].clone();
    let group = changed["binding_groups"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|g| g["index"] == 1)
        .unwrap();
    group["binding_entries"][0]["value"]["anisotropy"] = serde_json::json!(1);
    assert!(sampler_reference::require_sampler(&changed, &r.data["report"]).is_err());
}
#[test]
fn source_packed_signed_zero_and_immutable_scope_are_preserved() {
    let i4 =
        bytemuck::cast_slice::<[f32; 4], u8>(&glam::Mat4::IDENTITY.to_cols_array_2d()).to_vec();
    let i3 = bytemuck::cast_slice::<[f32; 4], u8>(&[
        [1., 0., 0., 0.],
        [0., 1., 0., 0.],
        [0., 0., 1., 0.],
    ])
    .to_vec();
    let mut view = i4.clone();
    view[4..8].copy_from_slice(&(-0f32).to_le_bytes());
    let sun = bytemuck::cast_slice(&[1f32, 2., 3.]);
    let zero = bytemuck::cast_slice(&[0f32; 3]);
    let t = StoneTransforms::captured(&i4, &view, sun, zero, &i4, &i3, &i3).unwrap();
    assert_eq!(t.bytes().len(), TRANSFORM_BYTES);
    assert_eq!(t.hot_bytes().len(), HOT_BYTES);
    assert_eq!(&t.bytes()[64..128], view);
    let mut rotated = i3.clone();
    rotated[0..4].copy_from_slice(&0f32.to_le_bytes());
    assert!(StoneTransforms::captured(&i4, &view, sun, zero, &i4, &rotated, &i3).is_err());
}
#[test]
fn resource_limits_and_empty_geometry_fail_closed_before_device_work() {
    let native = wgpu::Limits::default();
    gpu::validate_limits(&native).unwrap();
    assert!(gpu::validate_limits(&wgpu::Limits::downlevel_webgl2_defaults()).is_err());
    assert!(gpu::geometry_plan(&[], &native).is_err());
    assert_eq!(gpu::ReadyShared::payload_bytes(), 17_907_008);
    assert_eq!(gpu::ENTRIES.len(), 9);
}
#[test]
fn frozen130_job_bundle_policy_and_packed_camera_inputs_are_attested() {
    let r = reference::Reference::load().unwrap();
    for j in r.jobs().unwrap() {
        let t = r.transforms(j).unwrap();
        assert_eq!(t.hot_bytes().len(), 160);
        let c = &j["capture"];
        assert_eq!(
            &t.bytes()[64..128],
            reference::field(c, "cameraViewMatrix").unwrap()
        );
    }
    for (text, want) in [
        ("", b"".as_slice()),
        ("Zg==", b"f".as_slice()),
        ("Zm9v", b"foo".as_slice()),
        ("Zm9vYg==", b"foob".as_slice()),
    ] {
        assert_eq!(reference::base64(text, 16).unwrap(), want);
    }
    for bad in ["Zg=", "Zh==", "Zm9=", "Zg==Zg=="] {
        assert!(reference::base64(bad, 16).is_err());
    }
}
#[test]
fn missing_backend_policy_or_active_packed_bytes_cannot_qualify() {
    let mut r = reference::Reference::load().unwrap();
    r.data["report"]["backend"]["is_webgpu"] = serde_json::json!(false);
    assert!(r.validate().is_err());
    r.data["report"]["backend"]["is_webgpu"] = serde_json::json!(true);
    let j = r.data["jobs"].as_array_mut().unwrap().pop().unwrap();
    assert!(r.validate().is_err());
    r.data["jobs"].as_array_mut().unwrap().push(j);
    r.data["gates"]["hdr"]["maximum_ordered_half_steps"] = serde_json::json!(5);
    assert!(r.validate().is_err());
    r.data["gates"]["hdr"]["maximum_ordered_half_steps"] = serde_json::json!(4);
    r.data["jobs"][0]["capture"]["uniform_buffer_writes"] = serde_json::json!([]);
    assert!(r.transforms(&r.jobs().unwrap()[0]).is_err());
}
#[test]
fn hdr_requires_both_half_distance_and_absolute_bound_with_no_clear_exclusions() {
    let gates: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/building-stone-gpu-gates.json"
    ))
    .unwrap();
    let mut source = vec![0u8; 131072];
    source[..2].copy_from_slice(&0x3c00u16.to_le_bytes());
    source[6..8].copy_from_slice(&0x3c00u16.to_le_bytes());
    let mut native = source.clone();
    native[..2].copy_from_slice(&0x3c04u16.to_le_bytes());
    assert_eq!(
        compare::raw("hdr", &source, &native, &gates).unwrap()["pass"],
        true
    );
    native[..2].copy_from_slice(&0x3c05u16.to_le_bytes());
    assert_eq!(
        compare::raw("hdr", &source, &native, &gates).unwrap()["pass"],
        false
    );
    source[..2].copy_from_slice(&0x4000u16.to_le_bytes());
    native[..2].copy_from_slice(&0x4004u16.to_le_bytes());
    assert_eq!(
        compare::raw("hdr", &source, &native, &gates).unwrap()["pass"],
        false
    );
    let mut source = vec![0u8; 65536];
    source[3] = 255;
    let mut native = source.clone();
    native[0] = 2;
    assert_eq!(
        compare::encoded(&source, &native, &gates).unwrap()["pass"],
        true
    );
    native[0] = 3;
    assert_eq!(
        compare::encoded(&source, &native, &gates).unwrap()["pass"],
        false
    );
    native[0] = 0;
    native[4] = 1;
    assert_eq!(
        compare::encoded(&source, &native, &gates).unwrap()["pass"],
        false
    );
}
