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
fn main() -> anyhow::Result<()> {
    let args = std::env::args().collect::<Vec<_>>();
    anyhow::ensure!(args.len() >= 4, "DATA OUTPUT TILE...");
    let disk = Disk(PathBuf::from(&args[1]));
    let index = Arc::new(MapIndex::decode(&block(disk.read("index.json"))?)?);
    let mut rows = Vec::new();
    let mut failures = BTreeMap::<String, usize>::new();
    let mut refused_profiles = BTreeMap::<String, usize>::new();
    let mut refused_clusters = Vec::new();
    let mut requests = BTreeSet::<(String, String)>::new();
    for tile in args[3..].iter().filter(|a| !a.starts_with("--")) {
        let (i, j) = tile.split_once('_').unwrap();
        let id = TileId(i.parse()?, j.parse()?);
        let mut bytes = block(TileBytes::fetch(&disk, &index, id))?;
        block(bytes.fetch_shell(&disk, &index, building_shell::Request::Requested));
        let p = bytes.build_r1(index.clone(), None, None, || false)?;
        let source = p
            .shell
            .as_ref()
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .as_ref()
            .unwrap()
            .close
            .as_ref()
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let labels = block(close::labels::Inputs::fetch(&disk, &index, id))?;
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
            for street in &resolved.streets {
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
            rows.push(serde_json::json!({"tile":tile,"wall":w.id,"parents":w.parents,"style":style,"look":look,"bounds":w.bounds,"normal":w.normal,"complete":complete,"street_offers":offers,"caption_bytes":caption_bytes,"caption_work":caption_work,"required_house_artworks":required,"missing_house_artworks":missing,"houses":resolved.houses.iter().map(|h|serde_json::json!({"cp":h.cp,"co":h.co,"mount":h.mount})).collect::<Vec<_>>(),"streets":resolved.streets.iter().map(|s|serde_json::json!({"name":s.name,"caption":s.caption,"key":s.key,"distance":s.distance,"mount":s.mount,"at":prepared.facade.complete().plate_mounts()[s.mount]})).collect::<Vec<_>>(),"memorial_mounts":prepared.facade.complete().plaque_mounts(),"primary_triangles":prepared.facade.triangle_counts(),"work":prepared.work,"peak_bytes":prepared.peak_bytes}));
        }
    }
    let result = serde_json::json!({"area":index.area,"source_tiles":&args[3..],"refused_profiles":refused_profiles,"refused_clusters":refused_clusters,"supported_clusters":rows.len(),"primary_refusals":failures,"missing_house_clusters":rows.iter().filter(|r|r["missing_house_artworks"].as_u64().unwrap()>0).count(),"street_clusters":rows.iter().filter(|r|!r["streets"].as_array().unwrap().is_empty()).count(),"memorial_clusters":rows.iter().filter(|r|!r["memorial_mounts"].as_array().unwrap().is_empty()).count(),"requests":requests.iter().map(|(role,text)|serde_json::json!({"role":role,"text":text})).collect::<Vec<_>>(),"clusters":rows});
    std::fs::write(&args[2], serde_json::to_vec_pretty(&result)?)?;
    println!(
        "{}",
        serde_json::json!({"supported_clusters":result["supported_clusters"],"primary_refusals":result["primary_refusals"],"missing_house_clusters":result["missing_house_clusters"],"street_clusters":result["street_clusters"],"memorial_clusters":result["memorial_clusters"],"output":args[2]})
    );
    Ok(())
}
