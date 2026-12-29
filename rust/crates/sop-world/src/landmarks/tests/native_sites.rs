//! Every landmark of the native table on the real map: it loads on each of its tiles, hides the
//! surveyed house, whose triangles are all gone from what is drawn, leaves no error, and has no wall
//! in a way the map leads through the house.
//! Needs SOP_ACTUAL_PRAHA; SOP_SITES=a,b checks only those.
use super::*;
use crate::render_roles::Role;

/// Follows a way of the map where it runs inside the outline, in five lines up to 1.2 m to each side
/// and at three heights a person fills. Where it first meets a face of the model.
fn wall_in_the_way(way: &[[f64; 2]], width: f64, outline: &[crate::bounded::Polygon], model: &crate::models::landmarks::Prepared,
    ground: impl Fn(f64, f64) -> f64) -> Option<[f64; 3]> {
    let side = (width / 2. - 0.1).min(1.2);
    let inside = |p: glam::DVec2| outline.iter().any(|o| crate::bounded::in_polygon(o, p.x, p.y));
    for ends in way.windows(2) {
        let (a, b) = (glam::DVec2::from(ends[0]), glam::DVec2::from(ends[1]));
        let n = (a.distance(b) / 0.5).ceil().max(1.) as usize;
        let across = (b - a).normalize_or_zero().perp();
        for i in 0..n {
            let (p, q) = (a.lerp(b, i as f64 / n as f64), a.lerp(b, (i + 1) as f64 / n as f64));
            if !inside(p) || !inside(q) {
                continue;
            }
            for shift in [-1., -0.5, 0., 0.5, 1.] {
                let (p, q) = (p + across * side * shift, q + across * side * shift);
                for up in [0.5, 1.2, 2.] {
                    let from = glam::DVec3::new(p.x, ground(p.x, p.y) + up, -p.y);
                    let to = glam::DVec3::new(q.x, ground(q.x, q.y) + up, -q.y);
                    let hit = model.triangles.iter().any(|t| crosses(from, to, t.map(|v| glam::DVec3::from(model.positions[v as usize]))));
                    if hit {
                        return Some([p.x, p.y, up]);
                    }
                }
            }
        }
    }
    None
}

fn crosses(from: glam::DVec3, to: glam::DVec3, [a, b, c]: [glam::DVec3; 3]) -> bool {
    let (way, u, v) = (to - from, b - a, c - a);
    let h = way.cross(v);
    let det = u.dot(h);
    if det.abs() < 1e-12 {
        return false;
    }
    let s = from - a;
    let (x, k) = (s.dot(h) / det, s.cross(u));
    let (y, t) = (way.dot(k) / det, v.dot(k) / det);
    x >= 0. && y >= 0. && x + y <= 1. && (0. ..=1.).contains(&t)
}

#[test]
fn a_wall_across_a_way_is_met_and_one_beside_it_is_not() {
    let wall = |x: f64| [[x, 0., -5.], [x, 0., 5.], [x, 9., 0.]].map(glam::DVec3::from);
    let (from, to) = (glam::DVec3::new(0., 1., 0.), glam::DVec3::new(2., 1., 0.));
    assert!(crosses(from, to, wall(1.)));
    assert!(!crosses(from, to, wall(3.)));
}

