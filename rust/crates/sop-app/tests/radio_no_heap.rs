//! Separate test binary: transparent allocator audit, no media/DSP/network.
use sop_app::{
    persistence::radio_preferences::{Policy, ResourceError},
    sound::radio::*,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
struct Audit;
thread_local! {static ENABLED:Cell<bool>=const{Cell::new(false)};static ALLOCS:Cell<u64>=const{Cell::new(0)};static FREES:Cell<u64>=const{Cell::new(0)};}
// Test-only forwarding allocator. Production controller remains safe Rust.
unsafe impl GlobalAlloc for Audit {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let _ = ENABLED.try_with(|v| {
            if v.get() {
                ALLOCS.with(|n| n.set(n.get() + 1));
            }
        });
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let _ = ENABLED.try_with(|v| {
            if v.get() {
                FREES.with(|n| n.set(n.get() + 1));
            }
        });
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let _ = ENABLED.try_with(|v| {
            if v.get() {
                ALLOCS.with(|n| n.set(n.get() + 1));
                FREES.with(|n| n.set(n.get() + 1));
            }
        });
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static ALLOCATOR: Audit = Audit;
#[derive(Default)]
struct Fixed {
    frame: u64,
    draws: u64,
    callbacks: u64,
    paused: [bool; 10],
}
impl Effects for Fixed {
    type Permit = u16;
    fn reserve(&mut self, _: Budget) -> Result<u16, ResourceError> {
        Ok(0)
    }
    fn clock(&mut self, p: &mut u16) -> ContextFrame {
        *p += 1;
        self.frame += 128;
        ContextFrame::new(self.frame).unwrap()
    }
    fn random(&mut self, p: &mut u16) -> UnitRandom {
        *p += 1;
        self.draws += 1;
        UnitRandom::new(0.5).unwrap()
    }
    fn emit(&mut self, p: &mut u16, e: Effect) {
        *p += 1;
        self.callbacks += 1;
        assert!(*p <= 48);
        match e {
            Effect::Open { stream } | Effect::Close { stream } => {
                self.paused[stream.index()] = true
            }
            Effect::Play { stream } => self.paused[stream.index()] = false,
            _ => {}
        }
    }
    fn save_intent(&mut self, p: &mut u16, _: bool) -> bool {
        *p += 1;
        true
    }
    fn radio_intent(&mut self, p: &mut u16) -> bool {
        *p += 1;
        true
    }
    fn paused(&mut self, p: &mut u16, s: StreamToken) -> bool {
        *p += 1;
        self.paused[s.index()]
    }
}
#[test]
fn source_warm_owner_streaming_and_complete_effect_admission_have_no_hot_heap_work() {
    let mut io = Fixed::default();
    let mut radio = Controller::new(true, Policy::default(), &mut io).unwrap();
    radio.apply(Command::Pick(0), &mut io).unwrap();
    radio
        .apply(
            Command::Update {
                want: true,
                owner: Some(Owner {
                    key: 0,
                    remembered: None,
                }),
            },
            &mut io,
        )
        .unwrap();
    ALLOCS.with(|n| n.set(0));
    FREES.with(|n| n.set(0));
    ENABLED.with(|v| v.set(true));
    for i in 0..1024 {
        radio
            .apply(
                Command::Warm {
                    near: i % 2 == 0,
                    dt: 0.016,
                    near_linger: false,
                },
                &mut io,
            )
            .unwrap();
        if i % 64 == 0 {
            radio.apply(Command::SetStreaming(false), &mut io).unwrap();
            radio
                .apply(
                    Command::Update {
                        want: false,
                        owner: None,
                    },
                    &mut io,
                )
                .unwrap();
            radio.apply(Command::SetStreaming(true), &mut io).unwrap();
            radio
                .apply(
                    Command::Update {
                        want: true,
                        owner: Some(Owner {
                            key: 0,
                            remembered: Some(0),
                        }),
                    },
                    &mut io,
                )
                .unwrap();
        }
    }
    ENABLED.with(|v| v.set(false));
    assert_eq!(ALLOCS.with(Cell::get), 0);
    assert_eq!(FREES.with(Cell::get), 0);
    assert!(io.callbacks > 1024);
    assert_eq!(radio.station_index(), 0);
    eprintln!(
        "radio fixed controller={} prepared action={} effect={} budget={} policy={}",
        std::mem::size_of::<Controller>(),
        std::mem::size_of::<PreparedAction<u16>>(),
        std::mem::size_of::<Effect>(),
        std::mem::size_of::<Budget>(),
        std::mem::size_of::<Policy>()
    );
}
