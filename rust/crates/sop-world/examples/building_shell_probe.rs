//! Five actual route tiles, CPU only: source placement and admission, not GPU qualification.
use sop_world::{AssetSource, MapIndex, building_shell, streaming::TileId, tile_job::TileBytes};
use std::{
    future::Future,
    path::PathBuf,
    sync::Arc,
    task::{Context, Poll, Wake, Waker},
};
struct Disk(PathBuf);
impl AssetSource for Disk {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
}
struct Noop;
impl Wake for Noop {
    fn wake(self: Arc<Self>) {}
}
fn block<T>(f: impl Future<Output = T>) -> T {
    let w = Waker::from(Arc::new(Noop));
    let mut cx = Context::from_waker(&w);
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
        let tile = if args.iter().any(|a| a == "--r1") {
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
        let raw = sop_world::unpack(&block(disk.read(&format!(
            "tiles/{key}.ipr.bin{}",
            if index.gzip { ".gz" } else { "" }
        )))?)?;
        let started = std::time::Instant::now();
        let prepared = building_shell::prepare(&tile.world, &inputs, &raw, &[])?;
        println!(
            "{}",
            serde_json::json!({"tile":key,"stats":prepared.stats,"installed":receipt.stats,"r1":args.iter().any(|a|a=="--r1"),"ms":started.elapsed().as_millis(),"world_bytes":tile.cpu_budget_bytes,"chunks":prepared.chunks.len(),"input_encoded":tile.encoded_bytes,"owner":prepared.owns(&index)})
        );
    }
    Ok(())
}
