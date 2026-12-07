//! Actual source-cluster/label admission inventory. CPU only, one wall at a time.
use sop_world::{
    AssetSource, MapIndex, building_close as close, building_shell,
    streaming::{Ticket, TileId},
    tile_job::TileBytes,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    path::PathBuf,
    sync::Arc,
    task::{Context, Poll, Waker},
};
#[path="support/label_heap.rs"]
mod label_heap;
#[global_allocator]
static LABEL_HEAP:label_heap::Heap=label_heap::Heap;
struct Disk(PathBuf);
impl AssetSource for Disk {
    async fn read_optional(&self, path: &str) -> anyhow::Result<Option<Vec<u8>>> {
        match self.read(path).await {
            Ok(v) => Ok(Some(v)),
            Err(error)
                if error
                    .downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
            {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        if p.starts_with("tiles/") && p.ends_with(".json") {
            use std::io::Read;
            let file = std::fs::File::open(self.0.join(p))?;
            let limit = close::labels::TILE_INPUT_BYTES;
            let length = usize::try_from(file.metadata()?.len())?;
            anyhow::ensure!(length <= limit, "actual bounded neighbor JSON {p}");
            let mut out = Vec::with_capacity(length);
            file.take((limit + 1) as u64).read_to_end(&mut out)?;
            anyhow::ensure!(out.len() <= limit, "actual bounded neighbor JSON {p}");
            return Ok(out);
        }
        Ok(std::fs::read(self.0.join(p))?)
    }
}
fn block<T>(f: impl Future<Output = T>) -> T {
    let mut cx = Context::from_waker(Waker::noop());
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut cx) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("disk future unexpectedly pending"),
    }
}
fn selected_tiles(index:&MapIndex,args:&[String])->anyhow::Result<Vec<String>>{
    let explicit=args.iter().filter(|a|!a.starts_with("--")).cloned().collect::<Vec<_>>();
    let tiles=if args.iter().any(|a|a=="--all"){
        anyhow::ensure!(explicit.is_empty(),"--all cannot silently replace explicit source tiles");
        index.tile_ids().map(|t|format!("{}_{}",t.0,t.1)).collect()
    }else{explicit};
    anyhow::ensure!(!tiles.is_empty(),"actual indexed tiles required");
    let mut seen=BTreeSet::new();
    for key in &tiles{
        let (i,j)=key.split_once('_').ok_or_else(||anyhow::anyhow!("actual source tile i_j"))?;
        let tile=TileId(i.parse()?,j.parse()?);
        anyhow::ensure!(index.contains_tile(tile)&&seen.insert(tile),"unknown or duplicate actual source tile");
    }
    Ok(tiles)
}
fn hex(hash:[u8;32])->String{hash.iter().map(|b|format!("{b:02x}")).collect()}
fn main() -> anyhow::Result<()> {
    let args = std::env::args().collect::<Vec<_>>();
    anyhow::ensure!(args.len() >= 4, "DATA OUTPUT TILE...");
    let disk = Disk(PathBuf::from(&args[1]));
    let index_raw=block(disk.read("index.json"))?;
    let index = Arc::new(MapIndex::decode(&index_raw)?);
    if args.iter().any(|a|a=="--label-inputs-only") {
        let tiles=selected_tiles(&index,&args[3..])?;
        let mut rows=Vec::new();
        for tile in &tiles {
            let (i,j)=tile.split_once('_').unwrap();let id=TileId(i.parse()?,j.parse()?);
            let raw=block(disk.read(&format!("tiles/{tile}.json")))?;
            let (old,full)=label_heap::measure(||sop_world::TileMetadata::decode(&raw,&index,id.0,id.1))?;
            let full_roads=old.drive.len()+old.walk.len();drop(old);
            let (labels,projected)=label_heap::measure(||block(close::labels::Inputs::fetch(&disk,&index,id)))?;
            anyhow::ensure!(projected.peak<=labels.peak_bytes,"actual input allocation peak exceeds prepaid bound");
            rows.push(serde_json::json!({"tile":tile,"raw_json_bytes":raw.len(),"all_home_roads":full_roads,"full_home_metadata_heap":full,"projected_neighborhood_heap":projected,"label_input_retained":labels.bytes,"label_input_peak_bound":labels.peak_bytes,"neighbor_json_bytes":labels.tile_json_bytes,"road_json_bytes":labels.road_json_bytes,"eligible_neighborhood_roads":labels.roads.len(),"input_digest":hex(labels.digest)}));
        }
        let output=serde_json::json!({"kind":"actual label input only; no World, artwork or device claim","index_sha256":hex(sop_world::asset_hash::sha256(&index_raw)),"tiles":rows});
        std::fs::write(&args[2],serde_json::to_vec_pretty(&output)?)?;println!("{output}");return Ok(());
    }
    // Use the same positively known effective inputs as the live tile worker.
    // Shelters and landmark exclusions cannot be checked with unknown context.
    let sources = Arc::new(block(sop_world::tile_sources::TileSources::fetch(&disk))?);
    let tiles=selected_tiles(&index,&args[3..])?;
    let mut provenance=Vec::new();
    let mut rows = Vec::new();
    let mut failures = BTreeMap::<String, usize>::new();
    let mut refused_profiles = BTreeMap::<String, usize>::new();
    let mut refused_clusters = Vec::new();
    let mut requests = BTreeSet::<(String, String)>::new();
    for tile in &tiles {
        let (i, j) = tile.split_once('_').unwrap();
        let id = TileId(i.parse()?, j.parse()?);
        let prepare=||->anyhow::Result<_>{
            let mut bytes = block(TileBytes::fetch(&disk, &index, id))?;
            #[cfg(not(target_arch="wasm32"))]
            if args.iter().any(|a|a=="--native-full-city"){bytes=bytes.with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49);}
            block(bytes.fetch_shell(&disk, &index, building_shell::Request::Requested));
            bytes.build_r1(index.clone(),Some(sources.clone()),None,||false)
        };
        let prepared=if args.iter().any(|a|a=="--measure-world"){label_heap::measure(prepare).map(|(p,h)|(p,Some(h)))}else{prepare().map(|p|(p,None))};
        let(p,world_heap)=prepared.map_err(|error|anyhow::anyhow!("actual tile{tile} R1 World capture: {error:#}"))?;
        let shell=p.shell.as_ref().map_err(|e|anyhow::anyhow!("actual tile{tile} shell: {e}"))?;
        let Some(shell)=shell else{
            provenance.push(serde_json::json!({"tile":tile,"source_digest":hex(p.source_digest),"world_heap":world_heap,"close":false,"reason":"actual Source shell absent"}));
            continue;
        };
        let source=shell.close.as_ref().map_err(|e|anyhow::anyhow!("actual tile{tile} close source: {e}"))?;
        provenance.push(serde_json::json!({"tile":tile,"source_digest":hex(p.source_digest),"close_digest":hex(source.digest),"world_heap":world_heap,"close":true,"walls":source.walls.len(),"context_work":source.context_work,"context_input_groups":source.context_inputs[0],"context_split_triangles":source.context_inputs[1],"context_rays":source.context_inputs[2],"context_old_scan_quote_saturated":source.context_inputs[3],"ground_work":p.world.paved.as_ref().and_then(|p|p.stats.parent_clip_work),"world_retained_bytes":p.world.retained_bytes()?,"tile_cpu_budget_bytes":p.cpu_budget_bytes,"physics_stats":p.physics.as_ref().ok().and_then(Option::as_ref).map(|p|p.stats()),"ground_work_profile":if args.iter().any(|a|a=="--native-full-city"){"native_full_city_cache49"}else{"shared"}}));
        let labels = block(close::labels::Inputs::fetch(&disk, &index, id))
            .map_err(|error|anyhow::anyhow!("actual tile{tile} close label inputs: {error:#}"))?;
        eprintln!("{}", serde_json::json!({"tile":tile,"label_input_retained":labels.bytes,"label_input_peak_bound":labels.peak_bytes,"label_neighbor_json_bytes":labels.tile_json_bytes,"label_road_json_bytes":labels.road_json_bytes,"label_roads":labels.roads.len()}));
        for text in args.iter().filter_map(|a| a.strip_prefix("--point=")) {
            let (x, y) = text
                .split_once(',')
                .ok_or_else(|| anyhow::anyhow!("actual point x,y"))?;
            let (x, y) = (x.parse::<f64>()?, y.parse::<f64>()?);
            let z = p.world.ground(x, y);
            eprintln!(
                "{}",
                serde_json::json!({"tile":tile,"actual_route_point":[x,y],"ground":z,"cell0":p.world.cell_at(x,y,0,z)})
            );
        }
        for w in &source.walls {
            let packed = f64::from(w.input[0].facade[3]);
            let style = packed.floor() as usize;
            let look = (((packed - packed.floor()) * 32768.).floor() as usize) % 16;
            if let Some(filter) = args.iter().find_map(|a| a.strip_prefix("--style="))
                && style != filter.parse::<usize>()?
            {
                continue;
            }
            let key = close::Key {
                ticket: Ticket {
                    tile: id,
                    generation: 1,
                },
                wall: w.id,
                generation: 1,
                digest: source.digest,
            };
            let prepared = match close::prepare(source.clone(), key) {
                Ok(v) => v,
                Err(e) => {
                    *failures.entry(format!("{e:#}")).or_default() += 1;
                    *refused_profiles
                        .entry(format!("style{style}/look{look}: {e:#}"))
                        .or_default() += 1;
                    refused_clusters.push(serde_json::json!({"tile":tile,"wall":w.id,"style":style,"look":look,"packed":packed,"bounds":w.bounds,"normal":w.normal,"parents":w.parents,"reason":format!("{e:#}")}));
                    continue;
                }
            };
            let mut resolved =
                labels.resolve(w, prepared.facade.complete(), |x, y| p.world.ground(x, y))?;
            let offers = resolved.streets.len();
            let (caption_bytes, caption_work) = block(close::captions::resolve(
                &disk,
                &index,
                prepared.facade.complete(),
                &mut resolved,
            ))?;
            let mut missing = 0;
            let mut required = 0;
            for house in &resolved.houses {
                for text in [&house.cp, &house.co] {
                    if text.is_empty() {
                        continue;
                    }
                    required += 1;
                    requests.insert(("house".into(), text.clone()));
                    let hash = sop_world::asset_hash::sha256(format!("house\0{text}").as_bytes());
                    let key = hash.iter().map(|b| format!("{b:02x}")).collect::<String>();
                    missing += usize::from(
                        !disk
                            .0
                            .join(format!("native-frontage-art/{key}.json"))
                            .is_file(),
                    );
                }
            }
            let mut missing_street=0;
            for street in &resolved.streets {
                let text=street.name.to_uppercase()+"\n"+&street.caption.as_ref().unwrap().to_uppercase();
                let hash=hex(sop_world::asset_hash::sha256(format!("street\0{text}").as_bytes()));
                missing_street+=usize::from(!disk.0.join(format!("native-frontage-art/{hash}.json")).is_file());
                requests.insert((
                    "street".into(),
                    street.name.to_uppercase()
                        + "\n"
                        + &street.caption.as_ref().unwrap().to_uppercase(),
                ));
            }
            let complete = if args.iter().any(|a| a == "--complete")
                && (!args.iter().any(|a| a == "--positive-only") || !resolved.streets.is_empty())
            {
                match block(close::prepare_complete_bounded(
                    source.clone(),
                    prepared.key.clone(),
                    &p.world,
                    &disk,
                    &|| false,
                    p.ground_world_pin_bytes(),
                )) {
                    Ok(c) => {
                        serde_json::json!({"ready":true,"peak_bytes":c.peak_bytes,"retained_bytes":c.retained_bytes,"work":c.work,"street_labels":c.labels.streets.len()})
                    }
                    Err(e) => serde_json::json!({"ready":false,"error":format!("{e:#}")}),
                }
            } else {
                serde_json::Value::Null
            };
            rows.push(serde_json::json!({"tile":tile,"wall":w.id,"parents":w.parents,"style":style,"look":look,"bounds":w.bounds,"normal":w.normal,"complete":complete,"street_offers":offers,"caption_bytes":caption_bytes,"caption_work":caption_work,"required_house_artworks":required,"missing_house_artworks":missing,"required_street_artworks":resolved.streets.len(),"missing_street_artworks":missing_street,"houses":resolved.houses.iter().map(|h|serde_json::json!({"cp":h.cp,"co":h.co,"mount":h.mount})).collect::<Vec<_>>(),"streets":resolved.streets.iter().map(|s|serde_json::json!({"name":s.name,"caption":s.caption,"key":s.key,"distance":s.distance,"mount":s.mount,"at":prepared.facade.complete().plate_mounts()[s.mount]})).collect::<Vec<_>>(),"memorial_mounts":prepared.facade.complete().plaque_mounts(),"primary_triangles":prepared.facade.triangle_counts(),"work":prepared.work,"peak_bytes":prepared.peak_bytes}));
        }
    }
    let result = serde_json::json!({"area":index.area,"version":2,"source_index_sha256":hex(sop_world::asset_hash::sha256(&index_raw)),"source_tiles":tiles,"source_receipts":provenance,"all_indexed":args.iter().any(|a|a=="--all"),"refused_profiles":refused_profiles,"refused_clusters":refused_clusters,"supported_clusters":rows.len(),"primary_refusals":failures,"missing_house_clusters":rows.iter().filter(|r|r["missing_house_artworks"].as_u64().unwrap()>0).count(),"missing_street_clusters":rows.iter().filter(|r|r["missing_street_artworks"].as_u64().unwrap()>0).count(),"street_clusters":rows.iter().filter(|r|!r["streets"].as_array().unwrap().is_empty()).count(),"memorial_clusters":rows.iter().filter(|r|!r["memorial_mounts"].as_array().unwrap().is_empty()).count(),"requests":requests.iter().map(|(role,text)|serde_json::json!({"role":role,"text":text})).collect::<Vec<_>>(),"clusters":rows});
    let report=serde_json::to_vec_pretty(&result)?;
    std::fs::write(&args[2], &report)?;
    if let Some(path)=args.iter().find_map(|a|a.strip_prefix("--requests=")){
        anyhow::ensure!(path!=args[2],"requests must not overwrite the actual inventory");
        let request=serde_json::json!({"version":2,"source_index_sha256":result["source_index_sha256"],"inventory_sha256":hex(sop_world::asset_hash::sha256(&report)),"source_tile_count":tiles.len(),"all_indexed":result["all_indexed"],"requests":result["requests"]});
        let request=serde_json::to_vec(&request)?;
        anyhow::ensure!(request.len()<=2*1024*1024&&requests.len()<=8192,"actual resolved artwork request bound; inventory remains required");
        std::fs::write(path,request)?;
    }
    println!(
        "{}",
        serde_json::json!({"supported_clusters":result["supported_clusters"],"primary_refusals":result["primary_refusals"],"missing_house_clusters":result["missing_house_clusters"],"street_clusters":result["street_clusters"],"memorial_clusters":result["memorial_clusters"],"output":args[2]})
    );
    Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn all_selection_uses_actual_index_order_and_rejects_mixed_unknown_duplicate_tiles(){
        let index=MapIndex::decode(include_bytes!("../../../tests/fixtures/ujezd/index.json")).unwrap();
        let all=selected_tiles(&index,&["--all".into(),"--complete".into()]).unwrap();
        assert_eq!(all,index.tile_ids().map(|t|format!("{}_{}",t.0,t.1)).collect::<Vec<_>>());
        assert!(!all.is_empty());assert!(selected_tiles(&index,&["--all".into(),all[0].clone()]).is_err());
        assert!(selected_tiles(&index,&[all[0].clone(),all[0].clone()]).is_err());
        assert!(selected_tiles(&index,&["-1_-1".into()]).is_err());assert!(selected_tiles(&index,&["--complete".into()]).is_err());
    }
}
