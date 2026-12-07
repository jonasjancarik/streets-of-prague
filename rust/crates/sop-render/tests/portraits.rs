//! Source characters.ts picker portraits: shader validity, the exact GPU
//! invoice and the decode of every actual authored head and large portrait.
use sop_render::portraits::*;

#[test]
fn portrait_shader_validates_and_the_invoice_is_the_agreed_plan() {
    let m = wgpu::naga::front::wgsl::parse_str(include_str!("../../../shaders/portraits.wgsl"))
        .unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&m)
    .unwrap();
    // 1024^2 head atlas + 600x900 large + 128 quads x 64 B, one level each.
    assert_eq!(GPU_BYTES, 4_194_304 + 2_160_000 + 8_192);
    assert_eq!(GPU_BYTES, 6_362_496);
    assert_eq!(std::mem::size_of::<Instance>(), 64);
}

/// Each target format's pipeline: the override resolved as portraits_gpu sets
/// it (1 = sRGB surface encodes, 0 = Source UNORM output, shader OETF), and the
/// specialised fragment stage still validates.
#[test]
fn every_output_format_specialises_with_one_oetf() {
    use wgpu::naga::{self, back::pipeline_constants::process_overrides, valid};
    let module =
        naga::front::wgsl::parse_str(include_str!("../../../shaders/portraits.wgsl")).unwrap();
    let info = valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
        .validate(&module)
        .unwrap();
    for format in pipeline_formats(wgpu::TextureFormat::Bgra8UnormSrgb) {
        let value = srgb_output_constant(format);
        assert_eq!(value == 1., format.is_srgb(), "{format:?}");
        let mut constants = naga::back::PipelineConstants::default();
        constants.insert("srgb_output".to_string(), value);
        let (m, _) = process_overrides(
            &module,
            &info,
            Some((naga::ShaderStage::Fragment, "fs_main")),
            &constants,
        )
        .unwrap();
        valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
            .validate(&m)
            .unwrap();
        let resolved: Vec<_> = m
            .overrides
            .iter()
            .map(|(_, o)| o.init.map(|h| m.global_expressions[h].clone()))
            .collect();
        assert_eq!(
            resolved,
            [Some(naga::Expression::Literal(naga::Literal::Bool(
                value == 1.
            )))],
            "{format:?}"
        );
    }
}

#[test]
fn every_actual_source_portrait_decodes_as_credited() {
    let root =
        std::env::var_os("SOP_TEST_PUBLIC").map(std::path::PathBuf::from).unwrap_or_else(||std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public")).join("portraits/avatars");
    if !root.exists() {
        eprintln!("public portraits absent; decode check skipped");
        return;
    }
    for id in sop_world::models::avatar::CATALOGUE {
        let head = std::fs::read(root.join(format!("{id}-head.webp"))).unwrap();
        let h = decode(Kind::Head, &head).unwrap_or_else(|e| panic!("{id} head: {e:#}"));
        assert_eq!(h.retained_bytes(), HEAD_CPU_BYTES, "{id}");
        let large = std::fs::read(root.join(format!("{id}.webp"))).unwrap();
        let l = decode(Kind::Large, &large).unwrap_or_else(|e| panic!("{id} large: {e:#}"));
        assert_eq!(l.retained_bytes(), LARGE_CPU_BYTES, "{id}");
        assert!(decode(Kind::Head, &large).is_err() && decode(Kind::Large, &head).is_err());
    }
}

use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell};
#[derive(Clone, Copy, Default)]
struct Stats {
    on: bool,
    live: usize,
    peak: usize,
    allocations: usize,
}
thread_local! {static STATS:Cell<Stats>=const{Cell::new(Stats{on:false,live:0,peak:0,allocations:0})};}
struct Alloc;
fn plus(n: usize) {
    let _ = STATS.try_with(|c| {
        let mut s = c.get();
        if s.on {
            s.live += n;
            s.peak = s.peak.max(s.live);
            s.allocations += 1;
            c.set(s);
        }
    });
}
fn minus(n: usize) {
    let _ = STATS.try_with(|c| {
        let mut s = c.get();
        if s.on {
            s.live -= n;
            c.set(s);
        }
    });
}
unsafe impl GlobalAlloc for Alloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            plus(l.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            plus(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        minus(l.size());
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            minus(l.size());
            plus(n);
        }
        q
    }
}
#[global_allocator]
static ALLOC: Alloc = Alloc;
fn counted<T>(f: impl FnOnce() -> T) -> (T, Stats) {
    STATS.with(|c| {
        c.set(Stats {
            on: true,
            ..Stats::default()
        })
    });
    let out = f();
    let s = STATS.with(|c| {
        let s = c.get();
        c.set(Stats::default());
        s
    });
    (out, s)
}
/// All nine actual fixed assets, including opaque 2560x1440 skyline. No skip.
#[test]
fn actual_mission_eight_speakers_and_opaque_skyline_decode_peak(){
    use sop_render::mission_portraits::{self as m,Image};
    let root=std::env::var_os("SOP_TEST_PUBLIC").map(std::path::PathBuf::from).expect("actual public asset directory required");
    let cast:serde_json::Value=serde_json::from_slice(&std::fs::read(root.join("portraits/cast.json")).unwrap()).unwrap();
    for speaker in m::SPEAKERS {let d=speaker.descriptor();let row=cast.as_array().unwrap().iter().find(|r|r["id"]==d.id).unwrap();assert_eq!(row["w"],d.width);assert_eq!(row["h"],d.height);}
    let mut total=0;let mut max_peak=0;
    for image in std::iter::once(Image::Skyline).chain(m::SPEAKERS.into_iter().map(Image::Portrait)){
        let d=image.descriptor();let bytes=std::fs::read(root.join(d.path)).unwrap();image.validate(&bytes).unwrap();
        let (result,stats)=counted(||m::decode(image,&bytes));let decoded=result.unwrap();
        assert_eq!(decoded.level().pixels.capacity(),image.rgba_bytes());
        assert_eq!(stats.live,image.rgba_bytes());
        assert!(stats.peak+bytes.capacity()+std::mem::size_of_val(&decoded)<=m::DECODE_PREPARATION_BYTES,"{} actual decode peak {}",d.id,stats.peak);
        if matches!(image,Image::Skyline){assert!(decoded.level().pixels.as_chunks::<4>().0.iter().all(|p|p[3]==255));}
        max_peak=max_peak.max(stats.peak+bytes.capacity());total+=bytes.len();
        eprintln!("mission picture {}: encoded={} retained={} decode_peak={} upload={}",d.id,bytes.len(),stats.live,stats.peak,image.upload_bytes());
    }
    assert_eq!(total,m::ENCODED_BYTES);assert!(max_peak<m::DECODE_PREPARATION_BYTES);
    assert_eq!(m::GPU_BYTES,17_097_096);
}
