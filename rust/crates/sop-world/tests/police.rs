use sop_core::{
    player::Clip,
    police::{BodyKey, Livery},
};
use sop_world::models::{ActionSample, Model, police::PreparedPolice};
#[test]
fn actual_source_police_liveries_ram_and_figures_are_complete() {
    let public = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let cars = std::fs::read(public.join("e0af0444/cars.glb")).unwrap();
    let bank = PreparedPolice::prepare(&cars).unwrap();
    for key in BodyKey::ALL {
        let b = bank.get(key);
        assert_eq!(b.class, sop_core::vehicle::FourWheelClass::Police);
        assert!(!b.vertices.is_empty() && !b.indices.is_empty());
        assert!(b.cabin_layout.len() >= 15);
        let ordinary = bank.get(BodyKey { ram: false, ..key });
        if key.ram {
            assert!(b.vertices.len() > ordinary.vertices.len());
        }
        let profile =
            sop_core::vehicle::profile_with_style(b.class, key.livery.style(), None).unwrap();
        assert_eq!(profile.body_style, key.livery.style());
    }
    assert_ne!(
        bank.get(BodyKey {
            livery: Livery::Silver,
            ram: false
        })
        .wheel_mounts,
        bank.get(BodyKey {
            livery: Livery::City,
            ram: false
        })
        .wheel_mounts
    );
    assert!(bank.retained_bytes() < 16 * 1024 * 1024);
    assert!(bank.owns(&bank.identity()));
    let other = PreparedPolice::prepare(&cars).unwrap();
    assert!(!bank.owns(&other.identity()));
    let mut model =
        Model::decode(&std::fs::read(public.join("figures.glb")).unwrap(), true).unwrap();
    model.prepare_actions().unwrap();
    for clip in [
        Clip::Handsup,
        Clip::Cuffed,
        Clip::Cuffedwalk,
        Clip::Escort,
        Clip::Cuff,
        Clip::Tackle,
        Clip::Pin,
        Clip::Tackled,
        Clip::Pinned,
        Clip::Cuffedup,
    ] {
        for t in [0., clip.duration(), clip.duration() * 3.] {
            model
                .action_sample(ActionSample {
                    clip: clip.as_str(),
                    time: t,
                    from: None,
                    from_time: 0.,
                    weight: 0.,
                })
                .unwrap();
        }
    }
}

#[test]
fn actual_source_single_person_uniform_keeps_its_real_rig_maps_and_arrest_actions() {
    use sop_world::models::avatar::{MAX_FOREGROUND_AVATAR_CPU_BYTES, PreparedAvatar};
    let public = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/rocketbox");
    let uniform = std::fs::read(public.join("police-male-adult-10.ktx2")).unwrap();
    let asset = PreparedAvatar::prepare_police(
        &std::fs::read(public.join("male-adult-10.glb")).unwrap(),
        &uniform,
        &std::fs::read(public.join("clips.bin")).unwrap(),
        &std::fs::read(public.join("actions.bin")).unwrap(),
    )
    .unwrap();
    assert_eq!(asset.source.choice.id(), "male-adult-10");
    assert_eq!(asset.appearance.outfit, -1);
    assert!(asset.appearance.look.is_none());
    let body = asset
        .source
        .materials
        .iter()
        .find(|m| m.name.ends_with("_body"))
        .unwrap();
    assert_eq!(asset.source.images[body.color_image].encoded, uniform);
    assert_eq!(asset.source.images[body.color_image].name, "police-male-adult-10", "live police renderer role contract");
    assert_eq!(
        asset
            .clips
            .standing
            .iter()
            .map(|&i| asset.clips.clips[i].key.as_str())
            .collect::<Vec<_>>(),
        ["idle_neutral_01", "idle_neutral_02"]
    );
    for action in [
        "handsup",
        "cuffed",
        "cuffedwalk",
        "escort",
        "cuff",
        "tackle",
        "pin",
        "tackled",
        "pinned",
        "cuffedup",
    ] {
        assert!(asset.clips.index(action).is_some(), "{action}");
    }
    assert_eq!(asset.source.images.len(), asset.textures.len());
    assert!(asset.retained_bytes() < MAX_FOREGROUND_AVATAR_CPU_BYTES);
    assert!(asset.clips.owns(&asset.source));
    asset.civilian_controller(2, 0).unwrap();
}
