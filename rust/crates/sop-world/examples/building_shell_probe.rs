//! Five actual route tiles, CPU only: source placement and admission, not GPU qualification.
use sop_world::{AssetSource, MapIndex, building_shell, streaming::TileId, tile_job::TileBytes};
use std::{
    future::Future,
    path::PathBuf,
    sync::Arc,
    task::{Context, Poll, Waker},
};
struct Disk(PathBuf);
impl AssetSource for Disk {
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
    let args: Vec<_> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 3, "DATA TILE...");
    let disk = Disk(PathBuf::from(&args[1]));
    let index = Arc::new(MapIndex::decode(&block(disk.read("index.json"))?)?);
    for key in args[2..].iter().filter(|a| !a.starts_with("--")) {
        let (i, j) = key.split_once('_').unwrap();
        let id = TileId(i.parse()?, j.parse()?);
        let inputs = block(building_shell::Inputs::fetch(&disk, &index, id))?;
        let mut bytes = block(TileBytes::fetch(&disk, &index, id))?;
        block(bytes.fetch_shell(&disk, &index, building_shell::Request::Requested));
        let mut tile = if args.iter().any(|a| a == "--r1") {
            bytes.build_r1(index.clone(), None, None, || false)?
        } else {
            bytes.build(index.clone())?
        };
        let receipt = tile
            .shell
            .as_ref()
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .as_ref()
            .expect("actual shell requested");
        anyhow::ensure!(receipt.owns(&index), "actual installed shell owner");
        if args.iter().any(|a|a=="--close"){
            let source=receipt.close.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?;
            for wall in &source.walls {
                if !wall.parents.contains(&2188){continue;}
                let key=sop_world::building_close::Key{ticket:sop_world::streaming::Ticket{tile:id,generation:1},wall:wall.id,generation:1,digest:source.digest};
                let p=sop_world::building_close::prepare(source.clone(),key)?;
                let flights=p.flights(&tile.world)?;
                let labels=block(sop_world::building_close::labels::Inputs::fetch(&disk,&index,id))?;
                let resolved=labels.resolve(wall,p.facade.complete(),|x,y|tile.world.ground(x,y))?;
                let ready=block(sop_world::building_close::prepare_complete_bounded(source.clone(),p.key.clone(),&tile.world,&disk,&||false,tile.ground_world_pin_bytes()))?;
                let mask=sop_world::building_close::masked_indices(source,&tile.facade_chunks,&[wall.id])?;let bases=tile.facade_chunks.iter().filter(|c|c.family==sop_world::facade_route::FacadeFamily::Shell).collect::<Vec<_>>();let mut changed=0;for m in &mask{for(t,(before,after))in bases[m.shell].geometry.indices.as_chunks::<3>().0.iter().zip(m.indices.as_chunks::<3>().0).enumerate(){let selected=wall.links.iter().any(|l|l.chunk==m.shell&&t*3>=l.first&&t*3<l.first+l.count);anyhow::ensure!(if selected{after==&[before[0];3]}else{before==after},"exact parent all-or-fallback mask");changed+=usize::from(selected);}}anyhow::ensure!(changed>0,"actual parent mask absent");for f in &ready.flights{for tri in f.triangles(){let p=tri.map(|i|glam::DVec3::from_array(f.vertices()[i as usize]));anyhow::ensure!((p[1]-p[0]).cross(p[2]-p[0]).length_squared()>=1e-14,"Source step degenerate face");}let[a,b,c,d,ox,oz,_,_]=f.authored();anyhow::ensure!(f.contains((a+c+ox)*0.5,-(b+d+oz)*0.5),"actual map/render axes in Source flight");}
                println!("{}",serde_json::json!({"complete_wall":wall.id,"retained_bytes":ready.retained_bytes,"peak_bytes":ready.peak_bytes,"input_pin_bytes":ready.input_pin_bytes,"work":ready.work,"families":ready.chunks.len(),"all_primary_triangles":ready.primary.facade.triangle_counts(),"flight_count":ready.flights.len(),"real_house_labels":ready.labels.houses.len(),"real_street_labels":ready.labels.streets.len()}));
                tile.close=Arc::new(vec![Arc::new(ready)]);let ticket=sop_world::streaming::Ticket{tile:id,generation:1};let limits=sop_world::facade_shade::Limits::default();let shade_source=sop_world::facade_shade::Source::from_tile(ticket,&tile,limits,&||false)?;anyhow::ensure!(shade_source.needed_tiles()==[id],"actual bounded OBUV ground cohort");let ground=sop_world::facade_shade::Ground::from_tile(ticket,&tile)?;let shade=sop_world::facade_shade::prepare(&shade_source,&[ground],limits,&||false)?;anyhow::ensure!(!shade.indices().is_empty()&&shade_source.matches(&tile),"actual retained close shade owner/output");println!("{}",serde_json::json!({"close_contact_shade_vertices":shade.vertices().len(),"close_contact_shade_faces":shade.indices().len()/3,"close_contact_shade_work":shade.work,"close_contact_shade_bytes":shade.retained_bytes()}));
                println!("{}",serde_json::json!({"flights":flights.iter().map(|f|serde_json::json!({"vertices":f.vertices().len(),"triangles":f.triangles().len(),"bytes":f.retained_bytes(),"authored_f64":f.authored(),"current_world":f.owns_world(&tile.world)})).collect::<Vec<_>>(),"label_input_bytes":labels.bytes,"house_labels":resolved.houses.iter().map(|h|serde_json::json!({"mount":h.mount,"cp":h.cp,"co":h.co})).collect::<Vec<_>>(),"street_labels":resolved.streets.iter().map(|s|serde_json::json!({"mount":s.mount,"name":s.name,"key":s.key})).collect::<Vec<_>>()}));
                println!("{}",serde_json::json!({"tile":id,"wall":wall.id,"parents":wall.parents,"source_bytes":source.bytes,"triangles":p.facade.triangle_counts(),"vertices":p.facade.complete().input().position.len()/3,"steps":p.steps.iter().map(|s|s.authored).collect::<Vec<_>>(),"doors":p.facade.complete().door_plates(),"plates":p.facade.complete().plate_mounts(),"work":p.work,"peak_bytes":p.peak_bytes}));
            }
        }
        let raw = sop_world::unpack(&block(disk.read(&format!(
            "tiles/{key}.ipr.bin{}",
            if index.gzip { ".gz" } else { "" }
        )))?)?;
        let started = std::time::Instant::now();
        let prepared = building_shell::prepare(&tile.world, &inputs, &raw, &[])?;
        println!(
            "{}",
            serde_json::json!({"tile":key,"stats":prepared.stats,"installed":receipt.stats,"close_source":receipt.close_status(),"r1":args.iter().any(|a|a=="--r1"),"ms":started.elapsed().as_millis(),"world_bytes":tile.cpu_budget_bytes,"chunks":prepared.chunks.len(),"input_encoded":tile.encoded_bytes,"owner":prepared.owns(&index)})
        );
    }
    Ok(())
}
