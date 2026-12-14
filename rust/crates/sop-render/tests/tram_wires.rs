//! Carrier for src/tram_wires.rs before the crate declares it (Root wiring).
//! CPU only: shader validation for every profile, and the bank's ticket
//! ownership, caps, retirement and culling on a CPU buffer type, fed with
//! the actual prepared wires of a real tile. No GPU device is created.
#[path = "../src/portable_depth.rs"]
mod portable_depth;
#[path = "../src/shadow_quality/soft.rs"]
mod shadow_filter;
mod shadow_quality {
    pub use sop_render::shadow_quality::Quality;
    pub(crate) use crate::shadow_filter::adapt;
}
use sop_render::{ground_bags, source_scene, sun_shadows};
#[allow(dead_code)]
#[path = "../../sop-world/src/tram_wires.rs"]
mod cpu;
// This private embedding also carries public Native invoice exports.
#[allow(dead_code, unused_imports)]
#[path = "../src/tram_wires.rs"]
mod tram_wires;
use sop_world::streaming::{Ticket, TileId};
use source_scene::SourceProfile;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
use tram_wires::*;

struct Counting;
thread_local! {
    static ALLOCS: Cell<Option<usize>> = const { Cell::new(None) };
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCS.try_with(|c| c.set(c.get().map(|n| n + 1)));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static GLOBAL: Counting = Counting;

fn ticket(i: u32, generation: u64) -> Ticket {
    Ticket {
        tile: TileId(i32::try_from(i).unwrap(), 0),
        generation,
    }
}
const IDENTITY: [[f32; 4]; 4] = [
    [1., 0., 0., 0.],
    [0., 1., 0., 0.],
    [0., 0., 1., 0.],
    [0., 0., 0., 1.],
];

#[test]
fn every_profile_validates_with_source_wear_lighting_and_fog() {
    for profile in [
        None,
        Some(SourceProfile::BaseLightingNoPost),
        Some(SourceProfile::BaseLightingAtmosphereNoPost),
    ] {
        let code = shader(profile).unwrap();
        let module = wgpu::naga::front::wgsl::parse_str(&code)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
        for entry in ["vs_wire", "fs_wire", "vs_pole", "fs_pole"] {
            assert!(
                module.entry_points.iter().any(|e| e.name == entry),
                "{entry}"
            );
        }
        // The stop-sign POLE_WEAR port (foot .8, grime .85, streaks .6, mottle .2).
        assert!(code.contains("fn pole_wear(") && code.contains("material.control.z"));
        assert_eq!(code.contains("source_lambert(c,n,w)"), profile.is_some());
        assert_eq!(
            code.contains("source_apply_fog(c,depth)"),
            profile == Some(SourceProfile::BaseLightingAtmosphereNoPost)
        );
        assert!(
            !code.contains("LAMBERT_BODY")
                && !code.contains("FOG_BODY")
                && !code.contains("WEAR_FUNCTIONS")
        );
    }
}

fn prepared(area: &str, key: &str) -> cpu::PreparedWires {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../public/data")
        .join(area);
    let raw = std::fs::read(root.join(format!("tiles/{key}.json"))).unwrap();
    let source = cpu::Source::decode(&sop_world::unpack(&raw).unwrap(), true, &[]).unwrap();
    cpu::prepare(
        &source,
        &cpu::NoDecks,
        |x, y| 190. + 0.013 * x - 0.007 * y,
        || false,
    )
    .unwrap()
}
fn geometry(w: &cpu::PreparedWires) -> Geometry<'_> {
    Geometry {
        garlands: &w.garlands,
        wires: &w.wires,
        poles: &w.poles,
        bounds: w.bounds,
    }
}

