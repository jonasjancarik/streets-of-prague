use crate::{AssetSource, MapIndex, streaming::TileId, tile_job::TileBytes};
use std::{
    future::Future,
    path::PathBuf,
    sync::Arc,
    task::{Context, Poll, Waker},
};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        crate::validate_path(p)?;
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(p)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("immediate actual Source files"),
    }
}
#[test]
fn patch_screen_matches_ordered_production_manifest_and_rejects_reversed_ownership() {
    let files = Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap();
    let raw = ready(files.read("landmarks.json")).unwrap();
    let sources = crate::tile_sources::TileSources::decode(Some(&raw)).unwrap();
    let mut donors = Vec::new();
    for x in -1..=(index.size[0] / index.tile).ceil() as i32 {
        for y in -1..=(index.size[1] / index.tile).ceil() as i32 {
            let tile = TileId(x, y);
            let mut rows = sources.landmark_entries(tile).unwrap()
                .filter(|e| e.tiles.len() == 2 && e.home != Some(tile));
            let first = rows.next();
            assert_eq!(super::may_receive_patch(tile), first.is_some(), "{tile:?}");
            if let Some(entry) = first {
                assert_eq!(super::coupled_neighbor(entry), Some(tile));
                assert!(rows.next().is_none());
                donors.push((entry.name.as_str(), tile));
            }
        }
    }
    assert_eq!(donors, [("rudolfinum", TileId(55,65)), ("tyn", TileId(57,64)),
        ("muzeum", TileId(59,61)), ("ludmila", TileId(60,59)), ("fantova", TileId(60,63))]);
    let mut manifest: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    let row = manifest.as_array_mut().unwrap().iter_mut().find(|r| r["name"] == "ludmila").unwrap();
    row["home"] = "60_59".into();
    let changed = crate::tile_sources::TileSources::decode(Some(&serde_json::to_vec(&manifest).unwrap())).unwrap();
    let entry = changed.all_landmark_entries().unwrap().find(|e| e.name == "ludmila").unwrap();
    assert_eq!(super::coupled_neighbor(entry), None);
}
#[test]
fn actual_native_bank_duplicate_interests_keep_complete_landmark_family() {
    use crate::streaming::{Budget, Cache, Coverage, Demand};
    let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
    let files = Files(data);
    let index = MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap();
    let sources = ready(crate::tile_sources::TileSources::fetch(&files)).unwrap();
    let coverage = Coverage::new(&index);
    // R218's genuine accepted Narodni Foot and actual third-person camera.
    let point = [-3640.4741134079554, 2419.6526843992638];
    let eye = [-3640.1241134079555, 2416.052684399264];
    let mut demands = coverage.demand(point, eye, point, 2).unwrap();
    assert_eq!((demands.len(), demands.iter().map(|d| d.tile).collect::<std::collections::BTreeSet<_>>().len()), (43, 25));
    // Same repeated 3x3 player/prediction/camera interests used by Native.
    for p in [point, point, eye] {
        for x in [-8., 0., 8.] { for y in [-8., 0., 8.] {
            let tile = coverage.at([p[0] + x, p[1] + y]).unwrap();
            demands.push(Demand { tile, priority: 0, required: true, cpu_required: false, gpu_requested: true });
        }}
    }
    let tyn = sources.all_landmark_entries().unwrap().find(|e| e.name == "tyn").unwrap();
    assert_eq!(tyn.tiles, [TileId(56,64), TileId(57,64)]);
    // A genuine independent Source home interest exercises its coupled donor;
    // this is not a claim that the failed packet recorded its triggering family.
    demands.push(Demand { tile: tyn.home.unwrap(), priority: 17, required: false, cpu_required: true, gpu_requested: true });
    let capacity = demands.capacity();
    assert!(demands.len() > 49);
    super::source_demands(sources.all_landmark_entries().unwrap(), &mut demands, 49, |_| Ok(false)).unwrap();
    // The pinned placed sites add Smetanovo and the shared north-932 /
    // east-kinsky tile to the original 25-tile view and Tyn pair.
    let mut expected = (52..=56).flat_map(|x| (59..=63).map(move |y|TileId(x,y)))
        .collect::<std::collections::BTreeSet<_>>();
    expected.extend([TileId(56,64),TileId(57,64),TileId(54,64),TileId(56,65)]);
    assert_eq!(demands.len(), expected.len());
    assert_eq!(demands.iter().map(|d| d.tile).collect::<std::collections::BTreeSet<_>>(),expected);
    assert_eq!(demands.capacity(), capacity, "existing private demand allocation covers the complete family");
    for tile in &tyn.tiles {
        let row = demands.iter().find(|r| r.tile == *tile).unwrap();
        assert!(row.cpu_required && row.gpu_requested);
    }
    let mut cache = Cache::<()>::new(Budget { tiles:49, cpu_bytes:2*1024*1024*1024, ..Default::default() }).unwrap();
    let retained = cache.reserve_temporary_cpu(1024).unwrap();
    cache.reconcile(demands).unwrap();
    assert_eq!(cache.counts().wanted, expected.len());
    assert_eq!(retained.bytes(), 1024);
    let before = cache.residents().map(|r|r.ticket).collect::<Vec<_>>();
    let mut full = index.tile_ids().filter(|id|!tyn.tiles.contains(id)).take(48).map(|tile|Demand { tile,priority:0,required:true,cpu_required:true,gpu_requested:true }).collect::<Vec<_>>();
    full.push(Demand {tile:tyn.home.unwrap(),priority:0,required:true,cpu_required:true,gpu_requested:true});
    assert!(super::source_demands(sources.all_landmark_entries().unwrap(), &mut full, crate::streaming::NATIVE_CPU_WORLDS, |_| Ok(false)).is_err(), "real unique mandatory overflow remains a refusal");
    assert_eq!(cache.residents().map(|r|r.ticket).collect::<Vec<_>>(), before, "private refusal cannot retire current owners");
    // An optional requested picture is a candidate until render-union
    // reconciliation. Keep its intent and the complete mandatory pair.
    let mut ranked = full.clone();
    let optional = ranked.iter_mut().find(|r|!tyn.tiles.contains(&r.tile)).unwrap();
    optional.required=false;
    optional.cpu_required=false;
    let optional=optional.tile;
    super::source_demands(std::iter::once(tyn), &mut ranked, crate::streaming::NATIVE_CPU_WORLDS, |_| Ok(true)).unwrap();
    assert_eq!(ranked.len(),50);
    assert_eq!(ranked.iter().filter(|r|r.required).count(),49);
    assert!(ranked.iter().any(|r|r.tile==optional && r.gpu_requested && !r.required));
    assert!(tyn.tiles.iter().all(|tile|ranked.iter().any(|r|r.tile==*tile && r.required)));
    // A real mandatory image pair fits when one other owner is CPU-only.
    let mut mixed = full.clone();
    let cpu=mixed.iter_mut().find(|r|!tyn.tiles.contains(&r.tile)).unwrap();
    cpu.required=false;
    cpu.gpu_requested=false;
    let mut narrow=mixed.clone();
    assert!(super::source_demands(std::iter::once(tyn), &mut narrow, 49, |_| Ok(true)).is_err());
    super::source_demands(std::iter::once(tyn), &mut mixed, 50, |_| Ok(true)).unwrap();
    assert_eq!(mixed.len(),50);
    assert_eq!(mixed.iter().filter(|d| d.required).count(),49);
    assert!(tyn.tiles.iter().all(|tile|mixed.iter().any(|d| d.tile==*tile && d.required)));

    drop(retained);
    assert_eq!(cache.counts().cpu_bytes, 0);
}
#[test]
fn actual_final_two_material_banks_publish_whole_source_geometry_and_context() {
    let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let files = Files(public.join("data/praha_now"));
    let assets = Files(public);
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
    let catalogue = Arc::new(
        crate::native_bins::Catalogue::decode(
            index.clone(),
            &ready(files.read("street-furniture.json")).unwrap(),
            &ready(files.read("lamps.bin.gz")).unwrap(),
        )
        .unwrap(),
    );
    for (name, id, parts, vertices, triangles) in [
        ("okamura", TileId(42, 62), 4, 8742, 2914),
        ("tancici", TileId(54, 59), 7, 42879, 14293),
    ] {
        let mut bytes = ready(TileBytes::fetch(&files, &index, id)).unwrap();
        ready(bytes.fetch_shell(&files, &index, crate::building_shell::Request::Requested));
        ready(bytes.fetch_landmarks_with_neighbors(&assets, &files, &index, &sources, &[], &[]))
            .unwrap();
        let tile = bytes
            .with_standing_request(crate::standing_trees::Request::Requested)
            .with_land_use_request(crate::land_use::Request::Requested)
            .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
            .with_static_tram_request(crate::static_tram::Request::Requested)
            .with_worker_budget(crate::tile_job::physics_budget::WorkerBudget::Maximum)
            .build_r1(
                index.clone(),
                Some(sources.clone()),
                Some(catalogue.clone()),
                || false,
            )
            .unwrap();
        assert!(tile.cpu_budget_bytes <= 96 * 1024 * 1024);
        assert!(tile.shell.unwrap().is_some() && tile.land_use.unwrap().is_some());
        assert!(tile.static_tram.unwrap().is_some());
        let fences = tile.mapped_fences.unwrap().unwrap();
        if name == "okamura" {
            assert_eq!(fences.stats.vertices, [4152, 32256, 0, 0, 0]);
            assert_eq!(fences.stats.hedge_leaf_vertices, 151480);
            assert_eq!(fences.stats.hedge_indices, 227220);
        }
        assert!(tile.world.standing.is_some() && tile.world.standing_error.is_none());
        assert!(tile.world.landmarks.errors.is_empty());
        let bank = &tile.world.landmarks.replacements;
        assert_eq!(bank.len(), 1);
        let model = &bank[0].model;
        assert_eq!(model.name.as_ref(), name);
        assert_eq!(
            (model.vertices.len(), model.triangles.len()),
            (vertices, triangles)
        );
        assert_eq!(
            (model.textures.len(), model.primitives.len()),
            (parts, parts)
        );
        assert!(model.atlases_ready());
        assert!(model.vertices.iter().all(|v| v.normal == [0., 1., 0.]));
        let mut first = 0;
        for (i, primitive) in model.primitives.iter().enumerate() {
            assert_eq!(primitive.first_triangle, first);
            assert_eq!(
                (primitive.texture, primitive.material_id()),
                (i as u32, i as u32)
            );
            assert!(primitive.double_sided());
            first += primitive.triangles;
        }
        assert_eq!(first as usize, triangles);
        // These real assets are unindexed TRIANGLES. Identity indices must
        // preserve every authored corner and its material's original order.
        for (i, triangle) in model.triangles.iter().enumerate() {
            assert_eq!(
                *triangle,
                [i as u32 * 3, i as u32 * 3 + 1, i as u32 * 3 + 2]
            );
        }
        assert!(tile.physics.unwrap().is_some());
    }
}
mod native_sites;
struct SurfaceAreas {
    area: [f64; 8],
    patterned: [f64; 8],
    glazing: f64,
}

