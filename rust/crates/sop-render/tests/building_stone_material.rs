use sop_render::sky_textures;
#[path = "../src/building_stone_material.rs"]
#[allow(dead_code, reason = "the fixture embeds the production frame API; not every host adapter is exercised here")]
mod building_stone_material;
#[path = "support/shader_math.rs"]
mod shader_math;
use building_stone_material::{StoneFrame, StoneInput};
use serde_json::Value;
use shader_math::{Value as V, run};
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
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            count();
        }
        q
    }
}
#[global_allocator]
static ALLOC: Alloc = Alloc;
fn a<const N: usize>(v: &Value) -> [f32; N] {
    std::array::from_fn(|i| v[i].as_f64().unwrap() as f32)
}
fn input(p: &Value) -> StoneInput {
    StoneInput {
        facade: a(&p["facade"]),
        detail: a(&p["detail"]),
        sky: p["sky"].as_f64().unwrap() as f32,
        base: a(&p["base"]),
        dx: a(&p["dx"]),
        dy: a(&p["dy"]),
        normal_world: a(&p["normal"]),
        world: a(&p["world"]),
        plaster: a(&p["plaster"]),
    }
}
fn vector(v: &[f32]) -> V {
    V::vector(&v.iter().map(|v| f64::from(*v)).collect::<Vec<_>>())
}
fn scalar(v: f32) -> V {
    V::float(f64::from(v))
}
fn near(a: &[f32], b: &Value, tolerance: f64) {
    assert_eq!(a.len(), b.as_array().unwrap().len());
    for (a, b) in a.iter().zip(b.as_array().unwrap()) {
        let b = b.as_f64().unwrap();
        assert!(
            (f64::from(*a) - b).abs() <= tolerance,
            "{a} differs from {b}"
        );
    }
}
#[test]
fn actual_source_stone_color_normal_noise_ao_mask_and_zero_emissive_match_cpu_and_wgsl() {
    let fixture: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/building-stone-material.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(fixture["browser"], "158.0.8127.89");
    assert_eq!(fixture["cases"].as_array().unwrap().len(), 1386);
    assert_eq!(fixture["overwrite_variants"].as_array().unwrap().len(), 4);
    for name in ["building", "street"] {
        let m = &fixture["materials"][name];
        assert_eq!(m["type"], "MeshLambertMaterial");
        assert_eq!(m["lambert"], true);
        assert_eq!(m["color"], serde_json::json!([1, 1, 1]));
        assert_eq!(m["emissive"], serde_json::json!([0, 0, 0]));
        assert_eq!(m["vertex_colors"], true);
        assert_eq!(m["side"], 0);
        assert_eq!(m["transparent"], false);
        assert_eq!(m["depth_write"], true);
        assert_eq!(m["fog"], true);
    }
    let module = wgpu::naga::front::wgsl::parse_str(building_stone_material::WGSL).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    assert_eq!(module.entry_points.len(), 0, "inactive helper only");
    let (_, t) = module
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some("StoneFrame"))
        .unwrap();
    let wgpu::naga::TypeInner::Struct { ref members, span } = t.inner else {
        panic!("frame type")
    };
    assert_eq!(span, 32);
    assert_eq!(
        members.iter().map(|m| m.offset).collect::<Vec<_>>(),
        [0, 16]
    );
    let mut max_color = 0_f64;
    let mut max_noise = 0_f64;
    for case in fixture["cases"].as_array().unwrap() {
        let p = &case["input"];
        let expected = &case["output"];
        let input = input(p);
        let frame = StoneFrame::new(
            a(&p["cut"]),
            p["wet"].as_f64().unwrap() as f32,
            p["dirt"] == 1,
        )
        .unwrap();
        let output = building_stone_material::evaluate(input, &frame).unwrap();
        assert_eq!(output.visible, expected["mask"].as_bool().unwrap());
        near(&output.color, &expected["color"], 3e-6);
        near(&output.normal_world, &expected["normal"], 2e-7);
        near(
            &[output.sky_ao],
            &serde_json::json!([expected["ambient"]]),
            1e-7,
        );
        near(&output.plaster_uv, &expected["plaster_uv"][0], 5e-7);
        assert_eq!(expected["plaster_uv"].as_array().unwrap().len(), 2);
        assert_eq!(
            output.noise_count,
            expected["noise_uv"].as_array().unwrap().len()
        );
        assert!(output.noise_count <= 8);
        for (i, r) in output.noise.iter().take(output.noise_count).enumerate() {
            near(&r.uv, &expected["noise_uv"][i], 2e-7);
            let error = (f64::from(r.value) - expected["noise_samples"][i].as_f64().unwrap()).abs();
            max_noise = max_noise.max(error);
            assert!(error < 2e-5, "noise error {error}");
        }
        for (a, b) in output
            .color
            .iter()
            .zip(expected["color"].as_array().unwrap())
        {
            max_color = max_color.max((f64::from(*a) - b.as_f64().unwrap()).abs());
        }
        let values = expected["noise_samples"].as_array().unwrap();
        let mut cursor = 0;
        let mut take = || {
            let v = values[cursor].as_f64().unwrap() as f32;
            cursor += 1;
            v
        };
        let mut n = [0.; 4];
        let mut grain = 0.;
        if frame.dirt() {
            n[0] = (take() * 2. + take()) / 3.;
            n[1] = (take() * 2. + take()) / 3.;
            if input.facade[1] < 0.75 {
                n[2] = (take() * 2. + take()) / 3.;
            }
            if output.footprint < 0.085 {
                n[3] = take();
                grain = take();
            }
        }
        assert_eq!(cursor, values.len());
        let f = vector(&input.facade);
        let info = vector(&input.detail);
        near(
            &run(
                &module,
                "stone_color",
                &[
                    vector(&input.base),
                    f.clone(),
                    info.clone(),
                    scalar(output.footprint),
                    scalar(frame.wet()),
                    scalar(if frame.dirt() { 1. } else { 0. }),
                    scalar(input.plaster[0]),
                    vector(&n),
                    scalar(grain),
                ],
            )
            .components(),
            &expected["color"],
            3e-6,
        );
        near(
            &run(
                &module,
                "stone_normal",
                &[vector(&input.normal_world), vector(&input.plaster[1..3])],
            )
            .components(),
            &expected["normal"],
            2e-7,
        );
        near(
            &run(&module, "stone_plaster_uv", &[f, info]).components(),
            &expected["plaster_uv"][0],
            5e-7,
        );
        near(
            &run(&module, "stone_sky_ao", &[scalar(input.sky)]).components(),
            &serde_json::json!([expected["ambient"]]),
            1e-7,
        );
        let V::Bool(mask) = run(
            &module,
            "stone_cut_mask",
            &[vector(&input.world), vector(&frame.cut())],
        ) else {
            panic!("mask type")
        };
        assert_eq!(mask, output.visible);
        assert_eq!(
            run(&module, "stone_emissive", &[]).components(),
            vec![0., 0., 0.]
        );
        assert_eq!(expected["glow"], serde_json::json!([0, 0, 0]));
        // Exercise the parsed shader UV/fbm helpers independently of color math.
        let point = [
            input.facade[0] * 1.8 + (input.facade[3] - input.facade[3].floor()) * 97.,
            input.facade[1] * 0.12,
        ];
        let uv = building_stone_material::noise_uv(point);
        assert_eq!(
            run(&module, "stone_noise_uv", &[vector(&point)]).components(),
            uv
        );
        let fbm = run(&module, "stone_fbm2", &[scalar(0.3), scalar(0.7)]).components();
        assert!((fbm[0] - (0.3 * 2. + 0.7) / 3.).abs() < 1e-7);
    }
    println!(
        "1386 actual Chrome TSL cases x4 overwritten atlas probes: max CPU color absolute error={max_color}, max sampled-noise absolute error={max_noise}; no GPU claim"
    );
}
#[test]
fn frame_abi_domains_and_unsupported_families_fail_explicitly() {
    assert_eq!(std::mem::size_of::<StoneFrame>(), 32);
    assert_eq!(std::mem::align_of::<StoneFrame>(), 4);
    let frame = StoneFrame::new([0., 1., 0., 2.], 0.4, true).unwrap();
    assert_eq!(
        bytemuck::cast_slice::<StoneFrame, f32>(&[frame]),
        &[0., 1., 0., 2., 0.4, 1., 0., 0.]
    );
    assert!(StoneFrame::new([f32::NAN; 4], 0., false).is_err());
    assert!(StoneFrame::new([0.; 4], 1.01, false).is_err());
    let mut p = StoneInput {
        facade: [0., 0., 12., 0.],
        detail: [0., 1., 2., 0.],
        sky: 1.,
        base: [0.5; 3],
        dx: [0.; 4],
        dy: [0.; 4],
        normal_world: [0., 0., 1.],
        world: [0.; 3],
        plaster: [0.5; 4],
    };
    assert!(building_stone_material::evaluate(p, &frame).is_ok());
    for kind in [0., 1., 2.1, 5., 16.] {
        p.detail[2] = kind;
        assert!(building_stone_material::evaluate(p, &frame).is_err());
    }
    p.detail[2] = 2.;
    p.normal_world = [0.; 3];
    assert!(building_stone_material::evaluate(p, &frame).is_err());
    p.normal_world = [0., 0., 1.];
    p.sky = f32::NAN;
    assert!(building_stone_material::evaluate(p, &frame).is_err());
    p.sky = 1.;
    p.plaster[0] = 1.1;
    assert!(building_stone_material::evaluate(p, &frame).is_err());
}

#[test]
fn repeated_valid_sampling_has_fixed_stack_workspace_and_zero_requested_allocations() {
    let frame = StoneFrame::new([0., 1., 0., 2.], 0.6, true).unwrap();
    let mut p = StoneInput {
        facade: [-3.7, 0.13, 12., 1.0001],
        detail: [17., 0.73, 2., -0.27],
        sky: 0.63,
        base: [0.51, 0.33, 0.19],
        dx: [0.; 4],
        dy: [0.; 4],
        normal_world: [0., 0., 1.],
        world: [0.; 3],
        plaster: [0.73, 0.18, 0.89, 1.],
    };
    COUNT.with(|c| c.set(Some(0)));
    for i in 0..1024 {
        p.detail[2] = (2 + i % 3) as f32;
        std::hint::black_box(
            building_stone_material::evaluate(std::hint::black_box(p), &frame).unwrap(),
        );
    }
    let allocations = COUNT.with(|c| c.replace(None).unwrap());
    assert_eq!(allocations, 0);
}
