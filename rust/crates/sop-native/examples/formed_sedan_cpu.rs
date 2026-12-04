//! Cold loader interface check only; no window, device or game.
//! Optional args: ABSOLUTE_NEAR_CACHE ABSOLUTE_PUBLIC_DIRECTORY
#[path = "../src/assets.rs"]
#[allow(dead_code, reason = "Local model probe does not exercise optional country transport")]
mod assets;
#[path = "../src/native_near_traffic.rs"]
mod native_near_traffic;
fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let source = assets::Assets::new("public")?;
    fn send<T: Send>(_: T) {}
    send(native_near_traffic::prepare(
        std::path::Path::new("unused"),
        &source,
    ));
    if args.is_empty() {
        return Ok(());
    }
    anyhow::ensure!(args.len() == 2, "expected cache and public directory");
    let source = assets::Assets::new(
        args[1]
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("asset path encoding"))?,
    )?;
    let p = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(native_near_traffic::prepare(
            std::path::Path::new(&args[0]),
            &source,
        ))?;
    let formed = p.formed_sedan_cpu.map_err(anyhow::Error::msg)?;
    println!(
        "{}",
        serde_json::json!({"base_cpu_bytes":p.bodies.retained_bytes(),"drivers_cpu_bytes":p.drivers.as_ref().map(|d|d.retained_bytes()).ok(),"formed":formed.readiness(),
            "formed_coupe_cpu_bytes":p.formed_coupe_cpu.as_ref().map(|coupe|coupe.retained_bytes()).ok(),
            "formed_coupe_error":p.formed_coupe_cpu.as_ref().err()})
    );
    Ok(())
}