fn native_site(
    id: TileId,
    name: &str,
    houses: usize,
    parents: usize,
) -> anyhow::Result<(Arc<crate::bounded::World>, SurfaceAreas)> {
    let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let files = Files(
        std::env::var_os("SOP_ACTUAL_PRAHA")
            .map(PathBuf::from)
            .unwrap_or_else(|| public.join("data/praha_now")),
    );
    let assets = Files(public);
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let mut tile = ready(TileBytes::fetch(&files, &index, id))?;
    ready(tile.fetch_landmarks(&assets, &index, &sources, &[]))?;
    // Match the native launcher's full-city terrain profile. Vyšehrad's
    // dense survey exceeds the shared terrain render allocation.
    #[cfg(not(target_arch = "wasm32"))]
    let tile = tile.with_ground_work(crate::ground_work::Profile::NativeFullCityCache49);
    let world = tile.build_r1(index, Some(sources), None, || false)?.world;
    let bank = &world.landmarks;
    assert!(bank.errors.is_empty(), "{:?}", bank.errors);
    let mut matches = bank.replacements.iter().filter(|r| r.model.name.as_ref() == name);
    let site = matches.next().expect("native landmark absent");
    assert!(matches.next().is_none());
    assert_eq!(site.parents.len(), parents, "unexpected survey coverage for {name}");
    assert_eq!(site.houses.len(), houses);
    assert_eq!(site.model.primitives.len(), 1);
    assert!(site.model.atlases_ready());
    // Test actual coverage so trim alone cannot pass for a finished wall or roof.
    // The upper bits select the material and the lower bits carry glass strength.
    let mut area = [0.0; 8];
    let mut glazing = 0.0;
    let mut patterned = [0.0; 8];
    for tri in &site.model.triangles {
        let [a, b, c] = tri.map(|i| glam::DVec3::from_array(site.model.positions[i as usize]));
        let square_metres = (b - a).cross(c - a).length() * 0.5;
        let tags = tri.map(|i| site.model.vertices[i as usize].finish[2] as u16);
        assert_eq!(tags, [tags[0]; 3], "finish or glass seam inside triangle");
        let family = usize::from(tags[0] >> 12);
        area[family] += square_metres;
        // A swatch mapped to a single point loses all stone or tile courses.
        let [u, v, w] = tri.map(|i| glam::Vec2::from_array(site.model.vertices[i as usize].uv));
        if (v - u).perp_dot(w - u).abs() > 1e-10 {
            patterned[family] += square_metres;
        }
        if tags[0] & 0xfff != 0 {
            assert_eq!(tags[0], 14, "historic panes must carry only the glass flag");
            glazing += square_metres;
        }
    }
    Ok((world, SurfaceAreas { area, patterned, glazing }))
}

#[test]
fn nuselsky_most_keeps_valley_roads_open_and_pier_leaves_solid() -> anyhow::Result<()> {
    use sop_core::play::Ground;
    for (row, name, piers, road) in [
        (54, "nuselsky-most-south", [515.85, 631.38], 602.0),
        (55, "nuselsky-most-north", [746.48, 861.65], 757.4),
    ] {
        let (world, finishes) = native_site(TileId(59, row), name, 0, 0)?;
        assert!(finishes.area[6] > 4000., "missing concrete box or piers");
        assert!(finishes.area[5] > 250., "missing steel screens");
        let centre = |y: f64| -2519.31 - (y - 680.67) * 0.0256;
        for y in piers {
            let x = centre(y);
            // The native grid rasterizes the sides of each 1.2 m wall. A cell
            // entirely inside the concrete need not intersect a triangle.
            for dx in [-3.3, 3.3] {
                for sign in [-1., 1.] {
                    for face in [0.65, 1.85] {
                        assert!(
                            [-0.15, 0., 0.15].iter().any(|d|
                                world.solid(x + dx, y + sign * (face + d))),
                            "open pier face at {x},{y} {dx},{sign},{face}"
                        );
                    }
                }
            }
            assert!(!world.solid(x, y), "blocked slot at {x},{y}");
            let deck = world.raw_level_height(x + 5., y, 2);
            assert!(deck.is_finite() && deck - world.ground(x + 5., y) > 30.);
            assert_ne!(world.walker_cell_at(x + 5., y, 2, deck), 255);
        }
        for dx in -14..=14 {
            assert!(!world.solid(centre(road) + f64::from(dx), road), "blocked road at {road}");
        }
    }
    Ok(())
}

#[test]
fn old_new_synagogue_shares_josefov_tile_and_keeps_cervena_open() -> anyhow::Result<()> {
    use sop_core::play::Ground;
    let (world, surfaces) = native_site(TileId(55, 65), "old-new-synagogue", 1, 72)?;
    assert!(world.landmarks.replacements.iter().any(|r| r.model.name.as_ref() == "faculty-of-arts"));
    assert!(surfaces.area[1] > 350.0, "missing lime plaster");
    assert!(surfaces.area[3] > 300.0, "missing brick gables");
    assert!(surfaces.patterned[7] > 650.0, "missing textured clay roofs");
    assert!(surfaces.glazing > 5.0, "missing reflective panes");
    // Sample the ridge and low north roof, then the open lane between the
    // synagogue and the town hall to the south. Heights are above sea level.
    let elevation = |x, y| world.index.reference() + world.rooftop_owned(x, y);
    assert!((elevation(-3363., 3384.8) - 207.).abs() < 0.3);
    assert!((elevation(-3363., 3393.) - 191.).abs() < 0.5);
    assert!(!world.solid(-3363., 3372.));
    Ok(())
}

#[test]
fn petrin_calvary_retains_the_approach_and_glazed_portal() -> anyhow::Result<()> {
    use sop_core::play::Ground;
    let (world, surfaces) = native_site(TileId(49, 62), "petrin-calvary", 1, 26)?;
    assert!(surfaces.patterned[7] > 60., "missing hipped clay roof");
    assert!(surfaces.area[2] > 100., "missing entrance steps and side walls");
    assert!(surfaces.area[5] > 18., "missing metal fittings");
    assert!(surfaces.glazing > 3., "missing door glazing");
    let elevation = |x, y| world.index.reference() + world.rooftop_owned(x, y);
    assert!((elevation(-4952.55, 2621.1) - 335.31).abs() < 0.4);
    assert!((elevation(-4949.73, 2621.27) - 339.60).abs() < 0.7);
    assert!(!world.solid(-4960., 2621.));
    Ok(())
}

#[test]
fn petrin_holy_sepulchre_keeps_both_paths_clear() -> anyhow::Result<()> {
    use sop_core::play::Ground;
    // The survey only has the hexagonal lantern. The mapped chapel also
    // owns a separate extrusion running north to the end of the footway.
    let (world, surfaces) = native_site(TileId(49, 62), "petrin-holy-sepulchre", 1, 22)?;
    assert!(surfaces.patterned[1] > 130., "missing incised plaster");
    assert!(surfaces.area[2] > 100., "missing stone arcade");
    assert!(surfaces.area[5] > 80., "missing metal cap");
    let elevation = |x, y| world.index.reference() + world.rooftop_owned(x, y);
    assert!((elevation(-5007.49, 2651.12) - 333.87).abs() < 0.4);
    assert!((elevation(-5008., 2656.) - 328.43).abs() < 0.3);
    for (x, y) in [(-5003.85, 2653.), (-5012.95, 2653.), (-5007.56, 2660.)] {
        assert!(!world.solid(x, y), "blocked path at {x},{y}");
    }
    Ok(())
}

