//! Whether the house that keeps the windows out of a wall is really there.
//!
//! A wall back to back with another, or with another outline just outside it, is taken for
//! a party wall. But the other wall may be a porch's, and an outline may be drawn over the
//! pavement or be older than the survey. A wall like that on a street is a front.
use super::{frontage::{Side, Streets}, placement::Wall, *};
use std::collections::{HashMap, HashSet};
type P2 = [f64; 2];

/// How much of a wall a neighbour has to cover for it to be a party wall.
const COVERS: f64 = 0.4;
/// Narrower walls have no room for a row of windows.
const NARROW: f64 = 3.;
/// How far outside a wall its neighbour is looked for.
const OUT: f64 = 1.5;
const CELL: f64 = 4.;

struct Probe {
    wall: usize,
    at: P2,
    /// The least height of a roof here that hides the wall.
    need: f64,
}

/// The party walls that face a street with no house in front of them.
pub(super) fn missing(world: &World, input: &Inputs, vertices: &[Vertex], walls: &[Wall], party: &HashSet<usize>, work: &mut u64) -> Result<HashSet<usize>> {
    let streets = Streets::new(world);
    let area = world.tiles[0].metadata.r#box;
    let mut free = HashSet::new();
    let mut probes = Vec::new();
    for &i in party {
        let w = &walls[i];
        if w.length < NARROW || !matches!(streets.side(w, input, work)?, Side::Street(_)) {
            continue;
        }
        charge(work, w.tris.len() as u64)?;
        let low = super::placement::lowest(w, vertices);
        let high = (w.top_y - low) * COVERS;
        let mut own = Vec::new();
        for f in [0.1, 0.3, 0.5, 0.7, 0.9] {
            let at = |out: f64| [w.a[0] + (w.b[0] - w.a[0]) * f + w.nx * out, w.a[1] + (w.b[1] - w.a[1]) * f + w.nz * out];
            own.push(Probe { wall: i, at: at(OUT), need: low + high });
        }
        // What the survey of this tile can't tell: the next tile's houses, and those drawn
        // from their outlines because the survey lacks them. The outlines tell of both.
        let mut unknown = false;
        for p in &own {
            let at = [p.at[0], -p.at[1]];
            for s in &input.shapes {
                charge(work, 1)?;
                unknown |= !s.surveyed_in(area) && !s.part && s.h >= high.max(4.) && s.holds(at);
            }
        }
        if !unknown {
            free.insert(i);
            probes.append(&mut own);
        }
    }
    for i in under(&probes, vertices, work)? {
        free.remove(&i);
    }
    Ok(free)
}

/// The walls with a surveyed roof high enough over one of their probes.
fn under(probes: &[Probe], vertices: &[Vertex], work: &mut u64) -> Result<HashSet<usize>> {
    let mut found = HashSet::new();
    if probes.is_empty() {
        return Ok(found);
    }
    let cell = |x: f64| (x / CELL).floor() as i64;
    let mut cells = HashMap::<(i64, i64), Vec<&Probe>>::new();
    for p in probes {
        cells.entry((cell(p.at[0]), cell(p.at[1]))).or_default().push(p);
    }
    charge(work, vertices.len() as u64 / 3)?;
    for t in vertices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|v| v.position.map(f64::from));
        let det = (b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0]);
        if det.abs() < 1e-6 {
            continue;
        }
        let [x, z] = [0, 2].map(|k| [a[k].min(b[k]).min(c[k]), a[k].max(b[k]).max(c[k])].map(cell));
        for i in x[0]..=x[1] {
            for j in z[0]..=z[1] {
                for p in cells.get(&(i, j)).into_iter().flatten() {
                    charge(work, 1)?;
                    let d = [p.at[0] - a[0], p.at[1] - a[2]];
                    let u = (d[0] * (c[2] - a[2]) - d[1] * (c[0] - a[0])) / det;
                    let v = ((b[0] - a[0]) * d[1] - (b[2] - a[2]) * d[0]) / det;
                    if u >= 0. && v >= 0. && u + v <= 1. && a[1] + u * (b[1] - a[1]) + v * (c[1] - a[1]) >= p.need {
                        found.insert(p.wall);
                    }
                }
            }
        }
    }
    Ok(found)
}