#[test]
fn every_native_landmark_replaces_its_house_on_all_its_tiles() -> anyhow::Result<()> {
    let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let Some(map) = std::env::var_os("SOP_ACTUAL_PRAHA").map(PathBuf::from) else {
        eprintln!("SOP_ACTUAL_PRAHA is not set: nothing checked");
        return Ok(());
    };
    let (files, assets) = (Files(map), Files(public));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let table: serde_json::Value = serde_json::from_slice(crate::landmark_sites::CATALOGUES[1])?;
    let replaced: Vec<&str> = table["replaces"].as_array().into_iter().flatten().filter_map(|n| n.as_str()).collect();
    let only = std::env::var("SOP_SITES").ok();
    let mut wrong = Vec::new();
    for site in table["placed"].as_array().unwrap() {
        let name = site["name"].as_str().unwrap();
        if only.as_ref().is_some_and(|o| !o.split(',').any(|n| n == name)) {
            continue;
        }
        let mut hidden = 0;
        for key in site["tiles"].as_array().unwrap() {
            let (i, j) = key.as_str().unwrap().split_once('_').unwrap();
            let id = TileId(i.parse()?, j.parse()?);
            let mut tile = ready(TileBytes::fetch(&files, &index, id))?;
            ready(tile.fetch_landmarks(&assets, &index, &sources, &[]))?;
            #[cfg(not(target_arch = "wasm32"))]
            let tile = tile.with_ground_work(crate::ground_work::Profile::NativeFullCityCache49);
            let (world, chunks) = match tile.build_r1(index.clone(), Some(sources.clone()), None, || false) {
                Ok(built) => (built.world, built.chunks),
                Err(e) => {
                    wrong.push(format!("{name} on {key}: {e:#}"));
                    continue;
                }
            };
            let bank = &world.landmarks;
            for (n, e) in bank.errors.iter().filter(|(n, _)| n == name) {
                wrong.push(format!("{n} on {key}: {e}"));
            }
            for old in replaced.iter().filter(|old| bank.sites().any(|r| r.model.name.as_ref() == **old)) {
                wrong.push(format!("{old} on {key}: still there, though the native table replaces it"));
            }
            match bank.sites().find(|r| r.model.name.as_ref() == name) {
                None => wrong.push(format!("{name} on {key}: not there")),
                Some(r) => {
                    hidden += r.parents.len();
                    // Nothing of the old house is left in what is drawn: no face well above the ground inside the
                    // outline. (world.mesh is empty by now: the job hands its triangles over in chunks.)
                    // The ground, kerbs and garden walls have roles of their own, and may well run through under it.
                    let entry = sources.landmark_entries(id)?.find(|e| e.name == name).unwrap();
                    let (floor, mut drawn, mut left) = (r.model.bounds[0][1] + 4., 0, Vec::new());
                    for (c, t) in chunks.iter().flat_map(|c| c.indices.as_chunks::<3>().0.iter().map(move |t| (c, t))) {
                        let t = t.map(|i| c.vertices[i as usize]);
                        let [x, h, z] = std::array::from_fn(|k| t.iter().map(|v| f64::from(v.position[k])).sum::<f64>() / 3.);
                        drawn += 1;
                        if matches!(c.role, Role::Opaque | Role::OsmBuilding) && h > floor && entry.polygons.iter().any(|p| crate::bounded::in_polygon(p, x, -z)) {
                            left.push(format!("({x:.1}, {:.1}, {h:.1}) {:?} {:.1?}", -z, c.material, t[0].normal));
                        }
                    }
                    if drawn == 0 || !left.is_empty() {
                        let some = left.iter().step_by(left.len() / 6 + 1).map(String::as_str).collect::<Vec<_>>().join("; ");
                        wrong.push(format!("{name} on {key}: {} of {drawn} drawn triangles are left of the old house: {some}", left.len()));
                    }
                    if let Some(p) = &world.passages.prepared {
                        for way in &p.raw_passages {
                            if let Some(at) = wall_in_the_way(&way.pts, way.w, &entry.polygons, &r.model, |x, y| world.ground(x, y)) {
                                wrong.push(format!("{name} on {key}: the model stands in the map's way through the house at {at:.2?}"));
                            }
                        }
                    }
                    println!("{name} on {key}: hides {} triangles, {} whole and {} cut outlines, {} houses; model {} triangles",
                        r.parents.len(), r.solids.len(), r.partial_solids.len(), r.houses.len(), r.model.triangles.len());
                }
            }
        }
        if hidden == 0 {
            wrong.push(format!("{name}: hides nothing"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}
