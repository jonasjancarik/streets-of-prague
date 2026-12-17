use sop_render::sky_textures::{
    self, BANK_BYTES, BANK_HEIGHT, BANK_WIDTH, NOISE_R8, PreparedSkyTextures, sample_linear,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
#[derive(Clone, Copy, Default, Debug)]
struct Stats {
    enabled: bool,
    live: usize,
    peak: usize,
    count: usize,
}
thread_local! { static STATS: Cell<Stats> = const { Cell::new(Stats { enabled:false, live:0, peak:0, count:0 }) }; }
struct Counted;
fn allocated(bytes: usize) {
    let _ = STATS.try_with(|s| {
        let mut v = s.get();
        if v.enabled {
            v.live += bytes;
            v.peak = v.peak.max(v.live);
            v.count += 1;
            s.set(v);
        }
    });
}
fn freed(bytes: usize) {
    let _ = STATS.try_with(|s| {
        let mut v = s.get();
        if v.enabled {
            v.live -= bytes;
            s.set(v);
        }
    });
}
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        allocated(l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        allocated(l.size());
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        freed(l.size());
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        freed(l.size());
        allocated(n);
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static ALLOCATOR: Counted = Counted;
fn fixture() -> serde_json::Value {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/sky-textures.json.gz"
        ))
        .unwrap(),
    )
    .unwrap()
}
fn bank() -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/e0af0444/cloud-bank.webp"),
    )
    .unwrap()
}

