//! Compiles the assembled shaders with Direct3D's own compiler (FXC), as the game does on
//! Windows. naga accepts loops that FXC refuses, and a refused pipeline costs every frame
//! that draws it. Run through scripts/rust-fxc-check.mjs; add a new shader to `sources`.
use crate::source_scene::SourceProfile::BaseLightingAtmosphereNoPost as PROFILE;
use anyhow::Result;
use wgpu::naga::{self, Binding, ScalarKind, ShaderStage, TypeInner};

fn sources() -> Vec<(&'static str, Result<String>)> {
    let ground = [
        ("asphalt", crate::native_asphalt::shader()),
        ("lab reflection wet street", crate::native_asphalt::shader()
            .and_then(|code| crate::source_mirror::ground_shader_variant(&code, true))),
        ("pavement", crate::native_pavement::shader()),
        ("lab reflection wet mosaic", crate::native_pavement::shader()
            .and_then(|code| crate::source_mirror::ground_shader_variant(&code, true))),
        ("lab reflection wet setts", crate::native_setts::shader()
            .and_then(|code| crate::source_mirror::ground_shader_variant(&code, true))),
        ("setts", crate::native_setts::shader()),
        ("land use", crate::land_use::shader()),
        ("tram track", crate::static_tram::shader(false)),
        ("tram track in paving", crate::static_tram::shader(true)),
        ("street plants", crate::street_vegetation::shader()),
        ("mapped water", crate::mapped_water::shader()),
        ("foot shade", Ok(crate::foot_shade::shader())),
        ("sky", crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::Dome)),
    ];
    let fronts = [
        ("windows", Ok(crate::native_windows::sun_shader())),
        ("wall shell", Ok(crate::native_windows::shell_shader())),
        ("roofs", crate::native_windows::roof_shader()),
        ("stone", Ok(crate::native_stone::sun_shader())),
        ("masonry", Ok(crate::native_masonry::shader())),
        ("metals", Ok(crate::native_metals::shader())),
        ("finish", Ok(crate::native_finish::shader())),
        ("paint", Ok(crate::native_paint::shader())),
        ("shop signs", Ok(crate::native_shop_signs::shader())),
        ("shop windows", Ok(crate::native_display::sun_shader())),
        ("shopfront glass", Ok(crate::native_display::glass::shader())),
    ];
    let street = [
        ("street props", Ok(crate::furniture_bins::shader(PROFILE))),
        ("ironwork", crate::street_ironwork::shader()),
        ("road signs", crate::road_signs::shader()),
        ("standing trees", crate::standing_trees::shader()),
        ("tram wires", crate::tram_wires::shader(Some(PROFILE))),
        ("lab reflection tram wires", crate::tram_wires::wire_shader(Some(PROFILE), true)),
        ("umbrellas", crate::umbrellas::shader(true)),
        ("rain and snow", crate::precipitation::seed_shader(false)),
        ("rain and snow with vertex seeds", crate::precipitation::seed_shader(true)),
    ];
    let traffic = [
        ("near cars", crate::city_cars::near::shader(Some(PROFILE))),
        ("near chassis", crate::city_cars::near::chassis_shader(Some(PROFILE))),
        ("player's saloon", Ok(crate::formed_sedan::shader(PROFILE))),
        ("player's coupe", crate::formed_coupe::shader(PROFILE)),
        ("trams", crate::tram_service::shader()),
        ("buses", crate::bus_service::shader()),
        ("lorries", crate::heavy_road::shader()),
        ("ambulance", crate::ambulance_service::shader()),
        ("fire engine", crate::fire_service::shader()),
    ];
    let mut all = Vec::from(ground);
    all.extend(fronts);
    all.extend(street);
    all.extend(traffic);
    #[cfg(not(target_arch="wasm32"))]
    for (name, source) in [
        ("lab reflection near vehicles", crate::city_cars::near::shader(Some(PROFILE))),
        ("lab reflection saloon", Ok(crate::formed_sedan::shader(PROFILE))),
        ("lab reflection trams", crate::tram_service::shader()),
    ] {
        all.push((name, source.and_then(|s| crate::car_probe::installed_shader(s.into())
            .map(|code| code.into_owned()))));
    }
    use crate::source_post::{Module, module_source};
    let grade = crate::grade::WGSL;
    all.extend([
        ("picture finish", module_source(Module::Output, 4, grade)),
        ("picture finish with shade", module_source(Module::OutputAmbient, 4, grade)),
        ("picture finish with glow", module_source(Module::OutputGlow, 4, grade)),
        ("picture's own shade", module_source(Module::Gtao, 4, grade)),
    ]);
    all
}