#[test]
fn petrin_st_lawrence_preserves_the_path_and_both_belfries() -> anyhow::Result<()> {
    use sop_core::play::Ground;
    // Keep party walls shared with the two taller neighbours to the south.
    let (world, surfaces) = native_site(TileId(49, 62), "petrin-st-lawrence", 1, 231)?;
    for name in ["petrin-mirror-maze", "petrin-tower"] {
        assert!(world.landmarks.replacements.iter().any(|r| r.model.name.as_ref() == name));
    }
    assert!(surfaces.area[1] > 1_200., "missing plaster");
    assert!(surfaces.patterned[7] > 600., "missing clay tile courses");
    assert!(surfaces.area[5] > 200., "missing copper caps");
    assert!(surfaces.glazing > 40., "missing reflective panes");
    let elevation = |x, y| world.index.reference() + world.rooftop_owned(x, y);
    // Sample the shoulders of the three domes, clear of the finials.
    for x in [-4979.24, -4968.34] {
        assert!((elevation(x, 2612.71 + (x + 4974.) * 0.087) - 346.85).abs() < 0.6);
    }
    assert!((elevation(-4972.65, 2608.1) - 345.16).abs() < 0.5);
    assert!(!world.solid(-4975., 2620.));
    Ok(())
}

#[test]
fn petrin_mirror_maze_replaces_the_gate_and_keeps_the_approach_open() -> anyhow::Result<()> {
    use sop_core::play::Ground;
    let (world, surfaces) = native_site(TileId(49, 62), "petrin-mirror-maze", 1, 102)?;
    assert!(surfaces.patterned[4] > 460.0, "missing painted boards");
    assert!(surfaces.area[5] > 180.0, "missing metal roofs");
    assert!(surfaces.glazing > 45.0, "missing exhibition skylight");
    let elevation = |x, y| world.index.reference() + world.rooftop_owned(x, y);
    assert!((elevation(-4964.23, 2649.66) - 340.24).abs() < 1.4);
    assert!((elevation(-4965., 2666.) - 330.4).abs() < 0.4);
    assert!(!world.solid(-4964., 2645.));
    Ok(())
}

#[test]
fn st_martin_rotunda_has_tiled_cones_and_clear_vysehrad_paths() -> anyhow::Result<()> {
    use sop_core::play::Ground;
    // The survey projects the eaves to the ground. Using just the OSM
    // wall radius leaves nine generic façade triangles on the west.
    let (world, surfaces) = native_site(TileId(56, 54), "st-martin-rotunda", 1, 242)?;
    assert!(surfaces.patterned[2] > 450.0, "missing opuka courses");
    assert!(surfaces.patterned[7] > 105.0, "missing radial clay tiles");
    assert!(surfaces.glazing > 2.5, "missing leaded glass");
    // Sample the lantern, nave and eastern apse in Bpv, then the approaches.
    let elevation = |x, y| world.index.reference() + world.rooftop_owned(x, y);
    assert!((elevation(-3154., 446.5) - 246.21).abs() < 0.3);
    assert!((elevation(-3156.6, 446.1) - 241.45).abs() < 0.3);
    assert!((elevation(-3148., 447.6) - 238.03).abs() < 0.3);
    assert!(!world.solid(-3152.75, 440.8));
    assert!(!world.solid(-3145., 447.6));
    Ok(())
}

