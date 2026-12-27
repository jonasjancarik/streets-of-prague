//! Pictures of stations without the city: `shot <dir> U476:platform,hall,top …`,
//! an entrance as `street<exit>_<metres out>_<aside>_<turn>_<pitch>[_<up>]`,
//! at noon or with `SOP_DAY` = evening, rain or night.
use glam::{Mat4, Vec3, vec3};
use sop_metro::{desc, draw::*, layout::*, mesh, sky::{City, Day}, things};
use wgpu::*;
fn main() {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().expect("folder"));
    std::fs::create_dir_all(&dir).unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let adapter = rt.block_on(Instance::default().request_adapter(&RequestAdapterOptions { power_preference: PowerPreference::HighPerformance, ..Default::default() })).unwrap();
    let (d, q) = rt.block_on(adapter.request_device(&DeviceDescriptor { required_features: adapter.features() & Features::TEXTURE_COMPRESSION_BC, ..Default::default() })).unwrap();
    let format = TextureFormat::Rgba8Unorm;
    let noon = City::default();
    let day = Day::new(match std::env::var("SOP_DAY").as_deref() {
        Ok("evening") => City { zenith: vec3(0.071, 0.126, 0.282), horizon: vec3(0.406, 0.413, 0.435), sky: vec3(0.943, 0.763, 0.863), ground: vec3(0.22, 0.153, 0.113), sun: vec3(2.974, 1.264, 0.459), to_sun: vec3(-0.869, 0.421, 0.259), exposure: 1.05, shadow: vec3(0.944, 0.991, 1.065), light: vec3(1.052, 1.009, 0.939), sat: 1.056, contrast: 0.144, ..noon },
        Ok("rain") => City { zenith: vec3(0.144, 0.161, 0.182), horizon: vec3(0.245, 0.267, 0.298), sky: vec3(1.283, 1.363, 1.467), ground: vec3(0.841, 0.829, 0.802), sun: vec3(0.432, 0.376, 0.309), exposure: 1.25, haze: 0.4, sat: 0.84, contrast: 0., ..noon },
        Ok("night") => City { zenith: vec3(0.003, 0.004, 0.008), horizon: vec3(0.009, 0.012, 0.023), sky: vec3(0.028, 0.043, 0.106), ground: vec3(0.018, 0.018, 0.023), sun: vec3(0.128, 0.178, 0.321), to_sun: vec3(-0.308, -0.564, 0.766), exposure: 1.07, dark: 1., shadow: vec3(0.923, 0.981, 1.096), light: vec3(1.056, 1., 0.906), sat: 1.011, contrast: 0.133, ..noon },
        _ => noon,
    });
    let t = std::time::Instant::now();
    let mut painter = Painter::new(&d, &q);
    println!("{:?}, pipelines {:.0?}", adapter.get_info().name, t.elapsed());
    let [w, h] = [1280u32, 720];
    let size = Extent3d { width: w, height: h, depth_or_array_layers: 1 };
    let colour = d.create_texture(&TextureDescriptor { label: None, size, format, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, view_formats: &[] });
    let read = d.create_buffer(&BufferDescriptor { label: None, size: (w * h * 4) as u64, usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST, mapped_at_creation: false });
    for a in args {
        let (id, views) = a.split_once(':').unwrap_or((&a, "platform,hall,top"));
        let s = Station::new(desc::by_id(id).expect("station"));
        let b = mesh::build(&s, &painter.atlas);
        let own = painter.upload(&d, &b.mesh);
        let light = &b.light;
        let t = std::time::Instant::now();
        let mut echo = painter.echo(&d, &s);
        while let Some(c) = painter.listen(&d, &q, &mut echo, &s, &[&own], &day, 8) {
            q.submit([c]);
        }
        d.poll(PollType::wait_indefinitely()).unwrap();
        println!("{id}: {} triangles, echoes {:.0?}", b.mesh.indices.len() / 3, t.elapsed());
        let line = s.halls[0].desc.line.clone();
        let kind = things::Type::of(&line);
        let stops: Vec<String> = ["Nemocnice Motol", "Petřiny", "Nádraží Veleslavín", "Bořislavka", "Dejvická", "Hradčanská", "Malostranská", "Staroměstská", "Můstek", "Muzeum", "Náměstí Míru", "Jiřího z Poděbrad", "Flora", "Želivského", "Strašnická", "Skalka", "Depo Hostivař"].map(String::from).to_vec();
        let cars = [1i8, 0, -1].map(|c| painter.upload(&d, &things::car(kind, c, &line, &stops, "Depo Hostivař", &painter.atlas)));
        let (cab, leaves) = (painter.upload(&d, &things::cabin(false)), painter.upload(&d, &things::lift_door()));
        for view in views.split(',') {
            let (view, train) = view.strip_suffix('+').map_or((view, false), |v| (v, true));
            let h0 = &s.halls[0];
            let hall = h0.dir.y.atan2(h0.dir.x);
            let stairs = s.inclines.iter().filter(|i| i.lanes.iter().any(|l| l.kind != LaneKind::Stairs)).max_by(|a, b| (a.b.z - a.a.z).total_cmp(&(b.b.z - b.a.z)));
            let (p, yaw, pitch, top): (Vec3, f32, f32, bool) = match view {
                "platform" => (h0.point(-h0.length * 0.28, h0.lane(1), h0.floor(1)), hall + 0.22 * h0.out(1), 0.02, false),
                "door" => (h0.point(-h0.length * 0.28 + 12., h0.lane(1), h0.floor(1)), hall + 1.3 * h0.out(1), -0.02, false),
                "car" => (h0.point(-5., h0.gap * 0.5, h0.floor(1)), hall + 0.1, 0.05, false),
                "machine" => { let (p, n) = s.machines[0]; (p + (n * 1.5).extend(0.) + (n.perp() * 0.5).extend(0.), (-n).y.atan2(-n.x) + 0.25, -0.12, false) }
                "seat" => (h0.point(-5., h0.gap * 0.5, h0.floor(1)), hall + 0.9, 0.2, false),
                "front" => (h0.point(h0.length * 0.5 - 3. - 0., h0.lane(1), h0.floor(1)), hall + 2.75 * h0.out(1), -0.05, false),
                "lift" => { let l = &s.lifts[0]; ((l.at + l.face[0] * 4.).extend(l.z[0]), (-l.face[0]).y.atan2(-l.face[0].x) + 0.2, 0.1, false) }
                "wall" => (h0.point(0., h0.lane(1), h0.floor(1)), hall + 1.1 * h0.out(1), 0.05, false),
                "hall" => (h0.point(h0.reach[0] + 3., 0.3, h0.floor(1)), hall, 0.03, false),
                "end" => (h0.point(h0.reach[1] - 9., 0.2, h0.floor(1)), hall, 0.05, false),
                "tail" => (h0.point(h0.reach[0] + 9., 0.2, h0.floor(1)), hall + std::f32::consts::PI, 0.05, false),
                "up" => { let i = stairs.expect("escalator"); (i.point(1.5, i.lanes[0].v), i.dir().y.atan2(i.dir().x), 0.42, false) }
                "down" => { let i = stairs.expect("escalator"); (i.point(i.run() - 0.5, i.lanes[0].v), (-i.dir()).y.atan2(-i.dir().x), -0.42, false) }
                "foot" => { let i = stairs.expect("escalator"); (i.a - (i.dir() * 7.).extend(0.), i.dir().y.atan2(i.dir().x), 0.12, false) }
                "exit" => { let e = &s.exits[0]; (s.places[s.ways[e.node].first().map_or(e.node, |w| w.to)], e.dir.y.atan2(e.dir.x), 0.15, false) }
                "gate" => { let (g, n) = s.gates[0]; (g - (n * 4.).extend(0.), n.y.atan2(n.x), 0., false) }
                // From the street: exit, metres out and aside, turn off the way down, pitch.
                v if v.starts_with("street") => {
                    let n: Vec<f32> = v[6..].split('_').map(|x| x.parse().expect("number")).collect();
                    let e = &s.exits[n[0] as usize];
                    let back = -e.dir;
                    (e.at + (e.dir * n[1] + e.dir.perp() * n[2]).extend(n.get(5).copied().unwrap_or(0.)), back.y.atan2(back.x) + n[3].to_radians(), n[4].to_radians(), false)
                }
                v if v.starts_with("top") => (if v == "top" { h0.point(0., h0.lane(1), h0.floor(1)) } else { s.places[s.desc.nodes.iter().position(|n| n.id.ends_with(&v[3..])).expect("node")] }, hall, 0., true),
                v => { let i = s.desc.nodes.iter().position(|n| n.id == format!("{id}{v}")).expect("view or node"); (s.places[i], hall, 0., false) }
            };
            let aspect = w as f32 / h as f32;
            let eye = if top { p + vec3(0., -22., 34.) } else { p + Vec3::Z * 1.65 };
            let look = if top { (p - eye).normalize() } else { vec3(yaw.cos() * pitch.cos(), yaw.sin() * pitch.cos(), pitch.sin()) };
            let vp = Mat4::perspective_rh(if top { 0.8 } else { 1.13 }, aspect, 0.05, 500.) * Mat4::look_to_rh(eye, look, Vec3::Z);
            let view_ = View { vp, eye, player: p, yaw, top, cut: 2.3, time: 1.3, day, graded: 0.5, exposure: { let e = if view.starts_with("street") { mesh::adapt_near(&s, light, p, &day) } else { mesh::adapt(&s, light, p, &day) }; println!("{id} {view} exposure {e:.2}"); e }, fade: 0., city: None, openings: &[], sun: None, own: &[] };
            let mut list: Vec<(&Drawn, Thing)> = Vec::new();
            let probe = |p: Vec3| { let l = light.at(&s, p, Vec3::Z, 48); l.sum };
            if train {
                for i in 0..5usize {
                    let at = h0.point((2. - i as f32) * things::CAR, h0.gap * 0.5, h0.floor(1));
                    let mut t = Thing { model: Mat4::from_translation(at) * Mat4::from_rotation_z(hall), info: glam::vec4(0., 1., things::BODY, 0.), light: [glam::Vec4::ZERO; 12] };
                    for (k, l) in t.light.iter_mut().enumerate() {
                        let u = at + (h0.dir * things::CAR * (k as f32 / 11. - 0.5)).extend(1.) + (h0.dir.perp() * h0.out(1) * -2.).extend(0.);
                        *l = probe(u);
                    }
                    list.push((&cars[if i == 0 { 0 } else if i == 4 { 2 } else { 1 }], t));
                }
            }
            for l in s.lifts.iter().take(3) {
                let a = l.face[0].y.atan2(l.face[0].x);
                list.push((&cab, Thing { model: Mat4::from_translation(l.at.extend(l.z[0])) * Mat4::from_rotation_z(a), info: glam::vec4(0.7, 0., 1., 0.), light: [glam::Vec4::splat(0.3); 12] }));
                for k in 0..2 {
                    let a = l.face[k].y.atan2(l.face[k].x) - std::f32::consts::FRAC_PI_2;
                    list.push((&leaves, Thing { model: Mat4::from_translation((l.at + l.face[k] * 1.0).extend(l.z[k])) * Mat4::from_rotation_z(a), info: glam::vec4(if k == 0 { 0.7 } else { 0. }, 0., 1., 0.), light: [probe((l.at + l.face[k] * 2.).extend(l.z[k] + 1.)); 12] }));
                }
            }
            let c = painter.draw(&d, &q, (&colour.create_view(&Default::default()), format), [w, h], &view_, Some((&s, &[&own], &echo)), &list, &[]);
            let mut enc = d.create_command_encoder(&Default::default());
            enc.copy_texture_to_buffer(colour.as_image_copy(), TexelCopyBufferInfo { buffer: &read, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None } }, size);
            q.submit([c, enc.finish()]);
            read.slice(..).map_async(MapMode::Read, |r| r.unwrap());
            d.poll(PollType::wait_indefinitely()).unwrap();
            let mut png = png::Encoder::new(std::fs::File::create(dir.join(format!("{id}-{view}.png"))).unwrap(), w, h);
            png.set_color(png::ColorType::Rgba);
            png.write_header().unwrap().write_image_data(&read.slice(..).get_mapped_range().unwrap()).unwrap();
            read.unmap();
        }
    }
}
