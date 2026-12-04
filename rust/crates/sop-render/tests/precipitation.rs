use anyhow::Result;
#[test]
fn source_particle_shader_and_complete_street_admission() -> Result<()> {
    for code in [
        sop_render::precipitation::shader()?,
        sop_render::precipitation::MIST_WGSL.to_owned(),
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
    assert_eq!(sop_render::precipitation::GPU_BUFFER_BYTES, 368240);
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
            street,
            ground: 0.,
            radius: 100.,
            time: 30.,
            cover: [-36., -36., 72., ready],
        };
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