#[test]
fn authored_bank_decode_has_explicit_output_bounds_and_measured_transient_allocation() {
    let encoded = bank();
    STATS.with(|s| {
        s.set(Stats {
            enabled: true,
            ..Default::default()
        })
    });
    PreparedSkyTextures::preflight(&encoded, 4096).unwrap();
    assert_eq!(STATS.with(Cell::get).count, 0);
    let prepared = PreparedSkyTextures::decode(&encoded, 4096).unwrap();
    let stats = STATS.with(|s| {
        let v = s.get();
        s.set(Stats::default());
        v
    });
    assert_eq!(prepared.bank_rgba().len(), BANK_BYTES);
    assert_eq!(prepared.retained_cpu_bytes(), BANK_BYTES);
    assert_eq!(prepared.additional_texture_bytes(), 17_839_936);
    assert_eq!(stats.live, BANK_BYTES);
    eprintln!(
        "Canonical image0.25.8/image-webp0.2.4 decode: retained={} peak={} transient-over-output={} allocations={} borrowed-encoded={} overlap-input+peak={}",
        stats.live,
        stats.peak,
        stats.peak - stats.live,
        stats.count,
        encoded.len(),
        encoded.len() + stats.peak
    );
    // Qualification export only, not required by ordinary test runs.
    if let Ok(path) = std::env::var("SOP_SKY_DECODE_EVIDENCE") {
        std::fs::write(path, prepared.bank_rgba()).unwrap();
    }
    let f = fixture();
    assert_eq!(f["bank"]["width"], BANK_WIDTH);
    assert_eq!(f["bank"]["height"], BANK_HEIGHT);
    assert_eq!(f["bank"]["encoded_bytes"], encoded.len());
    if let Some(samples) = f["bank"]["decodes"]["rust"]["samples"].as_array() {
        for p in samples {
            let i = p["index"].as_u64().unwrap() as usize * 4;
            for c in 0..4 {
                assert_eq!(
                    u64::from(prepared.bank_rgba()[i + c]),
                    p["rgba"][c].as_u64().unwrap()
                );
            }
        }
    }
    assert!(
        prepared
            .bank_rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] != 255)
    );
}
#[test]
fn canonical_runtime_admission_matches_actual_source_gpu_and_stays_within_budget() {
    use sop_render::sky_admission::{
        CANONICAL_PREPARATION_BUDGET, CanonicalSkyTextures, canonical_version,
    };
    let encoded = bank();
    STATS.with(|s| {
        s.set(Stats {
            enabled: true,
            ..Default::default()
        })
    });
    CanonicalSkyTextures::validate_encoded(&encoded, 4096).unwrap();
    assert_eq!(STATS.with(Cell::get).count, 0);
    let prepared = CanonicalSkyTextures::decode(&encoded, 4096).unwrap();
    let stats = STATS.with(|s| {
        let v = s.get();
        s.set(Stats::default());
        v
    });
    assert_eq!(stats.live, BANK_BYTES);
    assert_eq!(prepared.retained_cpu_bytes(), BANK_BYTES);
    assert!(stats.peak + encoded.len() <= CANONICAL_PREPARATION_BUDGET);
    eprintln!(
        "Canonical qualified decode: peak={} retained={} count={} encoded-overlap={}",
        stats.peak,
        stats.live,
        stats.count,
        stats.peak + encoded.len()
    );
    let f: serde_json::Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/sky-admission.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    let hex = |bytes: [u8; 32]| bytes.iter().map(|x| format!("{x:02x}")).collect::<String>();
    assert_eq!(f["all_bytes_equal"], true);
    assert_eq!(f["source_gpu"]["rgba_bytes"], BANK_BYTES);
    assert_eq!(
        hex(prepared.version().rgba_sha256()),
        f["source_gpu"]["rgba_sha256"]
    );
    assert_eq!(
        hex(prepared.version().original_sha256()),
        f["source_gpu"]["source_webp_sha256"]
    );
    assert_eq!(prepared.version().id(), canonical_version().id());
    assert_eq!(prepared.version().encoded_bytes(), encoded.len());
    assert_eq!(prepared.additional_texture_bytes(), 17_839_936);
    // All structurally valid changed/foreign payloads fail before image allocation.
    for offset in [100, 1_000, encoded.len() - 1] {
        let mut changed = encoded.clone();
        changed[offset] ^= 1;
        STATS.with(|s| {
            s.set(Stats {
                enabled: true,
                ..Default::default()
            })
        });
        let rejected = CanonicalSkyTextures::decode(&changed, 4096);
        let stats = STATS.with(|s| {
            let v = s.get();
            s.set(Stats::default());
            v
        });
        assert!(rejected.is_err());
        assert!(stats.peak < 4096, "identity check allocated image output");
    }
    assert!(CanonicalSkyTextures::decode(&encoded[..encoded.len() - 1], 4096).is_err());
    assert!(CanonicalSkyTextures::decode(&encoded, 2048).is_err());
}
#[test]
fn malformed_or_incompatible_bank_is_rejected_before_decoder_output_allocation() {
    let encoded = bank();
    STATS.with(|s| {
        s.set(Stats {
            enabled: true,
            ..Default::default()
        })
    });
    let rejected = PreparedSkyTextures::decode(&encoded, 2048);
    let stats = STATS.with(|s| {
        let v = s.get();
        s.set(Stats::default());
        v
    });
    assert!(rejected.is_err());
    assert!(
        stats.peak < 4096,
        "capability rejection allocated image data"
    );
    for limit in [0, 256, 2048, 2759] {
        assert!(PreparedSkyTextures::preflight(&encoded, limit).is_err());
    }
    for cut in [0, 8, 12, 30, 100, encoded.len() - 1] {
        assert!(PreparedSkyTextures::preflight(&encoded[..cut], 4096).is_err());
    }
    // Container length, dimensions/animation, internal dimensions, trailing data.
    for offset in [4, 20, 24, 27, encoded.len() - 674362 + 6] {
        let mut changed = encoded.clone();
        changed[offset] ^= 1;
        assert!(
            PreparedSkyTextures::preflight(&changed, 4096).is_err(),
            "offset {offset}"
        );
    }
    let mut trailing = encoded.clone();
    trailing.extend_from_slice(&[0, 0]);
    assert!(PreparedSkyTextures::preflight(&trailing, 4096).is_err());
}
#[test]
fn exact_source_lattice_and_sampler_state_are_preserved() {
    let f = fixture();
    assert_eq!(f["three"], "187");
    let source_bank = &f["bank"]["sampler"];
    for name in ["mips", "flip_y", "premultiply_alpha"] {
        assert_eq!(source_bank[name], false);
    }
    assert_eq!(source_bank["color_space"], "");
    assert_eq!(source_bank["initial_ready"], 0);
    assert_eq!(source_bank["ready"], 1);
    assert_eq!(source_bank["wrap_s"], 1001); // actual Three ClampToEdgeWrapping
    assert_eq!(source_bank["wrap_t"], 1001);
    assert_eq!(source_bank["min"], 1006); // actual Three LinearFilter
    assert_eq!(source_bank["mag"], 1006);
    assert_eq!(source_bank["anisotropy"], 1);
    let source = f["noise"].as_array().unwrap();
    assert_eq!(source.len(), NOISE_R8.len());
    for (a, b) in NOISE_R8.iter().zip(source) {
        assert_eq!(u64::from(*a), b.as_u64().unwrap());
    }
    assert_eq!(f["node"]["noise_sha256"], f["chrome"]["noise_sha256"]);
    let bank = sky_textures::bank_sampler_descriptor();
    let noise = sky_textures::noise_sampler_descriptor();
    for s in [&bank, &noise] {
        assert_eq!(s.mag_filter, wgpu::FilterMode::Linear);
        assert_eq!(s.min_filter, wgpu::FilterMode::Linear);
        assert_eq!(s.mipmap_filter, wgpu::MipmapFilterMode::Nearest);
        assert_eq!(s.anisotropy_clamp, 1);
    }
    assert_eq!(bank.address_mode_u, wgpu::AddressMode::ClampToEdge);
    assert_eq!(bank.address_mode_v, wgpu::AddressMode::ClampToEdge);
    assert_eq!(noise.address_mode_u, wgpu::AddressMode::Repeat);
    assert_eq!(noise.address_mode_v, wgpu::AddressMode::Repeat);
    // Texel centers, repeat seam and clamp edge independently of actual content.
    let r8 = [0, 64, 128, 255];
    assert_eq!(
        sample_linear::<1>(&r8, [2, 2], [0.25, 0.25], true).unwrap(),
        [0.]
    );
    assert_eq!(
        sample_linear::<1>(&r8, [2, 2], [-0.25, 0.25], true).unwrap(),
        [64. / 255.]
    );
    assert_eq!(
        sample_linear::<1>(&r8, [2, 2], [-2., -1.], false).unwrap(),
        [0.]
    );
    assert_eq!(
        sample_linear::<1>(&r8, [2, 2], [1., 1.], false).unwrap(),
        [1.]
    );
    assert_eq!(
        sample_linear::<1>(&r8, [2, 2], [0., 0.], true).unwrap(),
        [447. / 1020.]
    );
    assert!(sample_linear::<1>(&r8, [2, 2], [f64::NAN, 0.], true).is_err());
    assert!(sample_linear::<4>(&r8, [2, 2], [0., 0.], true).is_err());
    assert!(sample_linear::<4>(&r8, [u32::MAX, u32::MAX], [0., 0.], true).is_err());
}
