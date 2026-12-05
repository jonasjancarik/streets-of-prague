#[path = "../src/portable_depth.rs"]
mod portable_depth;
#[path = "../src/shadow_quality/soft.rs"]
mod shadow_filter;
mod shadow_quality {
    pub use sop_render::shadow_quality::Quality;
    pub(crate) use crate::shadow_filter::adapt;
}
#[allow(dead_code)] // Same cold acknowledgement used by the included mip producer.
#[path = "../src/gpu_ready.rs"]
mod gpu_ready;
#[allow(dead_code)]
#[path = "../src/buffer_upload.rs"]
mod buffer_upload;
use sop_render::{sun_shadows, CameraUniform, shared_atmosphere, shared_lighting, sky_textures, source_scene};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static ALLOCS:Cell<Option<usize>>=const{Cell::new(None)};}
struct Alloc;
fn allocated() {
    let _ = ALLOCS.try_with(|s| {
        if let Some(n) = s.get() {
            s.set(Some(n + 1));
        }
    });
}
unsafe impl GlobalAlloc for Alloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        allocated();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        allocated();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        allocated();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Alloc = Alloc;
#[allow(dead_code)]
#[path = "../src/building_plaster_base.rs"]
mod building_plaster_base;
#[allow(dead_code)]
#[path = "../src/building_plaster_mips.rs"]
mod building_plaster_mips;
#[allow(dead_code)]
#[path = "../src/building_stone_frame.rs"]
mod building_stone_frame;
#[allow(dead_code)]
#[path = "../src/building_stone_material.rs"]
mod building_stone_material;
#[allow(dead_code)]
#[path = "../src/canonical_hash.rs"]
mod canonical_hash;
#[allow(dead_code)]
#[path = "../src/device_loss.rs"]
mod device_loss;
#[allow(dead_code)]
#[path = "../src/native_stone.rs"]
mod native_stone;
fn light(sec: f64) -> shared_lighting::LightingUniform {
    use sop_render::lighting::*;
    shared_lighting::LightingUniform::from_snapshot(
        &source_lighting(
            SourceLightingInput {
                sec_of_day: sec,
                day_of_year: 150.,
                weather: LightingWeather {
                    cloud: 0.,
                    mist: 0.,
                    cover: 0.,
                    flash: 0.,
                },
                street: true,
                real_seconds: 0.,
                curve: true,
            },
            LightTune::SOURCE,
            GradeTune::SOURCE,
        )
        .unwrap(),
    )
    .unwrap()
}
fn camera() -> sop_core::Camera {
    sop_core::Camera {
        eye: [1., 2., 3.],
        target: [2., 1., -5.],
        up: [0., 1., 0.],
        fov: 55.,
        near: 0.055,
    }
}
#[test]
fn native_packet_uses_actual_camera_and_same_directional_light() {
    let camera = camera();
    let l = light(43200.);
    let f = native_stone::NativeStoneFrame::new(camera, 1.25, &l, 0.4, true).unwrap();
    f.check(&CameraUniform::new(camera, 1.25), &l).unwrap();
    assert!(f.check(&CameraUniform::new(camera, 1.3), &l).is_err());
    assert!(f.check(f.camera(), &light(45000.)).is_err());
    let (p, v) = camera.matrices(1.25);
    assert_eq!(
        &f.transforms().bytes()[..64],
        bytemuck::bytes_of(&p.as_mat4().to_cols_array_2d())
    );
    assert_eq!(
        &f.transforms().bytes()[64..128],
        bytemuck::bytes_of(&v.as_mat4().to_cols_array_2d())
    );
    assert_eq!(&f.transforms().bytes()[128..140], &l.bytes()[..12]);
    assert_eq!(f.material().cut(), [0.; 4]);
    assert_eq!(f.material().wet(), 0.4);
    assert!(f.material().dirt());
    assert!(native_stone::NativeStoneFrame::new(camera, f32::NAN, &l, 0., true).is_err());
    assert!(native_stone::NativeStoneFrame::new(camera, 1., &l, 2., true).is_err());
    assert_eq!(native_stone::FRAME_UPLOAD_BYTES, 160 + 32);
    assert_eq!(native_stone::UNIFORM_BYTES, 320 + 32);
}
#[test]
fn native_frame_construction_and_validation_do_not_allocate() {
    let c = camera();
    let l = light(43200.);
    let camera = CameraUniform::new(c, 1.25);
    ALLOCS.set(Some(0));
    for _ in 0..4096 {
        let f = native_stone::NativeStoneFrame::new(std::hint::black_box(c), 1.25, &l, 0.2, true)
            .unwrap();
        f.check(&camera, &l).unwrap();
        std::hint::black_box(f);
    }
    let n = ALLOCS.replace(None).unwrap();
    assert_eq!(n, 0);
}
#[test]
fn live_source_packet_uses_one_atmosphere_light_camera_and_extent() {
    use sop_render::{
        atmosphere::{SourceAtmosphereInput, source_sky},
        lighting::{GradeTune, LightTune, LightingWeather, SourceLightingInput},
        shared_atmosphere::AtmosphereView,
        source_scene::{SourceExtent, SourceFramePacket},
    };
    let c = camera();
    let extent = SourceExtent::new(800, 640).unwrap();
    let (p, v) = c.matrices(1.25);
    let view = AtmosphereView::new(
        CameraUniform::new(c, 1.25),
        p.inverse().to_cols_array_2d(),
        v.inverse().to_cols_array_2d(),
        extent,
    )
    .unwrap();
    let sky = source_sky(
        SourceAtmosphereInput {
            lighting: SourceLightingInput {
                sec_of_day: 43200.,
                day_of_year: 150.,
                weather: LightingWeather {
                    cloud: 0.,
                    mist: 0.,
                    cover: 0.,
                    flash: 0.,
                },
                street: true,
                real_seconds: 0.,
                curve: true,
            },
            rain: 0.,
            storm: 0.,
            snow: 0.,
            sky_height: 300.,
            eye_reach: 400.,
            mist_haze: 0.06,
            show_dome: true,
        },
        LightTune::SOURCE,
        GradeTune::SOURCE,
    )
    .unwrap();
    let packet = SourceFramePacket::from_sky_frame(&sky, true, view).unwrap();
    assert!(packet.native_stone_frame().is_none());
    let native = packet.with_native_stone(c, extent, 0.3, true).unwrap();
    assert_eq!(native.native_stone_frame().unwrap().material().wet(), 0.3);
    assert!(
        packet
            .with_native_stone(c, SourceExtent::new(1280, 720).unwrap(), 0., true)
            .is_err()
    );
    let mut moved = c;
    moved.eye[0] += 1.;
    assert!(packet.with_native_stone(moved, extent, 0., true).is_err());
    assert!(
        SourceFramePacket::from_snapshot(&sky.lighting, true, [0.; 3])
            .unwrap()
            .with_native_stone(c, extent, 0., true)
            .is_err()
    );
}
#[test]
fn native_pipeline_shader_and_layouts_remain_source_stone() {
    let m = wgpu::naga::front::wgsl::parse_str(native_stone::WGSL).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&m)
    .unwrap();
    assert!(m.entry_points.iter().any(|e| e.name == "fs_hdr"));
    assert_eq!(native_stone::material_layout_entries().len(), 4);
    let s = native_stone::noise_sampler();
    assert_eq!(s.address_mode_u, wgpu::AddressMode::Repeat);
    assert_eq!(s.address_mode_v, wgpu::AddressMode::Repeat);
    assert_eq!(s.mipmap_filter, wgpu::MipmapFilterMode::Nearest);
    assert_eq!(s.lod_max_clamp, 32.);
    assert_eq!(s.anisotropy_clamp, 1);
    let mut l = wgpu::Limits {
        max_texture_dimension_2d: 8192,
        ..Default::default()
    };
    native_stone::validate_limits(&l).unwrap();
    l.max_samplers_per_shader_stage = 3;
    assert!(native_stone::validate_limits(&l).is_err());
}
#[allow(dead_code, clippy::too_many_arguments)]
fn preparation_future_is_send(
    adapter: &wgpu::Adapter,
    d: &wgpu::Device,
    q: &wgpu::Queue,
    o: &std::sync::Arc<()>,
    loss: &device_loss::DeviceLossState,
    camera: &wgpu::BindGroupLayout,
    shared: &wgpu::BindGroupLayout,
    token: &std::sync::Arc<()>,
    plaster: building_plaster_mips::ReadyPlaster,
    frame: &native_stone::NativeStoneFrame,
) {
    fn send(_: impl Send) {}
    send(native_stone::ReadyNativeStone::prepare(
        adapter, d, q, o, loss, camera, shared, token, plaster, frame,
    ));
}
