//! Placing vertices from the eye, for families drawn far from the city's origin.
//! Surfaces that lie on one another must both be placed this way, or neither.

/// `eye_offset` and `eye_clip`; put it in front of the shader that calls them.
pub const WGSL: &str = include_str!("../../../shaders/eye_relative.wgsl");

const CITY: &str = "return camera.view_projection*vec4(p.xyz-camera.eye.xyz*p.w,0.)+camera.view_projection*vec4(camera.eye.xyz,1.)*p.w;";

/// Every `camera.view_projection*point` of a shader, taken by way of the eye. The two are the
/// same sum, but the plain one adds up numbers as large as the way to the map's middle: a
/// street clock four kilometres out had its hands and dial change places by centimetres.
/// All shaders pass here together, because surfaces lying on one another must agree.
fn by_the_eye(source: std::borrow::Cow<'_, str>) -> std::borrow::Cow<'_, str> {
    const PRODUCT: &str = "camera.view_projection";
    let eye = ["eye:vec4<f32>", "eye: vec4<f32>", "eye : vec4<f32>"];
    let Some(at) = source.find("struct Camera") else { return source };
    let body = &source[at..];
    let body = &body[..body.find('}').unwrap_or(body.len())];
    if !eye.iter().any(|e| body.contains(e)) || source.contains("fn city_clip(") { return source; }
    // The hatch multiplies its matrices first.
    let written = source.replace("(camera.view_projection*car.model)*vec4(p,1.)", "camera.view_projection*(car.model*vec4(p,1.))");
    let (mut out, mut rest, mut found) = (String::with_capacity(source.len() + 512), &*written, false);
    while let Some(i) = rest.find(PRODUCT) {
        let (before, after) = rest.split_at(i);
        out.push_str(before);
        let tail = &after[PRODUCT.len()..];
        let operand = tail.trim_start().strip_prefix('*').map(str::trim_start).and_then(|t| Some((t, factor(t)?)));
        match operand {
            Some((t, n)) => {
                out.push_str("city_clip(");
                out.push_str(&t[..n]);
                out.push(')');
                rest = &t[n..];
                found = true;
            }
            None => {
                out.push_str(PRODUCT);
                rest = tail;
            }
        }
    }
    if !found { return source; }
    out.push_str(rest);
    out.push_str(&format!("\nfn city_clip(p:vec4<f32>)->vec4<f32>{{{CITY}}}\n"));
    out.into()
}

/// Places by way of the eye, kept that way. Graphics compilers may reorder sums, and where a
/// shader also works out the place in the city they went back to it: a third of a clock's hour
/// hand sank into the dial. `@invariant` forbids that for the position.
pub(crate) fn place(source: std::borrow::Cow<'_, str>) -> std::borrow::Cow<'_, str> {
    const POSITION: &str = "@builtin(position)";
    let source = by_the_eye(source);
    if !source.contains(POSITION) || source.contains("@invariant") { return source; }
    source.replace(POSITION, "@invariant @builtin(position)").into()
}

/// Length of what the matrix is multiplied with: names, members, calls and indices, and any
/// further products (`pose.model*vec4(p,1.)`).
fn factor(text: &str) -> Option<usize> {
    let (mut depth, mut end) = (0usize, None);
    for (i, c) in text.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' if depth > 0 => depth -= 1,
            _ if depth > 0 => {}
            'a'..='z' | 'A'..='Z' | '0'..='9' | '_' | '.' | '*' | ' ' | '\n' => {}
            _ => { end = Some(i); break; }
        }
    }
    let n = text[..end?].trim_end().len();
    // A bare member is a matrix, whose product is not a place.
    (n > 0 && (text[..n].contains('(') || !text[..n].contains('.'))).then_some(n)
}

#[cfg(test)]
mod tests {
    use glam::{DMat4, DVec3, DVec4, Mat4, Vec3, Vec4};

    /// Spread of the depth error over a poster column, in metres at its distance.
    fn spread(model: Mat4, eye: DVec3, clip: impl Fn(Mat4, Vec3) -> Vec4) -> f64 {
        let target = model.w_axis.truncate().as_dvec3() + DVec3::Y * 1.7;
        let view = (DMat4::perspective_rh(0.96, 1.6, 0.2, 6000.) * DMat4::look_at_rh(eye, target, DVec3::Y)).as_mat4();
        let distance = eye.distance(target);
        let errors = (0..240).map(|i| {
            let a = f64::from(i) * 0.7;
            let p = DVec3::new(0.6 * a.cos(), 0.3 + f64::from(i % 27) * 0.1, 0.6 * a.sin()).as_vec3();
            let exact: DVec4 = view.as_dmat4() * (model.as_dmat4() * p.as_dvec3().extend(1.));
            let got = clip(view, p);
            (f64::from(got.z / got.w) - exact.z / exact.w) * distance * distance / 0.2
        });
        let (low, high) = errors.fold((f64::MAX, f64::MIN), |(l, h), e| (l.min(e), h.max(e)));
        high - low
    }

