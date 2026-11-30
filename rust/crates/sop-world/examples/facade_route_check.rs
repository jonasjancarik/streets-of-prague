use sop_world::{MapIndex, Mesh, TileMetadata, facade_route};
fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    anyhow::ensure!(args.len() == 4, "usage: facade_route_check DATA CACHE TILE");
    let data = std::path::Path::new(&args[1]);
    let cache = std::path::Path::new(&args[2]);
    let key = &args[3];
    let (i, j) = key.split_once('_').unwrap();
    let index = MapIndex::decode(&std::fs::read(data.join("index.json"))?)?;
    let tile = TileMetadata::decode(
        &std::fs::read(data.join(format!("tiles/{key}.json")))?,
        &index,
        i.parse()?,
        j.parse()?,
    )?;
    let ipr = sop_world::unpack(&std::fs::read(
        data.join(format!("tiles/{key}.ipr.bin.gz")),
    )?)?;
    let encoded = std::fs::read(cache.join(format!("tiles/{key}.facades.bin")))?;
    let prepared = facade_route::prepare(&encoded, &index, &tile, &ipr)?;
    for path in [
        "index.json".to_owned(),
        format!("tiles/{key}.json"),
        format!("tiles/{key}.height.bin.gz"),
        format!("tiles/{key}.ipr.bin.gz"),
    ] {
        prepared.check_input(&path, &std::fs::read(data.join(&path))?)?;
    }
    let mut mesh = Mesh::ipr(
        &ipr,
        [tile.r#box[0], tile.r#box[1]],
        tile.ipr.as_ref().unwrap(),
    )?;
    let stone = prepared.apply(&mut mesh)?;
    let chunks = sop_world::chunks::partition(&mesh, 64.)?;
    println!(
        "{}",
        serde_json::json!({"tile":key,"cache_bytes":encoded.len(),"retained_cache":prepared.retained_bytes(),"groups":prepared.groups().len(),"parents":prepared.replacement_parents().count(),"primary_triangles":prepared.primary_triangles(),"kinds":prepared.triangle_counts(),"normal_mesh_bytes":mesh.vertices.capacity()*44,"normal_chunk_bytes":chunks.iter().map(|c|c.bytes()).sum::<usize>(),"normal_chunk_retained":chunks.iter().map(|c|c.retained_bytes()).sum::<usize>(),"stone_chunks":stone.len(),"stone_chunk_bytes":stone.iter().map(|c|c.bytes()).sum::<usize>(),"stone_chunk_retained":stone.iter().map(|c|c.retained_bytes()).sum::<usize>(),"source_profile":prepared.provenance().profile})
    );
    Ok(())
}