/// Where each numbered input or output of an entry point goes, with its scalar and size.
type Slots = Vec<(u32, ScalarKind, u32)>;

fn slots(m: &naga::Module, ty: naga::Handle<naga::Type>, binding: Option<&Binding>, out: &mut Slots) {
    let inner = &m.types[ty].inner;
    if let TypeInner::Struct { members, .. } = inner {
        for x in members {
            slots(m, x.ty, x.binding.as_ref(), out);
        }
    } else if let Some(Binding::Location { location, .. }) = binding {
        let (scalar, size) = match *inner {
            TypeInner::Scalar(s) => (s, 1),
            TypeInner::Vector { size, scalar } => (scalar, size as u32),
            ref other => panic!("location {location} holds {other:?}"),
        };
        out.push((*location, scalar.kind, size));
    }
}
fn inputs(m: &naga::Module, e: &naga::EntryPoint) -> Slots {
    let mut out = Vec::new();
    for a in &e.function.arguments {
        slots(m, a.ty, a.binding.as_ref(), &mut out);
    }
    out.sort_by_key(|x| x.0);
    out
}
fn outputs(m: &naga::Module, e: &naga::EntryPoint) -> Slots {
    let mut out = Vec::new();
    if let Some(r) = &e.function.result {
        slots(m, r.ty, r.binding.as_ref(), &mut out);
    }
    out.sort_by_key(|x| x.0);
    out
}
fn attribute((location, kind, size): (u32, ScalarKind, u32), at: u64) -> wgpu::VertexAttribute {
    use wgpu::VertexFormat as F;
    let formats = match kind {
        ScalarKind::Uint => [F::Uint32, F::Uint32x2, F::Uint32x3, F::Uint32x4],
        ScalarKind::Sint => [F::Sint32, F::Sint32x2, F::Sint32x3, F::Sint32x4],
        _ => [F::Float32, F::Float32x2, F::Float32x3, F::Float32x4],
    };
    wgpu::VertexAttribute { format: formats[size as usize - 1], offset: at * 16, shader_location: location }
}
fn target(slot: (u32, ScalarKind, u32)) -> wgpu::TextureFormat {
    use wgpu::TextureFormat as T;
    match slot {
        (_, ScalarKind::Uint, 1) => T::R32Uint,
        (_, ScalarKind::Uint, _) => T::Rgba16Uint,
        (_, ScalarKind::Sint, 1) => T::R32Sint,
        (_, ScalarKind::Sint, _) => T::Rgba16Sint,
        (_, _, 1) => T::R16Float,
        (_, _, 2) => T::Rg16Float,
        _ => T::Rgba16Float,
    }
}

fn build(
    device: &wgpu::Device,
    code: &wgpu::ShaderModule,
    m: &naga::Module,
    vertex: &naga::EntryPoint,
    fragment: Option<&naga::EntryPoint>,
) {
    let attributes: Vec<_> =
        inputs(m, vertex).into_iter().enumerate().map(|(i, s)| attribute(s, i as u64)).collect();
    let mut targets = Vec::new();
    for s in fragment.iter().flat_map(|f| outputs(m, f)) {
        targets.resize(s.0 as usize + 1, None);
        targets[s.0 as usize] = Some(target(s).into());
    }
    let buffers = [Some(wgpu::VertexBufferLayout {
        array_stride: attributes.len() as u64 * 16,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &attributes,
    })];
    let _pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: code,
            entry_point: Some(&vertex.name),
            compilation_options: Default::default(),
            buffers: if attributes.is_empty() { &[] } else { &buffers },
        },
        fragment: fragment.map(|f| wgpu::FragmentState {
            module: code,
            entry_point: Some(&f.name),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: 4, ..Default::default() },
        multiview_mask: None,
        cache: None,
    });
}

