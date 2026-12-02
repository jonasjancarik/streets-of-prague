//! CPU-only actual-source preparation; caller supplies generated cache path.
use std::{path::Path, sync::Arc};
fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    anyhow::ensure!(args.len() == 3, "usage: tram_service_cpu CACHE PUBLIC DATA");
    let public = Path::new(&args[1]);
    let data = Path::new(&args[2]);
    let cache = std::fs::read(&args[0])?;
    let tram = std::fs::read(public.join("trams.glb"))?;
    let drivers = std::fs::read(public.join("car-drivers.glb"))?;
    let models = sop_world::models::tram_service::PreparedTrams::decode(&cache, &tram, &drivers)?;
    let index = Arc::new(sop_world::MapIndex::decode(&std::fs::read(
        data.join("index.json"),
    )?)?);
    let bytes = std::fs::read(data.join("lines.json"))?;
    let doc = sop_world::timetables::parse_trams(&bytes, Default::default())?;
    let budget = sop_core::network::GraphBudget::new(Default::default());
    let service =
        sop_world::tram_service::PreparedService::prepare(index, &doc, &bytes, &budget, &|| false)?;
    println!(
        "{}",
        serde_json::json!({"models":models.readiness(),"line":service.line.reference,"halts":service.line.halts.len(),"length":service.line.length,"graph_bytes":budget.usage().bytes,"render_ready":false})
    );
    Ok(())
}
