use serde_json::Value;
use sop_world::models::avatar::{AvatarChoice, AvatarLook, AvatarWardrobe};
#[test]
fn actual_float32_wardrobe_and_all_resolved_source_palettes_match() {
    let f: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/avatar-dyes.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    let wardrobes: Vec<_> = (0..14)
        .map(|i| AvatarWardrobe::prepare(AvatarChoice::new(i).unwrap()).unwrap())
        .collect();
    for (case, c) in f["cases"].as_array().unwrap().iter().enumerate() {
        let look = AvatarLook::from_hex(
            std::array::from_fn(|i| c["hex"][i].as_u64().unwrap() as u32),
            false,
        )
        .unwrap();
        for (i, a) in look.colors.iter().enumerate() {
            assert_eq!(
                *a,
                c["wearing"][i].as_f64().unwrap() as f32,
                "Float32 case {case} channel {i}"
            );
        }
        for (i, w) in wardrobes.iter().enumerate() {
            let expected = &c["choices"][i];
            let which = expected["outfit"].as_i64().unwrap() as i8;
            let dye = w.wear(which).unwrap();
            for (j, a) in dye.top.iter().chain(&dye.bottom).enumerate() {
                assert_eq!(
                    *a,
                    expected["dye"][j].as_f64().unwrap() as f32,
                    "dye case {case} id {i} value {j}"
                );
            }
        }
    }
    assert_eq!(f["cases"][0]["choices"][0]["outfit"], 0);
    let selected = wardrobes[0].wear(0).unwrap();
    assert_eq!(selected.top, [0.; 4]);
    assert_eq!(selected.bottom, [0.; 4]);
    for (i, w) in wardrobes.iter().enumerate() {
        assert_eq!(
            w.source_sha256,
            f["source_hashes"]["src/avatarDyes.ts"].as_str().unwrap()
        );
        let r = w.regions();
        let expected = &f["regions"][i];
        for (k, &v) in r.rects.iter().flatten().enumerate() {
            assert_eq!(v, expected["rects"][k / 4][k % 4].as_f64().unwrap() as f32);
        }
        for (k, &v) in r.keyed.iter().flatten().enumerate() {
            assert_eq!(v, expected["keyed"][k].as_f64().unwrap() as f32);
        }
        for (k, &v) in r.keep.iter().flatten().enumerate() {
            assert_eq!(v, expected["keep"][k / 4][k % 4].as_f64().unwrap() as f32);
        }
        for (k, &v) in r.reference.iter().enumerate() {
            assert_eq!(v, expected["reference"][k].as_f64().unwrap() as f32);
        }
        for (k, &v) in r.light[..2].iter().enumerate() {
            assert_eq!(v, expected["light"][k].as_f64().unwrap() as f32);
        }
        let absent = w.wear(-1).unwrap();
        assert_eq!(absent.top, [0.; 4]);
        assert_eq!(absent.bottom, [0.; 4]);
        for which in 0..w.matching.len() {
            let dye = w.wear(which as i8).unwrap();
            for (part, actual) in [("top", dye.top), ("bottom", dye.bottom)] {
                let color = &expected[part][which];
                let want = if color.is_null() {
                    [0.; 4]
                } else {
                    [
                        color[0].as_f64().unwrap() as f32,
                        color[1].as_f64().unwrap() as f32,
                        color[2].as_f64().unwrap() as f32,
                        1.,
                    ]
                };
                assert_eq!(actual, want, "{} outfit {which} {part}", w.id);
            }
        }
        assert!(w.wear(-2).is_err());
        assert!(w.wear(w.matching.len() as i8).is_err());
    }
    assert_eq!(
        std::mem::size_of::<sop_world::models::avatar::AvatarDye>(),
        32
    );
    assert_eq!(
        std::mem::size_of::<sop_world::models::avatar::AvatarDyeRegions>(),
        384
    );
}
#[test]
fn source_look_rejects_invalid_colors_and_preserves_sleeves() {
    assert!(AvatarLook::from_hex([0x1000000; 4], false).is_err());
    let mut look = AvatarLook::from_hex([0xffffff; 4], true).unwrap();
    assert!(look.sleeves);
    look.validate().unwrap();
    look.colors[4] = f32::NAN;
    assert!(look.validate().is_err());
    look.colors[4] = 1.1;
    assert!(look.validate().is_err());
    look.colors[4] = -0.1;
    assert!(look.validate().is_err());
}
#[test]
fn pinned_browser_look_and_explicit_selected_outfit_match_without_replacing_node_evidence() {
    let f: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/avatar-dyes-chrome158.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(f["version"]["product"], "Chrome/158.0.8127.89");
    assert_eq!(f["version"]["jsVersion"], "15.8.62.31");
    assert_eq!(f["look_mismatches"], 0);
    assert_eq!(f["selected_default"], 0);
    for c in f["actual_cases"].as_array().unwrap() {
        let look = AvatarLook::from_hex(
            std::array::from_fn(|i| c["hex"][i].as_u64().unwrap() as u32),
            false,
        )
        .unwrap();
        for (i, &value) in look.colors.iter().enumerate() {
            assert_eq!(value, c["wearing"][i].as_f64().unwrap() as f32);
        }
    }
    let original = AvatarWardrobe::prepare(AvatarChoice::new(0).unwrap())
        .unwrap()
        .wear(f["selected_default"].as_i64().unwrap() as i8)
        .unwrap();
    assert_eq!(original.top, [0.; 4]);
    assert_eq!(original.bottom, [0.; 4]);
}
/// Source oracle (actual src/avatarDyes.ts outfit() under node with the Walker
/// look of people.ts, in AVATARS order): the colourway Source dresses the
/// player in for each body. One shared implementation serves crowd and player.
#[test]
fn the_player_wears_the_source_colourway_for_every_body() {
    use sop_world::models::avatar::source_outfit;
    let walker = sop_core::crowd::Look::SOURCE_SELF;
    assert_eq!(walker.hex, [0xd9612c, 0x2f3a4f, 0xe3b99a, 0x3a2618]);
    assert!(!walker.sleeves);
    let look = AvatarLook::from_hex(walker.hex, walker.sleeves).unwrap();
    let got: Vec<i8> = (0..14)
        .map(|i| {
            let w = AvatarWardrobe::prepare(AvatarChoice::new(i).unwrap()).unwrap();
            let which = source_outfit(&w.matching, look);
            w.wear(which).unwrap();
            which
        })
        .collect();
    assert_eq!(got, [0, 1, 1, 4, 0, 1, 0, 2, 1, 0, 0, 0, 1, 0]);
    // Without colours Source keeps the original clothes.
    let bare = AvatarLook {
        colors: [0.; 12],
        sleeves: false,
    };
    let w = AvatarWardrobe::prepare(AvatarChoice::new(3).unwrap()).unwrap();
    assert_eq!(source_outfit(&w.matching, bare), -1);
}