#[test]
fn actual_theatre_world_replaces_exact_ipr_roof_and_porch_with_complete_authored_ir() {
    use sop_core::play::Ground;
    let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let files = Files(public.join("data/praha_now"));
    let assets = Files(public);
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
    let id = TileId(54, 61);
    let old = ready(TileBytes::fetch(&files, &index, id))
        .unwrap()
        .build_with_sources(index.clone(), Some(sources.clone()))
        .unwrap();
    assert!(old.world.landmarks.replacements.is_empty());
    let mut bytes = ready(TileBytes::fetch(&files, &index, id)).unwrap();
    ready(bytes.fetch_shell(&files, &index, crate::building_shell::Request::Requested));
    ready(bytes.fetch_landmarks(&assets, &index, &sources, &[])).unwrap();
    let candidate = bytes
        .build_r1(index.clone(), Some(sources.clone()), None, || false)
        .unwrap();
    assert!(
        candidate.world.landmarks.errors.is_empty(),
        "{:?}",
        candidate.world.landmarks.errors
    );
    let models = &candidate.world.landmarks.replacements;
    assert_eq!(models.len(), 1);
    let p = &models[0];
    assert_eq!(p.model.name.as_ref(), "divadlo");
    assert_eq!(p.parents, (0..710).collect::<Vec<_>>());
    assert_eq!(p.solids, [3]);
    assert_eq!(p.houses, [3, 41, 42]);
    let ir = candidate.physics.as_ref().unwrap().as_ref().unwrap();
    let authored = ir
        .layers()
        .iter()
        .filter(|l| l.provenance() == crate::physics_source::Provenance::Landmark)
        .collect::<Vec<_>>();
    assert_eq!(authored.len(), 1);
    assert_eq!(
        authored[0].triangles().len() + authored[0].degenerate_triangles(),
        p.model.triangles.len()
    );
    assert!(candidate.world.rooftop_owned(-3728., 2355.).is_finite());
    // Authentic carriage porch. The old survey/outline obstruction remains in
    // the still-held old World while the authored entrance can become walkable.
    let samples = (0..23)
        .flat_map(|i| (0..24).map(move |j| [-3757. + j as f64 * 0.5, 2386. + i as f64 * 0.5]))
        .filter(|p| old.world.solid(p[0], p[1]) && !candidate.world.solid(p[0], p[1]))
        .collect::<Vec<_>>();
    for p in [
        [-3754., 2390.],
        [-3752., 2392.],
        [-3750., 2392.],
        [-3749., 2393.],
    ] {
        eprintln!(
            "PORCH {:?} old={} new={} ground={} roof={}",
            p,
            old.world.solid(p[0], p[1]),
            candidate.world.solid(p[0], p[1]),
            candidate.world.ground(p[0], p[1]),
            candidate.world.rooftop_owned(p[0], p[1])
        );
    }
    assert!(!samples.is_empty(), "actual Theatre porch opening absent");
    let wall_faces = p
        .model
        .triangles
        .iter()
        .filter(|ids| {
            let v = ids.map(|i| p.model.positions[i as usize]);
            let x = v.iter().map(|p| p[0]).sum::<f64>() / 3.;
            let y = -v.iter().map(|p| p[2]).sum::<f64>() / 3.;
            let floor = candidate.world.ground(x, y);
            let lo = v.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
            let hi = v.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
            hi - lo > 1. && lo < floor + 1.5 && hi > floor + 0.2 && candidate.world.solid(x, y)
        })
        .count();
    assert!(
        wall_faces > 0,
        "actual low authored wall triangles lost their raster collision"
    );
    for (x, y) in [(-3752., 2392.), (-3750., 2392.)] {
        assert!(
            !candidate.world.solid(x, y),
            "actual carriage passage must remain clear"
        );
        assert!(candidate.world.rooftop_owned(x, y) > candidate.world.ground(x, y) + 4.);
    }
    let metadata: serde_json::Value =
        serde_json::from_slice(&ready(files.read("tiles/54_61.json")).unwrap()).unwrap();
    let edge = metadata["walk"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "1548825606>1548825608>0")
        .unwrap();
    let points = edge["pts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
        .collect::<Vec<_>>();
    for segment in points.windows(2) {
        let length = (segment[1][0] - segment[0][0]).hypot(segment[1][1] - segment[0][1]);
        let steps = (length * 4.).ceil() as usize;
        for n in 0..=steps {
            let f = n as f64 / steps as f64;
            let p = std::array::from_fn::<_, 2, _>(|k| {
                segment[0][k] + (segment[1][k] - segment[0][k]) * f
            });
            assert!(
                !sop_core::play::foot_blocked(&candidate.world, p[0], p[1]),
                "actual Source porch walk footprint blocked at {p:?}"
            );
        }
    }
    assert!(candidate.cpu_budget_bytes <= crate::tile_job::physics_budget::RETAINED_BYTES);
    assert!(old.world.landmarks.replacements.is_empty());
    eprintln!(
        "Theatre whole Source PASS parents={} modelTriangles={} candidateCPU={} modelCPU={} modelGPU={} porch_clear={:?} shell={:?}",
        p.parents.len(),
        p.model.triangles.len(),
        candidate.cpu_budget_bytes,
        p.model.retained_bytes(),
        p.model.gpu_bytes(),
        samples.first(),
        candidate.shell.as_ref().map(|p| p.is_some())
    );
    // A later source recapture reuses the admitted immutable model; its genuine
    // atlas/geometry is also what GPU recovery uploads, without another decode.
    let mut next = ready(TileBytes::fetch(&files, &index, id)).unwrap();
    ready(next.fetch_landmarks(&assets, &index, &sources, models)).unwrap();
    let next = next.build_r1(index, Some(sources), None, || false).unwrap();
    assert_eq!(next.world.landmarks.replacements.len(), 1);
    assert!(Arc::ptr_eq(
        &p.model,
        &next.world.landmarks.replacements[0].model
    ));
    assert_eq!(p.digest, next.world.landmarks.replacements[0].digest);
}

#[test]
fn actual_square_five_offers_keep_other_owners_and_admit_column_hus_together() {
    use sop_core::play::{Ground, foot_blocked};
    let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let files = Files(public.join("data/praha_now"));
    let assets = Files(public);
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
    let catalogue = Arc::new(
        crate::native_bins::Catalogue::decode(
            index.clone(),
            &ready(files.read("street-furniture.json")).unwrap(),
            &ready(files.read("lamps.bin.gz")).unwrap(),
        )
        .unwrap(),
    );
    let id = TileId(56, 64);
    assert_eq!(
        sources
            .landmark_entries(id)
            .unwrap()
            .filter(|e| e.home == Some(id))
            .count(),
        5
    );
    let mut bytes = ready(TileBytes::fetch(&files, &index, id)).unwrap();
    ready(bytes.fetch_shell(&files, &index, crate::building_shell::Request::Requested));
    ready(bytes.fetch_landmarks(&assets, &index, &sources, &[])).unwrap();
    let tile = bytes
        .with_standing_request(crate::standing_trees::Request::Requested)
        .with_land_use_request(crate::land_use::Request::Requested)
        .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
        .with_static_tram_request(crate::static_tram::Request::Requested)
        .build_r1(
            index.clone(),
            Some(sources.clone()),
            Some(catalogue.clone()),
            || false,
        )
        .unwrap();
    let world = &tile.world;
    let bank = &world.landmarks;
    assert!(
        bank.attempted,
        "current-World unsupported offers must settle before optional replanning"
    );
    assert_eq!(
        bank.replacements
            .iter()
            .map(|p| p.model.name.as_ref())
            .collect::<Vec<_>>(),
        ["radnice", "mikulas", "hus", "sloup"]
    );
    assert_eq!(
        bank.errors.iter().map(|e| e.0.as_str()).collect::<Vec<_>>(),
        ["tyn"]
    );
    assert!(bank.errors[0].1.contains("multi-tile"));
    assert_eq!(bank.parents().len(), 1717);
    assert_eq!(bank.replacements[0].parents.len(), 893);
    assert_eq!(bank.replacements[1].parents.len(), 824);
    assert_eq!(bank.replacements[0].partial_solids, [12]);
    assert_eq!(bank.replacements[1].partial_solids, [7]);
    assert!(bank.replacements[2].houses.is_empty());
    assert_eq!(bank.replacements[3].houses, [101]);
    assert!(
        bank.replacements
            .iter()
            .all(|p| p.solids.is_empty() && p.model.owns(&index))
    );
    let baseline = ready(TileBytes::fetch(&files, &index, id))
        .unwrap()
        .with_standing_request(crate::standing_trees::Request::Requested)
        .with_land_use_request(crate::land_use::Request::Requested)
        .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
        .with_static_tram_request(crate::static_tram::Request::Requested)
        .build_r1(index.clone(), Some(sources), Some(catalogue), || false)
        .unwrap();
    let m = &world.tiles[0].metadata;
    // Substituting models changes authored contacts, never the independent
    // tiles.ts worker footprints used for flood, parking and crowd placement.
    assert_eq!(baseline.world.landmark_base_grid().len(), world.landmark_base_grid().len());
    for cell in 0..world.landmark_base_grid().len() {
        assert_eq!(baseline.world.placement_at(cell), world.placement_at(cell),
            "model substitution changed Source placement at {cell}");
    }
    let mut outside = [0usize; 2];
    let mut inside = [0usize; 2];
    let mut kept_other_rows = 0;
    let mut overlapping = 0;
    for r in 0..500 {
        for c in 0..500 {
            let p = [
                m.r#box[0] + (c as f64 + 0.5) / 2.,
                m.r#box[1] + (r as f64 + 0.5) / 2.,
            ];
            for (n, owner) in bank.replacements[..2].iter().enumerate() {
                let row = owner.partial_solids[0] as usize;
                if !crate::bounded::in_polygon(&m.solid[row], p[0], p[1]) {
                    continue;
                }
                let cut = owner
                    .footprints
                    .iter()
                    .any(|poly| crate::bounded::in_polygon(poly, p[0], p[1]));
                if cut {
                    inside[n] += 1;
                    let other =
                        m.solid.iter().enumerate().any(|(i, poly)| {
                            i != row && crate::bounded::in_polygon(poly, p[0], p[1])
                        });
                    if other {
                        overlapping += 1;
                        assert!(
                            world.solid(p[0], p[1]),
                            "other overlapping Source row was erased {p:?}"
                        );
                    }
                } else {
                    outside[n] += 1;
                    assert!(
                        world.solid(p[0], p[1]),
                        "neighbor part of genuine shared solid was erased {p:?}"
                    );
                }
            }
            let cut = bank.replacements.iter().any(|owner| {
                owner
                    .footprints
                    .iter()
                    .any(|poly| crate::bounded::in_polygon(poly, p[0], p[1]))
            });
            if !cut && baseline.world.solid(p[0], p[1]) {
                kept_other_rows += 1;
                assert!(
                    world.solid(p[0], p[1]),
                    "other Source contribution erased {p:?}"
                );
            }
        }
    }
    assert_eq!(inside, [6084, 4095]);
    assert_eq!(outside, [7008, 4992]);
    assert!(kept_other_rows > 12000);
    eprintln!(
        "Square partial solid integrity inside={inside:?} outside={outside:?} preserved_other={kept_other_rows} overlapping_other_rows={overlapping}"
    );
    let ir = tile.physics.as_ref().unwrap().as_ref().unwrap();
    assert_eq!(
        ir.layers()
            .iter()
            .filter(|l| l.provenance() == crate::physics_source::Provenance::PristineIpr)
            .map(|l| l.triangles().len())
            .sum::<usize>(),
        14517
    );
    assert_eq!(
        ir.layers()
            .iter()
            .filter(|l| l.provenance() == crate::physics_source::Provenance::Landmark)
            .map(|l| l.triangles().len())
            .sum::<usize>(),
        62245
    );
    assert_eq!(world.passages.declared, 19);
    assert!(world.passages.prepared.is_none());
    assert!(
        tile.shell.as_ref().unwrap().is_some()
            && tile.land_use.as_ref().unwrap().is_some()
            && tile.mapped_fences.as_ref().unwrap().is_some()
            && tile.static_tram.as_ref().unwrap().is_some()
    );
    // Authentic footway to the Square, then a short clear plaza connector.
    // Use Core's actual five probes, rather than a synthetic free-space path.
    let route: [[f64; 2]; 3] = [[-3120.88, 3106.59], [-3145.8, 3098.19], [-3159., 3088.]];
    for pair in route.windows(2) {
        let length = (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
        let steps = (length * 4.).ceil() as usize;
        for n in 0..=steps {
            let f = n as f64 / steps as f64;
            let p = std::array::from_fn::<_, 2, _>(|k| pair[0][k] + (pair[1][k] - pair[0][k]) * f);
            assert!(
                !foot_blocked(world, p[0], p[1]),
                "actual square approach blocked {p:?}"
            );
            assert!(world.height(p[0], p[1]).is_finite());
        }
    }
    assert!(tile.cpu_budget_bytes <= crate::tile_job::physics_budget::RETAINED_BYTES);
    eprintln!(
        "Square whole Source PASS ready=Radnice+Mikulas+Hus+Column fallback=Tyn CPU={} modelGPU={} sourceT={} sourceV={}",
        tile.cpu_budget_bytes,
        bank.gpu_bytes(),
        ir.stats().triangles,
        ir.stats().vertices
    );
}

#[test]
#[ignore = "requires SOP_SURVEY_DATA with the Old Town Square V2 passage bank"]
fn surveyed_square_passages_and_five_landmarks_share_three_donors() -> anyhow::Result<()> {
    use crate::{native_wires::Coverage, streaming::Ticket};
    let files = Files(std::env::var_os("SOP_SURVEY_DATA").expect("survey map").into());
    let assets = Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let build_profile = |id, donors: &[Coverage], capture: bool, refined: bool,
                         previous: &[Arc<crate::landmarks::Replacement>]| -> anyhow::Result<_> {
        let mut input = ready(TileBytes::fetch(&files, &index, id))?
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_standing_request(crate::standing_trees::Request::Requested)
            .with_land_use_request(crate::land_use::Request::Requested)
            .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
            .with_static_tram_request(crate::static_tram::Request::Requested)
            .with_ground_relief_request(crate::ground_relief::Request::Requested);
        ready(input.fetch_shell(&files, &index, crate::building_shell::Request::Requested));
        ready(input.fetch_ground_relief(&files, &index));
        if sources.traffic_sign_source().is_some() {
            ready(input.fetch_traffic_signs(&files, &index, &sources, Default::default(), &|| false))?;
        }
        if !donors.is_empty() || id == TileId(58, 64) {
            ready(input.fetch_landmarks_with_neighbors(&assets, &files, &index, &sources, previous, donors))?;
        }
        if refined {
            use crate::tile_job::physics_budget::WorkerBudget;
            let budget = if donors.is_empty() { WorkerBudget::Generated } else { WorkerBudget::Maximum };
            input = input.with_worker_budget(budget).with_roof_clutter(false)
                .with_ground_spacing(crate::ground_quality::Spacing { fine: 4., flat: 8. })?;
            input.build_with_sources_and_coverage_and_bins(
                index.clone(), Some(sources.clone()), donors, None, || false,
            )
        } else if capture {
            input.build_r1_with_coverage(index.clone(), Some(sources.clone()), None, donors, || false)
        } else {
            use crate::tile_job::physics_budget::WorkerBudget;
            let budget = if donors.is_empty() {
                WorkerBudget::SourceGround
            } else {
                WorkerBudget::for_ground_donors(donors)?
            };
            input.with_worker_budget(budget).with_source_ground().build_with_sources_and_coverage_and_bins(
                index.clone(), Some(sources.clone()), donors, None, || false,
            )
        }
    };
    let build = |id, donors: &[Coverage], capture| build_profile(id, donors, capture, false, &[]);
    {
        let home = TileId(51, 64);
        let north = TileId(51, 65);
        let refined = |tile, donors: &[Coverage]| build_profile(tile, donors, false, true, &[]);
        let pin = |tile, generation, page: &crate::tile_job::PreparedTile|
            Coverage::from_prepared_ground(Ticket { tile, generation }, page);
        let cold = refined(home, &[])?;
        let neighbor = refined(north, &[pin(home, 1, &cold)?])?;
        let page = refined(home, &[pin(north, 2, &neighbor)?])?;
        assert_eq!(page.world.landmarks.replacements[0].model.name.as_ref(), "mikulas-ms");
        let current = pin(home, 3, &page)?;
        let model_bytes = page.world.landmarks.replacements[0].model.retained_bytes();
        assert!(current.temporary_bytes() > model_bytes && model_bytes > 0);
        eprintln!("refined home {} model {model_bytes}", current.temporary_bytes());
        let joined = refined(north, &[current])?;
        assert_eq!(joined.source_digest, neighbor.source_digest);
        assert!(joined.world.passages.prepared.is_some());
        assert_eq!(joined.world.passages.required_ground_neighbors(), [home]);
        assert_eq!(joined.world.render_spacing, neighbor.world.render_spacing);
        assert!(!joined.world.render_roof_clutter && joined.physics.as_ref().unwrap().is_none());
    }
    {
        let page = build(TileId(58, 64), &[], false)?;
        let marks = &page.world.landmarks;
        assert!(marks.errors.is_empty(), "{:?}", marks.errors);
        assert_eq!(marks.replacements[0].model.name.as_ref(), "obecni");
        assert!(marks.replacements[0].model.atlases_ready());
        assert!(page.physics.as_ref().unwrap().is_none());
        eprintln!("Municipal House worker output {} model {}", page.cpu_budget_bytes, marks.replacements[0].model.retained_bytes());
    }
    {
        use crate::tile_job::physics_budget::WorkerBudget;
        let home = TileId(52, 63);
        let north = TileId(52, 64);
        let ground = build(north, &[], false)?;
        let pins = [Coverage::from_prepared_ground(Ticket { tile: north, generation: 1 }, &ground)?];
        let budget = WorkerBudget::for_ground_donors(&pins)?;
        assert_eq!(budget.bytes(), WorkerBudget::SourceGround.bytes());
        assert!(budget.actual_phases());
        assert!(budget.bytes() <= 351_465_777);
        let page = build(home, &pins, false)?;
        assert_eq!(page.world.passages.required_ground_neighbors(), [north]);
        assert!(page.world.passages.prepared.is_some());
        assert!(page.world.landmarks.errors.is_empty(), "{:?}", page.world.landmarks.errors);
        assert!(page.physics.as_ref().unwrap().is_none());
        let west = TileId(51, 64);
        let side = build(west, &[], false)?;
        let donors = [
            Coverage::from_prepared_ground(Ticket { tile: west, generation: 2 }, &side)?,
            Coverage::from_prepared_ground(Ticket { tile: home, generation: 3 }, &page)?,
        ];
        let joined = build(north, &donors, false)?;
        assert!(joined.world.passages.prepared.is_some());
        check_paving(&joined, crate::MaterialFamily::AreaSetts, 6);
    }
    {
        let home = TileId(51, 64);
        let north = TileId(51, 65);
        let pending = build(home, &[], false)?;
        assert_eq!(pending.world.passages.pending_ground_neighbors(), [north]);
        assert!(pending.world.source_ground);
        let ground = build(north, &[], false)?;
        let pin = Coverage::from_prepared_ground(Ticket { tile: north, generation: 1 }, &ground)?;
        let ready = build(home, &[pin], false)?;
        assert!(ready.world.passages.prepared.is_some());
        assert_eq!(ready.world.passages.required_ground_neighbors(), [north]);
        assert!(ready.world.landmarks.errors.is_empty(), "{:?}", ready.world.landmarks.errors);
        assert_eq!(ready.world.landmarks.replacements[0].model.name.as_ref(), "mikulas-ms");
    }
    // The reverse direction needs the actual old home ground while building
    // the adjacent alias. Without it the donor loses unrelated openings.
    {
        let home = TileId(54, 65);
        let east = TileId(55, 65);
        let seed = build(home, &[], true)?;
        let base = Coverage::from_prepared_ground(Ticket { tile: home, generation: 1 }, &seed)?;
        let donor = build(east, std::slice::from_ref(&base), false)?;
        assert!(donor.world.passages.prepared.is_some());
        assert_eq!(donor.world.passages.required_ground_neighbors(), [home]);
        let pin = Coverage::from_prepared_ground(Ticket { tile: east, generation: 2 }, &donor)?;
        let missing = build(home, std::slice::from_ref(&pin), false)?;
        assert!(missing.world.landmarks.errors.iter().any(|(name, error)|
            name == "rudolfinum" && error.contains("multi-tile landmark changed unrelated Source cell")
        ));
        drop(missing);
        let pins = [pin, base];
        use crate::tile_job::physics_budget::WorkerBudget;
        assert_eq!(WorkerBudget::for_ground_donors(&pins)?.bytes(), WorkerBudget::SourceGround.bytes());
        let model = build(home, &pins, false)?;
        check_paving(&model, crate::MaterialFamily::AreaAsphalt, 1);
        let marks = &model.world.landmarks;
        assert!(marks.errors.is_empty(), "{:?}",marks.errors);
        assert!(model.world.passages.prepared.is_some());
        let alias = &marks.replacements[0].neighbors[0];
        assert!(alias.prepared_owner(&donor.world));
        assert_eq!(alias.changed_cells(), 1629);
        assert!(model.wires.is_ok(), "{:?}", model.wires.as_ref().err());
        // A later Scene capture replaces the already-authored home. Its
        // reverse passage pin now retains the decoded Rudolfinum model.
        let owner = Coverage::from_prepared_ground(Ticket { tile: home, generation: 3 }, &model)?;
        let [east_pin, _] = pins;
        let captured = build_profile(home, &[east_pin, owner], true, false, &marks.replacements)?;
        let rebuilt = &captured.world.landmarks;
        assert!(rebuilt.errors.is_empty(), "{:?}", rebuilt.errors);
        let grid = &rebuilt.replacements[0].neighbors[0];
        assert!(grid.prepared_owner(&donor.world));
        assert_eq!(grid.changed_cells(), 1629);
    }
    fn check_paving(page: &crate::tile_job::PreparedTile, family: crate::MaterialFamily, polygons: usize) {
        let paved = page.world.paved.as_ref().unwrap();
        assert!(paved.error.is_none(), "{paved:?}");
        assert!(paved.stats.phase_peak <= crate::tile_job::physics_budget::WorkerBudget::SourceGround.bytes());
        assert!(paved.stats.work <= paved.stats.work_cap);
        assert!(paved.road_laying.as_ref().unwrap().error.is_none());
        assert_eq!(paved.stats.polygons, polygons);
        assert!(paved.stats.triangles > 0);
        assert!(page.chunks.iter().any(|c| c.material == family));
        assert_eq!(paved.square_laying.is_some(), family == crate::MaterialFamily::AreaSetts);
        assert!(paved.square_laying.is_none_or(|r| r.error.is_none()));
        eprintln!("paving {:?} {:?}", page.world.bounds, paved.stats);
    }
    let home = TileId(56, 64);
    let pending = build(home, &[], true)?;
    let required = pending.world.passages.pending_ground_neighbors();
    assert_eq!(required, [TileId(55, 64), TileId(56, 63)]);
    let mut donors = Vec::new();
    for tile in required.iter().copied().chain([TileId(57, 64)]) {
        donors.push(Coverage::from_prepared_ground(Ticket { tile, generation: 1 }, &build(tile, &[], true)?)?);
    }
    let page = build(home, &donors, true)?;
    let paved = page.world.paved.as_ref().unwrap();
    assert!(paved.error.is_none(), "{paved:?}");
    assert_eq!(paved.stats.polygons, 6);
    assert!(paved.stats.triangles > 0 && paved.stats.work <= paved.stats.work_cap);
    assert!(paved.road_laying.as_ref().unwrap().error.is_none());
    assert!(paved.square_laying.as_ref().unwrap().error.is_none());
    let marks = &page.world.landmarks;
    assert!(marks.errors.is_empty(), "{:?}", marks.errors);
    assert_eq!(marks.replacements.iter().map(|r| r.model.name.as_ref()).collect::<Vec<_>>(),
        ["tyn", "radnice", "mikulas", "hus", "sloup"]);
    assert!(marks.replacements.iter().all(|r| r.model.atlases_ready()));
    assert_eq!(marks.replacements[0].neighbors.len(), 1);
    let edits = &page.world.passages.prepared.as_ref().unwrap().edits;
    assert_eq!(edits.len(), 389);
    assert!(edits.iter().all(|e| !marks.excludes(e.parent)));
    assert!(page.physics.as_ref().unwrap().as_ref().unwrap().stats().triangles > 0);
    // The west passage also requires the square after all five models load.
    let square = Coverage::from_prepared_ground(Ticket { tile: home, generation: 2 }, &page)?;
    let ground = build(TileId(55, 64), std::slice::from_ref(&square), false)?;
    assert!(ground.world.passages.prepared.is_some());
    assert!(ground.physics.as_ref().unwrap().is_none());
    let west = build(TileId(55, 64), &[square], true)?;
    assert!(west.world.passages.prepared.is_some());
    assert_eq!(west.world.passages.required_ground_neighbors(), [home]);
    assert!(west.physics.as_ref().unwrap().as_ref().unwrap().stats().triangles > 0);

    // The Mostecká donor has its own reverse passage. Keep its actual decoded
    // model charged alongside the entire ordinary ground publication.
    let south = TileId(54, 63);
    let north = TileId(54, 64);
    let seed = Coverage::from_prepared_ground(Ticket { tile: south, generation: 1 }, &build(south, &[], true)?)?;
    let model = build(north, &[seed], false)?;
    let pins = [Coverage::from_prepared_ground(Ticket { tile: north, generation: 2 }, &model)?];
    let budget = crate::tile_job::physics_budget::WorkerBudget::for_ground_donors(&pins)?;
    assert!(budget.bytes() > crate::tile_job::physics_budget::WorkerBudget::SourceGround.bytes());
    assert!(budget.bytes() <= 382_304_202);
    let replacement = build(south, &pins, false)?;
    assert!(replacement.world.passages.prepared.is_some());
    assert!(replacement.physics.as_ref().unwrap().is_none());
    Ok(())
}

#[test]
fn actual_tyn_whole_square_fits_with_eastern_source_grid_and_same_source_retarget() {
    check_tyn_square(false);
}

#[test]
fn actual_tyn_whole_native_square_and_same_source_retarget() {
    check_tyn_square(true);
}

fn check_tyn_square(placed: bool) {
    use crate::{
        native_wires::Coverage,
        streaming::{Budget, Cache, Demand},
    };
    use sop_core::play::{Ground, foot_blocked};
    let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let files = Files(
        std::env::var_os("SOP_ACTUAL_PRAHA")
            .map(PathBuf::from)
            .unwrap_or_else(|| public.join("data/praha_now")),
    );
    let assets = Files(public);
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    // The original survey uses a donor patch. In the placed catalogue
    // both tiles prepare their own collision from the pinned model.
    let sources = Arc::new(if placed {
        ready(crate::tile_sources::TileSources::fetch(&files)).unwrap()
    } else {
        let raw = ready(files.read("landmarks.json")).unwrap();
        let mut survey = crate::tile_sources::TileSources::decode(Some(&raw)).unwrap();
        let signs = ready(crate::tile_sources::TileSources::fetch(&files)).unwrap();
        survey.road_signs = signs.road_signs;
        survey.road_signs_known = signs.road_signs_known;
        survey.paint_turns = signs.paint_turns;
        survey.paint_turns_digest = signs.paint_turns_digest;
        survey
    });
    let catalogue = Arc::new(
        crate::native_bins::Catalogue::decode(
            index.clone(),
            &ready(files.read("street-furniture.json")).unwrap(),
            &ready(files.read("lamps.bin.gz")).unwrap(),
        )
        .unwrap(),
    );
    let id = TileId(57, 64);
    let donor = ready(TileBytes::fetch(&files, &index, id))
        .unwrap()
        .with_source_ground()
        .build_with_sources(index.clone(), Some(sources.clone()))
        .unwrap();
    let mut cache = Cache::new(Budget {
        cpu_bytes: 768 * 1024 * 1024,
        gpu_bytes: 512 * 1024 * 1024,
        ..Default::default()
    })
    .unwrap();
    cache
        .reconcile([Demand { cpu_required: false, gpu_requested: true,
            tile: id,
            priority: 0,
            required: true,
        }])
        .unwrap();
    let ticket = cache.requests()[0];
    let donor_bytes = donor.cpu_budget_bytes;
    let coverage = [Coverage::from_prepared_ground(ticket, &donor).unwrap()];
    assert!(cache.finish(ticket, Ok((donor, donor_bytes))));
    assert!(cache.coarse_ready(ticket, 0));
    let mut input = ready(TileBytes::fetch(&files, &index, TileId(56, 64))).unwrap();
    #[cfg(not(target_arch = "wasm32"))]
    { input = input.with_ground_work(crate::ground_work::Profile::NativeFullCityCache49); }
    ready(input.fetch_shell(&files, &index, crate::building_shell::Request::Requested));
    ready(input.fetch_landmarks_with_neighbors(&assets, &files, &index, &sources, &[], &coverage))
        .unwrap();
    let home = input
        .with_standing_request(crate::standing_trees::Request::Requested)
        .with_land_use_request(crate::land_use::Request::Requested)
        .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
        .with_static_tram_request(crate::static_tram::Request::Requested)
        .build_r1_with_coverage(
            index.clone(),
            Some(sources.clone()),
            Some(catalogue.clone()),
            &coverage,
            || false,
        )
        .unwrap();
    assert!(home.world.landmarks.errors.is_empty(), "{:?}", home.world.landmarks.errors);
    assert_eq!(home.world.tiles.len(), 1);
    if !placed {
        assert!(home.cpu_budget_bytes <= crate::tile_job::physics_budget::RETAINED_BYTES);
    }
    // North 932 contributes neighbouring collision only. Its home is 56_65.
    assert_eq!(
        home.world
            .landmarks
            .replacements
            .iter()
            .map(|m| m.model.name.as_ref())
            .collect::<Vec<_>>(),
        if placed { &[
            "tyn", "radnice", "mikulas", "hus", "sloup", "north-934",
            "east-kinsky", "east-stone-bell", "east-tyn-school", "east-white-unicorn",
            "south-perimeter", "west-mikulasska",
        ][..] } else {
            &["tyn", "radnice", "mikulas", "hus", "sloup"][..]
        }
    );
    // Keep ordinary tile data within its historical target. The twelve
    // decoded models share the same paid worker with the inputs and donor.
    use crate::tile_job::physics_budget as budget;
    let models: usize = home.world.landmarks.replacements.iter()
        .map(|r| r.model.retained_bytes()).sum();
    let ordinary = home.cpu_budget_bytes.checked_sub(models).unwrap();
    assert!(ordinary <= budget::RETAINED_BYTES, "ordinary {ordinary}, models {models}");
    let live = budget::INPUT_BYTES + home.cpu_budget_bytes + coverage[0].temporary_bytes();
    assert!(live <= budget::CAPTURE_BYTES, "worker {live}");
    eprintln!("Old Town Square ordinary {ordinary} models {models} live {live}");
    assert!(
        home.land_use.as_ref().unwrap().is_some()
            && home.mapped_fences.as_ref().unwrap().is_some()
            && home.static_tram.as_ref().unwrap().is_some()
    );
    let tyn = &home.world.landmarks.replacements[0];
    assert_eq!(tyn.parents.len(), 924);
    assert_eq!(tyn.partial_solids, [35]);
    assert_eq!(tyn.houses, [92]);
    // A later actual IR/source recapture transfers these SAME decoded assets;
    // they stay in the worker total, never the 48 MiB terrain decoder category.
    let mut again = ready(TileBytes::fetch(&files, &index, TileId(56, 64))).unwrap();
    #[cfg(not(target_arch = "wasm32"))]
    { again = again.with_ground_work(crate::ground_work::Profile::NativeFullCityCache49); }
    ready(again.fetch_shell(&files, &index, crate::building_shell::Request::Requested));
    ready(again.fetch_landmarks_with_neighbors(
        &assets,
        &files,
        &index,
        &sources,
        &home.world.landmarks.reusable_sites(),
        &coverage,
    ))
    .unwrap();
    let recaptured = again
        .with_standing_request(crate::standing_trees::Request::Requested)
        .with_land_use_request(crate::land_use::Request::Requested)
        .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
        .with_static_tram_request(crate::static_tram::Request::Requested)
        .build_r1_with_coverage(
            index.clone(),
            Some(sources.clone()),
            Some(catalogue),
            &coverage,
            || false,
        )
        .unwrap();
    assert!(recaptured.world.landmarks.errors.is_empty());
    assert_eq!(recaptured.cpu_budget_bytes, home.cpu_budget_bytes);
    let first = &home.world.landmarks;
    let second = &recaptured.world.landmarks;
    assert_eq!(first.sites().count(), second.sites().count());
    assert!(first.sites().zip(second.sites()).all(|(a, b)| Arc::ptr_eq(&a.model, &b.model)));
    // The collector retains degenerate faces in the same index array.
    // Compare every authored corner in order, including those faces once.
    let ir = home.physics.as_ref().unwrap().as_ref().unwrap();
    let mut layers = ir.layers().iter()
        .filter(|l| l.provenance() == crate::physics_source::Provenance::Landmark);
    let layer = layers.next().unwrap();
    assert!(layers.next().is_none());
    let [east, north, _] = layer.origin();
    let mut recorded = layer.triangles().iter();
    for site in &first.replacements {
        for face in &site.model.triangles {
            let expected = face.map(|i| {
                let [x, y, z] = site.model.positions[i as usize];
                [x - east, -z - north, y]
            });
            assert_eq!(recorded.next().unwrap().map(|i| layer.positions()[i as usize]), expected);
        }
    }
    assert!(recorded.next().is_none());
    if placed {
        assert!(tyn.neighbors.is_empty());
        assert_eq!(recaptured.world.landmarks.replacements.len(), 12);
        assert!(home.world.landmarks.adjacent.iter().any(|r| r.model.name.as_ref() == "north-932"));
        return;
    }
    assert_eq!(tyn.neighbors.len(), 1);
    let patch = &tyn.neighbors[0];
    let donor = cache.resident(id).unwrap().payload.as_ref().unwrap();
    assert!(patch.changed_cells() > 0 && patch.prepared_owner(&donor.world));
    assert!(patch.current_source(ticket, donor.source_digest, &donor.world));
    let mut false_digest = donor.source_digest;
    false_digest[0] ^= 1;
    assert!(!patch.current_source(ticket, false_digest, &donor.world));
    struct East<'a> {
        world: &'a crate::bounded::World,
        patch: &'a crate::landmarks::NeighborGrid,
    }
    impl Ground for East<'_> {
        fn height(&self, x: f64, y: f64) -> f64 {
            self.world.ground(x, y)
        }
        fn solid(&self, x: f64, y: f64) -> bool {
            self.world.blocked_with_base(x, y, self.patch.base_at(x, y))
        }
        fn cell_at(&self, x: f64, y: f64, l: i32, z: f64) -> u8 {
            self.world
                .cell_at_with_base(x, y, l, z, self.patch.base_at(x, y))
        }
    }
    let east = East {
        world: &donor.world,
        patch,
    };
    let metadata: serde_json::Value =
        serde_json::from_slice(&ready(files.read("tiles/57_64.json")).unwrap()).unwrap();
    let path = metadata["walk"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "25660107>8600037681>0")
        .unwrap()["pts"]
        .as_array()
        .unwrap();
    for pair in path.windows(2) {
        let a = [pair[0][0].as_f64().unwrap(), pair[0][1].as_f64().unwrap()];
        let b = [pair[1][0].as_f64().unwrap(), pair[1][1].as_f64().unwrap()];
        for n in 0..=64 {
            let f = n as f64 / 64.;
            let p = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
            assert!(
                !foot_blocked(&east, p[0], p[1]),
                "actual Tyn eastern Source walk blocked {p:?}"
            );
        }
    }
    // Both unrelated partial-row cells and every cell outside the genuine
    // footprint/model envelope remain precisely the current donor's grid.
    let entry = sources
        .landmark_entries(id)
        .unwrap()
        .find(|e| e.name == "tyn")
        .unwrap();
    let bounds = donor.world.bounds;
    let mut protected = 0;
    for row in 0..500 {
        for col in 0..500 {
            let p = [
                bounds[0] + col as f64 * 0.5 + 0.25,
                bounds[1] + row as f64 * 0.5 + 0.25,
            ];
            let authored = p[0] + 0.25 >= tyn.model.bounds[0][0]
                && p[0] - 0.25 <= tyn.model.bounds[1][0]
                && p[1] + 0.25 >= -tyn.model.bounds[1][2]
                && p[1] - 0.25 <= -tyn.model.bounds[0][2];
            if !authored
                && !entry
                    .polygons
                    .iter()
                    .any(|r| crate::bounded::in_polygon(r, p[0], p[1]))
            {
                assert!(patch.base_at(p[0], p[1]).is_none());
                protected += 1;
            }
        }
    }
    let digest = donor.source_digest;
    drop(coverage);
    cache.reconcile([]).unwrap();
    cache
        .reconcile([Demand { cpu_required: false, gpu_requested: true,
            tile: id,
            priority: 0,
            required: true,
        }])
        .unwrap();
    let returned_ticket = cache.requests()[0];
    assert_ne!(ticket, returned_ticket);
    let returned = ready(TileBytes::fetch(&files, &index, id))
        .unwrap()
        .with_source_ground()
        .build_with_sources(index.clone(), Some(sources))
        .unwrap();
    assert_eq!(returned.source_digest, digest);
    assert!(!patch.prepared_owner(&returned.world));
    assert!(patch.current_source(returned_ticket, returned.source_digest, &returned.world));
    eprintln!(
        "whole Tyn five-family CPU={} east changed={} other protected={} IR={:?}",
        home.cpu_budget_bytes,
        patch.changed_cells(),
        protected,
        ir.stats()
    );
}