#[test]
fn only_a_roof_high_enough_over_a_probe_hides_its_wall() -> Result<()> {
    let at = |x: f32, y: f32, z: f32| Vertex { position: [x, y, z], normal: [0., 1., 0.], color: [1.; 3], uv: [0.; 2] };
    // A roof that climbs from 2 m at x = 0 to 12 m at x = 10, and an upright wall at x = 20.
    let mesh = [
        at(0., 2., 0.), at(10., 12., 0.), at(10., 12., 10.), at(0., 2., 0.), at(10., 12., 10.), at(0., 2., 10.),
        at(20., 0., 0.), at(20., 30., 0.), at(20., 30., 10.),
    ];
    let probe = |wall, x, z| Probe { wall, at: [x, z], need: 8. };
    let probes = [probe(0, 9., 2.), probe(1, 2., 7.), probe(2, 20., 5.), probe(3, -3., 5.), probe(4, 2., 7.), probe(4, 9., 2.)];
    let mut work = 0;
    assert_eq!(under(&probes, &mesh, &mut work)?, HashSet::from([0, 4]));
    assert!(work > 0);
    assert!(under(&[], &mesh, &mut work)?.is_empty());
    Ok(())
}

#[test]
fn a_house_is_the_surveys_only_within_its_own_tile() {
    let house = |own: bool, no_ipr: bool, neighbor: bool, bounds: [f64; 4]| {
        let mut s: Shape = serde_json::from_value(serde_json::json!({ "h": 9, "rings": [], "own": own, "noIpr": no_ipr })).unwrap();
        (s.neighbor, s.bounds) = (neighbor, bounds);
        s.surveyed_in([0., 0., 250., 250.])
    };
    let within = [10., 10., 20., 20.];
    assert!(house(true, false, false, within));
    assert!(house(false, false, true, within), "our own house as the next tile's file has it");
    assert!(!house(false, false, false, within), "reaches in from the next tile");
    assert!(!house(true, false, true, within), "the next tile's");
    assert!(!house(true, true, false, within), "drawn from its outline");
    assert!(!house(true, false, false, [240., 10., 260., 20.]), "on the edge");
}

#[test]
#[ignore = "actual tiles with fronts behind a porch, and with a true party wall"]
fn actual_fronts_without_a_neighbour_have_windows() -> Result<()> {
    use super::tests::{Files, ready};
    use crate::{facade_route::FacadeFamily, streaming::TileId, tile_job::{TileBytes, physics_budget::WorkerBudget}, tile_sources::TileSources};
    let files = Files(std::path::PathBuf::from(std::env::var_os("SOP_ACTUAL_PRAHA").unwrap()));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(TileSources::fetch(&files))?);
    // The middle of a wall in the map's metres, the way it faces, half its width, and
    // whether it has windows.
    for (id, [x, y], [nx, ny], half, windows) in [
        (TileId(68, 57), [-121.7, 1370.4], [0.44, -0.90], 7., true),
        (TileId(68, 65), [-165.4, 3356.7], [-0.27, 0.96], 7., true),
        (TileId(73, 56), [1112., 1067.8], [-0.96, -0.29], 14., false),
    ] {
        let mut bytes = ready(TileBytes::fetch(&files, &index, id))?;
        ready(bytes.fetch_shell(&files, &index, Request::Requested));
        let tile = bytes
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_worker_budget(WorkerBudget::Generated)
            .with_roof_clutter(false)
            .build_r1(index.clone(), Some(sources.clone()), None, || false)?;
        let (mut glazed, mut bare) = (0., 0.);
        for g in tile.facade_chunks.iter().filter(|c| matches!(c.family, FacadeFamily::Shell)).map(|c| &c.geometry) {
            for t in g.indices.as_chunks::<3>().0 {
                let v = t.map(|i| g.vertices[i as usize]);
                let on = v.iter().all(|v| {
                    let d = [f64::from(v.position[0]) - x, -f64::from(v.position[2]) - y];
                    (d[0] * nx + d[1] * ny).abs() < 0.6 && (d[1] * nx - d[0] * ny).abs() < half + 2.
                        && f64::from(v.normal[0]) * nx - f64::from(v.normal[2]) * ny > 0.99
                });
                if on {
                    *(if g.attributes[t[0] as usize].facade[3] < 5. { &mut glazed } else { &mut bare }) += super::tests::area(v);
                }
            }
        }
        println!("{id:?}: {glazed:.0} m2 with windows, {bare:.0} m2 bare");
        assert!(if windows { glazed > 100. && bare < 1. } else { glazed < 1. }, "{id:?}");
    }
    Ok(())
}
