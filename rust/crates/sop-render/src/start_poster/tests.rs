use super::*;

#[test]
#[ignore = "requires Windows DX12 and the authored launch pictures"]
fn dx12_start_poster_upload_display_and_release() {
    use crate::test_device::{dx12, ready};
    use sop_world::streaming::{Budget, Cache};
    use std::time::Duration;
    let mut r = dx12();
    let cache = Cache::<()>::new(Budget {
        tiles: 1,
        jobs: 1,
        cpu_bytes: 96 << 20,
        gpu_bytes: 64 << 20,
    })
    .unwrap();
    let worker = cache.reserve_temporary_cpu(WORKER_BYTES).unwrap();
    let pick = Pick {
        sky: 0,
        faces: [0, 6, 9],
    };
    let root = std::path::PathBuf::from(std::env::var_os("SOP_NATIVE_PUBLIC").unwrap());
    let files = pick
        .files()
        .map(|(p, _)| std::fs::read(root.join(p)).unwrap());
    let sheet = pick.decode(&files).unwrap();
    drop(files);
    let errors = r.device.push_error_scope(wgpu::ErrorFilter::Validation);
    r.install_start_poster(
        sheet,
        worker,
        cache.reserve_temporary_cpu(CPU_BYTES).unwrap(),
        cache.reserve_temporary_gpu(GPU_BYTES).unwrap(),
    )
    .unwrap();
    let wait = |r: &crate::Renderer| {
        r.device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(30)),
            })
            .unwrap();
    };
    let start = std::time::Instant::now();
    ready(r.upload_loading_poster()).unwrap();
    eprintln!("cold acknowledged poster {:?}", start.elapsed());
    assert!(r.start_poster_funded(&cache));
    let other = Cache::<()>::new(Budget::default()).unwrap();
    assert!(!r.start_poster_funded(&other));
    assert_eq!(cache.counts().cpu_bytes, CPU_BYTES);
    assert_eq!(
        r.start_poster_status().unwrap().upload_bytes,
        4 * (2560 * 1440 + 520 * 904 + 559 * 972 + 567 * 986 + 3 * 600 * 1000)
    );
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    r.hud = Some(crate::Hud {
        pipeline: r.create_hud_pipeline(format),
        fonts: crate::hud::typeface::upload(&r.device, &r.queue),
        vertices: r.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: crate::hud::GPU_BYTES,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }),
        count: 0,
        state: crate::hud::State::new(),
    });
    let page = r.take_loading_hud().unwrap();
    assert!(r.start_poster_status().is_none());
    assert!(r.hud.is_none());
    assert!(r.has_scene_hud());
    assert!(r.take_loading_hud().is_none());
    r.return_loading_hud(page);
    assert!(r.has_scene_hud());
    assert!(r.loading_hud_owner.upgrade().is_none());
    assert!(r.start_poster_funded(&cache));
    assert!(r.hud.is_some());
    let mut previous = None;
    for (name, width, height, light, weather, season, seconds) in [
        (
            "rise",
            1280,
            720,
            Light::Midday,
            Kind::Clear,
            Name::Summer,
            0.52,
        ),
        (
            "day",
            1280,
            720,
            Light::Midday,
            Kind::Clear,
            Name::Summer,
            4.,
        ),
        (
            "transition",
            960,
            640,
            Light::Night,
            Kind::Rain,
            Name::Autumn,
            5.2,
        ),
        ("rain", 960, 640, Light::Night, Kind::Rain, Name::Autumn, 7.),
        (
            "snow",
            512,
            896,
            Light::Morning,
            Kind::Snow,
            Name::Winter,
            9.,
        ),
    ] {
        let extent = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let frame = Picture {
            extent: [width, height],
            light,
            weather,
            season,
            seconds,
            reduced_motion: name == "snow",
        };
        if matches!(name, "rise" | "transition") {
            r.update_start_poster(Some(Picture {
                seconds: seconds.floor(),
                ..frame
            }), Side::People);
            wait(&r);
        }
        r.update_start_poster(Some(frame), Side::People);
        let menu = matches!(name, "day" | "rain");
        if menu {
            let cs = name == "rain";
            let mut rows = vec![String::new(); 22];
            rows[0] = if cs {
                "Ulice Prahy"
            } else {
                "Streets of Prague"
            }
            .into();
            rows[2] = "LIDICKÁ     10 428 Kč".into();
            rows[6] = if cs { " - POKRAČOVAT" } else { " - CONTINUE" }.into();
            rows[7] = if cs { "   NOVÁ HRA" } else { "   NEW GAME" }.into();
            rows[8] = if cs {
                "   GRAFIKA         AUTO"
            } else {
                "   GRAPHICS        AUTO"
            }
            .into();
            rows[20] = "   ESC".into();
            assert!(r.start_hud(&rows, width, height, cs).unwrap().start_card);
        }
        let texture = r.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let buffer = r.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(width * height * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut cmd = r.device.create_command_encoder(&Default::default());
        let bank = r.start_poster.as_ref().unwrap();
        let drawn = {
            let mut pass = cmd.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            let drawn = bank.draw(&mut pass, format, Output::Source).unwrap();
            if menu {
                let hud = r.hud.as_ref().unwrap();
                pass.set_pipeline(&hud.pipeline);
                pass.set_bind_group(0,&hud.fonts,&[]);
                pass.set_vertex_buffer(0, hud.vertices.slice(..));
                pass.draw(0..hud.count, 0..1);
            }
            drawn
        };
        cmd.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * width),
                    rows_per_image: None,
                },
            },
            extent,
        );
        r.queue.submit([cmd.finish()]);
        bank.submitted(drawn);
        buffer.map_async(wgpu::MapMode::Read, .., |v| v.unwrap());
        wait(&r);
        let pixels = buffer.slice(..).get_mapped_range().unwrap();
        assert!(pixels.chunks_exact(4).all(|p| p[3] == 255));
        assert!(pixels.chunks_exact(4).any(|p| p[0] > 165 && p[1] < 50));
        assert_ne!(previous, Some(sha256(&pixels)));
        previous = Some(sha256(&pixels));
        if let Some(dir) = std::env::var_os("SOP_POSTER_OUTPUT") {
            let path = std::path::PathBuf::from(dir).join(format!("{name}.webp"));
            let file = std::fs::File::create_new(path).unwrap();
            image::codecs::webp::WebPEncoder::new_lossless(file)
                .encode(&pixels, width, height, image::ExtendedColorType::Rgba8)
                .unwrap();
        }
    }
    assert_eq!(r.start_poster_status().unwrap().drawn_source, 5);
    r.update_start_poster(None, Side::People);
    assert_eq!(r.start_poster_status().unwrap().quads, 0);
    r.release_start_poster();
    wait(&r);
    if let Some(e) = ready(errors.pop()) {
        panic!("{e}");
    }
    assert_eq!((cache.counts().cpu_bytes, cache.counts().gpu_bytes), (0, 0));
}

