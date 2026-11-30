//! Allocation accounting only; not a timing or device performance claim.
use sop_render::atmosphere::{SourceAtmosphereInput, source_sky};
use sop_render::grade::GradeUniform;
use sop_render::lighting::{
    GradeTune, LightTune, LightingWeather, SourceLightingInput, source_lighting,
};
use sop_render::shared_lighting::LightingUniform;
use sop_render::source_scene::SourceFramePacket;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static COUNT:Cell<Option<usize>>=const {Cell::new(None)};}
struct Counted;
fn count() {
    let _ = COUNT.try_with(|n| {
        if let Some(v) = n.get() {
            n.set(Some(v + 1));
        }
    });
}
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Counted = Counted;
#[test]
fn first_repeated_reordered_source_lighting_uses_no_heap() {
    COUNT.with(|n| n.set(Some(0)));
    for i in 0..4096 {
        let k = if i % 2 == 0 { i } else { 4096 - i };
        let input = SourceLightingInput {
            sec_of_day: f64::from(k * 17 % 86400),
            day_of_year: f64::from(k % 365 + 1),
            weather: LightingWeather {
                cloud: f64::from(k % 101) / 100.,
                mist: 0.2,
                cover: 0.3,
                flash: if k % 7 == 0 { 1.7 } else { 0. },
            },
            street: k % 2 == 0,
            real_seconds: f64::from(k) * 0.125,
            curve: k % 3 != 0,
        };
        let snapshot = source_lighting(input, LightTune::SOURCE, GradeTune::SOURCE).unwrap();
        let packet = LightingUniform::from_snapshot(&snapshot).unwrap();
        std::hint::black_box(packet.bytes());
        let grade = GradeUniform::current_from_snapshot(&snapshot, k % 2 == 0).unwrap();
        std::hint::black_box(grade.bytes());
        let frame =
            SourceFramePacket::from_snapshot(&snapshot, k % 2 == 0, [0.38, 0.55, 0.72]).unwrap();
        std::hint::black_box(frame);
        let sky = source_sky(
            SourceAtmosphereInput {
                lighting: input,
                rain: 0.,
                storm: 0.,
                snow: 0.,
                sky_height: if input.street { 300. } else { 100. },
                eye_reach: 1050.,
                mist_haze: 0.06,
                show_dome: k % 2 == 0,
            },
            LightTune::SOURCE,
            GradeTune::SOURCE,
        )
        .unwrap();
        std::hint::black_box(sky);
        let ray = sop_render::sky_composition::SkyRay {
            direction: [0.3, 0.2, -0.7],
            over: [83.7, -133.9],
        };
        let samples = sop_render::sky_composition::SkySamples {
            deck_noise: [0.12, 0.38, 0.73, 0.24],
            bank: [[0.3, 0.2, 0.6, 0.45]; 4],
            cloud: [0.74, 0.28, 0.71],
            bank_ready: k % 2 == 0,
        };
        std::hint::black_box(
            sop_render::sky_composition::SkySamplePlan::new(&sky, ray, samples.bank_ready).unwrap(),
        );
        std::hint::black_box(sop_render::sky_composition::compose_sky(&sky, ray, samples).unwrap());
    }
    let allocations = COUNT.with(|n| n.replace(None)).unwrap();
    assert_eq!(allocations, 0);
}
