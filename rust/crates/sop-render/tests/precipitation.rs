use anyhow::Result;
#[test]
fn source_particle_shader_and_complete_street_admission() -> Result<()> {
    for code in [
        sop_render::precipitation::shader()?,
        sop_render::precipitation::MIST_WGSL.to_owned(),
        sop_render::local_mist::shader(1)?,
        sop_render::local_mist::shader(4)?,
    ] {
        let module = wgpu::naga::front::wgsl::parse_str(&code)
            .map_err(|e| anyhow::anyhow!(e.emit_to_string(&code)))?;
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    }
    let entries=sop_render::shared_atmosphere::layout_entries();
    for i in [8,9,10,11,15,16,17]{assert!(entries[i].visibility.contains(wgpu::ShaderStages::VERTEX_FRAGMENT));}
    for i in [12,13,14]{assert!(!entries[i].visibility.contains(wgpu::ShaderStages::VERTEX));}
    assert_eq!(sop_render::precipitation::GPU_BUFFER_BYTES, 368272);
    assert_eq!(sop_render::precipitation::GPU_TEXTURE_BYTES, 5184);
    Ok(())
}
#[test]
fn actual_source_weather_and_shelter_control_particle_counts() -> Result<()> {
    use sop_core::{
        Camera,
        season::Season,
        weather::{Kind, Weather},
    };
    use sop_render::{
        atmosphere::{SourceAtmosphereInput, source_sky},
        lighting::{GradeTune, LightTune, LightingWeather, SourceLightingInput},
        precipitation::{Input, View},
    };
    let camera = Camera {
        eye: [0., 2., 0.],
        target: [0., 2., -1.],
        up: [0., 1., 0.],
        fov: 55.,
        near: 0.1,
    };
    for kind in [Kind::Rain, Kind::Snow, Kind::Storm, Kind::Mist, Kind::Clear] {
        let w = Weather::new(Some(kind), 43200., Season::at(110.).unwrap(), 11)?.conditions();
        let sky = source_sky(
            SourceAtmosphereInput {
                lighting: SourceLightingInput {
                    sec_of_day: 43200.,
                    day_of_year: 110.,
                    weather: LightingWeather {
                        cloud: w.cloud,
                        mist: w.mist,
                        cover: w.cover,
                        flash: w.flash,
                    },
                    street: true,
                    real_seconds: 0.,
                    curve: true,
                },
                rain: w.rain,
                storm: w.storm,
                snow: w.snow,
                sky_height: 300.,
                eye_reach: 400.,
                mist_haze: 0.06,
                show_dome: true,
            },
            LightTune::SOURCE,
            GradeTune::SOURCE,
        )?;
        let view = |street, ready| View {
            camera,
            extent: [960, 640],
            aspect: 960. / 640.,
            street,
            ground: 0.,
            radius: 100.,
            time: 30.,
            cover: [-36., -36., 72., ready],
        };
        let actual=view(true,1.);let base=Input::from_source(actual,w,&sky)?;
        let mut thick=w;
        thick.mist=1.;
        for full in [2.,14.] {
            let layers=sop_render::local_mist::Sheets{sheets:full,..sop_render::local_mist::Sheets::SOURCE};
            assert_eq!(Input::at_centre_with_sheets(actual,thick,&sky,0.,[0.;2],layers)?.mist_sheets(),full as u32);
        }
        let source_origin=([37.,4.25,-91.],123.);
        assert_eq!(base.with_mist_origin(Some(source_origin))?.mist_sheets(),base.mist_sheets());
        assert!(base.with_mist_origin(Some(([f64::NAN,0.,0.],123.))).is_err());
        assert!(base.with_mist_origin(Some((source_origin.0,0.))).is_err());
        let volume=base.with_local_mist(&actual,w.mist,&sky,7,Some((1,49)))?;
        assert_eq!(volume.mist_sheets(),0);assert_eq!(volume.local_mist_banks(),Some(49));
        let mut stale=actual;stale.camera.eye[0]+=1.;assert!(base.with_local_mist(&stale,w.mist,&sky,7,Some((1,49))).is_err());
        assert!(base.with_local_mist(&actual,w.mist,&sky,7,Some((1,170))).is_err());
        assert_eq!(
            Input::from_source(view(true, 0.), w, &sky)?.mist_sheets(),
            match kind {
                Kind::Clear => 0,
                Kind::Storm => 4,
                Kind::Mist => 7,
                _ => 3,
            }
        );
        assert_eq!(
            Input::from_source(view(true, 1.), w, &sky)?
                .with_mist_origin(None)?
                .mist_sheets(),
            0
        );
        assert_eq!(
            Input::from_source(view(true, 0.), w, &sky)?.counts(),
            [0, 0]
        );
        assert_eq!(
            Input::from_source(view(true, 1.), w, &sky)?.counts(),
            match kind {
                Kind::Rain | Kind::Storm => [3500, 0],
                Kind::Snow => [0, 2500],
                _ => [0, 0],
            }
        );
        assert_eq!(
            Input::from_source(view(false, 0.), w, &sky)?.counts(),
            match kind {
                Kind::Rain | Kind::Storm => [13000, 0],
                Kind::Snow => [0, 10000],
                _ => [0, 0],
            }
        );
    }
    Ok(())
}