#[test]
fn cast_with_source_exclusion_and_responsive_poster() {
    // Remove hacker first, then reject journalist after splice.
    let mut draws = [3, 14, 16, 0, 0].into_iter();
    let pick = Pick::draw(|_| draws.next().unwrap());
    assert_eq!(pick.faces, [14, 0, 1]);
    assert!(draws.next().is_none());
    for sky in 0..4 {
        for (extent, n) in [
            ([1920, 1080], 3),
            ([960, 640], 2),
            ([960, 480], 2),
            ([400, 900], 1),
        ] {
            let p = Pick { sky, ..pick };
            let rows = p.rows(Picture {
                extent,
                light: Light::Evening,
                weather: Kind::Storm,
                season: Name::Winter,
                seconds: 0.,
                reduced_motion: false,
            });
            assert_eq!(rows.iter().filter(|r| r.mode == 1).count(), n);
            assert!(rows[0].uv.iter().all(|v| v.is_finite()));
            assert!(rows[0].uv[1] >= -1e-6);
            if let Some((top, left)) = SKIES[sky].mark {
                let [u, v, s, t] = rows[0].uv;
                assert!(((left - u) / (s - u) - 0.4916).abs() < 1e-5);
                assert!(((top - v) / (t - v) - 0.07).abs() < 1e-5);
            }
        }
    }
}

#[test]
fn camera_pictures_fill_their_cards_and_come_in_one_after_another() {
    for extent in [[1920, 1080], [2560, 1080], [960, 640], [800, 450]] {
        for chosen in 0..3 {
            let rows = camera_rows(extent, chosen, 1.).unwrap();
            for (i, row) in rows.iter().enumerate() {
                assert_eq!((row.mode, row.color[3]), (3, if i == chosen { 1. } else { 0. }));
                let [u, v, s, t] = row.uv;
                let (wide, high) = ((s - u) * ATLAS.0 as f32, (t - v) * ATLAS.1 as f32);
                // The picture keeps its proportions and stays in its slot.
                assert!((wide / high - row.color[0] / row.color[1]).abs() < 0.01);
                assert!(u * 1800. >= i as f32 * 600. && s * 1800. <= (i + 1) as f32 * 600.);
                assert!(v * 2000. >= 1000. && t <= 1.);
                assert!(row.rect[2] <= 1. && row.rect[1] < 1. && row.rect[3] > -1.);
            }
        }
        let early = camera_rows(extent, 1, 0.3).unwrap();
        assert!(early[0].rect[0] > camera_rows(extent, 1, 1.).unwrap()[0].rect[0]);
        assert_eq!(camera_rows(extent, 1, 0.).unwrap()[2].rect, [0.; 4]);
    }
    assert!(camera_rows([400, 900], 1, 1.).is_none(), "an upright window lists the cameras");
}

