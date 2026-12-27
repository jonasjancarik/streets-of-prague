//! Pictures of a station at work: `life <dir> <public/rocketbox> U476:platform,car,ride …`.
use glam::{Mat4, Vec2, Vec3, vec3};
use sop_metro::{desc, draw::*, mesh, text::Atlas, things, world::*};
use std::{collections::HashMap, sync::Arc};
use wgpu::*;
fn main() {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().expect("folder"));
    let box_ = std::path::PathBuf::from(args.next().expect("figures"));
    std::fs::create_dir_all(&dir).unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let adapter = rt.block_on(Instance::default().request_adapter(&RequestAdapterOptions { power_preference: PowerPreference::HighPerformance, ..Default::default() })).unwrap();
    let (d, q) = rt.block_on(adapter.request_device(&Default::default())).unwrap();
    let format = TextureFormat::Rgba8Unorm;
    let day = sop_metro::sky::Day::default();
    let mut painter = Painter::new(&d, &q);
    let crowd = sop_world::models::avatar::middle::Atlas::decode(&std::fs::read(box_.join("crowd.bin.gz")).unwrap()).unwrap();
    let cloth = sop_render::simple_people::middle::atlas_pixels(&std::fs::read(box_.join("crowd.webp")).unwrap()).unwrap();
    painter.set_cast(&d, &q, &Cast::street(crowd, cloth));
    let [w, h] = [1280u32, 720];
    let size = Extent3d { width: w, height: h, depth_or_array_layers: 1 };
    let colour = d.create_texture(&TextureDescriptor { label: None, size, format, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, view_formats: &[] });
    let read = d.create_buffer(&BufferDescriptor { label: None, size: (w * h * 4) as u64, usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST, mapped_at_creation: false });
    let atlas = Arc::new(Atlas::new());
    let net = desc::network();
    for a in args {
        let (id, views) = a.split_once(':').unwrap_or((&a, "platform,car,ride"));
        let place = Arc::new(Place::load(desc::by_id(id).expect("station"), &atlas, &|_, _| None));
        // Every line through here, with this station in the middle of three stops.
        let lines: Vec<Line> = place.s.halls.iter().map(|x| {
            let other: Vec<&str> = net.stations.iter().filter(|s| s.name != place.s.desc.name && s.halls.iter().any(|y| y.line == x.desc.line)).map(|s| s.name.as_str()).collect();
            Line { letter: x.desc.line.clone(), stops: [other[0], &place.s.desc.name, other[1]].iter().enumerate().map(|(i, n)| (n.to_string(), i as f64 * 100.)).collect(), per_hour: 26. }
        }).collect();
        let station = painter.upload(&d, &place.mesh);
        let mut echo = painter.echo(&d, &place.s);
        while let Some(c) = painter.listen(&d, &q, &mut echo, &place.s, &[&station], &day, 8) { q.submit([c]); }
        for view in views.split(',') {
            let mut world = World::new(place.clone(), lines.clone(), atlas.clone(), 30_000.);
            let i = 0;
            let (hall, side) = (place.s.halls[world.trains[i].hall].clone(), world.trains[i].side);
            world.p = hall.point(-hall.length * 0.2, hall.lane(side), hall.floor(side));
            let until = |w: &mut World, f: &dyn Fn(&World) -> bool| for _ in 0..60 * 400 { if f(w) { break } w.tick(1. / 60., Vec2::ZERO); };
            let at = hall.dir.y.atan2(hall.dir.x);
            let mut top = false;
            let mut figure = false;
            until(&mut world, &|w| w.time > 30_090.);
            match view {
                "coming" => until(&mut world, &|w| matches!(w.trains[i].phase, Phase::Coming(d) if d < 55.)),
                "platform" | "top" | "back" => until(&mut world, &|w| matches!(w.trains[i].phase, Phase::Standing(l) if l < 19.)),
                "board" => until(&mut world, &|w| matches!(w.trains[i].phase, Phase::Standing(l) if l < 14.)),
                "stairs" => {}
                "nose" => {
                    until(&mut world, &|w| matches!(w.trains[i].phase, Phase::Coming(d) if d < 0.4));
                    let f = world.frame(i).unwrap();
                    let u = hall.local(f.out(vec3(things::TRAIN * 0.5 + 5., 0., 0.)).truncate()).x;
                    world.p = hall.point(u, hall.lane(side) - hall.out(side) * -0.6, hall.floor(side));
                    world.yaw = (-f.dir).y.atan2(-f.dir.x);
                }
                _ => {
                    until(&mut world, &|w| w.trains[i].doors > 0.9);
                    let f = world.frame(i).unwrap();
                    world.p = f.out(vec3(-3.4, 0., 0.));
                    world.yaw = f.dir.y.atan2(f.dir.x);
                    if view == "ride" || view == "window" { until(&mut world, &|w| w.ride.as_ref().is_some_and(|r| r.t > 4.)); }
                }
            }
            let (yaw, pitch): (f32, f32) = match view {
                "platform" | "coming" => (at + 0.12 * hall.out(side), 0.),
                "board" => (at + 0.75 * hall.out(side), -0.03),
                "car" => (world.yaw + 0.12, 0.),
                "ride" => (world.yaw + 0.5, 0.),
                "window" => (world.yaw + 1.35, 0.02),
                "nose" => { let q = world.frame(i).unwrap().out(vec3(things::TRAIN * 0.5, 0., 1.4)) - world.p; (q.y.atan2(q.x), -0.02) }
                "back" => { figure = true; (at + 0.35 * hall.out(side), -0.12) }
                "stairs" => {
                    let i = place.s.inclines.iter().filter(|i| i.exit.is_none()).max_by(|a, b| (a.b.z - a.a.z).total_cmp(&(b.b.z - b.a.z))).unwrap();
                    world.p = i.a - (i.dir() * 4.).extend(0.);
                    (i.dir().y.atan2(i.dir().x), 0.25)
                }
                _ => { top = true; figure = true; (at, 0.) }
            };
            world.yaw = yaw;
            let look = if top { vec3(0., 0.54, -0.84).normalize() } else { vec3(yaw.cos() * pitch.cos(), yaw.sin() * pitch.cos(), pitch.sin()) };
            let mut eye = world.p + Vec3::Z * 1.65;
            if view == "back" { eye += vec3(-yaw.cos(), -yaw.sin(), 0.) * 2.4 + Vec3::Z * 0.35 }
            if top { eye = world.p - look * 38. }
            let vp = Mat4::perspective_rh(if top { 0.8 } else { 1.13 }, w as f32 / h as f32, 0.05, 500.) * Mat4::look_to_rh(eye, look, Vec3::Z);
            let riding = world.ride.is_some();
            let exposure = if riding { 0.9 } else { mesh::adapt(&place.s, &place.light, world.p, &day) };
            let v = View { vp, eye, player: world.p, yaw, top, cut: 2.3, time: world.time as f32 % 1000., day, graded: 0.5, exposure, fade: 0., city: None, openings: &[], sun: None, own: &[] };
            let list = world.things();
            let mut models: HashMap<Model, Drawn> = HashMap::new();
            for (m, _) in &list {
                models.entry(*m).or_insert_with(|| painter.upload(&d, &match m {
                    Model::Car { kind, cab, way } => { let l = &lines[way.line]; things::car(*kind, *cab, &l.letter, &l.stops.iter().map(|s| s.0.clone()).collect::<Vec<_>>(), world.towards(*way), &atlas) }
                    Model::Cabin(t) => things::cabin(*t),
                    Model::LiftDoor => things::lift_door(),
                    Model::Tube => things::tube(),
                }));
            }
            let things: Vec<_> = list.iter().map(|(m, t)| (&models[m], *t)).collect();
            let mut people = world.people(painter.members(), &[]);
            if figure { people.extend(world.figure(painter.members(), 1, 0.)); }
            println!("{id} {view}: {} things, {} people, exposure {exposure:.2}", things.len(), people.len());
            let c = painter.draw(&d, &q, (&colour.create_view(&Default::default()), format), [w, h], &v, (!riding).then_some((&place.s, &[&station][..], &echo)), &things, &people);
            let mut enc = d.create_command_encoder(&Default::default());
            enc.copy_texture_to_buffer(colour.as_image_copy(), TexelCopyBufferInfo { buffer: &read, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None } }, size);
            q.submit([c, enc.finish()]);
            read.slice(..).map_async(MapMode::Read, |r| r.unwrap());
            d.poll(PollType::wait_indefinitely()).unwrap();
            let mut png = png::Encoder::new(std::fs::File::create(dir.join(format!("{id}-life-{view}.png"))).unwrap(), w, h);
            png.set_color(png::ColorType::Rgba);
            png.write_header().unwrap().write_image_data(&read.slice(..).get_mapped_range().unwrap()).unwrap();
            read.unmap();
        }
    }
}
