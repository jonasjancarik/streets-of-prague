//! Actual GPU resource ownership/recreation check, without a game or timing claims.
use anyhow::{Result, ensure};
use sop_render::{
    Renderer,
    capabilities::Profile,
    lighting::{GradeTune, LightTune, LightingWeather, SourceLightingInput, source_lighting},
    shared_lighting::LightingUniform,
};
fn packet(sec: f64) -> Result<LightingUniform> {
    LightingUniform::from_snapshot(&source_lighting(
        SourceLightingInput {
            sec_of_day: sec,
            day_of_year: 172.,
            weather: LightingWeather {
                cloud: 0.,
                mist: 0.,
                cover: 0.,
                flash: 0.,
            },
            street: true,
            real_seconds: 1234.,
            curve: true,
        },
        LightTune::SOURCE,
        GradeTune::SOURCE,
    )?)
}
#[tokio::main]
async fn main() -> Result<()> {
    let instance = wgpu::Instance::default();
    let mesh = sop_world::Mesh::default();
    let mut a = Renderer::new(&instance, None, &mesh, Profile::Native).await?;
    let mut b = Renderer::new(&instance, None, &mesh, Profile::Native).await?;
    let noon = packet(43200.)?;
    let night = packet(0.)?;
    ensure!(
        a.lighting_uniform(&noon).is_err(),
        "unprepared update accepted"
    );
    let ready = a.prepare_lighting(&noon).await?;
    ensure!(
        ready.bytes().total() == 66688 && ready.preparation_upload_bytes() == 66688,
        "source logical bytes changed"
    );
    ensure!(
        b.install_lighting(ready).is_err(),
        "foreign renderer accepted resources"
    );
    let before = (a.retained_buffer_bytes(), a.retained_texture_bytes());
    let ready = a.prepare_lighting(&noon).await?;
    a.install_lighting(ready)?;
    ensure!(
        a.retained_buffer_bytes() - before.0 == 128,
        "uniform accounting"
    );
    ensure!(
        a.retained_texture_bytes() - before.1 == 66560,
        "texture accounting"
    );
    for i in 0..256 {
        a.lighting_uniform(if i % 2 == 0 { &noon } else { &night })?;
    }
    a.queue.submit([]);
    a.device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(std::time::Duration::from_secs(10)),
    })?;
    let adapter = format!("{:?}", a.adapter.get_info());
    drop(a);
    drop(b);
    let mut c = Renderer::new(&instance, None, &mesh, Profile::Portable).await?;
    let ready = c.prepare_lighting(&night).await?;
    c.install_lighting(ready)?;
    c.lighting_uniform(&noon)?;
    c.queue.submit([]);
    c.device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(std::time::Duration::from_secs(10)),
    })?;
    ensure!(
        c.retained_lighting_bytes() == 66688,
        "recreated source payload changed"
    );
    println!(
        "{}",
        serde_json::json!({"passed":true,"adapter":adapter,"foreign_owner_rejected":true,"updates":257,"uniform_bytes":128,"texture_bytes":66560,"native_and_portable_recreation":true,"active_scene_lighting":false})
    );
    Ok(())
}
