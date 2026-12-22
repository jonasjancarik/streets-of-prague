//! What the detailed fronts of a real street weigh, and that none is too big.
use super::*;
use crate::{AssetSource, building_shell, streaming::{Ticket, TileId}};
use std::path::PathBuf;

struct Files {
    data: PathBuf,
    public: PathBuf,
}
impl AssetSource for Files {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        let data = self.data.join(p);
        std::fs::read(if data.exists() { data } else { self.public.join(p) }).with_context(|| format!("no file {p}"))
    }
    async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
        if self.data.join(p).exists() || self.public.join(p).exists() { self.read(p).await.map(Some) } else { Ok(None) }
    }
}
fn ready<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) {
        std::task::Poll::Ready(v) => v,
        std::task::Poll::Pending => panic!("files are read at once"),
    }
}
/// `SOP_FRONTS=lat,lon,metres` measures another place.
#[test]
#[ignore = "needs the map of Prague"]
fn fronts_of_a_real_street_fit() -> Result<()> {
    let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let files = Files { data: public.join("data/praha_now"), public };
    let index = Arc::new(crate::MapIndex::decode(&ready(files.read("index.json"))?)?);
    let place = std::env::var("SOP_FRONTS").unwrap_or("50.0924,14.4495,70".into());
    let place = place.split(',').map(|v| v.parse::<f64>()).collect::<std::result::Result<Vec<_>, _>>()?;
    let [x, y] = index.projection()?.to_local(place[1], place[0])?;
    let mut rows = Vec::new();
    let tiles: std::collections::BTreeSet<_> = [-1., 0., 1.]
        .into_iter()
        .flat_map(|i| [-1., 0., 1.].map(|j| [x + i * place[2], y + j * place[2]]))
        .map(|[x, y]| [0, 1].map(|k| ((if k == 0 { x } else { y } + index.origin[k]) / index.tile).floor() as i32))
        .collect();
    for [tx, ty] in tiles {
        let id = TileId(tx as _, ty as _);
        let tile = ready(crate::tile_job::TileBytes::fetch(&files, &index, id))?.with_source_ground().build(index.clone())?;
        let input = ready(building_shell::Inputs::fetch(&files, &index, id))?;
        let raw = crate::unpack(&ready(files.read(&format!("tiles/{tx}_{ty}.ipr.bin.gz")))?)?;
        let shell = building_shell::prepare(&tile.world, &input, &raw, &[])?;
        let source = shell.close.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?.clone();
        let eye = [x, tile.world.ground(x, y) + 1.75, -y];
        for wall in &source.walls {
            if wall.distance(eye).is_none_or(|d| d > place[2]) {
                continue;
            }
            let key = Key { ticket: Ticket { tile: id, generation: 1 }, wall: wall.id, generation: 1, digest: source.digest };
            let f = wall.input[0].facade;
            let style = f[3].floor() as usize;
            let head = format!("{tx}_{ty}/{} style {style} look {} width {:.0} set {}", wall.id, ((f[3].fract() * 32768.) as usize) % 16, f[2] % 1024., geometry::authored(f64::from(f[3])));
            match ready(prepare_complete(source.clone(), key.clone(), &tile.world, &files, &|| false)) {
                Ok(c) => {
                    let face = c.primary.facade.complete();
                    let ground = tables().f_ground[style] as f32;
                    let storey = tables().f_storey[style] as f32;
                    let mut floors = [0; 9];
                    let mut kinds = BTreeMap::<i32, usize>::new();
                    for (f, d) in face.facades().iter().zip(face.details()) {
                        floors[if f[1] < ground { 0 } else { (((f[1] - ground) / storey) as usize + 1).min(8) }] += 1;
                        *kinds.entry(d[2] as i32).or_default() += 1;
                    }
                    rows.push((c.peak_bytes, format!("{:.1} MB {:?} {head}: {} vertices, floors {floors:?}, kinds {kinds:?}", c.peak_bytes as f64 / 1048576., c.primary.cut, face.positions().len())));
                }
                Err(e) if e.downcast_ref::<SourceNone>().is_some() => {}
                // The street artwork is generated on each machine and may not be here.
                Err(e) if format!("{e:#}").contains("no file") => match prepare(source.clone(), key) {
                    Ok(p) => rows.push((p.peak_bytes, format!("{:.1} MB {:?} {head}, without its signs ({e:#}): {} vertices", p.peak_bytes as f64 / 1048576., p.cut, p.facade.complete().positions().len()))),
                    Err(e) => rows.push((usize::MAX, format!("FAILED {head}: {e:#}"))),
                },
                Err(e) => rows.push((usize::MAX, format!("FAILED {head}: {e:#}"))),
            }
        }
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r.0));
    let failed = rows.iter().filter(|r| r.0 == usize::MAX).count();
    let mean = rows.iter().filter(|r| r.0 < usize::MAX).map(|r| r.0).sum::<usize>() / (rows.len() - failed).max(1);
    println!("{} fronts, mean {:.1} MB, {failed} failed", rows.len(), mean as f64 / 1048576.);
    for (_, line) in rows.iter().take(14) {
        println!("{line}");
    }
    ensure!(failed == 0, "{failed} fronts do not fit");
    Ok(())
}
