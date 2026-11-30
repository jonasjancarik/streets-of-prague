//! CPU admission checks only; actual family pipeline/device lifecycle is native.
use sop_render::{
    Renderer,
    lighting::{GradeTune, LightTune, LightingWeather, SourceLightingInput, source_lighting},
    source_scene::{
        self, ReadySourceScene, ReadySourceTarget, SourceExtent, SourceFramePacket, SourceProfile,
    },
};
fn packet() -> SourceFramePacket {
    let s = source_lighting(
        SourceLightingInput {
            sec_of_day: 43200.,
            day_of_year: 172.,
            weather: LightingWeather {
                cloud: 0.,
                mist: 0.,
                cover: 0.,
                flash: 0.,
            },
            street: true,
            real_seconds: 12.,
            curve: true,
        },
        LightTune::SOURCE,
        GradeTune::SOURCE,
    )
    .unwrap();
    SourceFramePacket::from_snapshot(&s, true, [0.38, 0.55, 0.72]).unwrap()
}
#[test]
fn targets_have_checked_bounds_and_explicit_native_portable_requirements() {
    assert!(SourceExtent::new(0, 720).is_err());
    for l in [
        wgpu::Limits::default(),
        wgpu::Limits::downlevel_webgl2_defaults(),
    ] {
        let e = SourceExtent::new(1280, 720).unwrap();
        assert_eq!(
            source_scene::validate_target(e, &l).unwrap(),
            1280 * 720 * 12
        );
        assert!(
            source_scene::validate_target(SourceExtent::new(u32::MAX, u32::MAX).unwrap(), &l)
                .is_err()
        );
    }
    let l = wgpu::Limits {
        max_texture_dimension_2d: u32::MAX,
        ..Default::default()
    };
    assert!(source_scene::validate_target(SourceExtent::new(8192, 8192).unwrap(), &l).is_err());
    assert_eq!(packet().upload_bytes(), 176);
}
#[test]
fn half_float_blending_and_both_unorm_outputs_must_be_available() {
    let render = wgpu::TextureFormatFeatures {
        allowed_usages: wgpu::TextureUsages::RENDER_ATTACHMENT,
        flags: wgpu::TextureFormatFeatureFlags::empty(),
    };
    let hdr = wgpu::TextureFormatFeatures {
        allowed_usages: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING,
        flags: wgpu::TextureFormatFeatureFlags::BLENDABLE,
    };
    assert!(source_scene::validate_target_formats(hdr, render, [render; 2]).is_ok());
    let mut bad = hdr;
    bad.flags = wgpu::TextureFormatFeatureFlags::empty();
    assert!(source_scene::validate_target_formats(bad, render, [render; 2]).is_err());
    bad = render;
    bad.allowed_usages = wgpu::TextureUsages::empty();
    assert!(source_scene::validate_target_formats(hdr, render, [render, bad]).is_err());
}
#[test]
fn both_preparation_futures_are_send_without_running_a_device() {
    fn send<T>(_: impl std::future::Future<Output = anyhow::Result<T>> + Send) {}
    fn scene(r: &Renderer, p: &SourceFramePacket) {
        send::<ReadySourceScene>(r.prepare_source_scene(SourceProfile::BaseLightingNoPost, p));
    }
    fn target(r: &Renderer, s: &ReadySourceScene) {
        send::<ReadySourceTarget>(r.prepare_source_target(s, SourceExtent::new(32, 32).unwrap()));
    }
    let _: fn(&Renderer, &SourceFramePacket) = scene;
    let _: fn(&Renderer, &ReadySourceScene) = target;
}