    #[test]
    fn products_go_by_way_of_the_eye() {
        let camera = "struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};";
        let place = |body: &str| super::place(format!("{camera}{body}").into()).into_owned();
        for (from, to) in [
            ("o.clip=camera.view_projection*vec4(p,1.);", "o.clip=city_clip(vec4(p,1.));"),
            ("out.clip = camera.view_projection * vec4(position, 1.0);", "out.clip = city_clip(vec4(position, 1.0));"),
            ("return camera.view_projection*p.model*vec4(local,1.);", "return city_clip(p.model*vec4(local,1.));"),
            ("return Out(camera.view_projection*world,world.xyz);", "return Out(city_clip(world),world.xyz);"),
            ("out.clip=(camera.view_projection*car.model)*vec4(p,1.);", "out.clip=city_clip((car.model*vec4(p,1.)));"),
            ("let m=camera.view_projection*car.model;", "let m=camera.view_projection*car.model;"),
            ("return camera.view_projection*vec4(a,1.)+camera.view_projection*vec4(b,0.);", "return city_clip(vec4(a,1.))+city_clip(vec4(b,0.));"),
        ] {
            assert!(place(from).contains(to), "{from}: {}", place(from));
        }
        let plain = "let x=camera.view_projection[0][0];o.clip=eye_clip(camera.view_projection,near,camera.eye.xyz);";
        assert_eq!(place(plain), format!("{camera}{plain}"));
        assert_eq!(super::place("struct Camera{view_projection:mat4x4<f32>};camera.view_projection*w;".into()), "struct Camera{view_projection:mat4x4<f32>};camera.view_projection*w;");
    }

    #[test]
    fn depth_holds_across_the_city() {
        let (mut plain, mut relative, mut placed) = (0f64, 0f64, 0f64);
        for turn in 0..12 {
            let a = f64::from(turn) * 0.53;
            let model = Mat4::from_rotation_translation(glam::Quat::from_rotation_y(a as f32), Vec3::new(-4154.6, 9.09, -2505.7));
            let eye = model.w_axis.truncate().as_dvec3() + DVec3::new(8. * a.cos(), 1.65, 8. * a.sin());
            let e = eye.as_vec3();
            plain = plain.max(spread(model, eye, |view, p| view * (model * p.extend(1.))));
            // `city_clip`, for shaders that only know the finished place.
            placed = placed.max(spread(model, eye, |view, p| {
                let w = model * p.extend(1.);
                view * (w.truncate() - e).extend(0.) + view * e.extend(1.)
            }));
            relative = relative.max(spread(model, eye, |view, p| {
                let near = (model * p.extend(0.)).truncate() + (model.w_axis.truncate() - e);
                view * near.extend(0.) + view * e.extend(1.)
            }));
        }
        assert!(relative < 0.008, "{relative} m");
        assert!(placed < 0.008, "{placed} m");
        eprintln!("depth spread: plain {plain} m, by the eye {relative} m, finished place {placed} m");
        assert!(plain > 0.012, "the plain product is good enough now: {plain} m");
    }

