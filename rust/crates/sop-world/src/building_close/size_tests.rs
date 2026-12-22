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
        // Traffic signs come from a bank of their own and stand on no wall.
        if p != "traffic-signs.json" && self.data.join(p).exists() || p != "traffic-signs.json" && self.public.join(p).exists() { self.read(p).await.map(Some) } else { Ok(None) }
    }
}
fn ready<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) {
        std::task::Poll::Ready(v) => v,
        std::task::Poll::Pending => panic!("files are read at once"),
    }
}
/// Vertices by floor and by surface, and the panes of the ground floor by surface and code.
fn parts(face: &crate::building_stone::CompleteFacade, style: usize) -> String {
    let [ground, storey] = [tables().f_ground[style] as f32, tables().f_storey[style] as f32];
    let mut floors = [0; 9];
    let mut kinds = BTreeMap::<i32, usize>::new();
    let mut panes = BTreeMap::<(i32, i32), usize>::new();
    for (f, d) in face.facades().iter().zip(face.details()) {
        let kind = d[2] as i32;
        floors[if f[1] < ground { 0 } else { (((f[1] - ground) / storey) as usize + 1).min(8) }] += 1;
        *kinds.entry(kind).or_default() += 1;
        if f[1] < ground && f[1] > 0.5 && matches!(kind, 1 | 7 | 9 | 16) {
            *panes.entry((kind, d[3].floor() as i32)).or_default() += 1;
        }
    }
    format!("{} vertices, floors {floors:?}, kinds {kinds:?}, panes {panes:?}", face.positions().len())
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
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let mut rows = Vec::new();
    let tiles: std::collections::BTreeSet<_> = [-1., 0., 1.]
        .into_iter()
        .flat_map(|i| [-1., 0., 1.].map(|j| [x + i * place[2], y + j * place[2]]))
        .map(|[x, y]| [0, 1].map(|k| ((if k == 0 { x } else { y } + index.origin[k]) / index.tile).floor() as i32))
        .collect();
    for [tx, ty] in tiles {
        let id = TileId(tx as _, ty as _);
        let mut bytes = ready(crate::tile_job::TileBytes::fetch(&files, &index, id))?;
        ready(bytes.fetch_shell(&files, &index, building_shell::Request::Requested));
        let tile = bytes
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_worker_budget(crate::tile_job::physics_budget::WorkerBudget::Generated)
            .build_r1(index.clone(), Some(sources.clone()), None, || false)?;
        let shell = tile.shell.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?.as_ref().context("no building shell")?;
        let source = shell.close.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?.clone();
        let eye = [x, tile.world.ground(x, y) + 1.75, -y];
        for wall in &source.walls {
            if wall.distance(eye).is_none_or(|d| d > place[2]) {
                continue;
            }
            let key = Key { ticket: Ticket { tile: id, generation: 1 }, wall: wall.id, generation: 1, digest: source.digest };
            let f = wall.input[0].facade;
            let style = f[3].floor() as usize;
            let away = wall.distance(eye).unwrap_or(0.);
            let head = format!("{away:.0} m off, {tx}_{ty}/{} style {style} look {} width {:.0} set {}", wall.id, ((f[3].fract() * 32768.) as usize) % 16, f[2] % 1024., geometry::authored(f64::from(f[3])));
            match ready(prepare_complete(source.clone(), key.clone(), &tile.world, &files, &|| false)) {
                Ok(c) => rows.push((c.peak_bytes, format!("{:.1} MB {:?} {head}: {}", c.peak_bytes as f64 / 1048576., c.primary.cut, parts(c.primary.facade.complete(), style)))),
                Err(e) if e.downcast_ref::<SourceNone>().is_some() => println!("NONE {head}"),
                // The street artwork is generated on each machine and may not be here.
                Err(e) if format!("{e:#}").contains("no file") => match prepare(source.clone(), key) {
                    Ok(p) => rows.push((p.peak_bytes, format!("{:.1} MB {:?} {head}, without its signs: {}", p.peak_bytes as f64 / 1048576., p.cut, parts(p.facade.complete(), style)))),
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
/// A front too rich for its memory gets lighter step by step, and is never refused.
#[test]
fn a_very_long_wall_always_fits() {
    let index = Arc::new(crate::MapIndex::decode(include_bytes!("../../../../tests/fixtures/ujezd/index.json")).unwrap());
    // Old plain and rich tenements, and a panel block.
    for (style, look, floors, part) in [(0, 0, 7, 0.7), (0, 7, 5, 0.7), (0, 7, 7, 0.93), (1, 1, 5, 0.7), (2, 2, 7, 0.7), (3, 0, 12, 0.7), (3, 3, 12, 0.7), (3, 10, 12, 0.7)] {
        let facade = style as f32 + ((512 * 5 + look) as f32 + part) / 32768.;
        let bay = tables().f_bay[style] as f32;
        for bays in [6., 34., 100.] {
            let (w, h) = (bay * bays, (tables().f_ground[style] + tables().f_storey[style] * floors as f64) as f32);
            let corner = |x: f32, y: f32| InputVertex {
                vertex: Vertex { position: [x, y, 0.], normal: [0., 0., 1.], color: [0.5; 3], uv: [0.; 2] },
                facade: [x, y, w + floors as f32 * 1024., facade],
                sky: 1.,
            };
            let input = [[0., 0.], [w, 0.], [w, h], [0., 0.], [w, h], [0., h]].map(|p| corner(p[0], p[1])).to_vec();
            let wall = Wall {
                id: 7,
                parents: vec![0, 1],
                input,
                links: Vec::new(),
                bounds: [[0., 0., 0.], [w, h, 0.]],
                normal: [0., 0., 1.],
                shops: Vec::new(),
                plaques: Vec::new(),
            };
            let tile = TileId(0, 0);
            let source = Arc::new(Source::new(&index, tile, [7; 32], vec![wall]).unwrap());
            let key = Key { ticket: Ticket { tile, generation: 1 }, wall: 7, generation: 1, digest: [7; 32] };
            let mut cuts = Vec::new();
            let full = geometry::prepare_fitting(source.clone(), key.clone(), PREPARATION_BYTES, &|| false).unwrap();
            for limit in if bays < 40. { [64, 32, 20] } else { [64; 3] } {
                let p = geometry::prepare_fitting(source.clone(), key.clone(), limit * 1024 * 1024, &|| false)
                    .unwrap_or_else(|e| panic!("style {style}, {bays} bays, {limit} MB: {e:#}"));
                assert!(p.peak_bytes <= limit * 1024 * 1024);
                cuts.push(p.cut);
            }
            assert!(cuts.is_sorted(), "less memory never gives more detail");
            println!("LONG style {style} look {look}, {bays} bays, {floors} floors: {:.1} MB in full, {cuts:?}", full.peak_bytes as f64 / 1048576.);
        }
    }
}
