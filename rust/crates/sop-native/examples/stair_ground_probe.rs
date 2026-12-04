//! Local immutable map preparation only: no window, GPU, sound or HTTP.
use anyhow::{Context, Result, ensure};
use serde_json::json;
use sop_world::{
    AssetSource, MapIndex, streaming::TileId, tile_job::TileBytes, tile_sources::TileSources,
};
use std::{path::PathBuf, sync::Arc};
#[path = "../src/assets.rs"]
#[allow(dead_code, reason = "Local geometry probe does not exercise optional country transport")]
mod assets;
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    ensure!(
        args.len() == 3,
        "local centrum directory, fresh output file and 4_10|wanted required"
    );
    let directory = PathBuf::from(&args[0]).canonicalize()?;
    let out = PathBuf::from(&args[1]);
    ensure!(
        directory.is_dir() && !out.exists(),
        "local directory and fresh output required"
    );
    let mode = args[2].to_str().context("mode UTF8")?;
    let ids = match mode {
        "4_10" => vec![TileId(4, 10)],
        "wanted" => (2..=6)
            .flat_map(|x| (6..=10).map(move |y| TileId(x, y)))
            .collect(),
        _ => anyhow::bail!("only actual failed4_10 or stop-scene wanted25 supported"),
    };
    let source = assets::Assets::new(directory.to_str().context("directory UTF8")?)?;
    let index = Arc::new(MapIndex::decode(&source.read("index.json").await?)?);
    ensure!(index.area == "centrum", "probe pinned to real centrum data");
    let context = Arc::new(TileSources::fetch(&source).await?);
    let mut records = Vec::new();
    let mut failed = 0;
    for id in ids {
        let result = async {
            TileBytes::fetch(&source, &index, id)
                .await?
                .build_with_sources(index.clone(), Some(context.clone()))
        }
        .await;
        let record = match result {
            Ok(tile) => {
                let vertices: usize = tile.chunks.iter().map(|c| c.vertices.len()).sum();
                json!({"tile":[id.0,id.1],"passed":true,"flights":tile.world.tiles[0].metadata.flights.len(),"terrain_triangles":tile.world.terrain_triangles,"render_vertices":vertices,"chunks":tile.chunks.len(),"cpu_budget_bytes":tile.cpu_budget_bytes})
            }
            Err(error) => {
                failed += 1;
                json!({"tile":[id.0,id.1],"passed":false,"error":format!("{error:#}")})
            }
        };
        println!("{record}");
        records.push(record);
    }
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(
        out,
        serde_json::to_vec_pretty(
            &json!({"passed":failed==0,"gpu_run":false,"performance_qualified":false,"directory":directory,"mode":mode,"tiles":records}),
        )?,
    )?;
    ensure!(
        failed == 0,
        "{failed} actual map tiles failed; evidence retained"
    );
    Ok(())
}
