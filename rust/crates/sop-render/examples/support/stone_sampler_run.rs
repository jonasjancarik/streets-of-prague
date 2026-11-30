//! Root-only separate diagnostic execution. No sample substitution admitted.
use super::*;
fn draw(
    target: &Targets,
    d: &Device,
    p: &gpu::sampler_probe::Probe<'_>,
    index: usize,
    kind: usize,
) -> Result<Vec<u8>> {
    let mut e = d.device.create_command_encoder(&Default::default());
    {
        let mut pass = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("isolated sampler counterfactual"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.views[1],
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &target.views[3],
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.draw(&mut pass, &d.owner, index, kind)?;
    }
    readcopy(&mut e, &target.diag, &target.read, 16);
    d.wait(d.queue.submit([e.finish()]))?;
    mapped(d, &target.read, (PIXELS * 16) as u64)
}
fn stats(a: &[u8], b: &[u8]) -> Result<Value> {
    ensure!(
        a.len() == 262144 && b.len() == a.len(),
        "all diagnostic pixels"
    );
    let (mut max, mut changed, mut sum) = ([0f64; 4], [0usize; 4], [0f64; 4]);
    for (i, (a, b)) in a
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .enumerate()
    {
        let a = f64::from(f32::from_le_bytes(*a));
        let b = f64::from(f32::from_le_bytes(*b));
        ensure!(a.is_finite() && b.is_finite(), "nonfinite sampler output");
        let d = (a - b).abs();
        max[i % 4] = max[i % 4].max(d);
        sum[i % 4] += d;
        if d != 0. {
            changed[i % 4] += 1;
        }
    }
    Ok(
        json!({"all_pixels":16384,"maximum_absolute":max,"mean_absolute":sum.map(|s|s/16384.),"changed_components":changed,"exact":a==b}),
    )
}
pub fn actual(
    adapter: &wgpu::Adapter,
    r: &reference::Reference,
    geometry: &Path,
    base: &building_plaster_base::CanonicalPlasterBase,
    bank: &CanonicalSkyTextures,
    out: &Path,
    input: &sampler_reference::Input,
) -> Result<Value> {
    let end = Instant::now() + Duration::from_secs(180);
    let first = frame::frame(r, &r.jobs()?[input.records[0].anchor])?;
    let d = Device::request(adapter, Profile::Native)?;
    let shared = super::shared(adapter, &d, bank, &first)?;
    let (kit, mips) = super::kit(adapter, &d, &shared, base, r, geometry)?;
    let probe = block_on(gpu::sampler_probe::Probe::prepare(
        adapter, &d.device, &d.queue, &d.owner, &d.loss, &kit, &shared,
    ))??;
    let targets = Targets::prepare(&d, &first.grade)?;
    let mut rows = Vec::new();
    let mut actual = std::collections::BTreeMap::new();
    let mut stable = true;
    for record in &input.records {
        ensure!(Instant::now() < end, "bounded native sampler session");
        let j = &r.jobs()?[record.anchor];
        let f = frame::frame(r, j)?;
        let transforms = r.transforms(j)?;
        let index = r.wall_index(j)?;
        let variant = gpu::sampler_probe::KINDS
            .iter()
            .position(|k| *k == record.kind);
        shared.upload(&d.queue, &d.owner, &f.shared)?;
        kit.upload(&d.queue, &d.owner, &shared, &transforms, &f.stone)?;
        let raw = if let Some(k) = variant {
            draw(&targets, &d, &probe, index, k)?
        } else {
            ensure!(record.kind == "coverage", "sampler kind");
            targets.draw(&d, &kit, &shared, index, 1)?
        };
        shared.upload(&d.queue, &d.owner, &f.shared)?;
        kit.upload(&d.queue, &d.owner, &shared, &transforms, &f.stone)?;
        let repeated = if let Some(k) = variant {
            draw(&targets, &d, &probe, index, k)?
        } else {
            targets.draw(&d, &kit, &shared, index, 1)?
        };
        let repeat = raw == repeated;
        stable &= repeat;
        let diff = stats(&record.raw, &raw)?;
        if record.kind == "coverage" {
            stable &= diff["exact"] == true;
        }
        let row = json!({"name":record.name,"kind":record.kind,"source_sha256":hex(&canonical_hash::sha256(&record.raw)),"native_sha256":hex(&canonical_hash::sha256(&raw)),"repeat_exact":repeat,"native_vs_corresponding_source":diff,"actual_source_shader_sha256":hex(&canonical_hash::sha256(record.capture["shaders"]["fragmentShader"].as_str().context("source WGSL")?.as_bytes()))});
        save(&out.join(format!("native-{}.raw", record.name)), &raw)?;
        save(
            &out.join(format!("native-{}.json", record.name)),
            &serde_json::to_vec_pretty(&row)?,
        )?;
        rows.push(row);
        actual.insert(record.name.as_str(), raw);
    }
    let mut alternatives = Vec::new();
    for implicit in input
        .records
        .iter()
        .filter(|r| r.kind == "sampler_implicit")
    {
        let stem = implicit.name.strip_suffix("-sampler_implicit").unwrap();
        for variant in ["implicit", "default", "coarse", "fine"] {
            let name = format!("{stem}-sampler_{variant}");
            let source = &input
                .records
                .iter()
                .find(|r| r.name == name)
                .context("complete source alternative")?
                .raw;
            let native = actual
                .get(name.as_str())
                .context("complete native alternative")?;
            alternatives.push(json!({"frame":stem,"variant":variant,"source_implicit_vs_source_variant":stats(&implicit.raw,source)?,"source_implicit_vs_native_variant":stats(&implicit.raw,native)?}));
        }
    }
    d.clean()?;
    ensure!(
        rows.len() == 63 && alternatives.len() == 28,
        "all diagnostic variants"
    );
    Ok(
        json!({"version":1,"sampler_protocol_complete":stable,"substitution_qualified":false,"native_qualified":false,"frozen130_changed":false,"adapter":format!("{:?}",adapter.get_info()),"source_report_sha256":input.report_sha,"source_reference_helpers":input.report["reference_helper_hashes"],"candidate_sources":candidate_hashes(),"probe_implementation_sha256":hex(&canonical_hash::sha256(include_bytes!("../../src/building_stone_sampler_probe.rs"))),"probe_runner_sha256":hex(&canonical_hash::sha256(include_bytes!("stone_sampler_run.rs"))),"probe_capture_reader_sha256":hex(&canonical_hash::sha256(include_bytes!("stone_sampler_reference.rs"))),"probe_shader_sha256":hex(&canonical_hash::sha256(gpu::sampler_probe::WGSL.as_bytes())),"mips":mips,"jobs":rows,"source_implicit_comparisons":alternatives,"geometry_gpu_bytes":kit.plan().gpu,"complete_cpu_owner_bytes":kit.plan().cpu,"new_probe_gpu_uniform_texture_bytes":0,"new_probe_pipelines":8,"readback_bytes":63*2*262144,"scope":"Separate implicit-vs-explicit-gradient diagnosis, every pixel included. No chosen substitution or changed material/source policy; frozen130 remains the required qualification."}),
    )
}