    fn wait<F: Future>(work: F) -> F::Output {
        let mut work = std::pin::pin!(work);
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        loop {
            if let std::task::Poll::Ready(done) = work.as_mut().poll(&mut context) { return done; }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// Two surfaces 2 mm apart, 15 m away in Smichov, worked out by the graphics chip itself:
    /// its compiler may turn the way round the eye back into the plain product.
    #[test]
    #[ignore = "needs a graphics adapter"]
    fn the_chip_keeps_surfaces_apart() {
        let instance = wgpu::Instance::default();
        let adapter = wait(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) = wait(adapter.request_device(&Default::default())).unwrap();
        let source = format!("{}\nstruct Camera{{view_projection:mat4x4<f32>,eye:vec4<f32>}};struct In{{camera:Camera,model:mat4x4<f32>}};@group(0) @binding(0) var<storage,read> i:In;@group(0) @binding(1) var<storage,read> points:array<vec4<f32>>;@group(0) @binding(2) var<storage,read_write> out:array<vec4<f32>>;
            fn city(p:vec4<f32>,camera:Camera)->vec4<f32>{{{}}}
            @compute @workgroup_size(64) fn main(@builtin(global_invocation_id) g:vec3<u32>){{let k=g.x;if(k>=arrayLength(&points)){{return;}}let p=points[k].xyz;let camera=i.camera;
            let a=camera.view_projection*(i.model*vec4(p,1.));let b=eye_clip(camera.view_projection,eye_offset(i.model,p,camera.eye.xyz),camera.eye.xyz);let c=city(i.model*vec4(p,1.),camera);
            out[k]=vec4(a.z/a.w,b.z/b.w,c.z/c.w,b.w);}}", super::WGSL, super::CITY);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(source.into()) });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
        let mut worst = [0f64; 3];
        for turn in 0..16 {
            let a = f64::from(turn) * 0.41;
            let model = Mat4::from_rotation_translation(glam::Quat::from_rotation_y(1.1), Vec3::new(-4399.1, 11.2, -1390.3));
            let normal = (model.as_dmat4() * DVec4::Z).truncate();
            let eye = model.w_axis.truncate().as_dvec3() + normal * (13. + a) + DVec3::new(2. * a.sin(), 1.65, a.cos());
            let view = (DMat4::perspective_rh(0.96, 1.6, 0.2, 6000.) * DMat4::look_at_rh(eye, model.w_axis.truncate().as_dvec3() + DVec3::Y * 3., DVec3::Y)).as_mat4();
            let points: Vec<[f32; 4]> = (0..256).flat_map(|k| {
                let (x, y) = (f64::from(k % 16) * 0.03 - 0.24, 3.2 + f64::from(k / 16) * 0.03);
                [0.2515, 0.2535].map(|z: f64| [x as f32, y as f32, z as f32, 1.])
            }).collect();
            let mut head = view.to_cols_array().to_vec();
            head.extend(eye.as_vec3().extend(1.).to_array());
            head.extend(model.to_cols_array());
            use wgpu::util::DeviceExt;
            let buffer = |bytes: &[u8], usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytes, usage });
            let input = buffer(bytemuck::cast_slice(&head), wgpu::BufferUsages::STORAGE);
            let list = buffer(bytemuck::cast_slice(&points), wgpu::BufferUsages::STORAGE);
            let size = (points.len() * 16) as u64;
            let out = device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
            let read = device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipeline.get_bind_group_layout(0), entries: &[&input, &list, &out].into_iter().enumerate().map(|(k, b)| wgpu::BindGroupEntry { binding: k as u32, resource: b.as_entire_binding() }).collect::<Vec<_>>() });
            let mut encoder = device.create_command_encoder(&Default::default());
            { let mut pass = encoder.begin_compute_pass(&Default::default()); pass.set_pipeline(&pipeline); pass.set_bind_group(0, &bind, &[]); pass.dispatch_workgroups(points.len().div_ceil(64) as u32, 1, 1); }
            encoder.copy_buffer_to_buffer(&out, 0, &read, 0, size);
            queue.submit([encoder.finish()]);
            read.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            let got: Vec<[f32; 4]> = bytemuck::cast_slice(&read.slice(..).get_mapped_range().unwrap()).to_vec();
            for pair in got.chunks_exact(2) {
                let scale = f64::from(pair[0][3]).powi(2) / 0.2;
                for (k, w) in worst.iter_mut().enumerate() {
                    let gap = f64::from(pair[0][k]) - f64::from(pair[1][k]);
                    *w = w.max((gap * scale - 0.002).abs());
                }
            }
        }
        eprintln!("worst error of a 2 mm gap: plain {:.2} mm, props {:.2} mm, every other shader {:.2} mm", worst[0] * 1e3, worst[1] * 1e3, worst[2] * 1e3);
        assert!(worst[1] < 0.001 && worst[2] < 0.001, "{worst:?}");
    }

    /// A clock's hour hand 2 mm in front of its dial, drawn as the street pieces draw it, from
    /// where a picture of 24 December lost it. Counts the hand's pixels that show.
    #[test]
    #[ignore = "needs a graphics adapter"]
    fn the_hour_hand_shows() {
        use wgpu::util::DeviceExt;
        let instance = wgpu::Instance::default();
        let adapter = wait(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) = wait(adapter.request_device(&Default::default())).unwrap();
        let eye = DVec3::new(-4391.055699222211, 15.986241828526149, -1382.8065962831217);
        let at = DVec3::new(-4391.816234760788, 16.105954035815067, -1383.4447613730383);
        let view = (DMat4::perspective_rh(55f64.to_radians(), 1.6, 0.2, 6000.) * DMat4::look_at_rh(eye, at, DVec3::Y)).as_mat4();
        let shape = |hand: bool| if hand { [[-0.021f32, 3.417, 0.431], [0.021, 3.417, 0.431], [0.021, 3.655, 0.431], [-0.021, 3.417, 0.431], [0.021, 3.655, 0.431], [-0.021, 3.655, 0.431]] }
            else { [[-0.364f32, 3.086, 0.429], [0.364, 3.086, 0.429], [0.364, 3.814, 0.429], [-0.364, 3.086, 0.429], [0.364, 3.814, 0.429], [-0.364, 3.814, 0.429]] };
        let points: Vec<[f32; 3]> = [shape(false), shape(true)].concat();
        let buffer = |bytes: &[u8], usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytes, usage });
        let mesh = buffer(bytemuck::cast_slice(&points), wgpu::BufferUsages::VERTEX);
        let mut camera = view.to_cols_array().to_vec();
        camera.extend(eye.as_vec3().extend(1.).to_array());
        let camera = buffer(bytemuck::cast_slice(&camera), wgpu::BufferUsages::UNIFORM);
        let texture = |format, usage| device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: 1600, height: 1000, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[] });
        let count = |clip: &str, behind: bool| {
            let source = super::place(format!("{}\nstruct Camera{{view_projection:mat4x4<f32>,eye:vec4<f32>}};@group(0) @binding(0) var<uniform> camera:Camera;@group(0) @binding(1) var<storage,read> models:array<mat4x4<f32>>;
                struct Out{{@builtin(position) clip:vec4<f32>,@location(0) world:vec3<f32>,@location(1) @interpolate(flat) hand:f32}};
                @vertex fn vs(@location(0) p:vec3<f32>,@builtin(instance_index) index:u32,@builtin(vertex_index) k:u32)->Out{{var o:Out;let m=models[index];let w=vec4((m*vec4(p,1.)).xyz,1.);o.world=w.xyz;o.clip={clip};o.hand=select(0.,1.,k>=6u);return o;}}
                @fragment fn fs(i:Out)->@location(0) vec4<f32>{{return vec4(i.hand,fract(i.world.x),0.,1.);}}", super::WGSL).into());
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(source) });
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None, layout: None, multiview_mask: None, cache: None, multisample: Default::default(), primitive: Default::default(),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 12, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0=>Float32x3] })] },
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())] }),
                depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(if behind { wgpu::CompareFunction::Always } else { wgpu::CompareFunction::LessEqual }), stencil: Default::default(), bias: Default::default() }),
            });
            let mut shown = 0;
            for turn in 0..24 {
                // The clock stands about 13 m ahead, turned any way that shows the dial.
                let dir = (at - eye).normalize();
                let foot = eye + DVec3::new(dir.x, 0., dir.z).normalize() * (12. + 0.17 * f64::from(turn)) - DVec3::Y * 1.65;
                let model = Mat4::from_rotation_translation(glam::Quat::from_rotation_y(0.87 + (turn as f32 - 12.) * 0.06), foot.as_vec3());
                let models = buffer(bytemuck::cast_slice(&model.to_cols_array()), wgpu::BufferUsages::STORAGE);
                let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipeline.get_bind_group_layout(0), entries: &[wgpu::BindGroupEntry { binding: 0, resource: camera.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: models.as_entire_binding() }] });
                let color = texture(wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
                let depth = texture(wgpu::TextureFormat::Depth32Float, wgpu::TextureUsages::RENDER_ATTACHMENT);
                let read = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 6400 * 1000, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
                let mut encoder = device.create_command_encoder(&Default::default());
                {
                    let (color, depth) = (color.create_view(&Default::default()), depth.create_view(&Default::default()));
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &color, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.), store: wgpu::StoreOp::Store }), stencil_ops: None }) });
                    pass.set_pipeline(&pipeline); pass.set_bind_group(0, &bind, &[]); pass.set_vertex_buffer(0, mesh.slice(..)); pass.draw(0..12, 0..1);
                }
                encoder.copy_texture_to_buffer(color.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &read, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(6400), rows_per_image: None } }, wgpu::Extent3d { width: 1600, height: 1000, depth_or_array_layers: 1 });
                queue.submit([encoder.finish()]);
                read.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
                device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                shown += read.slice(..).get_mapped_range().unwrap().chunks_exact(4).filter(|c| c[0] > 128).count();
            }
            shown
        };
        const PROP: &str = "eye_clip(camera.view_projection,eye_offset(m,p,camera.eye.xyz),camera.eye.xyz)";
        for (name, clip) in [("street pieces", PROP), ("every other shader", "camera.view_projection*w")] {
            let part = count(clip, false) as f64 / count(clip, true) as f64;
            assert!(part > 0.99, "{name}: {:.1} % of the hand shows", part * 100.);
        }
    }
}