#[test]
fn real_prepared_tile_installs_with_source_layouts_and_atomic_refusals() {
    let w = prepared("ujezd_now", "4_2");
    assert!(w.counts.poles > 0 && w.counts.rosettes > 0);
    let mut bank = Bank::<(usize, &'static str)>::default();
    let mut uploads = Vec::new();
    bank.install(ticket(4, 1), geometry(&w), |label, bytes| {
        uploads.push((label, bytes.to_vec()));
        (bytes.len(), label)
    })
    .unwrap();
    // Exactly the prepared streams, at the pipelines' strides.
    assert_eq!(uploads.len(), 2);
    assert_eq!(uploads[0].1, bytemuck::cast_slice::<_, u8>(&w.wires));
    assert_eq!(uploads[1].1, bytemuck::cast_slice::<_, u8>(&w.poles));
    assert_eq!(
        uploads[0].1.len() as u64,
        w.wires.len() as u64 * WIRE_STRIDE
    );
    assert_eq!(
        uploads[1].1.len() as u64,
        w.poles.len() as u64 * POLE_STRIDE
    );
    assert_eq!(bank.bytes(), w.gpu_bytes());
    // Same ticket, or another generation of the tile, is refused without upload.
    let refuse =
        |bank: &mut Bank<_>, t, g| bank.install(t, g, |_, _| panic!("uploaded a refused tile"));
    assert_eq!(
        refuse(&mut bank, ticket(4, 1), geometry(&w)),
        Err(Error::Duplicate)
    );
    assert_eq!(
        refuse(&mut bank, ticket(4, 2), geometry(&w)),
        Err(Error::TileResident)
    );
    let mut bad = geometry(&w);
    bad.bounds = None;
    assert_eq!(
        refuse(&mut bank, ticket(5, 1), bad),
        Err(Error::Invalid("bounds"))
    );
    bad = geometry(&w);
    bad.wires = &w.wires[..w.wires.len() - 1];
    assert_eq!(
        refuse(&mut bank, ticket(5, 1), bad),
        Err(Error::Invalid("incomplete triangle list"))
    );
    let mut b = w.bounds.unwrap();
    b[1][1] -= 1.;
    bad = geometry(&w);
    bad.bounds = Some(b);
    assert_eq!(
        refuse(&mut bank, ticket(5, 1), bad),
        Err(Error::Invalid("vertex outside bounds"))
    );
    assert_eq!((bank.len(), bank.bytes()), (1, w.gpu_bytes()));
    // An old generation's retirement never removes the newer one.
    assert!(!bank.retire(ticket(4, 0)));
    assert!(bank.retire(ticket(4, 1)));
    assert_eq!((bank.len(), bank.bytes()), (0, 0));
    bank.install(ticket(4, 2), geometry(&w), |l, b| (b.len(), l))
        .unwrap();
    // A tile without wires is resident (ownership) but draws nothing.
    let empty = Geometry {
        garlands: &[],
        wires: &[],
        poles: &[],
        bounds: None,
    };
    bank.install(ticket(9, 1), empty, |_, _| panic!("uploaded an empty tile"))
        .unwrap();
    assert_eq!(
        bank.tickets().collect::<Vec<_>>(),
        [ticket(4, 2), ticket(9, 1)]
    );
    assert_eq!(bank.retire_tile(TileId(4, 0)), 1);
    assert_eq!(bank.retire_tile(TileId(4, 0)), 0);
    assert_eq!((bank.len(), bank.bytes()), (1, 0));
    bank.clear();
    assert!(bank.is_empty());
}

#[test]
fn caps_and_per_frame_culling_without_allocation() {
    let wires = [[0.1f32, 0.2, 0.5]; 3];
    let poles = [[0.1f32, 0.2, 0.5, 0., 1., 0., 0.]; 3];
    let near = Geometry {
        garlands: &[],
        wires: &wires,
        poles: &poles,
        bounds: Some([[0., 0., 0.], [0.5, 0.5, 0.5]]),
    };
    let far_wires = [[5.1f32, 0.2, 0.5]; 3];
    let far = Geometry {
        garlands: &[],
        wires: &far_wires,
        poles: &[],
        bounds: Some([[5., 0., 0.], [6., 0.5, 0.5]]),
    };
    let mut bank = Bank::<u32>::default();
    let mut id = 0;
    for i in 0..MAX_TILES as u32 {
        let g = if i % 2 == 0 { near } else { far };
        bank.install(ticket(i, 7), g, |_, _| {
            id += 1;
            id
        })
        .unwrap();
    }
    assert_eq!(
        bank.install(ticket(9999, 1), near, |_, _| 0),
        Err(Error::Limit("resident tiles"))
    );
    let mut seen = Vec::with_capacity(4 * MAX_TILES);
    ALLOCS.with(|c| c.set(Some(0)));
    let (tiles, culled) = bank.visit(IDENTITY, |w, p| {
        seen.push((w.map(|(b, n)| (*b, n)), p.map(|(b, n)| (*b, n))));
    });
    let allocations = ALLOCS.with(|c| c.replace(None)).unwrap();
    assert_eq!(allocations, 0);
    assert_eq!(
        (tiles, culled),
        (MAX_TILES as u64 / 2, MAX_TILES as u64 / 2)
    );
    // Ticket order; the near tiles' two streams, wires first.
    assert_eq!(seen[0], (Some((1, 3)), Some((2, 3))));
    assert_eq!(seen[1], (Some((4, 3)), Some((5, 3))));
    // Byte cap: one tile larger than the whole budget is refused.
    let huge = vec![[0.1f32, 0.2, 0.5]; (MAX_GPU_BYTES / WIRE_STRIDE) as usize + 3];
    let mut small = Bank::<()>::default();
    let g = Geometry {
        garlands: &[],
        wires: &huge,
        poles: &[],
        bounds: Some([[0.; 3], [1.; 3]]),
    };
    assert_eq!(
        small.install(ticket(1, 1), g, |_, _| ()),
        Err(Error::Limit("vertex bytes"))
    );
    assert!(small.is_empty());
}
