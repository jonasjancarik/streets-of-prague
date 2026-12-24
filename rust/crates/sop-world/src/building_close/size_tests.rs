//! What the detailed fronts of a real street weigh, and that none is too big.
use crate::street_vegetation::grass;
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
/// Every wall near a place, with its tile.
fn walls_near(place: [f64; 3], mut each: impl FnMut(&crate::bounded::World, &Wall)) -> Result<()> {
    source_near(place, |world, _, wall, _| each(world, wall))
}
/// The map, once for many tiles.
struct City {
    files: Files,
    index: Arc<crate::MapIndex>,
    sources: Arc<crate::tile_sources::TileSources>,
}
fn tile_near(place: [f64; 3]) -> Result<(crate::tile_job::PreparedTile, [f64; 2])> {
    let city = City::open()?;
    let [x, y] = city.index.projection()?.to_local(place[1], place[0])?;
    let index = &city.index;
    let id = TileId(((x + index.origin[0]) / index.tile).floor() as _, ((y + index.origin[1]) / index.tile).floor() as _);
    Ok((city.tile(id)?, [x, y]))
}
impl City {
    fn open() -> Result<Self> {
        let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
        let files = Files { data: public.join("data/praha_now"), public };
        let index = Arc::new(crate::MapIndex::decode(&ready(files.read("index.json"))?)?);
        let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
        Ok(Self { files, index, sources })
    }
    fn tile(&self, id: TileId) -> Result<crate::tile_job::PreparedTile> {
        let Self { files, index, sources } = self;
        let mut bytes = ready(crate::tile_job::TileBytes::fetch(files, index, id))?;
        ready(bytes.fetch_shell(files, index, building_shell::Request::Requested));
        let tile = bytes
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_worker_budget(crate::tile_job::physics_budget::WorkerBudget::Generated)
            .build_r1(index.clone(), Some(sources.clone()), None, || false)?;
        // The renderer ends the game over a wall style it doesn't know (sop-render, pages.rs).
        use crate::facade_route::FacadeFamily::{FlatEquipment, OsmBuilding, Shell};
        for c in tile.facade_chunks.iter() {
            let known: fn(f32) -> bool = match c.family {
                Shell => building_shell::drawn,
                OsmBuilding | FlatEquipment => |w| (0. ..14.).contains(&w),
                _ => continue,
            };
            assert!(c.geometry.attributes.iter().all(|a| known(a.facade[3])), "{:?} has an unknown wall style", c.family);
        }
        Ok(tile)
    }
}
fn source_near(place: [f64; 3], mut each: impl FnMut(&crate::bounded::World, &Arc<Source>, &Wall, [f64; 2])) -> Result<()> {
    let (tile, [x, y]) = tile_near(place)?;
    let shell = tile.shell.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?.as_ref().context("no building shell")?;
    let source = shell.close.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?.clone();
    for wall in &source.walls {
        if (f64::from(wall.bounds[0][0]) - x).hypot(f64::from(wall.bounds[0][2]) + y) < place[2] {
            each(&tile.world, &source, wall, [x, y]);
        }
    }
    Ok(())
}
/// The shade along the walls round a place, laid over the ground as the game does it. A tile
/// whose shade doesn't fit keeps all its fronts flat. `SOP_FRONTS=lat,lon,metres`.
#[test]
#[ignore = "needs the map of Prague"]
fn wall_shade_fits() -> Result<()> {
    use crate::facade_shade::{Ground, Limits, Source as Shade, prepare_shade_sliced};
    let place = std::env::var("SOP_FRONTS").unwrap_or("50.071798,14.409302,60".into());
    let place = place.split(',').map(|v| v.parse::<f64>()).collect::<std::result::Result<Vec<_>, _>>()?;
    let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let files = Files { data: std::env::var_os("SOP_ACTUAL_PRAHA").map_or_else(|| public.join("data/praha_now"), PathBuf::from), public };
    let index = Arc::new(crate::MapIndex::decode(&ready(files.read("index.json"))?)?);
    let [x, y] = index.projection()?.to_local(place[1], place[0])?;
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let id = TileId(((x + index.origin[0]) / index.tile).floor() as _, ((y + index.origin[1]) / index.tile).floor() as _);
    let mut bytes = ready(crate::tile_job::TileBytes::fetch(&files, &index, id))?;
    ready(bytes.fetch_shell(&files, &index, building_shell::Request::Requested));
    bytes = bytes.with_ground_relief_request(crate::ground_relief::Request::Requested);
    ready(bytes.fetch_ground_relief(&files, &index));
    let mut tile = bytes.with_source_ground().with_standing_request(crate::standing_trees::Request::Requested).with_land_use_request(crate::land_use::Request::Requested).with_mapped_fences_request(crate::mapped_fences::Request::Requested).with_static_tram_request(crate::static_tram::Request::Requested).with_ground_work(crate::ground_work::Profile::NativeFullCityCache49).build_r1(index.clone(), Some(sources), None, || false)?;
    let shell = tile.shell.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?.as_ref().context("no building shell")?;
    let source = shell.close.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?.clone();
    let ticket = Ticket { tile: id, generation: 1 };
    let mut close = Vec::new();
    for wall in &source.walls {
        if (f64::from(wall.bounds[0][0]) - x).hypot(f64::from(wall.bounds[0][2]) + y) < place[2] {
            let key = Key { ticket, wall: wall.id, generation: 1, digest: source.digest };
            if let Ok(done) = ready(prepare_complete(source.clone(), key, &tile.world, &files, &|| false)) {
                close.push(Arc::new(done));
            }
        }
    }

    let far = |c: &Arc<Complete>| source.walls.iter().find(|w| w.id == c.primary.key.wall).map_or(f64::INFINITY, |w| (f64::from(w.bounds[0][0]) - x).hypot(f64::from(w.bounds[0][2]) + y));
    close.sort_by(|a, b| far(a).total_cmp(&far(b)));
    let all = close.clone();
    let mut laid = Vec::new();
    let grounds = tile.chunks.clone();
    let mut run = |walls: Vec<Arc<Complete>>| -> Result<_> {
        tile.close = Arc::new(walls);
        let shade = Shade::from_tile(ticket, &tile, Limits::default(), &|| false)?;
        let ground = Ground::from_tile_with_source_proof(ticket, &tile)?;
        Ok(prepare_shade_sliced(&shade, &[ground], &|| false, &|_| {})?)
    };
    let one = std::env::var("SOP_WALL").ok().and_then(|v| v.parse::<u32>().ok());
    for c in all.iter().filter(|c| one == Some(c.primary.key.wall as u32)) {
        for t in c.primary.facade.complete().foot_shades() {
            let near = |k: usize| t.iter().fold([f32::INFINITY, f32::NEG_INFINITY], |b, p| [b[0].min(p[k]), b[1].max(p[k])]);
            let (bx, bz) = (near(0), near(2));
            let mut n = BTreeMap::<String, (usize, f32)>::new();
            for g in grounds.iter() {
                for i in g.indices.chunks_exact(3) {
                    let p = i.iter().map(|&i| g.vertices[i as usize].position).collect::<Vec<_>>();
                    let hit = |k: usize, b: [f32; 2]| p.iter().any(|p| p[k] >= b[0]) && p.iter().any(|p| p[k] <= b[1]);
                    if hit(0, bx) && hit(2, bz) {
                        let e = n.entry(format!("{:?} two {} normal {:.1}", g.role, g.double_sided, g.vertices[i[0] as usize].normal[1])).or_default();
                        e.0 += 1;
                        e.1 += ((p[1][0] - p[0][0]) * (p[2][2] - p[0][2]) - (p[1][2] - p[0][2]) * (p[2][0] - p[0][0])).abs() * 0.5;
                    }
                }
            }
            println!("  {t:?}\n    {n:?}");
        }
    }
    for c in &all {
        let faces = c.primary.facade.complete().foot_shades();
        let size = |t: &[[f32; 4]; 3]| { let [a, b, c] = t.map(|p| [p[0], p[2]]); ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() * 0.5 };
        let area = faces.iter().map(size).sum::<f32>();
        match run(vec![c.clone()]) {
            Ok(p) => { laid.push(c.clone()); println!("wall {}: {} faces of {area:.0} m2, {} vertices {} indices", c.primary.key.wall, faces.len(), p.vertices().len(), p.indices().len()) }
            Err(e) => println!("wall {}: {} faces of {area:.0} m2, {e}", c.primary.key.wall, faces.len()),
        }
    }
    // As many as the game ever shows in detail.
    laid.truncate(MAX_SOURCE_WALLS);
    let n = laid.len();
    println!("{n} walls: {} vertices", run(laid)?.vertices().len());
    Ok(())
}
/// How doors, windows and shops of the ground floor meet the pavement outside them.
#[test]
#[ignore = "needs the map of Prague"]
fn openings_and_the_ground_outside() -> Result<()> {
    let places = [
        ("Karlin, flat", 50.0924, 14.4495), ("Nusle", 50.0627, 14.4405), ("Zizkov", 50.0845, 14.4530), ("Vinohrady", 50.0755, 14.4420),
        ("Mala Strana", 50.0885, 14.3985), ("Smichov", 50.0700, 14.4000), ("Vrsovice", 50.0690, 14.4560), ("Letna", 50.0990, 14.4250),
        ("Brevnov", 50.0850, 14.3600), ("Haje", 50.0320, 14.5270), ("Hanspaulka", 50.1060, 14.3800), ("Old Town", 50.0870, 14.4210),
    ];
    // A third of them at a time: SOP_PART=0..2.
    let part = std::env::var("SOP_PART").ok().and_then(|v| v.parse::<usize>().ok());
    for (_, (name, lat, lon)) in places.into_iter().enumerate().filter(|(i, _)| part.is_none_or(|p| i % 3 == p)) {
        let mut drops = Vec::new();
        let (mut walls, mut uneven) = (0, 0);
        let mut n = [0usize; 14];
        let mut lifted = Vec::new();
        walls_near([lat, lon, 350.], |world, w| {
            let a = w.input[0].facade;
            let (style, width) = (a[3].floor() as usize, f64::from(a[2] % 1024.));
            if style > 4 || width < 3. {
                return;
            }
            let base = |v: &InputVertex| v.vertex.position[1] - v.facade[1];
            let datum = base(&w.input[0]);
            if w.input.iter().any(|v| (base(v) - datum).abs() > 0.05) {
                uneven += 1;
            }
            let low = w.input.iter().map(|v| v.facade[1]).fold(f32::INFINITY, f32::min);
            // Walls that end over the pavement: a hole, or an oriel and the like.
            let mid = [0, 2].map(|k| f64::from(w.bounds[0][k] + w.bounds[1][k]) * 0.5 + f64::from(w.normal[k]) * 0.5);
            let gap = f64::from(low + datum) - world.mapped_fence_height(mid[0], -mid[1]);
            if gap > 0.1 {
                lifted.push(gap);
            }
            if low > 1. {
                return;
            }
            walls += 1;
            let look = (((f64::from(a[3]) - style as f64) * 32768.).floor() as usize) % 16;
            let pitch = if look == 13 { tables().f_mod[13] } else { tables().f_bay[style] };
            let bays = (width / pitch + 0.5).floor() as usize;
            if bays == 0 {
                return;
            }
            let bay = width / bays as f64;
            let ground = tables().f_ground[style];
            // Along the wall on the map, half a metre outside it.
            let (p, q) = w.input.iter().fold((&w.input[0], &w.input[0]), |(p, q), v| (if v.facade[0] < p.facade[0] { v } else { p }, if v.facade[0] > q.facade[0] { v } else { q }));
            let at = |u: f64| {
                let k = (u - f64::from(p.facade[0])) / f64::from(q.facade[0] - p.facade[0]).max(0.01);
                let f = |i: usize| f64::from(p.vertex.position[i]) + (f64::from(q.vertex.position[i]) - f64::from(p.vertex.position[i])) * k + f64::from(w.normal[i]) * 0.5;
                world.mapped_fence_height(f(0), -f(2)) - f64::from(datum)
            };
            let line = (0..=bays * 2).map(|i| at(i as f64 * bay / 2.)).collect::<Vec<_>>();
            let (lo, hi) = line.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
            drops.push(hi - lo);
            for j in 0..bays {
                let layer = module(f64::from(a[3]), j, 0, bays);
                let (left, right) = (line[j * 2], line[j * 2 + 2]);
                let mid = line[j * 2 + 1];
                let door = tables().f_door.contains(&layer);
                let shop = tables().shopfronts.contains(&layer);
                let sill = tables().openings[layer].iter().map(|r| (1. - r[3] / 512.) * ground).fold(f64::INFINITY, f64::min);
                let above = left.max(right).max(mid);
                n[10] += usize::from(door && mid < -0.6);
                n[11] += usize::from(mid < -1.);
                n[12] += usize::from(mid < -ground);
                n[13] += 1;
                if door || shop {
                    n[if door { 0 } else { 3 }] += 1;
                    n[if door { 1 } else { 4 }] += usize::from(above > 0.25);
                    n[if door { 2 } else { 5 }] += usize::from(left.min(right).min(mid) < -0.25);
                } else if sill.is_finite() {
                    n[6] += 1;
                    n[7] += usize::from(above > sill + 0.02);
                    n[8] += usize::from(above > sill + 0.6);
                }
                n[9] += usize::from(above > ground);
            }
        })?;
        lifted.sort_by(f64::total_cmp);
        println!("LIFTED {name}: {} walls; under 0.5 m {}, under 1.5 m {}, under 2.5 m {}", lifted.len(), lifted.iter().filter(|g| **g < 0.5).count(), lifted.iter().filter(|g| **g < 1.5).count(), lifted.iter().filter(|g| **g < 2.5).count());
        drops.sort_by(f64::total_cmp);
        let part = |k: f64| drops.get((drops.len() as f64 * k) as usize).copied().unwrap_or_default();
        println!("{name}: {walls} walls, {uneven} with a broken level; the pavement falls {:.2} m (median), {:.2} (75%), {:.2} (90%), {:.2} (98%)", part(0.5), part(0.75), part(0.9), part(0.98));
        println!("   doors {}: {} sunk, {} floating; shops {}: {} sunk, {} floating; windows {}: {} touch the ground, {} mostly under; {} bays wholly under\n   of {} bays {} stand over 1 m up and {} over a storey; {} doors over 0.6 m up", n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7], n[8], n[9], n[13], n[11], n[12], n[10]);
    }
    Ok(())
}
/// Writes the detailed fronts round a place, with the ground, for assets/facade-blocks/street.py
/// to draw without the game: `SOP_STREET=out.bin SOP_FRONTS=lat,lon,metres`.
#[test]
#[ignore = "needs the map of Prague and writes a file"]
fn write_street() -> Result<()> {
    let Ok(path) = std::env::var("SOP_STREET") else { return Ok(()) };
    let place = std::env::var("SOP_FRONTS").unwrap_or("50.0924,14.4495,45".into());
    let place = place.split(',').map(|v| v.parse::<f64>()).collect::<std::result::Result<Vec<_>, _>>()?;
    let place = [place[0], place[1], place[2]];
    let mut list = Vec::new();
    let mut ground = Vec::<f32>::new();
    let mut origin = [0f64; 3];
    const N: usize = 160;
    source_near(place, |world, source, wall, [x, y]| {
        if ground.is_empty() {
            origin = [x, world.mapped_fence_height(x, y), -y];
            let step = place[2] * 2.4 / N as f64;
            for i in 0..=N {
                for j in 0..=N {
                    let [dx, dz] = [i, j].map(|k| k as f64 * step - place[2] * 1.2);
                    ground.extend([dx as f32, (world.mapped_fence_height(x + dx, y - dz) - origin[1]) as f32, dz as f32]);
                }
            }
        }
        let key = Key { ticket: Ticket { tile: source.tile, generation: 1 }, wall: wall.id, generation: 1, digest: source.digest };
        list.push(prepare(source.clone(), key));
    })?;
    for mapped in [true, false] {
        let count = |n: usize| geometry::WIDTHS.with_borrow(|w| w.iter().filter(|w| **w == (n, mapped)).count());
        println!("shops {} the map by bays, one to five: {:?}", if mapped { "on" } else { "not on" }, [1, 2, 3, 4, 5].map(count));
    }
    for e in list.iter().filter_map(|p| p.as_ref().err()).filter(|e| e.downcast_ref::<SourceNone>().is_none()) {
        println!("left out: {e:#}");
    }
    if path.is_empty() {
        return Ok(());
    }
    let mut words = vec![N as f32 + 1.];
    words.extend(&ground);
    for p in list.iter().flatten() {
        let c = p.facade.complete();
        for i in 0..c.positions().len() {
            let at = c.positions()[i];
            words.extend((0..3).map(|k| (f64::from(at[k]) - origin[k]) as f32));
            words.extend(c.colors()[i]);
            words.extend(c.details()[i]);
            words.extend(&c.facades()[i][..2]);
        }
    }
    println!("{} fronts, {} left out, {} vertices", list.iter().flatten().count(), list.iter().filter(|p| p.is_err()).count(), words.len() / 12);
    // Everything the shaders read, for assets/facades/wall-preview.py.
    if let Ok(path) = std::env::var("SOP_WALLS") {
        let mut words = vec![relief_table().len() as f32, 0.];
        words.extend(relief_table().iter().flatten().map(|v| f32::from_bits(*v)));
        words[1] = ground.len() as f32;
        words.extend(&ground);
        for c in list.iter().flatten().map(|p| p.facade.complete()) {
            for i in 0..c.positions().len() {
                words.extend((0..3).map(|k| (f64::from(c.positions()[i][k]) - origin[k]) as f32));
                words.extend(c.normals()[i]);
                words.extend(c.colors()[i]);
                words.extend(c.facades()[i]);
                words.extend(c.details()[i]);
                words.push(c.skies()[i]);
            }
        }
        // The coarse walls that stand where no detailed front does, as kinds 20 and 21.
        let (tile, _) = tile_near(place)?;
        for c in tile.facade_chunks.iter() {
            use crate::facade_route::FacadeFamily::{OsmBuilding, Shell};
            let kind = match c.family { Shell => 20., OsmBuilding => 21., _ => continue };
            let g = &c.geometry;
            for t in g.indices.chunks_exact(3) {
                let at = |i: u32| g.vertices[i as usize].position.map(f64::from);
                if t.iter().all(|i| (at(*i)[0] - origin[0]).hypot(at(*i)[2] - origin[2]) > place[2] * 1.5) {
                    continue;
                }
                for i in t {
                    let (v, a) = (g.vertices[*i as usize], g.attributes[*i as usize]);
                    words.extend((0..3).map(|k| (at(*i)[k] - origin[k]) as f32));
                    words.extend(v.normal);
                    words.extend(v.color);
                    words.extend(a.facade);
                    words.extend([a.detail[0], a.detail[1], kind, a.detail[3], a.sky]);
                }
            }
        }
        println!("origin {origin:?}");
        std::fs::write(path, words.iter().flat_map(|v| v.to_bits().to_le_bytes()).collect::<Vec<_>>())?;
    }
    std::fs::write(path, words.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>())?;
    Ok(())
}
/// Writes all that stands round a place, with the doors of its garages and sheds, for
/// assets/street-props/preview.py --scene: `SOP_YARDS=out.bin SOP_FRONTS=lat,lon,metres`.
/// `SOP_BARE=1` leaves out what hangs on the low walls of houses.
#[test]
#[ignore = "needs the map of Prague and writes a file"]
fn write_yards() -> Result<()> {
    let Ok(path) = std::env::var("SOP_YARDS") else { return Ok(()) };
    let place = std::env::var("SOP_FRONTS").unwrap_or("50.013810,14.441310,38".into());
    let place = place.split(',').map(|v| v.parse::<f64>()).collect::<std::result::Result<Vec<_>, _>>()?;
    let (tile, [x, y]) = tile_near([place[0], place[1], place[2]])?;
    let origin = [x, tile.world.mapped_fence_height(x, y), -y];
    let mut words = Vec::<f32>::new();
    let mut put = |vertices: &[Vertex], indices: &[u32]| {
        for t in indices.chunks_exact(3) {
            let p = t.iter().map(|&i| vertices[i as usize]).collect::<Vec<_>>();
            if p.iter().any(|v| (f64::from(v.position[0]) - origin[0]).hypot(f64::from(v.position[2]) - origin[2]) > place[2]) {
                continue;
            }
            for v in p {
                words.extend((0..3).map(|k| (f64::from(v.position[k]) - origin[k]) as f32));
                words.extend(v.normal);
                words.extend(v.color);
            }
        }
    };
    for c in tile.chunks.iter().filter(|c| !c.visibility.above_only) {
        put(&c.vertices, &c.indices);
    }
    for c in tile.facade_chunks.iter().filter(|c| !matches!(c.family, crate::facade_route::FacadeFamily::RoofFitting(_))) {
        put(&c.geometry.vertices, &c.geometry.indices);
    }
    let shell = tile.shell.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?.as_ref().context("no building shell")?;
    let bare = std::env::var_os("SOP_BARE").is_some();
    let yards = shell.yards.iter().filter(|f| !bare || !matches!(f.kind, building_shell::yards::Yard::House(_))).cloned().collect::<Vec<_>>();
    let props = crate::native_bins::street_props::doors_of(&tile.world, &yards);
    println!("{} vertices, {} doors for garages and sheds on the tile, {} of them for cars, {} pieces", words.len() / 9, shell.yards.len(), shell.yards.iter().filter(|f| f.drive_in()).count(), props.len());
    words.insert(0, (words.len() / 9) as f32);
    for p in &props {
        let mut m = p.matrix;
        for k in 0..3 {
            m[12 + k] = (f64::from(m[12 + k]) - origin[k]) as f32;
        }
        words.extend([p.model as u8 as f32, f32::from(p.design)]);
        words.extend(m);
    }
    std::fs::write(path, words.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>())?;
    Ok(())
}
/// Builds the tiles of the petrol stations and looks at what the game put there: nothing in a
/// street, everything on its own tile, the same twice, and never more than its share.
/// `SOP_STATIONS=5` takes every fifth.
#[test]
#[ignore = "needs the map of Prague"]
fn petrol_stations_on_the_map() -> Result<()> {
    use crate::native_bins::street_props::Model;
    let step = std::env::var("SOP_STATIONS").ok().and_then(|v| v.parse().ok()).unwrap_or(1usize);
    let (mut seen, mut bare) = (std::collections::BTreeSet::new(), 0);
    for s in crate::fuel_canopies::stations().iter().step_by(step) {
        let (tile, _) = tile_near([s.at[1] / 1e7, s.at[0] / 1e7, 0.])?;
        let t = &tile.world.tiles[0].metadata;
        if !seen.insert((t.i, t.j)) {
            continue;
        }
        let props = || crate::native_bins::street_props::doors_of(&tile.world, &[]).into_iter().filter(|p| format!("{:?}", p.model).starts_with("Fuel")).collect::<Vec<_>>();
        let all = props();
        assert_eq!(all, props());
        assert!(all.len() <= 900);
        let count = |m: &[Model]| all.iter().filter(|p| m.contains(&p.model)).count();
        // Every roof of this tile stands on something.
        for c in t.canopies.iter().filter(|c| {
            let n = c.ring.len() as f64;
            let [x, y] = c.ring.iter().fold([0., 0.], |m, p| [m[0] + p[0] / n, m[1] + p[1] / n]);
            (t.r#box[0]..t.r#box[2]).contains(&x) && (t.r#box[1]..t.r#box[3]).contains(&y)
        }) {
            let posts = all.iter().filter(|p| p.model == Model::FuelColumn && c.holds([f64::from(p.matrix[12]), -f64::from(p.matrix[14])])).count();
            if posts == 0 {
                println!("BARE {} at {:.6},{:.6}, drawn here {}", c.way, s.at[1] / 1e7, s.at[0] / 1e7, t.buildings.iter().any(|b| b.own && b.id == c.way));
                bare += 1;
            }
        }
        println!("{:.6},{:.6} tile {}_{}: {} canopies, {} pieces, {} islands, {} pumps, {} columns, {} slabs, {} totem", s.at[1] / 1e7, s.at[0] / 1e7, t.i, t.j, t.canopies.len(), all.len(),
            count(&[Model::FuelIsland, Model::FuelIslandShort]), count(&[Model::FuelPump, Model::FuelPumpTwo]), count(&[Model::FuelColumn]), count(&[Model::FuelSlab]), count(&[Model::FuelTotem]));
        for p in all.iter().filter(|p| matches!(p.model, Model::FuelPump | Model::FuelPumpTwo | Model::FuelColumn | Model::FuelTotem | Model::FuelVents | Model::FuelAir | Model::FuelGuard)) {
            let [x, y] = [f64::from(p.matrix[12]), -f64::from(p.matrix[14])];
            for d in &t.drive {
                let away = d.pts.windows(2).map(|w| {
                    let v = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
                    let k = (((x - w[0][0]) * v[0] + (y - w[0][1]) * v[1]) / (v[0] * v[0] + v[1] * v[1]).max(1e-9)).clamp(0., 1.);
                    (x - w[0][0] - k * v[0]).hypot(y - w[0][1] - k * v[1])
                }).fold(f64::INFINITY, f64::min);
                assert!(away > d.width.unwrap_or(6.) / 2., "{:?} at {x:.1}, {y:.1} stands in {:?}", p.model, d.name);
            }
            // Whoever walks up to a pump finds open ground round it.
            if p.model == Model::FuelPump {
                assert_eq!(tile.world.placement_raw(x, y, 0), 0);
            }
        }
    }
    println!("{} tiles", seen.len());
    assert_eq!(bare, 0, "roofs without a column");
    Ok(())
}
struct Yard<'a>(&'a crate::tile_job::PreparedTile);
impl crate::street_vegetation::Ground for Yard<'_> {
    fn grass(&mut self, p: [f64; 2]) -> Result<bool> {
        let t = &self.0.world.tiles[0].metadata;
        let sound = self.0.sound.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?;
        let near = |w: &crate::bounded::Barrier| w.pts.windows(2).any(|w| grass::Wall { a: w[0], b: w[1], half: 0. }.distance(p) < 0.1);
        Ok(self.open(p)? && sound.foot_surface(p[0], p[1], 0, true)? == crate::sound_surface::Footing::Grass && !t.fences.iter().any(near))
    }
    fn open(&mut self, [x, y]: [f64; 2]) -> Result<bool> {
        let [a, b, c, d] = self.0.world.tiles[0].metadata.r#box;
        Ok(x > a && y > b && x < c && y < d && !self.0.world.blocked(x, y))
    }
    fn height(&mut self, [x, y]: [f64; 2]) -> Result<Option<f64>> {
        Ok(Some(self.0.world.ground(x, y)).filter(|h| h.is_finite()))
    }
    fn wood(&mut self, p: [f64; 2]) -> Result<bool> {
        let sound = self.0.sound.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(sound.wood_at(p[0], p[1])?)
    }
    fn weeds(&mut self, cell: grass::Cell, out: &mut Vec<crate::ground_relief::weeds::Weed>) -> Result<()> {
        let cues = self.0.ground_relief.as_ref().ok().and_then(|r| r.as_ref()?.cues.as_ref());
        for w in cues.into_iter().flat_map(|c| &c.weeds) {
            if grass::Cell::at(w.at.map(f64::from))? == cell {
                out.push(*w);
            }
        }
        Ok(())
    }
    fn walls(&mut self, cell: grass::Cell, out: &mut Vec<grass::Wall>) -> Result<()> {
        for row in &self.0.world.tiles[0].metadata.walls {
            let half = crate::steps::wall_half(row);
            out.extend(row.pts.windows(2).map(|w| grass::Wall { a: w[0], b: w[1], half }).filter(|w| w.distance(cell.centre()) < grass::CELL + half));
        }
        Ok(())
    }
}
/// Writes the ground round a place as the renderer gets it, with where weeds stand, for a
/// drawing without the game: `SOP_GROUND=out.bin SOP_FRONTS=lat,lon,metres`. A line of JSON
/// names the groups, then come their triangles as f32: position, normal, colour and uv for
/// the meshes, position and lay for the land, position, coordinate and hold for the borders.
#[test]
#[ignore = "needs the map of Prague and writes a file"]
fn write_ground() -> Result<()> {
    let Ok(path) = std::env::var("SOP_GROUND") else { return Ok(()) };
    let place = std::env::var("SOP_FRONTS").unwrap_or("50.071884,14.393058,60".into());
    let place = place.split(',').map(|v| v.parse::<f64>()).collect::<std::result::Result<Vec<_>, _>>()?;
    let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let files = Files { data: public.join("data/praha_now"), public };
    let index = Arc::new(crate::MapIndex::decode(&ready(files.read("index.json"))?)?);
    let [x, y] = index.projection()?.to_local(place[1], place[0])?;
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let id = TileId(((x + index.origin[0]) / index.tile).floor() as _, ((y + index.origin[1]) / index.tile).floor() as _);
    let mut bytes = ready(crate::tile_job::TileBytes::fetch(&files, &index, id))?;
    ready(bytes.fetch_shell(&files, &index, building_shell::Request::Requested));
    bytes = bytes.with_ground_relief_request(crate::ground_relief::Request::Requested);
    ready(bytes.fetch_ground_relief(&files, &index));
    let tile = bytes.with_source_ground().with_standing_request(crate::standing_trees::Request::Requested).with_land_use_request(crate::land_use::Request::Requested).with_mapped_fences_request(crate::mapped_fences::Request::Requested).with_static_tram_request(crate::static_tram::Request::Requested).with_ground_work(crate::ground_work::Profile::NativeFullCityCache49).build_r1(index.clone(), Some(sources), None, || false)?;
    let land = tile.land_use.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?.as_ref().context("no land")?;
    println!("{id:?} land {:?}", land.stats);
    let mut layers = BTreeMap::<u16, [usize; 3]>::new();
    for p in &land.parts {
        let n = layers.entry(p.layer).or_default();
        n[0] += 1;
        n[1] += p.indices.len() / 3;
        n[2] += p.gpu_bytes();
    }
    for (layer, [parts, triangles, bytes]) in &layers {
        println!("  {}: {parts} parts, {triangles} triangles, {bytes} bytes", crate::land_use::SPECS.get(usize::from(*layer)).map_or("tunnel depth", |s| s.name));
    }
    let near = |p: &[[f32; 3]]| p.iter().any(|p| (f64::from(p[0]) - x).hypot(f64::from(p[2]) + y) < place[2]);
    let mut groups = Vec::new();
    let mut words = Vec::<f32>::new();
    let mut put = |kind: &str, name: String, more: serde_json::Value, body: Vec<f32>| {
        if !body.is_empty() {
            groups.push(serde_json::json!({"kind": kind, "name": name, "more": more, "at": words.len(), "words": body.len()}));
            words.extend(body);
        }
    };
    for p in &land.parts {
        let body = p.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| p.vertices[i as usize])).filter(|t| near(&t.map(|v| v.position))).flatten().flat_map(|v| [v.position[0], v.position[1], v.position[2], v.lay]).collect();
        put("land", crate::land_use::SPECS.get(usize::from(p.layer)).map_or("tunnel", |s| s.name).into(), p.layer.into(), body);
    }
    for c in tile.chunks.iter().filter(|c| !c.visibility.above_only) {
        let body = c.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| c.vertices[i as usize])).filter(|t| near(&t.map(|v| v.position))).flatten().flat_map(|v| {
            let (p, n, c, uv) = (v.position, v.normal, v.color, v.uv);
            [p[0], p[1], p[2], n[0], n[1], n[2], c[0], c[1], c[2], uv[0], uv[1]]
        }).collect();
        put("mesh", format!("{:?}", c.material), format!("{:?}", c.role).into(), body);
    }
    if let Ok(Some(tram)) = &tile.static_tram {
        for p in &tram.parts {
            let Some(hold) = &p.hold else { continue };
            let body = p.indices.as_chunks::<3>().0.iter().map(|t| t.map(usize::from)).filter(|t| near(&t.map(|i| p.vertices[i].position))).flatten().flat_map(|i| {
                let (v, h) = (p.vertices[i], hold[i]);
                [v.position[0], v.position[1], v.position[2], v.coordinate, h[0], h[1], h[2]]
            }).collect();
            put("border", format!("{:?}", p.kind), p.order.into(), body);
        }
    }
    // The blades within 15 m as the game plants them: colour holds tone, u and v.
    let mut yard = Yard(&tile);
    let mut body = Vec::new();
    let [i, j] = [x, y].map(|v| (v / grass::CELL).floor() as i32);
    for (u, v) in (-3..=3).flat_map(|u| (-3..=3).map(move |v| (u, v))) {
        let mut builder = grass::Builder::new(grass::Cell(i + u, j + v))?;
        while !builder.step(&mut yard, 64)? {}
        for v in builder.finish()?.cards.iter().flat_map(|c| [0, 1, 2, 0, 2, 3].map(|k| c.vertices()[k])) {
            body.extend([0, 1, 2].map(|k| v.centre[k] + v.corner[k]));
            body.extend([0., 1., 0., v.blade[0], v.uv[0], v.uv[1], 0., 0.]);
        }
    }
    println!("{} blade triangles near by", body.len() / 33);
    put("cards", "cards".into(), serde_json::Value::Null, body);
    let relief = tile.ground_relief.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?;
    if let Some(cues) = relief.as_ref().and_then(|r| r.cues.as_ref()) {
        let mut stands = [0; 4];
        cues.weeds.iter().for_each(|w| stands[(w.size / 2.) as usize] += 1);
        if std::env::var_os("SOP_WEEDS").is_some() {
            for w in cues.weeds.iter().filter(|w| (f64::from(w.at[0]) - x).hypot(f64::from(w.at[1]) - y) < 8.) {
                println!("stand {:.2} {:.2} {:?} {:?}", f64::from(w.at[0]) - x, f64::from(w.at[1]) - y, w.away, w.stand());
            }
        }
        println!("weeds {}, long grass at edges {}, at fences {}, at trunks {}", stands[0], stands[1], stands[2], stands[3]);
    }
    // What wet ground shows again: the fronts (position, normal, colour, metres along and
    // up, the wall's number), the lamps, and the maps that tell where walls and kerbs are.
    if let Some(shell) = tile.shell.as_ref().map_err(|e| anyhow::anyhow!("{e}"))? {
        let close = shell.close.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?;
        let body = close.walls.iter().flat_map(|w| w.input.iter().map(move |v| (w.id, v))).flat_map(|(id, v)| {
            let (p, n, c) = (v.vertex.position, v.vertex.normal, v.vertex.color);
            [p[0], p[1], p[2], n[0], n[1], n[2], c[0], c[1], c[2], v.facade[0] + 1000. * (id % 997) as f32, v.facade[1]]
        }).collect();
        put("walls", "walls".into(), serde_json::Value::Null, body);
    }
    let lamps = crate::street_lamps::Source::decode(&index, &ready(files.read("lamps.bin.gz"))?, &sop_core::network::GraphBudget::new(Default::default()))?;
    let mut body = Vec::new();
    lamps.near([x, y], 150., 5600, |r| body.extend([r.point[0] as f32, tile.world.ground(r.point[0], r.point[1]) as f32, -r.point[1] as f32, f32::from(r.kind)]))?;
    put("lamps", "lamps".into(), serde_json::Value::Null, body);
    if let Some(relief) = relief {
        let side = relief.sky.extent[0];
        put("sky", "sky".into(), side.into(), relief.sky.texels.iter().map(|&v| f32::from(v)).collect());
        if let Some(cues) = &relief.cues {
            put("cues", "cues".into(), cues.side.into(), cues.texels.iter().map(|&v| f32::from(v)).collect());
        }
    }
    let head = serde_json::json!({"at": [x, tile.world.ground(x, y), -y], "tile": [id.0, id.1], "box": tile.world.tiles[0].metadata.r#box, "groups": groups});
    let mut out = serde_json::to_vec(&head)?;
    out.push(b'\n');
    out.extend(words.iter().flat_map(|v| v.to_le_bytes()));
    std::fs::write(path, out)?;
    Ok(())
}
/// Writes the shops and the house on a slope that assets/review/export.py puts in the review
/// catalogue: `SOP_SAMPLES=folder`.
#[test]
#[ignore = "writes files for the review catalogue"]
fn write_samples() -> Result<()> {
    let Ok(folder) = std::env::var("SOP_SAMPLES") else { return Ok(()) };
    let bytes = |words: Vec<f32>| words.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>();
    std::fs::write(format!("{folder}/shops.bin"), bytes(geometry::samples()))?;
    let index = Arc::new(crate::MapIndex::decode(include_bytes!("../../../../tests/fixtures/ujezd/index.json"))?);
    // A corner of Vinohrady: seven bays, the pavement falling by 2.4 metres.
    let (style, look, bays, floors) = (0usize, 7usize, 7., 2.);
    let bay = tables().f_bay[style] as f32;
    let (w, h) = (bay * bays, (tables().f_ground[style] + tables().f_storey[style] * floors) as f32 + 0.6);
    let fall = 2.4f32;
    let best = (0..32u32)
        .flat_map(|pick| (0..5u32).map(move |comp| (pick, comp)))
        .filter_map(|(pick, comp)| {
            let facade = f64::from(pick * 1024 + 14 * 32 + look as u32) / 32768. + (f64::from(comp) + 0.5) / 8. / 32768. + style as f64;
            let door = (0..7).find(|&j| cell::house_door(module(facade, j, 0, 7)))?;
            let shops = (0..7).filter(|&j| tables().shopfronts.contains(&module(facade, j, 0, 7))).count();
            (door < 3 && (2..5).contains(&shops)).then_some(facade as f32)
        })
        .next()
        .context("no such house")?;
    let corner = |x: f32, y: f32| InputVertex {
        vertex: Vertex { position: [-x, y, 0.], normal: [0., 0., 1.], color: [0.60, 0.50, 0.33], uv: [0.; 2] },
        facade: [x, y, w + floors as f32 * 1024., best],
        sky: 1.,
    };
    let input = [[0., -3.], [w, h], [w, -3.], [0., -3.], [0., h], [w, h]].map(|p| corner(p[0], p[1])).to_vec();
    let wall = Wall {
        id: 7,
        parents: vec![0, 1],
        input,
        links: Vec::new(),
        bounds: [[-w, -3., 0.], [0., h, 0.]],
        normal: [0., 0., 1.],
        shops: Vec::new(),
        plaques: Vec::new(),
        foot: (0..=20).map(|i| -fall * i as f32 / 20.).collect(),
    };
    let tile = TileId(0, 0);
    let source = Arc::new(Source::new(&index, tile, [7; 32], vec![wall])?);
    let made = prepare(source, Key { ticket: Ticket { tile, generation: 1 }, wall: 7, generation: 1, digest: [7; 32] })?;
    let c = made.facade.complete();
    let mut words = Vec::new();
    for i in 0..c.positions().len() {
        words.extend(c.positions()[i]);
        words.extend(c.colors()[i]);
        words.extend(c.details()[i]);
        words.extend(&c.facades()[i][..2]);
    }
    std::fs::write(format!("{folder}/slope.bin"), bytes(words))?;
    println!("a house {w:.1} by {h:.1} m, facade {best}");
    Ok(())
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
/// The plain walls round a place with their colour, and how their foot meets the ground: the
/// height the walls are built for and the one that is drawn. `SOP_FRONTS=lat,lon,metres`.
#[test]
#[ignore = "needs the map of Prague"]
fn what_the_walls_are_made_of() -> Result<()> {
    let place = std::env::var("SOP_FRONTS").unwrap_or("50.093915,14.376296,60".into());
    let place = place.split(',').map(|v| v.parse::<f64>()).collect::<std::result::Result<Vec<_>, _>>()?;
    let (tile, [x, y]) = tile_near([place[0], place[1], place[2]])?;
    let srgb = |v: f32| (if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1. / 2.4) - 0.055 } * 255.).round() as i32;
    let mut walls = std::collections::BTreeMap::<_, (usize, f64, [f32; 3], [f32; 2], Vec<i32>)>::new();
    for c in tile.facade_chunks.iter() {
        let g = &c.geometry;
        for t in g.indices.as_chunks::<3>().0 {
            let v = t.map(|i| g.vertices[i as usize]);
            let p = v.map(|v| glam::DVec3::from_array(v.position.map(f64::from)));
            let n = (p[1] - p[0]).cross(p[2] - p[0]);
            if n.length() < 1e-6 || n.normalize().y.abs() > 0.3 || (p[0].x - x).hypot(p[0].z + y) > place[2] {
                continue;
            }
            let a = n.normalize();
            let key = (format!("{:?}", c.family), g.attributes.get(t[0] as usize).map_or(-1, |a| a.facade[3].floor() as i32), v[0].color.map(srgb), (a.x * 10.).round() as i32, ((a.x * p[0].x + a.z * p[0].z) * 2.).round() as i64);
            let w = walls.entry(key).or_insert((0, 0., v[0].position, [f32::INFINITY, f32::NEG_INFINITY], Vec::new()));
            w.4.extend(t.iter().filter_map(|i| g.attributes.get(*i as usize)).map(|a| (a.sky * 100.) as i32));
            w.0 += 1;
            w.1 += n.length() * 0.5;
            for v in v {
                if v.position[1] < w.2[1] { w.2 = v.position; }
                w.3 = [w.3[0].min(v.position[1]), w.3[1].max(v.position[1])];
            }
        }
    }
    let mut walls = walls.into_iter().filter(|(_, w)| w.1 > 6.).collect::<Vec<_>>();
    walls.sort_by(|a, b| b.1.1.total_cmp(&a.1.1));
    for ((family, style, colour, nx, _), (n, area, at, [low, high], mut sky)) in walls {
        let nx = f64::from(nx) / 10.;
        sky.sort_unstable();
        sky.dedup();
        sky.truncate(6);
        let [px, _, pz] = at.map(f64::from);
        let nz = (1. - nx * nx).max(0.).sqrt();
        let ground = [-0.6, 0.6].map(|d| {
            let q = [px + nx * d, -(pz + nz * d)];
            (tile.world.mapped_fence_height(q[0], q[1]), tile.world.ground(q[0], q[1]))
        });
        let [lon, lat] = tile.world.index.projection().unwrap().to_lon_lat(px, -pz).unwrap();
        println!("{family} style {style} faces {nx:.1} east, sky {sky:?} {colour:?} {area:.0} m2 {n} tris {low:.2}..{high:.2} at {lat:.6},{lon:.6}; built for / drawn ground {:.2}/{:.2} and {:.2}/{:.2}", ground[0].0, ground[0].1, ground[1].0, ground[1].1);
    }
    Ok(())
}
/// How far the pavement that is drawn lies from the one the houses are built on, along the
/// foot of every detailed front. `SOP_FRONTS=lat,lon,metres`.
#[test]
#[ignore = "needs the map of Prague"]
fn pavement_drawn_at_the_foot_of_houses() -> Result<()> {
    let place = std::env::var("SOP_FRONTS").unwrap_or("50.071234,14.409003,60".into());
    let place = place.split(',').map(|v| v.parse::<f64>()).collect::<std::result::Result<Vec<_>, _>>()?;
    let (tile, [x, y]) = tile_near([place[0], place[1], place[2]])?;
    let world = &tile.world;
    let mut cells = std::collections::HashMap::<[i32; 2], Vec<[glam::DVec3; 3]>>::new();
    let cell = |v: f64| v.floor() as i32;
    let mut add = |p: [glam::DVec3; 3]| {
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        if n.length() < 1e-9 || n.normalize().y.abs() < 0.7 || (p[0].x - x).hypot(p[0].z + y) > place[2] + 60. {
            return;
        }
        let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
        for i in cell(lo.x)..=cell(hi.x) {
            for j in cell(lo.z)..=cell(hi.z) {
                cells.entry([i, j]).or_default().push(p);
            }
        }
    };
    let point = |v: &crate::Vertex| glam::DVec3::from_array(v.position.map(f64::from));
    for c in tile.chunks.iter() {
        for t in c.indices.as_chunks::<3>().0 {
            add(t.map(|i| point(&c.vertices[i as usize])));
        }
    }
    let shell = tile.shell.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?.as_ref().context("no building shell")?;
    let source = shell.close.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?.clone();
    let mut off = Vec::new();
    for w in source.walls.iter().filter(|w| (f64::from(w.bounds[0][0]) - x).hypot(f64::from(w.bounds[0][2]) + y) < place[2]) {
        let [nx, _, nz] = w.normal.map(f64::from);
        for k in 1..8 {
            // Along the wall, whichever way its box runs.
            let t = f64::from(k) / 8.;
            let [a, b] = w.bounds.map(|p| p.map(f64::from));
            let px = a[0] + (b[0] - a[0]) * t;
            let pz = if nx * nz > 0. { b[2] + (a[2] - b[2]) * t } else { a[2] + (b[2] - a[2]) * t };
            let (px, pz) = (px + nx * 0.25, pz + nz * 0.25);
            let built = world.mapped_fence_height(px, -pz);
            let drawn = cells.get(&[cell(px), cell(pz)]).into_iter().flatten().filter_map(|t| {
                let d = (t[1].z - t[2].z) * (t[0].x - t[2].x) + (t[2].x - t[1].x) * (t[0].z - t[2].z);
                let u = ((t[1].z - t[2].z) * (px - t[2].x) + (t[2].x - t[1].x) * (pz - t[2].z)) / d;
                let v = ((t[2].z - t[0].z) * (px - t[2].x) + (t[0].x - t[2].x) * (pz - t[2].z)) / d;
                let h = u * t[0].y + v * t[1].y + (1. - u - v) * t[2].y;
                (u >= -1e-6 && v >= -1e-6 && u + v <= 1.000001 && (h - built).abs() < 1.5).then_some(h)
            }).fold(f64::NEG_INFINITY, f64::max);
            if drawn.is_finite() {
                let [lon, lat] = world.index.projection().unwrap().to_lon_lat(px, -pz).unwrap();
                off.push((drawn - built, lat, lon));
            }
        }
    }
    off.sort_by(|a, b| a.0.total_cmp(&b.0));
    let share = |f: &dyn Fn(f64) -> bool| 100. * off.iter().filter(|o| f(o.0)).count() as f64 / off.len().max(1) as f64;
    println!("{} points; more than 5 cm too low {:.1} %, 10 cm {:.1} %, 20 cm {:.1} %; more than 5 cm too high {:.1} %", off.len(), share(&|d| d < -0.05), share(&|d| d < -0.1), share(&|d| d < -0.2), share(&|d| d > 0.05));
    for (d, lat, lon) in off.iter().step_by((off.len() / 200).max(1)).take(8) { println!("{d:.2} at {lat:.6},{lon:.6}"); }
    Ok(())
}
/// Trees stand in every map area named in `SOP_AREAS=i,j;i,j`. Where they fail, nothing else
/// stands on the streets for areas around, and the game waits for them for good.
#[test]
#[ignore = "needs the map of Prague"]
fn trees_stand_in_these_areas() -> Result<()> {
    let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let files = Files { data: public.join("data/praha_now"), public };
    let index = Arc::new(crate::MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let mut failed = 0;
    let list = std::env::var("SOP_AREAS").unwrap_or("66,64".into());
    for area in list.split(';') {
        let (i, j) = area.split_once(',').context("i,j")?;
        let id = TileId(i.parse()?, j.parse()?);
        let build = || {
            ready(crate::tile_job::TileBytes::fetch(&files, &index, id))?
                .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
                .with_worker_budget(crate::tile_job::physics_budget::WorkerBudget::Generated)
                .with_standing_request(crate::standing_trees::Request::Requested)
                .build_r1(index.clone(), Some(sources.clone()), None, || false)
        };
        let error = match build() {
            Ok(tile) => tile.world.standing_error.clone(),
            Err(e) => Some(format!("no tile: {e:#}")),
        };
        if let Some(error) = error {
            failed += 1;
            println!("{area}: {error}");
        }
    }
    println!("{failed} of {} areas failed", list.split(';').count());
    ensure!(failed == 0);
    Ok(())
}
/// Where the enamel plates hang round `SOP_FRONTS`, with a place to stand and look at each:
/// latitude, longitude, compass heading and pitch as the picture script takes them.
#[test]
#[ignore = "needs the map of Prague"]
fn where_the_plates_hang() -> Result<()> {
    let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let files = Files { data: public.join("data/praha_now"), public };
    let place = std::env::var("SOP_FRONTS").unwrap_or("50.0924,14.4495,70".into());
    let place = place.split(',').map(|v| v.parse::<f64>()).collect::<std::result::Result<Vec<_>, _>>()?;
    let mut n = [0; 4];
    let (tile, [x, y]) = tile_near([place[0], place[1], place[2]])?;
    let world = &tile.world;
    let id = TileId(((x + world.index.origin[0]) / world.index.tile).floor() as _, ((y + world.index.origin[1]) / world.index.tile).floor() as _);
    let shell = tile.shell.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?.as_ref().context("no building shell")?;
    let source = shell.close.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?.clone();
    for wall in source.walls.iter().filter(|w| (f64::from(w.bounds[0][0]) - x).hypot(f64::from(w.bounds[0][2]) + y) < place[2]) {
        let key = Key { ticket: Ticket { tile: id, generation: 1 }, wall: wall.id, generation: 1, digest: source.digest };
        let c = match ready(prepare_complete(source.clone(), key, world, &files, &|| false)) {
            Ok(c) => c,
            Err(e) => {
                if e.downcast_ref::<SourceNone>().is_none() { println!("LEFT OUT {e:#}"); }
                continue;
            }
        };
        let face = c.primary.facade.complete();
        n[0] += 1;
        n[1] += face.door_plates().len();
        n[2] += c.labels.houses.len();
        n[3] += c.labels.streets.len();
        let [nx, _, nz] = wall.normal.map(f64::from);
        let stand = |at: [f32; 3], away: f64| {
            let [x, y, z] = at.map(f64::from);
            let (px, pz) = (x + nx * away, z + nz * away);
            let eye = world.ground(px, -pz) + 1.68;
            let [lon, lat] = world.index.projection().unwrap().to_lon_lat(px, -pz).unwrap();
            format!("{lat:.6},{lon:.6},{:.0} {:.2}", (-nx).atan2(nz).to_degrees().rem_euclid(360.), ((y - eye) / away).atan())
        };
        for s in &c.labels.streets {
            println!("street {} ({}) {}", stand(face.plate_mounts()[s.mount], 2.4), s.caption.as_deref().unwrap_or(""), s.name);
        }
        for h in &c.labels.houses {
            println!("house {} {} / {} {:?}", stand(face.door_plates()[h.mount], 1.5), h.cp, h.co, h.quarter);
        }
    }
    println!("{} fronts, {} doors with room for plates, {} with numbers, {} street plates", n[0], n[1], n[2], n[3]);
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
                foot: Vec::new(),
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
/// What hangs on the low blank walls of houses: how much of it there is, and that every piece is
/// on a wall that is drawn, stands clear of the ground and of the house next door, and never two
/// in one place. `SOP_EXTENSIONS=40` takes every fortieth tile of the city, otherwise six quarters.
#[test]
#[ignore = "needs the map of Prague"]
fn blank_walls_of_houses_on_the_map() -> Result<()> {
    use building_shell::yards::{HOUSES, Part, Yard};
    let city = City::open()?;
    let index = &city.index;
    let tiles = match std::env::var("SOP_EXTENSIONS").ok().and_then(|v| v.parse::<usize>().ok()) {
        Some(step) => index.tiles.iter().step_by(step).map(|t| TileId(t[0] as i32, t[1] as i32)).collect::<Vec<_>>(),
        // Ořechovka, Hanspaulka, Spořilov, Břevnov, Žižkov's yards and Nusle.
        None => [[50.0937, 14.3764], [50.1060, 14.3765], [50.0475, 14.4830], [50.0850, 14.3560], [50.0860, 14.4510], [50.0630, 14.4400]].iter().map(|p| {
            let [x, y] = index.projection().unwrap().to_local(p[1], p[0]).unwrap();
            TileId(((x + index.origin[0]) / index.tile).floor() as _, ((y + index.origin[1]) / index.tile).floor() as _)
        }).collect(),
    };
    let mut wrong = Vec::<String>::new();
    let (mut sum, mut walls, mut most, mut worst) = ([0usize; 7], 0usize, 0, 0.);
    for &id in &tiles {
        let Ok(tile) = city.tile(id) else { continue };
        let Ok(Some(shell)) = tile.shell.as_ref().map(|s| s.as_ref()) else { continue };
        let all = shell.yards.iter().filter_map(|f| if let Yard::House(p) = f.kind { Some((p, f)) } else { None }).collect::<Vec<_>>();
        most = most.max(all.len());
        assert!(all.len() <= HOUSES);
        walls += all.iter().map(|(_, f)| f.parent).collect::<std::collections::BTreeSet<_>>().len();
        let mut drawn = std::collections::HashMap::<[i32; 2], Vec<[glam::DVec3; 3]>>::new();
        for c in tile.facade_chunks.iter() {
            for t in c.geometry.indices.as_chunks::<3>().0 {
                let p = t.map(|i| glam::DVec3::from_array(c.geometry.vertices[i as usize].position.map(f64::from)));
                let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
                let cells = |lo: f64, hi: f64| ((lo - 0.1) / 8.).floor() as i32..=((hi + 0.1) / 8.).floor() as i32;
                for i in cells(lo.x, hi.x) {
                    for j in cells(lo.z, hi.z) {
                        drawn.entry([i, j]).or_default().push(p);
                    }
                }
            }
        }
        for (k, (part, f)) in all.iter().enumerate() {
            sum[*part as usize] += 1;
            let [lon, lat] = index.projection()?.to_lon_lat(f.at[0], f.at[1])?;
            let place = format!("{part:?} {:.1} m at {lat:.6},{lon:.6}, {:.2} to {:.2}, tile {id:?}", f.width, f.level, f.top);
            let hung = !matches!(part, Part::Edge | Part::Gutter);
            // Its middle and, but for what follows the top of a wall, its corners.
            for (u, v) in [(0., 0.5), (-0.45, 0.1), (0.45, 0.1), (-0.45, 0.9), (0.45, 0.9)].into_iter().take(if hung { 5 } else { 1 }) {
                let p = glam::DVec3::new(f.at[0] - f.normal[1] * u * f.width, f.level + (f.top - f.level) * v, -(f.at[1] + f.normal[0] * u * f.width));
                let on = drawn.get(&[(p.x / 8.).floor() as i32, (p.z / 8.).floor() as i32]).into_iter().flatten().any(|t| {
                    let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                    let away = (p - t[0]).dot(n);
                    let q = p - n * away;
                    away.abs() < 0.05 && n.x * f.normal[0] - n.z * f.normal[1] > 0.99
                        && (0..3).all(|i| (t[(i + 1) % 3] - t[i]).cross(q - t[i]).dot(n) > -0.02 * (t[(i + 1) % 3] - t[i]).length())
                });
                if !on {
                    wrong.push(format!("not on a wall: {place}"));
                    break;
                }
            }
            let before = |d: f64| [f.at[0] + f.normal[0] * d, f.at[1] + f.normal[1] * d];
            let [x, y] = before(0.35);
            let clear = f.level - tile.world.mapped_fence_height(x, y);
            worst = f64::min(worst, clear);
            if clear < -0.03 {
                wrong.push(format!("{clear:.2} m over the ground: {place}"));
            }
            if hung {
                let out = glam::DVec3::new(f.normal[0], 0., -f.normal[1]);
                let from = glam::DVec3::new(f.at[0], (f.level + f.top) / 2., -f.at[1]) + out * 0.06;
                let stands = [from, from + out].iter().flat_map(|p| drawn.get(&[(p.x / 8.).floor() as i32, (p.z / 8.).floor() as i32])).flatten().any(|t| {
                    let n = (t[1] - t[0]).cross(t[2] - t[0]);
                    let far = (t[0] - from).dot(n) / out.dot(n);
                    let q = from + out * far;
                    (0. ..1.).contains(&far) && n.y.abs() < 0.3 * n.length() && (0..3).all(|i| (t[(i + 1) % 3] - t[i]).cross(q - t[i]).dot(n) > 0.)
                });
                if stands {
                    wrong.push(format!("a building before it: {place}"));
                }
            }
            if matches!(part, Part::Window | Part::Vent) {
                if clear < 0.25 {
                    wrong.push(format!("a window in the ground: {place}"));
                }
            }
            for (_, o) in &all[..k] {
                let [dx, dy] = [o.at[0] - f.at[0], o.at[1] - f.at[1]];
                let beside = (dx * f.normal[1] - dy * f.normal[0]).abs();
                let apart = beside > (o.width + f.width) / 2. - 0.02 || (dx * f.normal[0] + dy * f.normal[1]).abs() > 0.3 || o.normal[0] * f.normal[0] + o.normal[1] * f.normal[1] < 0.5 || o.level >= f.top - 0.001 || f.level >= o.top - 0.001;
                if !apart {
                    wrong.push(format!("two in one place: {place}"));
                }
            }
            if std::env::var_os("SOP_LIST").is_some() {
                println!("{place}, faces {:.0}", f.normal[0].atan2(f.normal[1]).to_degrees().rem_euclid(360.));
            }
        }
    }
    println!("{} tiles, {walls} walls: garage doors, side doors, windows, vents, pipes, gutters, edges {sum:?}; at most {most} on one tile, lowest {worst:.2} m", tiles.len());
    assert!(wrong.is_empty(), "{} pieces hang wrong:\n{}", wrong.len(), wrong.join("\n"));
    assert!(sum.iter().all(|n| *n > 0));
    Ok(())
}
/// What the quays, retaining walls and garden walls of the city are built of, and that every
/// drawn face says so and knows how deep it lies under its top. `SOP_STONES=out.bin` writes what
/// stands round `SOP_FRONTS=lat,lon,metres`, otherwise every `SOP_EVERY`th tile is counted.
#[test]
#[ignore = "needs the map of Prague"]
fn stone_walls_on_the_map() -> Result<()> {
    use crate::render_roles::Role;
    let city = City::open()?;
    let index = &city.index;
    let local = |p: &[f64]| index.projection()?.to_local(p[1], p[0]);
    let id = |[x, y]: [f64; 2]| TileId(((x + index.origin[0]) / index.tile).floor() as _, ((y + index.origin[1]) / index.tile).floor() as _);
    let place = std::env::var("SOP_FRONTS").unwrap_or("50.08,14.4138,60".into());
    let place = place.split(',').map(|v| v.parse::<f64>()).collect::<std::result::Result<Vec<_>, _>>()?;
    let middle = local(&place)?;
    let step = std::env::var("SOP_EVERY").ok().and_then(|v| v.parse::<usize>().ok());
    let tiles = step.map_or(vec![id(middle)], |n| index.tiles.iter().step_by(n).map(|t| TileId(t[0] as i32, t[1] as i32)).collect());
    let mut out = Vec::<f32>::new();
    // By kind of wall and stone: square metres, triangles of the wall and of its cap stones.
    let mut sum = std::collections::BTreeMap::<(&str, &str), [f64; 3]>::new();
    let mut most = 0;
    for &id in &tiles {
        let Ok(tile) = city.tile(id) else { continue };
        let mut here = 0;
        for c in tile.chunks.iter() {
            let role = match c.role {
                Role::StonePanel => 1.,
                Role::StepWall => 0.,
                r if r.ground_level().is_some() => 2.,
                _ => continue,
            };
            for t in c.indices.as_chunks::<3>().0 {
                let v = t.map(|i| c.vertices[i as usize]);
                let p = v.map(|v| glam::DVec3::from_array(v.position.map(f64::from)));
                if step.is_none() {
                    if (p[0].x - middle[0]).hypot(p[0].z + middle[1]) < place[2] {
                        for (v, p) in v.iter().zip(p) {
                            out.extend([p.x - middle[0], p.y, p.z + middle[1]].map(|v| v as f32));
                            out.extend(v.normal.iter().chain(&v.color).chain(&v.uv));
                            out.push(role);
                        }
                    }
                }
                if role > 1. { continue }
                let stone = match v[0].color[0] {
                    r if r < 0.23 => "ashlar",
                    r if r < 0.30 => "rubble",
                    r if r < 0.39 => "concrete",
                    _ => "plaster",
                };
                let cap = v.iter().all(|v| v.uv[1] < -0.001 && v.uv[1] > -0.9);
                let row = sum.entry((if role > 0.5 { "free" } else { "terrace" }, stone)).or_default();
                let area = (p[1] - p[0]).cross(p[2] - p[0]).length() / 2.;
                row[0] += area;
                row[if cap { 2 } else { 1 }] += 1.;
                here += usize::from(cap);
                for v in &v {
                    let over = (f64::from(v.color[2] / v.color[0]) - 0.70) * 40.;
                    assert!([0.20, 0.26, 0.34, 0.44].iter().any(|r| (v.color[0] - r).abs() < 1e-4), "{v:?}");
                    assert!((-0.05..30.1).contains(&over) && v.uv.iter().all(|u| u.is_finite()) && v.uv[1] < 60., "{v:?}");
                }
            }
        }
        most = most.max(here);
    }
    println!("{} tiles, at most {most} triangles of cap stones in one", tiles.len());
    for (k, [area, wall, cap]) in sum {
        println!("{k:?}: {area:.0} m2, {wall} triangles, {cap} of cap stones");
    }
    if let (None, Ok(path)) = (step, std::env::var("SOP_STONES")) {
        std::fs::write(path, bytemuck::cast_slice(&out))?;
    }
    Ok(())
}