#[test]
fn actual_muzeum_retained_rgb_is_lossless_opaque_rgba() {
    let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
    let files = Files(data);
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = ready(crate::tile_sources::TileSources::fetch(&files)).unwrap();
    let entry = sources
        .all_landmark_entries()
        .unwrap()
        .find(|e| e.name == "muzeum")
        .unwrap();
    let encoded = ready(files.read(entry.file.as_ref().unwrap())).unwrap();
    let mut model = crate::models::landmarks::Prepared::survey_with_budget(
        &index,
        entry,
        &encoded,
        crate::models::landmarks::PREPARATION_BYTES,
    )
    .unwrap();
    model
        .decode_atlas(encoded.len(), 384 * 1024 * 1024)
        .unwrap();
    let rgb = model.textures[0].rgb8.as_ref().unwrap();
    assert_eq!(rgb.len(), 4096 * 4096 * 3);
    assert_eq!(model.textures[0].rgba_bytes() - rgb.len(), 16 * 1024 * 1024);
    let old =
        image::load_from_memory_with_format(&model.textures[0].jpeg, image::ImageFormat::Jpeg)
            .unwrap()
            .into_rgba8();
    assert!(
        rgb.as_chunks::<3>()
            .0
            .iter()
            .zip(old.as_raw().as_chunks::<4>().0.iter())
            .all(|(a, b)| a == &b[..3] && b[3] == 255)
    );
    assert_eq!(
        model.upload_bytes(),
        model.gpu_bytes() + model.textures[0].rgba_bytes() + crate::models::landmarks::upload_budget::MIP_UNIFORM_BYTES
    );
    assert_eq!(
        crate::landmarks::PAGE_ALLOWANCE,
        1024 + crate::models::landmarks::UPLOAD_SCRATCH_BYTES
    );
}