#[test]
fn cold_entrance_starts_at_first_display_and_motion_preference_freezes_all_rows() {
    let pick = Pick {
        sky: 0,
        faces: [0, 6, 9],
    };
    let mut m = Motion::default();
    let mut p = Picture {
        extent: [1280, 720],
        light: Light::Midday,
        season: Name::Summer,
        weather: Kind::Clear,
        seconds: 26.,
        reduced_motion: false,
    };
    let first = m.frame(pick, p);
    assert_eq!(first[0].color[3], 0.4);
    assert_eq!(first[4].color[3], 0.);
    p.seconds += 2.;
    let up = m.frame(pick, p);
    assert_eq!(up[0].color[3], 0.);
    assert_eq!(up[4].color[3], 1.2);
    for i in 1..4 {
        assert!(up[i].rect[1] > first[i].rect[1] + 0.4);
    }
    p.weather = Kind::Snow;
    let change = m.frame(pick, p);
    assert_eq!(m.shown,Look::new(up[0].mode));
    assert_eq!(change[0].shear, 0.);
    p.seconds += 0.4;
    assert!((m.frame(pick, p)[0].shear - 0.8024).abs() < 0.001);
    p.seconds += 0.41;
    assert_eq!(m.frame(pick, p)[0].shear, 1.);
    p.reduced_motion = true;
    let still = m.frame(pick, p);
    p.seconds += 36.;
    assert_eq!(still, m.frame(pick, p));
    assert_eq!(still[4].color[2], 0.);
    assert_eq!(still[0].color[3], 0.);
}

#[test]
fn interrupted_sky_and_weather_keep_the_displayed_frame(){
    let pick=Pick{sky:0,faces:[0,6,9]};
    let mut m=Motion::default();
    let mut p=Picture{extent:[1280,720],light:Light::Midday,season:Name::Summer,weather:Kind::Clear,seconds:0.,reduced_motion:false};
    m.frame(pick,p);
    assert_eq!(m.title,[0.;2]);
    assert_eq!(m.controls,0.);
    p.seconds=0.25;
    p.weather=Kind::Rain;
    m.frame(pick,p);
    assert!(m.title[0]>0. && m.title[1]==0.);
    for kind in [Kind::Snow,Kind::Mist,Kind::Cloudy,Kind::Storm] {
        p.seconds+=0.18;
        m.frame(pick,p);
        let before=m.shown;
        p.weather=kind;
        p.light=Light::Night;
        m.frame(pick,p);
        assert_eq!(m.shown,before);
    }
    assert_eq!(m.title,[1.;2]);
    assert!(m.controls>0. && m.controls<1.);
    p.seconds+=5.55;
    m.frame(pick,p);
    assert_eq!(m.controls,1.);
    assert!((m.shown.effects[6]-0.5).abs()<0.001);
    p.reduced_motion=true;
    m.frame(pick,p);
    assert_eq!(m.shown.effects[6],0.);
    assert_eq!(m.shown.effects[2],1.);
}

#[test]
fn launch_shader_is_valid() {
    use wgpu::naga::{
        front::wgsl,
        valid::{Capabilities, ValidationFlags, Validator},
    };
    let module = wgsl::parse_str(SHADER).unwrap_or_else(|e| panic!("{}", e.emit_to_string(SHADER)));
    Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .unwrap();
}

#[test]
#[ignore = "requires authored public skylines and portraits"]
fn actual_source_poster_assets() {
    let root = std::path::PathBuf::from(std::env::var_os("SOP_NATIVE_PUBLIC").unwrap());
    for a in SKIES.into_iter().chain(CAST).chain(CAMERAS) {
        let bytes = std::fs::read(root.join(a.path)).unwrap();
        assert_eq!(bytes.len(), a.length);
        assert_eq!(sha256(&bytes), a.sha);
        let level =
            crate::portraits::decode_picture(&bytes, a.size, a.length, a.path.starts_with("portraits/")).unwrap();
        assert_eq!(
            level.pixels.len(),
            a.size.0 as usize * a.size.1 as usize * 4
        );
    }
}