/// For a machine that can't run FXC: `-- --ignored --exact` this one `--nocapture`.
#[test]
#[ignore = "prints every shader in full"]
fn print_the_assembled_shaders() {
    for (name, source) in sources() {
        let source = source.unwrap_or_else(|e| panic!("{name}: {e:#}"));
        println!("//==== {name}\n{}", crate::shadow_quality::declare(source.into(), false).unwrap());
    }
}

#[test]
#[ignore = "requires a Windows DX12 GPU and FXC"]
fn fxc_compiles_the_assembled_shaders() {
    use crate::test_device::{dx12, ready};
    let only = std::env::var("SOP_FXC_ONLY").unwrap_or_default();
    let r = dx12();
    let d = &r.device;
    let (mut built, mut refused, mut skipped) = (0, Vec::new(), Vec::new());
    for (name, source) in sources() {
        if !name.contains(only.as_str()) {
            continue;
        }
        let mut source = source.unwrap_or_else(|e| panic!("{name}: {e:#}"));
        // The props' part is long: SOP_FXC_PROPS=FILE times another version of it as it is written.
        if let (true, Some(file)) = (name == "street props", std::env::var_os("SOP_FXC_PROPS")) {
            source = source.replace(include_str!("furniture_bins/props.wgsl"), &std::fs::read_to_string(file).unwrap());
        }
        let started = std::time::Instant::now();
        let scope = d.push_error_scope(wgpu::ErrorFilter::Validation);
        let code = crate::portable_depth::create(
            d,
            wgpu::ShaderModuleDescriptor { label: Some(name), source: wgpu::ShaderSource::Wgsl(source.as_str().into()) },
        );
        if let Some(e) = ready(scope.pop()) {
            refused.push(format!("{name}: {e}"));
            continue;
        }
        let m = naga::front::wgsl::parse_str(&source).unwrap();
        let stage = |s| m.entry_points.iter().filter(move |e| e.stage == s);
        let mut pairs = Vec::new();
        for f in stage(ShaderStage::Fragment) {
            let wants = inputs(&m, f);
            match stage(ShaderStage::Vertex).find(|v| {
                let has = outputs(&m, v);
                wants.iter().all(|w| has.contains(w))
            }) {
                Some(v) => pairs.push((v, Some(f))),
                None => skipped.push(format!("{name} {}", f.name)),
            }
        }
        let paired: Vec<_> = pairs.iter().map(|(v, _)| v.name.clone()).collect();
        pairs.extend(stage(ShaderStage::Vertex).filter(|v| !paired.contains(&v.name)).map(|v| (v, None)));
        for (v, f) in pairs {
            let scope = d.push_error_scope(wgpu::ErrorFilter::Validation);
            let started = std::time::Instant::now();
            build(d, &code, &m, v, f);
            let failed = ready(scope.pop());
            eprintln!("  {:6.1} s {} {}", started.elapsed().as_secs_f32(), v.name, f.map_or("", |f| &f.name));
            match failed {
                Some(e) => refused.push(format!("{name} {} {}: {e}", v.name, f.map_or("", |f| &f.name))),
                None => built += 1,
            }
        }
        eprintln!("{name}: {:.1} s", started.elapsed().as_secs_f32());
    }
    eprintln!("{built} pipelines compiled, {} refused", refused.len());
    for s in &skipped {
        eprintln!("not checked, no vertex stage of its own: {s}");
    }
    assert!(refused.is_empty(), "\n{}", refused.join("\n\n"));
    assert!(built > 0, "nothing is called {only:?}");
}