#[test]
fn actual_manes_acknowledged_upload_funds_exact_r193_replacement_without_releasing_current(){
 use crate::{MapIndex,tile_sources::TileSources,models::landmarks::Prepared,streaming::{Budget,Cache,Demand,TileId}};
 use std::{sync::Arc,fs};
 let public=std::env::var("SOP_NATIVE_PUBLIC").unwrap_or_else(|_|std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public").to_string_lossy().into_owned());
 let map=Arc::new(MapIndex::decode(&fs::read(format!("{public}/data/praha_now/index.json")).unwrap()).unwrap());
 let sources=TileSources::decode(Some(&fs::read(format!("{public}/data/praha_now/landmarks.json")).unwrap())).unwrap();
 let entry=sources.all_landmark_entries().unwrap().find(|e|e.name=="manes").unwrap();
 let raw=fs::read(format!("{public}/data/praha_now/{}",entry.file.as_deref().unwrap())).unwrap();
 let model=Prepared::survey_with_budget(&map,entry,&raw,64*1024*1024).unwrap();
 assert_eq!((model.vertices.len(),model.triangles.len()),(394,273));
 assert_eq!(model.gpu_bytes(),89_494_384);
 let overlap=model.upload_bytes()-model.gpu_bytes();assert_eq!(overlap,67_108_880);
 const LIMIT:usize=949_402_044;const PAGE:usize=292_089_752;const EXTERNAL:usize=559_824_720;const CANDIDATE:usize=163_556_612;
 let mut cache=Cache::<&str>::new(Budget{tiles:1,jobs:1,cpu_bytes:1024,gpu_bytes:LIMIT}).unwrap();
 cache.reconcile([Demand{tile:TileId(54,60),required:false,cpu_required:false,gpu_requested:true,priority:0}]).unwrap();
 let old_bill=model.upload_bytes();
 let other_current=PAGE-old_bill;
 let old=cache.requests()[0];assert!(cache.finish(old,Ok(("actual accepted World",32))));assert!(cache.reserve_upload(old,old_bill));
 let external=cache.reserve_temporary_gpu(EXTERNAL+other_current).unwrap();
 // Before completion/ACK no upload allowance can be used by the candidate.
 assert!(cache.reserve_temporary_gpu(CANDIDATE).is_none());assert_eq!(cache.resident(old.tile).unwrap().gpu_bytes,old_bill);
 // The production renderer proves every RGB/mip ACK, dropped upload owner,
 // exact World/ticket/ordinal and retained actual GPU sizes before this call.
 assert!(cache.coarse_ready(old,old_bill-overlap));
 let mut claim=cache.reserve_temporary_gpu(CANDIDATE).unwrap();
 assert_eq!(cache.gpu_limit()-cache.counts().gpu_bytes,1_039_840);
 let replacement=cache.begin_replacement(old,0).unwrap();let next=replacement.next();
 let mut cpu=cache.reserve_temporary_cpu(256).unwrap();
 assert!(cache.add_fine_gpu_from_claim(old,CANDIDATE,&mut claim));assert_eq!(claim.bytes(),0);
 assert_eq!(cache.gpu_limit()-cache.counts().gpu_bytes,1_039_840);
 let mut charged=CANDIDATE;let retained=CANDIDATE-overlap;
 assert!(cache.release_fine_gpu_bytes(old,charged-retained));charged=retained;
 // A second settlement is a no-op; cancellation refunds only this genuine
 // retained candidate. An unrelated generation cannot release the old owner.
 assert_eq!(charged-retained,0);assert!(!cache.release_fine_gpu_bytes(next,1));
 let retired=cache.retire_fine_gpu_bytes(old,charged).unwrap();
 assert_eq!(retired.bytes(),retained);assert_eq!(cache.resident(old.tile).unwrap().gpu_bytes,old_bill-overlap);
 assert!(cache.cancel_replacement(&replacement));drop(cpu);
 assert!(cache.reserve_temporary_gpu(CANDIDATE).is_none(),"cancelled submitted candidate remains Queue-owned");
 drop(retired);assert!(cache.reserve_temporary_gpu(CANDIDATE).is_some());
 assert_eq!(cache.resident(old.tile).unwrap().payload,Some("actual accepted World"));
 let again=cache.begin_replacement(old,0).unwrap();
 cpu=cache.reserve_temporary_cpu(256).unwrap();
 assert!(cache.add_fine_gpu_bytes(old,CANDIDATE));
 assert!(cache.release_fine_gpu_bytes(old,overlap));
 let old_frame=cache.prepare_reserved_replacement(&again,40,retained,&mut cpu).unwrap().publish_retiring_gpu("actual replacement World");
 assert_eq!(cache.resident(old.tile).unwrap().ticket,again.next());assert_eq!(cache.resident(old.tile).unwrap().gpu_bytes,retained);
 assert_eq!(old_frame.bytes(),old_bill-overlap);
 assert!(!cache.release_fine_gpu_bytes(old,1),"retired old generation cannot refund the new image");
 assert!(!cache.cancel_replacement(&again));drop(cpu);drop(old_frame);
 drop(external);
 println!("retained={} upload={} overlap={} exact replacement={} spare={}",model.gpu_bytes(),model.upload_bytes(),overlap,CANDIDATE,1_039_840);
}

#[test]
fn actual_r194_twenty_one_page_union_funds_bounded_manes_stripes_and_keeps_cancelled_owner(){
 use crate::{MapIndex,tile_sources::TileSources,models::landmarks::Prepared,streaming::{Budget,Cache,Demand,TileId}};
 use crate::models::landmarks::upload_budget;
 use std::{sync::Arc,fs};
 let public=std::env::var("SOP_NATIVE_PUBLIC").unwrap_or_else(|_|std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public").to_string_lossy().into_owned());
 let map=Arc::new(MapIndex::decode(&fs::read(format!("{public}/data/praha_now/index.json")).unwrap()).unwrap());
 let sources=TileSources::decode(Some(&fs::read(format!("{public}/data/praha_now/landmarks.json")).unwrap())).unwrap();
 let entry=sources.all_landmark_entries().unwrap().find(|e|e.name=="manes").unwrap();
 let raw=fs::read(format!("{public}/data/praha_now/{}",entry.file.as_deref().unwrap())).unwrap();
 let model=Prepared::survey_with_budget(&map,entry,&raw,64*1024*1024).unwrap();
 assert_eq!((model.vertices.len(),model.triangles.len(),model.gpu_bytes()),(394,273,89_494_384));
 const CURRENT:usize=240_276_484;const EXTERNAL:usize=560_164_752;const CAPACITY:usize=949_402_044;
 const LEGACY_CANDIDATE:usize=163_556_600;
 // R194's old4B uniform invoice is immutable evidence, not the new16B bill.
 let legacy_queue=model.textures.iter().map(|t|t.rgba_bytes()).sum::<usize>()+4;
 let retained=LEGACY_CANDIDATE-legacy_queue;
 let peak=upload_budget::admission_bytes(model.gpu_bytes(),model.textures.iter().map(|t|t.size)).unwrap();
 let candidate=retained-model.gpu_bytes()+peak;
 assert_eq!((peak,candidate),(91_591_552,98_544_900));
 let mut cache=Cache::<&str>::new(Budget{tiles:1,jobs:1,cpu_bytes:1024,gpu_bytes:CAPACITY}).unwrap();
 cache.reconcile([Demand{tile:TileId(54,60),required:false,cpu_required:false,gpu_requested:true,priority:0}]).unwrap();
 let old=cache.requests()[0];assert!(cache.finish(old,Ok(("current Mánes model owner",32))));assert!(cache.coarse_ready(old,model.gpu_bytes()));
 // All other21-page current geometry AND external owners remain fully paid.
 let other=cache.reserve_temporary_gpu(EXTERNAL+CURRENT-model.gpu_bytes()).unwrap();
 assert_eq!(cache.gpu_limit()-cache.counts().gpu_bytes,148_960_808);
 assert!(cache.reserve_temporary_gpu(LEGACY_CANDIDATE).is_none());
 let mut claim=cache.reserve_temporary_gpu(candidate).unwrap();
 let replacement=cache.begin_replacement(old,0).unwrap();
 assert!(cache.add_fine_gpu_from_claim(old,candidate,&mut claim));assert_eq!(claim.bytes(),0);
 assert_eq!(cache.gpu_limit()-cache.counts().gpu_bytes,50_415_908);
 // No real stripe ACK has occurred: cancellation must retain the WHOLE
 // candidate including the maximum outstanding stripe and mip uniform.
 let cancelled=cache.retire_fine_gpu_bytes(old,candidate).unwrap();
 assert!(cache.cancel_replacement(&replacement));
 assert!(cache.reserve_temporary_gpu(candidate).is_none());
 assert_eq!(cache.resident(old.tile).unwrap().gpu_bytes,model.gpu_bytes());
 drop(cancelled);assert!(cache.reserve_temporary_gpu(candidate).is_some());
 assert_eq!(cache.resident(old.tile).unwrap().payload,Some("current Mánes model owner"));
 drop(other);
 println!("live current={CURRENT} external={EXTERNAL} legacy deficit={} bounded candidate={candidate} spare={}",CURRENT+EXTERNAL+LEGACY_CANDIDATE-CAPACITY,50_415_908);

 // R196's larger LIVE Ultra/current cohort, after all prior stripe refunds.
 // These are captured whole-union bytes, not a reconstruction of other pages.
 let (current,external,full)=(288_633_956usize,600_038_588usize,99_787_764usize);
 let new_parts=full-peak;
 assert_eq!(new_parts,8_196_212);
 assert_eq!(current+full-(CAPACITY-external),39_058_264);
 let mut cache=Cache::<&str>::new(Budget{tiles:1,jobs:1,cpu_bytes:1024,gpu_bytes:CAPACITY}).unwrap();
 cache.reconcile([Demand{tile:TileId(54,60),required:false,cpu_required:false,gpu_requested:true,priority:0}]).unwrap();
 let old=cache.requests()[0];assert!(cache.finish(old,Ok(("actual immutable Mánes bank",32))));assert!(cache.coarse_ready(old,model.gpu_bytes()));
 let other=cache.reserve_temporary_gpu(external+current-model.gpu_bytes()).unwrap();
 assert!(cache.reserve_temporary_gpu(full).is_none(),"unchanged full reupload cannot fit the actual R196 envelope");
 let mut claim=cache.reserve_temporary_gpu(new_parts).unwrap();
 let replacement=cache.begin_replacement(old,0).unwrap();assert!(cache.add_fine_gpu_from_claim(old,new_parts,&mut claim));
 let before=cache.counts().gpu_bytes+cache.counts().external_gpu_bytes;
 // Production performs this atomic existing-resident -> external handoff
 // before cloning any acknowledged buffer/texture/style/bind handles.
 let bank=Arc::new(cache.retire_fine_gpu_bytes(old,model.gpu_bytes()).unwrap());
 let current_bank=bank.clone();let cancelled_alias=bank.clone();
 assert_eq!(cache.counts().gpu_bytes+cache.counts().external_gpu_bytes,before);
 assert_eq!(CAPACITY-before,52_533_288);
 assert!(cache.owns_temporary_gpu(&bank));
 let foreign=Cache::<&str>::new(Budget{tiles:1,jobs:1,cpu_bytes:1024,gpu_bytes:CAPACITY}).unwrap();
 assert!(!foreign.owns_temporary_gpu(&bank),"another Cache may not subtract this externally owned bank");
 let cancelled=cache.retire_fine_gpu_bytes(old,new_parts).unwrap();assert!(cache.cancel_replacement(&replacement));
 drop(cancelled_alias);assert_eq!(bank.bytes(),model.gpu_bytes());
 assert_eq!(cache.counts().gpu_bytes+cache.counts().external_gpu_bytes,before,"uncertain candidate ACK cannot refund new parts");
 drop(cancelled);assert_eq!(cache.counts().gpu_bytes+cache.counts().external_gpu_bytes,before-new_parts);
 // Retry aliases the SAME paid bank; retiring the old page cannot release it.
 let next=cache.begin_replacement(old,0).unwrap();assert!(cache.add_fine_gpu_bytes(old,new_parts));
 let next_bank=bank.clone();let mut worker=cache.reserve_temporary_cpu(128).unwrap();
 let retired=cache.prepare_reserved_replacement(&next,40,new_parts,&mut worker).unwrap().publish_retiring_gpu("new ground/clutter with actual Mánes bank");
 drop(current_bank);drop(bank);drop(retired);
 assert_eq!(cache.counts().gpu_bytes,new_parts);assert_eq!(next_bank.bytes(),model.gpu_bytes());
 assert_eq!(cache.counts().external_gpu_bytes,other.bytes()+model.gpu_bytes());
 // The renderer's existing Queue/loss retirement owns this final Arc's loan
 // after the last page alias drops; no future callback is treated as ACK here.
 let queue_owner=Arc::try_unwrap(next_bank).ok().unwrap();
 assert_eq!(cache.counts().external_gpu_bytes,other.bytes()+model.gpu_bytes());
 drop(queue_owner);assert_eq!(cache.counts().external_gpu_bytes,other.bytes());
 drop(other);
 println!("R196 exact live union current={current} external={external} full={full} new_parts={new_parts} one_bank={} spare={}",model.gpu_bytes(),52_533_288);
}
