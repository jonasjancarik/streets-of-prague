use super::*;
use sop_world::{AssetSource, tile_job::TileBytes};
use std::{
    path::PathBuf,
    task::{Context, Poll, Waker},
};
struct Files(PathBuf);

/// Replay an actual native standing query without putting city data or driver logs in Git.
/// SOP_TRAM_STANDING_QUERY is the JSON-lines native log from a queued line 9 run.
#[test]
#[ignore = "requires installed Prague tiles and the captured Arbesovo namesti query"]
fn arbesovo_standing_contact_preserves_all_rows_under_budget() {
    let path = std::env::var_os("SOP_TRAM_STANDING_QUERY").unwrap();
    let log = std::fs::read_to_string(path).unwrap();
    let data: serde_json::Value = log.lines().find_map(|line| {
        let event: serde_json::Value = serde_json::from_str(line).ok()?;
        if event["target"] != "sop_physics::standing" { return None; }
        serde_json::from_str(event["fields"]["query"].as_str()?).ok()
    }).expect("missing standing refusal query");
    let bodies = data["bounds"].as_array().unwrap().iter().map(|b| {
        let [min, max]: [[f64; 3]; 2] = serde_json::from_value(b.clone()).unwrap();
        Some(Bounds { min: DVec3::from_array(min), max: DVec3::from_array(max) })
    });
    let mut scratch = body_scratch(bodies);
    let mut work = 0;
    let query = body_query(&mut scratch, &mut work).unwrap();
    // The diagnostic payload already has sorted bodies. Retain the original sort bill.
    work = work.max(data["index_work"].as_u64().unwrap() as usize);
    let files = Files(PathBuf::from(std::env::var_os("SOP_PRAGUE_DATA").unwrap()));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let source = PreparedTrees::prepare().unwrap();
    let templates = [Template::prepare(&source, 4).unwrap(), Template::prepare(&source, 5).unwrap()];
    assert!(templates.iter().all(|t| t.wood_extent.iter().all(|&e| e <= 1.)));
    let mut windows = ContactCover::new(&mut work).unwrap();
    let mut mask = [0; sop_world::standing_trees::MAX_TREES.div_ceil(64)];
    work += mask.len();
    let mut total = 0;
    let mut used = 0;
    let mut contacts = 0;
    let mut lookup = 0;
    let mut fallback = 0;
    for home in data["homes"].as_array().unwrap() {
        if home[4] != true { continue; }
        let x = serde_json::from_value(home[0].clone()).unwrap();
        let y = serde_json::from_value(home[1].clone()).unwrap();
        let tile = ready(TileBytes::fetch(&files, &index, TileId(x, y))).unwrap()
            .with_standing_request(sop_world::standing_trees::Request::Requested)
            .with_source_ground()
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
            .build_r1(index.clone(), Some(context.clone()), None, || false).unwrap();
        let standing = tile.world.standing.as_ref().unwrap();
        let trees = &standing.instances;
        let start = work;
        total += trees.count();
        let policy = |i| if i >= trees.count() - trees.shrubs - trees.conifers {
                standing.ground(i).map(|ground| RootPolicy {
                    ground, reach: standing.breakable(i).map(|r| r.reach)
                })
            } else { None };
        assert_eq!(home[3], trees.count(), "Source membership in {x}.{y}");
        let mut exact = Vec::new();
        for i in 0..trees.count() {
            let full = required_tree(&source, &templates, trees, i, &query, &mut 0, policy(i)).unwrap();
            if full != TreeNeed::Unused { exact.push((i, full)); }
        }
        let mut charge = 0;
        let cover = windows.for_region(&query, standing.post_bounds.region(), &mut charge).unwrap();
        let selected = standing.contact_candidates(Some(cover), &mut mask, &mut charge, 65536).unwrap();
        work += charge;
        lookup += charge;
        let mut hits = Vec::new();
        let mut bins = [0; 4];
        for i in selected {
            let mut cost = 0;
            let hit = required_tree(&source, &templates, trees, i, &query, &mut cost, policy(i)).unwrap();
            bins[if cost <= 16 { 0 } else if cost <= 32 { 1 } else if cost <= 64 { 2 } else { 3 }] += 1;
            work += cost;
            used += 1;
            if standing.unit_wood_contact_cell(i).is_none() { fallback += cost; }
            if hit != TreeNeed::Unused { hits.push((i, hit)); }
        }
        assert_eq!(hits, exact, "{x}.{y} full unfiltered result");
        contacts += hits.len();
        eprintln!("standing {x}.{y} index={charge} checks={bins:?} work={}", work - start);
    }
    eprintln!("standing total={total} used={used} contacts={contacts} work={work} index={lookup} fallback={fallback}");
    assert!(total > 0 && !query.bodies.is_empty());
    assert!(work <= 65536, "standing query costs {work}");
}

#[test]
#[ignore = "uses the western route's installed Prague tiles and recorded body centres"]
fn evropska_standing_contact_query_preserves_source_order() {
    // This is a stress case, not an exact replay. The crash log preserves
    // positions, but lacks the final sweeps and the previous fallen rows.
    let input = std::fs::read(std::env::var_os("SOP_WEST_STANDING").unwrap()).unwrap();
    let data: serde_json::Value = serde_json::from_slice(&input).unwrap();
    assert_eq!(data["step"], 60893);
    let bodies = data["bodies"].as_array().unwrap().iter().map(|b| {
        let centre = DVec3::from_array(serde_json::from_value(b["centre"].clone()).unwrap());
        Some(Bounds::points([centre]).expand(b["radius"].as_f64().unwrap()))
    });
    let mut scratch = body_scratch(bodies);
    let mut work = 0;
    let query = body_query(&mut scratch, &mut work).unwrap();
    assert_eq!(query.bodies.len(), 29);
    let files = Files(PathBuf::from(std::env::var_os("SOP_PRAGUE_DATA").unwrap()));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let source = PreparedTrees::prepare().unwrap();
    let templates = [Template::prepare(&source, 4).unwrap(), Template::prepare(&source, 5).unwrap()];
    assert!(templates.iter().all(|t| t.wood_extent.iter().all(|&e| e <= 1.)));
    let cover = contact_windows(query.bodies, &mut work).unwrap();
    let mut mask = [0; sop_world::standing_trees::MAX_TREES.div_ceil(64)];
    let mut legacy = work;
    work += mask.len();
    let mut total = 0;
    let mut used = 0;
    let mut rows = Vec::new();
    for pair in data["cells"].as_array().unwrap() {
        let [x, y] = serde_json::from_value(pair.clone()).unwrap();
        let tile = ready(TileBytes::fetch(&files, &index, TileId(x, y))).unwrap()
            .with_standing_request(sop_world::standing_trees::Request::Requested)
            .with_source_ground()
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
            .build_r1(index.clone(), Some(context.clone()), None, || false).unwrap();
        let standing = tile.world.standing.as_ref().unwrap();
        let trees = &standing.instances;
        let start = work;
        total += trees.count();
        let policy = |i| if i >= trees.count() - trees.shrubs - trees.conifers {
                standing.ground(i).map(|ground| RootPolicy {
                    ground, reach: standing.breakable(i).map(|r| r.reach)
                })
            } else { None };
        let mut expected = Vec::new();
        let mut exact = Vec::new();
        for i in 0..trees.count() {
            let mut cost = 0;
            let full = required_tree(&source, &templates, trees, i, &query, &mut cost, policy(i)).unwrap();
            legacy += 2;
            if let Some(cell) = standing.unit_wood_contact_cell(i)
                && cover[usize::from(cell >> 6)] & (1_u64 << (cell & 63)) == 0
            {
                assert!(matches!(full, TreeNeed::Unused), "{pair}/{i}");
                continue;
            }
            expected.push(i);
            legacy += cost;
            if full != TreeNeed::Unused { exact.push((i, full)); }
        }
        assert!(standing.contact_candidates(None, &mut mask, &mut 0, 65536).unwrap().eq(0..trees.count()));
        assert!(standing.contact_candidates(Some(&cover), &mut mask, &mut 0, 1).is_none());
        let selected: Vec<_> = standing.contact_candidates(Some(&cover), &mut mask, &mut work, 65536)
            .unwrap().collect();
        assert_eq!(selected, expected, "{pair} in Source order");
        used += selected.len();
        let mut hits = Vec::new();
        for i in selected {
            let hit = required_tree(&source, &templates, trees, i, &query, &mut work, policy(i)).unwrap();
            if hit != TreeNeed::Unused { hits.push((i, hit)); }
        }
        assert_eq!(hits, exact, "{pair} full unfiltered result");
        rows.extend(hits);
        eprintln!("{x}.{y} trees={} tested={} work={} cumulative={work}", trees.count(), expected.len(), work-start);
    }
    eprintln!("West standing total={total} tested={used} legacy={legacy} work={work} contacts={}", rows.len());
    assert_eq!((total, used, rows.len()), (26254, 869, 5));
    assert!(legacy > 65536);
    assert!(work <= 65536);
}

#[test]
fn scoped_cover_keeps_closed_pivot_reach_and_clears_distant_wraps() {
    for count in [1, 64] {
        let p = DVec3::new(-1024., 1., -2048.);
        let b = Bounds { min: p, max: p };
        let mut scratch = body_scratch(std::iter::repeat_n(Some(b), count));
        let mut work = 0;
        let query = body_query(&mut scratch, &mut work).unwrap();
        let global = contact_windows(&[b], &mut 0).unwrap();
        let mut cover = ContactCover::new(&mut work).unwrap();
        // Closed reach in map Y points the opposite way to physics Z. Both
        // certified bands cross a 1,024 m grid seam at this pivot.
        let reach = CONTACT_RADII[CONTACT_RADII.len() - 1];
        for dx in [-reach, reach] {
            for dy in [-reach, reach] {
                let pivot = [p.x + dx, -p.z + dy];
                let remote = [pivot[0] + 1024., pivot[1]];
                let selected = cover.for_region(&query, Some([pivot; 2]), &mut work).unwrap();
                assert_eq!(selected, &global);
                let skipped = cover.for_region(&query, Some([remote; 2]), &mut work).unwrap();
                assert!(skipped.iter().all(|&row| row == 0));
            }
        }
        let empty = cover.for_region(&query, None, &mut work).unwrap();
        assert!(empty.iter().all(|&row| row == 0));
        assert!(matches!(cover.for_region(&query, None, &mut 65536), Err(Error::Limit)));
    }
}

#[test]
fn certified_contact_cover_keeps_closed_sweeps_across_signed_grid_seams() {
    for x in [-1024., -16., 0., 1024.] {
        for z in [-1024., -32., 0., 1024.] {
            let b = Bounds {
                min: DVec3::new(x - 15., 0., z - 15.),
                max: DVec3::new(x + 33., 1., z + 65.),
            };
            let mut work = 0;
            let cover = contact_windows(&[b], &mut work).unwrap();
            for (rows, r) in cover.as_chunks::<GRID_ROWS>().0.iter().zip(CONTACT_RADII) {
                for px in [b.min.x - r, x, b.max.x + r] {
                    for pz in [b.min.z - r, z, b.max.z + r] {
                        let col = (px / 16.).floor() as i64;
                        let row = (pz / 8.).floor() as i64;
                        assert_ne!(rows[row as usize % GRID_ROWS] & (1_u64 << (col as u32 % 64)), 0);
                    }
                }
                assert_eq!(rows[((z / 8.).floor() as i64 + 32).rem_euclid(128) as usize], 0);
            }
        }
    }
}

fn body_scratch(bodies: impl IntoIterator<Item=Option<Bounds>>) -> BodyScratch {
    let mut scratch=BodyScratch::new();for b in bodies.into_iter().flatten(){scratch.push(b).unwrap();}scratch
}
#[test]
fn actual_fantova_collapsed_big_row_keeps_source_grid_and_near_hold() {
    let files = Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, TileId(60, 62))).unwrap()
        .with_standing_request(sop_world::standing_trees::Request::Requested)
        .build_r1(index, Some(context), None, || false).unwrap();
    let standing = tile.world.standing.as_ref().unwrap();
    let trees = &standing.instances;
    assert_eq!((trees.count(), trees.big), (10, 2));
    let matrix = trees.matrices[9];
    assert!(matrix[..12].iter().all(|v| *v == 0.));
    assert_eq!(matrix[15], 1.);
    assert_eq!([matrix[12],matrix[13],matrix[14]].map(f64::from), [-2276.669921875,29.767452239990234,-2500.89697265625]);
    let source = PreparedTrees::prepare().unwrap();
    let templates = [Template::prepare(&source, 4).unwrap(), Template::prepare(&source, 5).unwrap()];
    // Conservative box around both actual cold body roots in the R34 receipt.
    // This changes no live body, source row, render instance or grid cell.
    let cold = [Some(Bounds::points([
        DVec3::new(-2225., -100., -2640.), DVec3::new(-2205., 100., -2620.)
    ]))];
    let mut work = 0;
    let mut cold=body_scratch(cold);
    let query = body_query(&mut cold, &mut work).unwrap();
    assert_eq!(required_tree(&source,&templates,trees,9,&query,&mut work,None).unwrap(), TreeNeed::Unused);
    // A query intersecting its authored 0.35m grid circle still holds;
    // a collapsed row cannot supply invented positive-height rigid wood.
    let root = DVec3::new(f64::from(matrix[12]), f64::from(matrix[13]), f64::from(matrix[14]));
    let near = [Some(Bounds::points([root-DVec3::splat(0.1), root+DVec3::splat(0.1)]))];
    let mut near=body_scratch(near);
    let query = body_query(&mut near, &mut work).unwrap();
    assert_eq!(required_tree(&source,&templates,trees,9,&query,&mut work,None).unwrap(), TreeNeed::Unsupported);
    assert!(tile.world.standing_tree_blocked(root.x, -root.z, 0));
    assert!(!standing.down(9));
    assert_eq!(standing.matrix(9), Some(matrix));
    assert!(work <= 65536);
}
#[test]
#[ignore = "uses a preserved actual-state receipt; no device or simulation"]
fn actual_funicular_dense_standing_reader_keeps_all_source_rows_inside_work_limit(){
    let path=std::env::var_os("SOP_FUNI_STANDING_RECEIPT").expect("preserved last.json");
    let raw=std::fs::read(path).unwrap();assert!(raw.len()<=16*1024*1024);
    let record:serde_json::Value=serde_json::from_slice(&raw).unwrap();let last=record.get("last").unwrap_or(&record);
    let steps=last["physics"]["scene"]["steps"].as_u64().unwrap();
    let exact=std::env::var_os("SOP_FUNI_STANDING_QUERY").map(|path|{
        assert!(std::fs::metadata(&path).unwrap().len()<=16*1024*1024);
        let log=std::fs::read_to_string(path).unwrap();
        let event=log.lines().filter_map(|line|serde_json::from_str::<serde_json::Value>(line).ok())
            .rfind(|e|e["target"]=="sop_physics::standing"&&e["fields"]["query"].is_string()).expect("actual exact query refusal record");
        let query:serde_json::Value=serde_json::from_str(event["fields"]["query"].as_str().unwrap()).unwrap();
        assert_eq!(query["epoch"],last["physics"]["epoch"]);if steps==1366 && query["step"]==1377 {
            // Vinohrady's last successful poll preceded a refused 12-step batch.
            // Use the preflight's complete bounds, never the older body positions.
            assert_eq!(event["fields"]["tile"],"TileId(63, 62)");
            assert_eq!(event["fields"]["row"],387);
            assert_eq!(event["fields"]["body_count"],55);
        } else {assert_eq!(query["step"],steps);}
        if event["fields"]["needed"].as_u64().is_some_and(|n|n>16){assert!(event["fields"]["work"].as_u64().is_some_and(|n|n<=65536));}else{assert_eq!(event["fields"]["error"],"Limit");if event["fields"]["work"]==65541 {
            // A charged block can straddle the ceiling. Pin the actual Újezd refusal.
            assert_eq!(steps,593);
            assert_eq!(event["fields"]["tile"],"TileId(51, 63)");
            assert_eq!(event["fields"]["row"],438);
            assert_eq!(event["fields"]["body_count"],164);
        }else if steps==1294 && event["fields"]["work"]==65543 {
            assert_eq!(event["fields"]["tile"],"TileId(51, 58)");
            assert_eq!(event["fields"]["row"],89);
            assert_eq!(event["fields"]["body_count"],329);
        }else if steps==3791 && event["fields"]["work"]==65542 {
            assert_eq!(event["fields"]["tile"],"TileId(51, 58)");
            assert_eq!(event["fields"]["row"],88);
            assert_eq!(event["fields"]["body_count"],378);
        }else if steps==4214 && event["fields"]["work"]==65542 {
            assert_eq!(event["fields"]["tile"],"TileId(50, 59)");
            assert_eq!(event["fields"]["row"],128);
            assert_eq!(event["fields"]["body_count"],450);
        }else{assert_eq!(event["fields"]["work"],65537);}}
        assert_eq!(query["bounds"].as_array().unwrap().len() as u64,event["fields"]["body_count"].as_u64().unwrap());
        assert!(query["bounds"].as_array().unwrap().len()<=BODY_CAPACITY);
        for field in ["index_work","prefix_work","sort_work"]{assert!(query[field].as_u64().is_some_and(|n|n<=65536));}
        let captured=last["physics"]["installed"].as_array().unwrap().len();
        let homes=query["homes"].as_array().unwrap();
        if steps==593 && event["fields"]["work"]==65541 {
            // The refused preflight saw one additional authenticated ticket
            // after the last successful poll at the same fixed step.
            assert_eq!(captured,9);
            assert_eq!(homes.len(),10);
            assert_eq!(homes[9],serde_json::json!([51,63,68,537,true]));
        }else{assert_eq!(homes.len(),captured);}
        for(home,captured)in query["homes"].as_array().unwrap().iter().zip(last["physics"]["installed"].as_array().unwrap()){
            assert_eq!(home[0],captured["tile"][0]);assert_eq!(home[1],captured["tile"][1]);assert_eq!(home[2],captured["generation"],"capture changed actual Scene ticket after refusal");
        }
        query
    });
    let old=steps==16890;let parking=steps==730;let standing=steps==1333;let cook_hold=steps==1680;assert!(exact.is_some()||old||parking||standing||cook_hold||steps==5034,"new captures require exact logged bounds, never a guessed incomplete roster");
    let r2=&last["physics"]["r2"];
    let mut bodies=Vec::new();
    if let Some(q)=&exact{
        for raw in q["bounds"].as_array().unwrap(){let [min,max]:[[f64;3];2]=serde_json::from_value(raw.clone()).unwrap();bodies.push(Some(Bounds{min:DVec3::from_array(min),max:DVec3::from_array(max)}));}
    }else{
    let mut add=|value:&serde_json::Value,d:sop_core::vehicle::Dimensions|{
        let matrix:[[f64;4];4]=serde_json::from_value(value["model"].clone()).unwrap();let m=DMat4::from_cols_array_2d(&matrix);
        // Conservative captured-body replay: 24m/s bounds every retained input;
        // the margin exceeds its exact recorded sweep, without moving any body.
        bodies.push(Some(Bounds::points([-d.length/2.,d.length/2.].into_iter().flat_map(|x|[0.,d.height].into_iter().flat_map(move|y|[-d.width/2.,d.width/2.].into_iter().map(move|z|m.transform_point3(DVec3::new(x,y,z)))))).expand(1.3)));
    };
    add(&r2["readback"],sop_core::driving::Car::new(0.,0.,0.).dimensions());
    for row in r2["nearby_four_wheel"].as_array().unwrap(){
        let mass=row["readback"]["mass"].as_f64().unwrap();
        let class=serde_json::from_value(row["class"].clone()).unwrap();
        // Rapier retains inverse mass and exposes its reciprocal: genuine
        // nominal1700 reads back1700.0000000000002. Authenticate that exact
        // representation, not an epsilon or a guessed replacement profile.
        let dims=sop_core::vehicle::profiles().filter(|p|p.class==class&&p.body_style==sop_core::vehicle::BodyStyle::Default&&(p.spec.mass==mass||p.spec.mass.recip().recip()==mass)).map(|p|sop_core::driving::Car::from_profile(p,0.,0.,0.).unwrap().dimensions()).reduce(|a,b|sop_core::vehicle::Dimensions{length:a.length.max(b.length),width:a.width.max(b.width),height:a.height.max(b.height)}).unwrap_or_else(||panic!("no authentic Source profile for captured class{class:?} mass{mass:?}"));
        add(&row["readback"],dims);
    }
    for row in r2["ridden_bikes"].as_array().unwrap(){let kind=match row["readback"]["kind"].as_str().unwrap(){"bike"=>sop_core::two_wheel::Kind::Bike,"moto"=>sop_core::two_wheel::Kind::Moto,_=>panic!("actual source two-wheel")};add(&row["readback"],sop_core::driving::Car::from_two_wheel(kind,0.,0.,0.).unwrap().dimensions());}
    }
    let roots=bodies.len();if exact.is_none(){assert_eq!(roots,if old{8}else if parking{206}else if standing{266}else if cook_hold{306}else{5});}
    if standing||cook_hold{eprintln!("R163/R165 captured PARTIAL Inputs: {roots} Original/road/ridden bodies; detached non-home prop/complete actor input state absent. This is query evidence, not exact live preflight replay or cook-fit proof.");}
    // Same complete fixed1058-slot dense storage as production; only actual
    // captured bodies populate its checked prefix. Every installed Source tree
    // is still visited; this does not reconstruct uncaptured actor/prop Inputs.
    let mut bodies=body_scratch(bodies);
    // Read the same authenticated existing data without linking/copying it into a worker checkout.
    let files=Files(std::env::var_os("SOP_FUNI_STANDING_DATA").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let source=PreparedTrees::prepare().unwrap();let templates=[Template::prepare(&source,4).unwrap(),Template::prepare(&source,5).unwrap()];
    let(mut work,mut total,mut needed,mut unsupported)=(0,0,0,0);let query=body_query(&mut bodies,&mut work).unwrap();
    if let Some(q)=&exact{
        for(b,raw)in query.bodies.iter().zip(q["bounds"].as_array().unwrap()){
            let logged:[[f64;3];2]=serde_json::from_value(raw.clone()).unwrap();
            assert_eq!([b.min.to_array(),b.max.to_array()].map(|v|v.map(f64::to_bits)),logged.map(|v|v.map(f64::to_bits)),"same complete sorted bounds, including ties/signed zero");
        }
        // Re-sorting already ordered logged bounds has a different comparison
        // count. Substitute ONLY its actual recorded native comparisons plus
        // the recorded cold prefix; all current index/query work is still billed.
        work=work.checked_sub(query.sort_work).unwrap()+usize::try_from(q["sort_work"].as_u64().unwrap()).unwrap()+usize::try_from(q["prefix_work"].as_u64().unwrap()).unwrap();
        let recorded_envelope=q.get("envelope_work").map_or(0,|v|v.as_u64().unwrap());
        assert!(recorded_envelope==0||recorded_envelope==roots as u64*4);
        let recorded_rank=q.get("rank_work").map_or(0,|v|v.as_u64().unwrap());
        assert!(recorded_rank==0||recorded_rank==query.rank_work as u64);
        let recorded_grid=q.get("grid_work").map_or(0,|v|v.as_u64().unwrap());
        assert!(recorded_grid==0||recorded_grid==query.grid_work as u64
            ||recorded_grid+WINDOW_WORK as u64==query.grid_work as u64);
        let expected=q["index_work"].as_u64().unwrap().checked_sub(recorded_envelope+recorded_rank+recorded_grid).unwrap()+(if query.grid.is_none(){roots as u64*4}else{0})+query.rank_work as u64+query.grid_work as u64;
        assert_eq!(work as u64,expected,"recorded index plus current envelope and occupied-row work");
        assert_eq!(last["physics"]["trunks"]["snapped"],0,"reader does not invent uncaptured fallen-tree state");
        eprintln!("EXACT recorded swept Bounds: {roots}; epoch={}, step={}, recorded index={}, actual current index={work}; source query only, not a solver/cook replay",q["epoch"],q["step"],q["index_work"]);
    }
    eprintln!("captured standing index: work={work}, roots={roots}, scratch=1058");
    let homes:Vec<[i32;2]>=if let Some(q)=&exact {
        q["homes"].as_array().unwrap().iter().map(|h|serde_json::from_value(serde_json::json!([h[0],h[1]])).unwrap()).collect()
    }else{
        last["physics"]["installed"].as_array().unwrap().iter().map(|r|serde_json::from_value(r["tile"].clone()).unwrap()).collect()
    };
    let cover=contact_windows(query.bodies,&mut work).unwrap();
    assert!(templates.iter().all(|t| t.wood_extent.iter().all(|&e|e<=1.)));
    for pair in homes {
        let builder=ready(TileBytes::fetch(&files,&index,TileId(pair[0],pair[1]))).unwrap().with_standing_request(sop_world::standing_trees::Request::Requested);
        let builder=if exact.is_some(){builder.with_source_ground()}else{builder};
        let tile=builder.build_r1(index.clone(),Some(context.clone()),None,||false).unwrap();
        let standing=tile.world.standing.as_ref().unwrap();total+=standing.instances.count();let before=work;let mut bins=[0;4];
        if let Some(q)=&exact{
            let home=q["homes"].as_array().unwrap().iter().find(|h|h[0]==pair[0]&&h[1]==pair[1]).unwrap();
            assert_eq!(home[3].as_u64().unwrap(),standing.instances.count() as u64,"actual Source row membership");
            assert_eq!(home[4],true,"reader refuses unrequested Source membership rather than guessing");
        }
        for i in 0..standing.instances.count(){
            let policy=if exact.is_some()&&i>=standing.instances.count()-standing.instances.shrubs-standing.instances.conifers{standing.ground(i).map(|ground|RootPolicy{ground,reach:standing.breakable(i).map(|r|r.reach)})}else{None};
            work+=2;
            assert!(work<=65536);
            if let Some(cell)=standing.unit_wood_contact_cell(i)
                && cover[usize::from(cell>>6)] & (1_u64<<(cell&63))==0 {
                // Check the unfiltered query independently of production accounting.
                let full = required_tree(&source,&templates,&standing.instances,i,&query,&mut 0,policy);
                assert!(matches!(full, Ok(TreeNeed::Unused)), "tile{pair:?} row{i}");
                continue;
            }
            let start=work;
            let result=required_tree(&source,&templates,&standing.instances,i,&query,&mut work,policy);
            let delta=work-start;bins[if delta<=32{0}else if delta<=64{1}else if delta<=256{2}else{3}]+=1;
            let need=result.unwrap_or_else(|e|panic!("tile{pair:?} row{i} work{work}: {e:?}; tile_work={}, row_cost_bins={bins:?}",work-before));
            match need {TreeNeed::Unused=>{},TreeNeed::Required(_)=>needed+=1,TreeNeed::Unsupported=>unsupported+=1}
        }
        eprintln!("captured standing tile{pair:?}: rows={}, work={}, cumulative={work}, row_cost_bins(<=32,<=64,<=256,>256)={bins:?}",standing.instances.count(),work-before);
    }
    if exact.is_none(){assert_eq!(total,if old{2726}else if parking{1595}else if standing{1991}else if cook_hold{1595}else{974});}assert!(work<=65536);
    eprintln!("actual captured standing reader: {total} source rows,{roots} roots, input={}, work={work}/65536; required={needed}, unsupported={unsupported}; records={}B",if exact.is_some(){"exact recorded swept bounds"}else{"PARTIAL conservative Source-class dimensions/1.3m sweeps"},Trunks::records_bytes());
}
#[test]
fn standing_body_rows_grid_preserves_closed_edges_aliases_and_large_bounds() {
    let mut scratch = BodyScratch::new();
    for x in [-1024., -512., -8., -0., 8., 504., 512., 1024.] {
        for z in [-2048., -1024., -8., 0., 8., 1016., 1024., 2048.] {
            let at = DVec3::new(x, 0., z);
            scratch.push(Bounds { min: at - DVec3::splat(1.), max: at }).unwrap();
        }
    }
    let mut work = 0;
    let q = body_query(&mut scratch, &mut work).unwrap();
    assert!(q.grid.is_some() && q.grid_work > 0);
    for b in q.bodies {
        for p in [b.min, b.max, b.max + DVec3::splat(4. * f64::EPSILON)] {
            for width in [0., 8., 15.999, 16., 511., 512., 1024., 4096.] {
                let mut billed = work;
                let mut scan = q.candidates([p.x, p.z, p.x + width, p.z + width], &mut billed).unwrap();
                let c = scan.clip;
                for hit in q.bodies.iter().filter(|v| v.max.x >= c[0] && v.min.x <= c[2]
                    && v.max.z >= c[1] && v.min.z <= c[3]) {
                    assert!(std::ptr::eq(scan.next(&mut billed).unwrap().unwrap(), hit));
                }
                assert!(scan.next(&mut billed).unwrap().is_none());
            }
        }
    }
    // Last column and last starting row, touching only at the opposite
    // corner across both wraps. The two-row reach must include row one.
    let mut edge = BodyScratch::new();
    for _ in 0..64 {
        let p = DVec3::new(1024., 0., 1032.);
        edge.push(Bounds { min: p, max: p }).unwrap();
    }
    let mut paid = 0;
    let exact = body_query(&mut edge, &mut paid).unwrap();
    let mut hits = exact.candidates([1008.5, 1016.5, 1024., 1032.], &mut paid).unwrap();
    for b in exact.bodies { assert!(std::ptr::eq(hits.next(&mut paid).unwrap().unwrap(), b)); }
    assert!(hits.next(&mut paid).unwrap().is_none());
    let mut billed = 65531;
    assert!(q.candidates([300., 200., 301., 201.], &mut billed).unwrap().next(&mut billed).unwrap().is_none());
    assert_eq!(billed, 65536);
    let mut billed = 65532;
    assert!(matches!(q.candidates([300., 200., 301., 201.], &mut billed), Err(Error::Limit)));
    let mut wide = BodyScratch::new();
    for _ in 0..64 {
        wide.push(Bounds { min: DVec3::splat(-4096.), max: DVec3::splat(4096.) }).unwrap();
    }
    let mut meter = 0;
    let q = body_query(&mut wide, &mut meter).unwrap();
    let mut scan = q.candidates([511., 1023., 513., 1025.], &mut meter).unwrap();
    for hit in q.bodies { assert!(std::ptr::eq(scan.next(&mut meter).unwrap().unwrap(), hit)); }
    assert!(scan.next(&mut meter).unwrap().is_none());
}

#[test]
fn standing_body_rows_keep_ties_and_continue_after_singleton_windows() {
    let mut scratch = BodyScratch::new();
    for z in [64., 0., 32.] {
        for x in (-30..=30).rev() {
            for half in [0., 0.125, 1.] {
                let center = DVec3::new(f64::from(x), 0., z);
                let radius = DVec3::new(half, 1., 1.);
                scratch.push(Bounds { min: center - radius, max: center + radius }).unwrap();
            }
        }
    }
    let mut work = 0;
    let q = body_query(&mut scratch, &mut work).unwrap();
    for i in -64..=64 {
        for width in [0., 0.125, 1., 12., 64.] {
            let x = f64::from(i) / 2.;
            let mut billed = work;
            let mut scan = q.candidates([x, -1., x + width, 65.], &mut billed).unwrap();
            let clip = scan.clip;
            for expected in q.bodies.iter().filter(|b| b.max.x >= clip[0] && b.min.x <= clip[2]) {
                assert!(std::ptr::eq(scan.next(&mut billed).unwrap().unwrap(), expected));
            }
            assert!(scan.next(&mut billed).unwrap().is_none());
        }
    }
    let mut scan = q.candidates([0., 0., 0., 64.], &mut work).unwrap();
    assert!(scan.next(&mut work).unwrap().is_some());
    // The second exact hit is in the already admitted range. Its one
    // remaining bounds read is legal at the ceiling, never above it.
    let mut last = scan;
    let mut work = 65535;
    assert!(last.next(&mut work).unwrap().is_some());
    assert_eq!(work, 65536);
    assert!(matches!(scan.next(&mut work), Err(Error::Limit)));
    assert_eq!(work, 65537);
}

#[test]
fn standing_body_rows_match_ordered_search_across_mask_edges() {
    for span in [63,64,200] {
        let mut scratch=BodyScratch::new();
        for row in [-32,-27,-1,0,span-32] {
            let at=DVec3::new(1.,0.,(f64::from(row)+0.5)*BODY_ROW);
            scratch.push(Bounds{min:at-DVec3::splat(1.),max:at+DVec3::splat(1.)}).unwrap();
        }
        let mut work=0;
        let q=body_query(&mut scratch,&mut work).unwrap();
        assert_eq!(q.occupied!=0,span<64);
        for i in -34..=span-30 {
            for width in [0.,1.,33.,65536.] {
                let lo=f64::from(i)*BODY_ROW;
                let mut scan=q.candidates([0.,lo,2.,lo+width],&mut work).unwrap();
                let clip=scan.clip;
                for expected in q.bodies.iter().filter(|b|b.max.z>=clip[1]&&b.min.z<=clip[3]) {
                    assert!(std::ptr::eq(scan.next(&mut work).unwrap().unwrap(),expected));
                }
                assert!(scan.next(&mut work).unwrap().is_none());
            }
        }
        assert!(work<=65536);
    }
}
#[test]
fn standing_body_rows_cover_brute_force_bounds_without_far_axis_work() {
    let mut empty=BodyScratch::new();let mut empty_work=0;
    let query=body_query(&mut empty,&mut empty_work).unwrap();
    assert!(query.bodies.is_empty()&&query.rows.is_empty());
    for clip in [[-1.,-1.,1.,1.],[-1000.,-1000.,-999.,-999.]] {
        assert!(query.candidates(clip,&mut empty_work).unwrap().next(&mut empty_work).unwrap().is_none());
    }
    eprintln!("standing scratch: dense={}B, query={}B, iterator={}B, including four iterator copies={}B <= previous={}B",std::mem::size_of::<BodyScratch>(),std::mem::size_of::<BodyQuery<'static>>(),std::mem::size_of::<BodyCandidates<'static>>(),std::mem::size_of::<BodyScratch>()+std::mem::size_of::<BodyQuery<'static>>()+4*std::mem::size_of::<BodyCandidates<'static>>(),std::mem::size_of::<[Option<Bounds>;BODY_CAPACITY]>());
    // Same existing 1024-car union, true long-body extents, negative row
    // boundaries and empty rows. The index may return conservative extras;
    // it must retain every actual touching body, including exact tangencies.
    let mut bodies:Vec<_>=(0..1024).map(|i|{
        let x=(i%32) as f64*7.-112.;let z=(i/32) as f64*40.-640.;
        let half=DVec3::new(if i%7==0{14.}else{2.5},1.6,if i%11==0{18.}else{1.5});
        let c=DVec3::new(x,0.,z);Some(Bounds{min:c-half,max:c+half})
    }).collect();
    // Cached integral keys and both fallback directions are the same actual
    // f64 row predicate. No global coordinate bound or geometry clamp is added.
    for key in [f64::from(i16::MIN),f64::from(i16::MIN)-128.,f64::from(i16::MAX)+128.]{let centre=DVec3::new(0.,0.,(key+0.5)*BODY_ROW);bodies.push(Some(Bounds{min:centre-DVec3::splat(1.),max:centre+DVec3::splat(1.)}));}
    let original=bodies.clone();let mut bodies=body_scratch(bodies);let mut work=0;
    let query=body_query(&mut bodies,&mut work).unwrap();
    let diagnostic=format!("{:?}",QueryRefusal{bodies:query.bodies,chunks:&[],index_work:work,prefix_work:0,sort_work:query.sort_work,rank_work:query.rank_work,grid_work:query.grid_work,epoch:2,step:597});
    let exact:serde_json::Value=serde_json::from_str(&diagnostic).unwrap();
    assert_eq!(exact["epoch"],2);assert_eq!(exact["step"],597);assert_eq!(exact["index_work"],work);assert_eq!(exact["sort_work"],query.sort_work);
    assert_eq!(exact["bounds"].as_array().unwrap().len(),query.bodies.len());
    for (recorded,b) in exact["bounds"].as_array().unwrap().iter().zip(query.bodies){
        let pair:[[f64;3];2]=serde_json::from_value(recorded.clone()).unwrap();
        assert_eq!(pair.map(|v|v.map(f64::to_bits)),[b.min.to_array(),b.max.to_array()].map(|v|v.map(f64::to_bits)),"every exact body bound round-trips, not a sampled subset");
    }
    assert!(query.rows.iter().any(|r|r.key==i16::MIN));
    let mut key_work=0;for row in query.rows{assert_eq!(row_key(*row,query.bodies,&mut key_work),body_row(&query.bodies[usize::from(row.first)]));}
    let far_low=(f64::from(i16::MIN)-128.+0.5)*BODY_ROW;let far_high=(f64::from(i16::MAX)+128.+0.5)*BODY_ROW;
    for clip in [[-110.,-642.,-109.5,-640.],[-98.,-32.,-96.,0.],[-1.,-1.,1.,1.],[-126.,-658.,-126.,-658.],[110.,600.,125.,620.],[-1.,far_low-1.,1.,far_low+1.],[-1.,far_high-1.,1.,far_high+1.],[-1000.,-1.,-999.,1.],[999.,-1.,1000.,1.]] {
        let mut scan=query.candidates(clip,&mut work).unwrap();let padded=scan.clip;let mut found=Vec::new();
        while let Some(b)=scan.next(&mut work).unwrap(){found.push([b.min.to_array(),b.max.to_array()]);}
        let ordered:Vec<_>=query.bodies.iter().filter(|b|b.min.x<=padded[2]&&b.max.x>=padded[0]&&b.min.z<=padded[3]&&b.max.z>=padded[1]).map(|b|[b.min.to_array(),b.max.to_array()]).collect();assert_eq!(found,ordered,"same complete candidate order, including conservative padding");
        for b in original.iter().flatten().filter(|b|b.min.x<=clip[2]&&b.max.x>=clip[0]&&b.min.z<=clip[3]&&b.max.z>=clip[1]){
            assert!(found.contains(&[b.min.to_array(),b.max.to_array()]),"no missing exact 2D overlap");
        }
    }
    assert!(work<65536);
    // Both sorting and actual index reads stay in the same honest meter.
    let mut work=65536;let scan=query.candidates([-1.,-1.,1.,1.],&mut work);
    assert!(matches!(scan,Err(Error::Limit)));
    // Closed union faces, corners and padding-only overlap use the same final
    // predicate, rather than a raw/unpadded envelope or rounded coordinates.
    let b=Bounds{min:DVec3::new(-2.,-1.,-3.),max:DVec3::new(4.,2.,5.)};
    let mut local=body_scratch([Some(b)]);let mut work=0;
    let query=body_query(&mut local,&mut work).unwrap();
    assert_eq!(query.envelope,[-2.,-3.,4.,5.]);
    for clip in [[-2.,-3.,-2.,-3.],[4.,5.,4.,5.],[-2.-f64::EPSILON,-3.,-2.-f64::EPSILON,-3.],
        [4.+8.*f64::EPSILON,0.,4.+8.*f64::EPSILON,0.],[-1000.,0.,-999.,1.],
        [999.,0.,1000.,1.],[0.,-1000.,1.,-999.],[0.,999.,1.,1000.]]{
        let before=work;let mut scan=query.candidates(clip,&mut work).unwrap();let padded=scan.clip;
        let expected=b.min.x<=padded[2]&&b.max.x>=padded[0]&&b.min.z<=padded[3]&&b.max.z>=padded[1];
        assert_eq!(scan.next(&mut work).unwrap().is_some(),expected);
        assert!(scan.next(&mut work).unwrap().is_none());
        if !expected{assert!((1..=4).contains(&(work-before)),"remote rejection still pays every actual short-circuit comparison");}
    }
    let mut work=65536;
    assert!(matches!(query.candidates([999.,0.,1000.,1.],&mut work),Err(Error::Limit)));
}
#[test]
fn actual_52_61_two_tree_cold_cooks_clear_only_authored_wood_spans() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, TileId(52, 61)))
        .unwrap()
        .with_standing_request(sop_world::standing_trees::Request::Requested)
        .build_r1(index, Some(context), None, || false)
        .unwrap();
    let source = PreparedTrees::prepare().unwrap();
    let templates = [
        Template::prepare(&source, 4).unwrap(),
        Template::prepare(&source, 5).unwrap(),
    ];
    assert_eq!(templates[0].wood_vertices, 1481..2321);
    assert_eq!(templates[1].wood_vertices, 2861..4001);
    let trees = &tile.world.standing.as_ref().unwrap().instances;
    let broadleaf = trees.count() - trees.big - trees.shrubs - trees.conifers;
    let mut backend = Backend::new();
    let mut maps = 0;
    for ordinal in [5, 6] {
        let kind = usize::from(ordinal >= broadleaf);
        let template = &templates[kind];
        let candidate = Candidate {
            chunk: 0,
            ticket: Ticket {
                tile: TileId(52, 61),
                generation: 1,
            },
            ordinal,
            matrix: trees.matrices[ordinal],
            year: trees.yearly[ordinal],
            kind,
        };
        let collider = template
            .cook(&source, &candidate, trees.outlines[ordinal])
            .unwrap();
        let mesh = collider.shape().as_trimesh().unwrap();
        assert_eq!(
            (mesh.vertices().len(), mesh.indices().len()),
            WOOD_COUNTS[kind]
        );
        assert!(mesh.vertices().iter().all(|v| v.is_finite()));
        maps += template.wood_vertices.len();
        backend.insert_static(collider);
    }
    assert_eq!(backend.world.colliders.len(), 2);
    assert!(maps < 2 * source.vertices().len());
    // Same real canonical recipes, with the existing per-call work bank almost
    // spent by the complete query. Preparation must progress without exposing
    // a partial collider set or retaining another World owner.
    let source=Arc::new(source);
    let ticket=Ticket{tile:TileId(52,61),generation:1};
    let chunks=[Chunk{#[cfg(not(target_arch="wasm32"))] recipe:None,fence_handle:None,panes:Vec::new(),ticket,world:tile.world.clone(),digest:tile.source_digest,colliders:Vec::new(),bytes:0}];
    let selected=[5,6].map(|ordinal|Some(Candidate{chunk:0,ticket,ordinal,matrix:trees.matrices[ordinal],year:trees.yearly[ordinal],kind:usize::from(ordinal>=broadleaf)}));
    let mut bank=Trunks::prepare(&source,CAPACITY).unwrap();
    let first=selected[0].unwrap();let second=selected[1].unwrap();
    let owners=Arc::strong_count(&tile.world);
    // The full repeated query can leave less room than ONE complete cook.
    // Actual district receipt1796855727600-14080 leaves61585 units spent.
    // Every retry must make real geometry progress without a partial backend
    // publication, additional World owner, or a larger work/shape allowance.
    for candidate in selected.iter().flatten(){
      for query_work in [61585,64730,65535] {
        let expected=bank.templates[candidate.kind].cook(&source,candidate,trees.outlines[candidate.ordinal]).unwrap();
        let mut partial_bank=Trunks::prepare(&source,CAPACITY).unwrap();
        let one=[Some(*candidate)];let mut paid=0;let mut calls=0;
        loop{let mut work=query_work;let held=partial_bank.prepare_cooks(&source,&chunks,&one,&mut work).unwrap();paid+=work-query_work;calls+=1;
            assert!(work<=65536);assert_eq!(partial_bank.count(),0);assert_eq!(partial_bank.bytes(),if held.is_some(){wood_shape_bytes(candidate.kind)}else{retained_wood_bytes(&expected,candidate.kind).unwrap()});assert_eq!(Arc::strong_count(&tile.world),owners);
            if held.is_none(){break;}assert!(partial_bank.cooking.is_some());assert!(calls<=cook_work(&source,&bank.templates,candidate));
            partial_bank.reconcile_prepared(&one,&chunks);
        }
        assert_eq!(paid,cook_work(&source,&bank.templates,candidate));
        let actual=partial_bank.prepared.iter().flatten().next().unwrap().collider.shape().as_trimesh().unwrap();
        let expected=expected.shape().as_trimesh().unwrap();assert_eq!(actual.vertices(),expected.vertices());assert_eq!(actual.indices(),expected.indices());
        // Cancellation must also release a partly constructed current shape.
        partial_bank.prepared.iter_mut().for_each(|p|*p=None);let mut work=64000;
        assert!(partial_bank.prepare_cooks(&source,&chunks,&one,&mut work).unwrap().is_some());assert!(partial_bank.cooking.is_some());
        let mut changed=one;changed[0].as_mut().unwrap().year+=1.;partial_bank.reconcile_prepared(&changed,&chunks);assert_eq!(partial_bank.bytes(),0);
        let mut work=64000;partial_bank.prepare_cooks(&source,&chunks,&one,&mut work).unwrap();
        partial_bank.retire_prepared(Ticket{generation:2,..ticket});assert!(partial_bank.cooking.is_some());partial_bank.retire_prepared(ticket);assert_eq!(partial_bank.bytes(),0);
      }
    }
    let mut work=65536-cook_work(&source,&bank.templates,&first);
    assert_eq!(bank.prepare_cooks(&source,&chunks,&selected,&mut work).unwrap(),Some((ticket.tile,second.ordinal)));
    assert_eq!(work,65536);assert_eq!(bank.prepared.iter().flatten().count(),1);
    assert_eq!(bank.bytes(),bank.prepared.iter().flatten().map(|p|p.shape_bytes).sum::<usize>());assert_eq!(bank.count(),0);
    assert_eq!(backend.world.colliders.len(),2);assert_eq!(Arc::strong_count(&tile.world),owners);
    bank.reconcile_prepared(&selected,&chunks);work=0;
    assert_eq!(bank.prepare_cooks(&source,&chunks,&selected,&mut work).unwrap(),None);
    assert_eq!(work,cook_work(&source,&bank.templates,&second),"retry recooked already paid geometry");
    assert_eq!(bank.bytes(),bank.prepared.iter().flatten().map(|p|p.shape_bytes).sum::<usize>());
    assert!(bank.bytes()<wood_shape_bytes(first.kind)+wood_shape_bytes(second.kind));
    for c in selected.iter().flatten(){let p=bank.prepared.iter().flatten().find(|p|p.matches(c,&chunks)).unwrap();assert_eq!(p.shape_bytes,super::super::cook::retained_mesh_bytes(p.collider.shape().as_trimesh().unwrap()).unwrap());assert_eq!(bank.candidate_shape_bytes(c,&chunks),p.shape_bytes);}
    // A ready candidate does not need its construction overlap a second time.
    let next=selected.iter().flatten().map(|c|bank.candidate_shape_bytes(c,&chunks)).sum::<usize>();
    assert_eq!(next,bank.pending_bytes());
    assert_eq!(bank.bytes()+next-bank.pending_bytes(),bank.bytes());
    eprintln!("ACTUAL_WOOD_INVOICE retained={} cold={}",bank.bytes(),wood_shape_bytes(first.kind)+wood_shape_bytes(second.kind));
    assert_eq!(bank.prepared.iter().flatten().count(),2);assert_eq!(bank.count(),0);
    for p in bank.prepared.iter().flatten(){let mesh=p.collider.shape().as_trimesh().unwrap();assert_eq!((mesh.vertices().len(),mesh.indices().len()),WOOD_COUNTS[p.candidate.kind]);}
    let mut changed=selected;changed[0].as_mut().unwrap().matrix[13]+=1.;
    bank.reconcile_prepared(&changed,&chunks);assert_eq!(bank.prepared.iter().flatten().count(),1,"changed rest recipe reused");
    bank.prepared.iter_mut().flatten().next().unwrap().world=std::sync::Weak::new();
    bank.reconcile_prepared(&selected,&chunks);assert_eq!(bank.bytes(),0,"foreign/expired World reused");
    work=0;bank.prepare_cooks(&source,&chunks,&selected,&mut work).unwrap();
    bank.retire_prepared(Ticket{generation:2,..ticket});assert_eq!(bank.prepared.iter().flatten().count(),2,"other generation cancelled a current recipe");
    bank.retire_prepared(ticket);assert_eq!(bank.bytes(),0);assert_eq!(backend.world.colliders.len(),2);
    eprintln!(
        "actual52_61 rows5+6: identical canonical wood counts; cold maps {maps} vs {} whole-asset entries, cap65536 unchanged; records={}B",
        2 * source.vertices().len(),
        Trunks::records_bytes()
    );
}
#[test]
fn actual_coarse_tree_ground_upgrade_preserves_live_shape_and_fallen_pose() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let fetch = || {
        ready(TileBytes::fetch(&files, &index, TileId(52, 60)))
            .unwrap()
            .with_standing_request(sop_world::standing_trees::Request::Requested)
    };
    let coarse = fetch()
        .build_with_sources(index.clone(), Some(context.clone()))
        .unwrap();
    let captured = fetch()
        .build_r1(index, Some(context), None, || false)
        .unwrap();
    assert_eq!(coarse.source_digest, captured.source_digest);
    let old = coarse.world.standing.as_ref().unwrap();
    let new = captured.world.standing.as_ref().unwrap();
    assert!(new.runtime_compatible(old));
    let changed = old
        .instances
        .matrices
        .iter()
        .zip(&new.instances.matrices)
        .enumerate()
        .filter(|(_, (a, b))| a[13] != b[13])
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    assert_eq!(changed.len(), 6);
    let fallen = changed[0];
    let live = changed[1];
    assert!(old.breakable_broadleaf(fallen).is_some());
    let raw = ready(files.read("tiles/52_60.json")).unwrap();
    let mut foreign = sop_world::standing_trees::prepare(
        &captured.world,
        &raw,
        sop_world::standing_trees::PREPARATION_BYTES,
    )
    .unwrap();
    foreign.instances.matrices[live][12] += 1.;
    assert!(
        !foreign.runtime_compatible(old),
        "a different tree cannot inherit the fall"
    );
    let source = Arc::new(PreparedTrees::prepare().unwrap());
    let mut bank = Trunks::prepare(&source,CAPACITY).unwrap();
    let mut backend = Backend::new();
    let ticket = Ticket {
        tile: TileId(52, 60),
        generation: 1,
    };
    for (slot, ordinal) in [fallen, live].into_iter().enumerate() {
        let candidate = Candidate {
            chunk: 0,
            ticket,
            ordinal,
            matrix: old.instances.matrices[ordinal],
            year: old.instances.yearly[ordinal],
            kind: 0,
        };
        let collider = bank.templates[0]
            .cook(&source, &candidate, old.instances.outlines[ordinal])
            .unwrap();
        let handle = backend.insert_static(collider);
        bank.slots[slot] = Some(Installed {
            ticket,
            world: coarse.world.clone(),
            ordinal,
            matrix: candidate.matrix,
            year: candidate.year,
            digest: coarse.source_digest,
            kind: 0,
            collider: Some(handle),
            shape_bytes:retained_wood_bytes(&backend.world.colliders[handle],0).unwrap(),
            fall: Fall::Standing,
        });
    }
    // Controlled Source fall state tests publication continuity. The ordinary
    // row4 contact test separately proves the solver owns the actual snap.
    assert!(old.snap_broadleaf(fallen, 0.7));
    assert!(old.set_fall_angle(fallen, 0.4));
    bank.slots[0].as_mut().unwrap().fall = Fall::Ticks(0.5);
    let pose = old.matrix(fallen).unwrap();
    let pivot = old.ground(fallen);
    let live_handle = bank.slots[1].as_ref().unwrap().collider.unwrap();
    let live_shape = backend.world.colliders[live_handle].shared_shape().clone();
    let live_position = backend.world.colliders[live_handle].translation();
    // Independent support outside this tile, no forced sleep.
    let support = backend.insert_static(ColliderBuilder::cuboid(2., 0.5, 2.).build());
    let remote = backend.insert_bin([0.3, 0.5, 0.3], [0., 1.1, 0.], [0., 0., 0., 1.]);
    backend.detach(remote);
    for _ in 0..600 { backend.step(); }
    assert!(backend.sleeping(remote));
    let bytes = bank.bytes();
    bank.check_replace(ticket, &captured.world).unwrap();
    bank.replace(
        ticket,
        Ticket {
            generation: 2,
            ..ticket
        },
        &captured.world,
        &mut backend,
    );
    assert!(backend.sleeping(remote), "unrelated island woken by tree refinement");
    backend.step();
    assert!(backend.sleeping(remote));
    backend.remove(remote);
    backend.remove_static(support);
    assert_eq!(new.matrix(fallen), Some(pose));
    assert_eq!(new.ground(fallen), pivot);
    assert_eq!(new.rest_matrix(fallen), old.rest_matrix(fallen));
    assert_eq!(bank.slots[0].as_ref().unwrap().fall.seconds(None), Some(0.5));
    assert_eq!(
        bank.slots[1].as_ref().unwrap().matrix,
        new.instances.matrices[live]
    );
    let rise =
        f64::from(new.instances.matrices[live][13]) - f64::from(old.instances.matrices[live][13]);
    assert_eq!(
        backend.world.colliders[live_handle].translation(),
        live_position + Vector::new(0., rise, 0.)
    );
    assert!(std::ptr::eq(
        live_shape.as_ref(),
        backend.world.colliders[live_handle].shared_shape().as_ref()
    ));
    assert_eq!(backend.world.colliders.len(), 2);
    assert_eq!(bank.bytes(), bytes);
    eprintln!(
        "actual52_60 coarse/source: 84 same recipes, 6 genuine root refinements; live shape/handle retained, fallen pose/pivot/timer exact; runtime={}B",
        new.runtime_bytes()
    );
}
#[test]
fn actual_mature_crown_uses_one_full_wood_collider_and_existing_wall_relay() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, TileId(52, 61)))
        .unwrap()
        .with_standing_request(sop_world::standing_trees::Request::Requested)
        .build_r1(index.clone(), Some(context), None, || false)
        .unwrap();
    let models = Arc::new(PreparedTrees::prepare().unwrap());
    let trees = &tile.world.standing.as_ref().unwrap().instances;
    let ordinal = 5;
    let kind = usize::from(ordinal >= trees.count() - trees.big - trees.shrubs - trees.conifers);
    let matrix = trees.matrices[ordinal];
    let year = trees.yearly[ordinal];
    let outline = trees.outlines[ordinal];
    let m = DMat4::from_cols_array(&matrix.map(f64::from));
    let stem = (f64::from(year) / 4.).floor() / 128.;
    let top = ((stem + 0.52) * 0.17).max(2.2 / m.y_axis.y.max(0.1)) - stem;
    let rise = (0.2 - top) / 1.5;
    let template = Template::prepare(&models, kind + 4).unwrap();
    let (_, crown) = template.positions(matrix, year).unwrap();
    let root = DVec3::new(
        f64::from(matrix[12]),
        f64::from(matrix[13]),
        f64::from(matrix[14]),
    );
    let part = &models.parts()[kind + 4];
    // Controlled CPU contact setup on ONE real Source tree. The highest eastern
    // outer wood triangle comes from canonical geometry, not a branch guess.
    let target = models.indices()[part.first as usize..(part.first + part.count) as usize]
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|t| {
            let v = t.map(|i| models.vertices()[i as usize]);
            if !v.iter().all(|v| v.part[0] > 0.5 && v.part[1] < 0.) {
                return None;
            }
            let p = v.map(|v| wood_point(v, &m, stem, rise, &outline));
            let centre = (p[0] + p[1] + p[2]) / 3.;
            (centre.x - root.x > 0.8 && centre.y > crown + 1.)
                .then_some(centre)
        })
        .max_by(|a, b| a.y.total_cmp(&b.y))
        .expect("actual raised outer crown wood");
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let mut scene = Scene::new(
        1,
        index,
        assets,
        Limits {
            shape_bytes: 94 * 1024 * 1024,
            ..Default::default()
        },
    )
    .unwrap();
    let ticket = Ticket {
        tile: TileId(52, 61),
        generation: 1,
    };
    scene.expect(1, ticket).unwrap();
    scene
        .install(
            1,
            ticket,
            Cooked::prepare(
                tile.physics.as_ref().unwrap().as_ref().unwrap(),
                CookLimits::default(),
                || false,
            )
            .unwrap(),
        )
        .unwrap();
    let mut car = sop_core::driving::Car::new(target.x - 2.05, -target.z, 0.);
    car.vx = 6.;
    let mut pose = DMat4::from_translation(DVec3::new(
        car.x,
        target.y - car.dimensions().height / 2.,
        target.z,
    ))
    .to_cols_array_2d();
    let input = actors::Inputs::default();
    let mut hit = None;
    for _ in 0..45 {
        let admitted = scene
            .prepare_r2_trunks(1, Some(&models), &car, pose, &input)
            .unwrap();
        if let Some((_, row)) = admitted {
            eprintln!(
                "crown readiness target={target:?}, car=({},{}), pose={pose:?}, wait={}, held_row={row} matrix={:?} year={} outline={:?}",
                car.x,
                car.y,
                scene.r2_trunk_status(),
                trees.matrices[row],
                trees.yearly[row],
                trees.outlines[row]
            );
        }
        assert_eq!(admitted, None);
        scene.prepare_r2(1, &car, pose, &input).unwrap();
        let step = scene
            .run_r2(
                1,
                &mut car,
                Some(sop_core::driving::Controls::default()),
                &input,
                Default::default(),
            )
            .unwrap();
        if let Some(contact) = scene.trunks.as_ref().and_then(|b| b.last_wall)
            && contact.ordinal == ordinal
        {
            assert_eq!(step.collisions, 1);
            assert!(
                contact.closing_speed > 1.2 && DVec3::from_array(contact.impulse).length() > 0.
            );
            assert_eq!(contact.ticket, ticket);
            hit = Some(contact);
        }
        scene.take_r2_prop_impacts(1).unwrap();
        scene.acknowledge_r2(1).unwrap();
        pose = sop_core::presentation::Transform {
            origin: car.origin,
            axes: car.axes,
        }
        .render_matrix_f64()
        .to_cols_array_2d();
        if hit.is_some() {
            break;
        }
    }
    let hit = hit.expect("actual canonical crown must produce the existing solved Wall relay");
    assert!(
        (hit.point[0] - root.x).hypot(hit.point[2] - root.z) > 0.8,
        "this must be actual upper wood outside the lower tube"
    );
    let bank = scene.trunks.as_ref().unwrap();
    assert_eq!(
        bank.slots
            .iter()
            .flatten()
            .filter(|s| s.ordinal == ordinal)
            .count(),
        1
    );
    assert!(matches!(scene.retire(1, ticket), Err(Error::Pinned(_))));
    assert!(scene.status().shape_reservation_bytes <= 94 * 1024 * 1024);
    assert!(scene.status().owned_bytes < super::super::R2_OWNER_RECORD_BYTES);
    eprintln!(
        "actual full crown target={target:?} contact={:?} speed={} impulse={:?} shapes={} records={} tree_records={}",
        hit.point,
        hit.closing_speed,
        hit.impulse,
        scene.status().shape_reservation_bytes,
        scene.status().owned_bytes,
        Trunks::records_bytes()
    );
}
#[test]
fn actual_police_route_row26_distinguishes_empty_crown_space_from_canonical_wood() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, TileId(52, 60)))
        .unwrap()
        .with_standing_request(sop_world::standing_trees::Request::Requested)
        .build_r1(index, Some(context), None, || false)
        .unwrap();
    let models = PreparedTrees::prepare().unwrap();
    let trees = &tile.world.standing.as_ref().unwrap().instances;
    let broadleaf = trees.count() - trees.big - trees.shrubs - trees.conifers;
    let i = 26;
    let kind = usize::from(i >= broadleaf);
    let template = Template::prepare(&models, kind + 4).unwrap();
    // Exact held ordinary-route pose/velocity from preserved failed receipt
    // 1796237461421-23096. This is a geometry replay, not an actor/RNG rewrite.
    let m = DMat4::from_cols_array_2d(&[
        [
            0.036903247072752166,
            -0.0006229666952419907,
            0.9993186490144091,
            0.,
        ],
        [
            -0.001462276517645895,
            0.999998701444123,
            0.0006773901783699593,
            0.,
        ],
        [
            -0.9993177733348252,
            -0.001486278091216433,
            0.03690228820225405,
            0.,
        ],
        [
            -4183.028133325417,
            11.522095292713994,
            -2010.371980552336,
            1.,
        ],
    ]);
    let mut car = sop_core::driving::Car::new(m.w_axis.x, -m.w_axis.z, -1.5338846913067816);
    car.vx = 0.6941980864830012;
    car.vy = -21.865624648228245;
    let d = car.dimensions();
    let spin = DVec3::new(
        0.06229154272731101,
        0.011944426005357445,
        -0.1199042032950719,
    )
    .length();
    let peer = 0.39458818320781575_f64.hypot(9.483676128838852);
    let extra = (car.speed() + 2.5 * peer + spin * d.length) * DT + 2. * 9. * DT * DT + 0.05;
    let body = Bounds::points([-d.length / 2., d.length / 2.].into_iter().flat_map(|x| {
        [0., d.height].into_iter().flat_map(move |y| {
            [-d.width / 2., d.width / 2.]
                .into_iter()
                .map(move |z| m.transform_point3(DVec3::new(x, y, z)))
        })
    }))
    .expand(extra);
    let upper = template
        .upper_bounds(trees.matrices[i], trees.yearly[i], trees.outlines[i])
        .unwrap();
    assert!(
        body.overlaps(upper.expand(0.05)),
        "actual old broad-phase refusal must reproduce"
    );
    let mut work = 0;
    let hit = upper_contact(
        &models,
        &Template::prepare(&models,kind+4).unwrap(),
        trees.matrices[i],
        trees.yearly[i],
        trees.outlines[i],
        body.expand(0.05),
        &mut work,
    )
    .unwrap();
    eprintln!(
        "actual row26 root={:?} year={} outline={:?} body={:?}/{:?} upper={:?}/{:?} triangles_hit={hit} work={work}; retained trunk records={}",
        [
            trees.matrices[i][12],
            trees.matrices[i][13],
            trees.matrices[i][14]
        ],
        trees.yearly[i],
        trees.outlines[i],
        body.min,
        body.max,
        upper.min,
        upper.max,
        Trunks::records_bytes()
    );
    assert!(
        !hit,
        "genuine canonical wood intersection still requires its physical consumer"
    );
    let p = DVec3::ZERO;
    let b = Bounds {
        min: DVec3::splat(-1.),
        max: DVec3::splat(1.),
    };
    assert!(triangle_box([p, DVec3::X, DVec3::Y], b).unwrap());
    assert!(
        triangle_box([p; 3], b).unwrap(),
        "degenerate point inside remains conservative"
    );
    assert!(
        triangle_box([DVec3::new(1. + f64::EPSILON, 0., 0.); 3], b).unwrap(),
        "near-bound contact remains a refusal"
    );
    assert!(triangle_box([DVec3::splat(f64::NAN); 3], b).is_err());
}
impl AssetSource for Files {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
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
fn ready<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        _ => panic!("local files"),
    }
}
#[test]
fn actual_mature_pair_uses_canonical_stems_one_scene_and_real_wall_damage() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, TileId(52, 61)))
        .unwrap()
        .with_standing_request(sop_world::standing_trees::Request::Requested)
        .build_r1(index.clone(), Some(context), None, || false)
        .unwrap();
    let models = Arc::new(PreparedTrees::prepare().unwrap());
    let trees = &tile.world.standing.as_ref().unwrap().instances;
    assert!((f64::from(trees.matrices[5][12]) + 4113.10009765625).abs() < 1e-8);
    assert!((f64::from(trees.matrices[36][14]) + 2226.199951171875).abs() < 1e-8);
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let mut scene = Scene::new(
        1,
        index,
        assets,
        Limits {
            shape_bytes: 63 * 1024 * 1024,
            ..Default::default()
        },
    )
    .unwrap();
    let ticket = Ticket {
        tile: TileId(52, 61),
        generation: 1,
    };
    scene.expect(1, ticket).unwrap();
    scene
        .install(
            1,
            ticket,
            Cooked::prepare(
                tile.physics.as_ref().unwrap().as_ref().unwrap(),
                CookLimits::default(),
                || false,
            )
            .unwrap(),
        )
        .unwrap();
    // Controlled CPU contact setup on the actual source World, not an ordinary
    // live driving receipt. No primitive floor or patched tree geometry.
    let mut car = sop_core::driving::Car::new(
        f64::from(trees.matrices[5][12]) - 3.1,
        -f64::from(trees.matrices[5][14]),
        0.,
    );
    car.vx = 4.8;
    let mut support = sop_core::support::Support::default();
    support.track(&*tile.world, car.x, car.y);
    let mut matrix = sop_core::presentation::car_transform(&car, &support, &*tile.world)
        .unwrap()
        .render_matrix_f64()
        .to_cols_array_2d();
    let input = actors::Inputs::default();
    let mut hit = None;
    let mut admitted = false;
    for _ in 0..180 {
        assert_eq!(
            scene
                .prepare_r2_trunks(1, Some(&models), &car, matrix, &input)
                .unwrap(),
            None
        );
        scene.prepare_r2(1, &car, matrix, &input).unwrap();
        let before = scene.steps();
        if scene.r2_trunks_active() {
            let first = !admitted;
            admitted = true;
            let t = scene.trunks.as_ref().unwrap();
            assert!(
                t.slots
                    .iter()
                    .flatten()
                    .all(|s| Arc::ptr_eq(&s.world, &tile.world))
            );
            assert!(t.slots.iter().flatten().any(|s| s.ordinal == 5));
            assert_eq!(
                scene.steps(),
                before,
                "cold first-use admission must not step"
            );
            if first {
                use rapier3d_f64::{parry::query::Ray, prelude::QueryFilter};
                let stem = scene.trunks.as_ref().unwrap().templates[0]
                    .positions(trees.matrices[5], trees.yearly[5])
                    .unwrap()
                    .0;
                let ground = stem.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
                let hit = scene
                    .backend
                    .world
                    .broad_phase
                    .as_query_pipeline(
                        scene.backend.world.narrow_phase.query_dispatcher(),
                        &scene.backend.world.bodies,
                        &scene.backend.world.colliders,
                        QueryFilter::default().exclude_collider(scene.r2_body().unwrap().collider),
                    )
                    .cast_ray(
                        &Ray::new(
                            Vector::new(
                                f64::from(trees.matrices[5][12]) - 1.,
                                ground + 0.8,
                                f64::from(trees.matrices[5][14]),
                            ),
                            Vector::X,
                        ),
                        2.,
                        true,
                    )
                    .unwrap();
                assert!(
                    scene
                        .trunks
                        .as_ref()
                        .unwrap()
                        .handles()
                        .into_iter()
                        .flatten()
                        .any(|h| h == hit.0),
                    "new canonical stem must be visible to actual queries before stepping"
                );
                assert_eq!(scene.steps(), before);
            }
        }
        let step = scene
            .run_r2(
                1,
                &mut car,
                Some(sop_core::driving::Controls {
                    handbrake: hit.is_some(),
                    ..Default::default()
                }),
                &input,
                Default::default(),
            )
            .unwrap();
        if step.collisions > 0 {
            hit = Some((car.damage, scene.trunks.as_ref().unwrap().contacts));
        }
        scene.take_r2_prop_impacts(1).unwrap();
        scene.acknowledge_r2(1).unwrap();
        matrix = sop_core::presentation::Transform {
            origin: car.origin,
            axes: car.axes,
        }
        .render_matrix_f64()
        .to_cols_array_2d();
    }
    assert!(admitted);
    let (damage, contacts) = hit.expect("actual mature stem needs a genuine solved wall impact");
    assert!(
        damage > 0.
            && contacts.into_iter().flatten().any(|c| c.ordinal == 5
                && c.closing_speed > 1.2
                && DVec3::from_array(c.impulse).length() > 0.)
    );
    let wall = scene
        .trunks
        .as_ref()
        .unwrap()
        .last_wall
        .expect("retain the genuine delivered Wall receipt across quiet frames");
    assert_eq!(wall.epoch, 1);
    assert!(wall.sequence <= scene.steps());
    assert!(wall.damage > 0.);
    assert!((wall.damage - (wall.closing_speed - 3.).max(0.) * 0.85).abs() < 1e-12);
    let shape = scene.status().shape_reservation_bytes;
    let handles = scene.trunks.as_ref().unwrap().handles();
    assert!(
        scene.status().owned_bytes < super::super::R2_OWNER_RECORD_BYTES && shape < 63 * 1024 * 1024
    );
    assert!(
        matches!(scene.retire(1, ticket), Err(Error::Pinned(_))),
        "parked supported owner must remain resident"
    );
    assert!(
        Arc::strong_count(&models) > 1,
        "GPU-independent Scene must retain its actual canonical model"
    );
    assert_eq!(scene.trunks.as_ref().unwrap().handles(), handles);
    assert_eq!(scene.status().shape_reservation_bytes, shape);
    let foreign = Arc::new(PreparedTrees::prepare().unwrap());
    assert!(matches!(
        scene.prepare_r2_trunks(1, Some(&foreign), &car, matrix, &input),
        Err(Error::ForeignSource)
    ));
    assert_eq!(scene.trunks.as_ref().unwrap().handles(), handles);
    eprintln!(
        "actual mature pair shape={} records={} canonicalSlot={} WesternWith2={}",
        shape,
        scene.status().owned_bytes,
        SHAPE_BYTES,
        65_995_872 + 2 * SHAPE_BYTES
    );
}
#[test]
fn complete_canonical_lower_stem_and_pair_reservation_use_existing_envelopes() {
    let source = PreparedTrees::prepare().unwrap();
    for part in [4, 5] {
        let t = Template::prepare(&source, part).unwrap();
        assert!(t.vertices.iter().any(|v| v.rise == 0.) && t.vertices.iter().any(|v| v.rise == 1.));
        let p = &source.parts()[part];
        assert_eq!(
            source.indices()[p.first as usize..(p.first + p.count) as usize]
                .as_chunks::<3>()
                .0
                .iter()
                .filter(|t| t.iter().all(|&i| {
                    let v = source.vertices()[i as usize];
                    v.part[0] > 0.5 && v.part[1] >= 0.
                }))
                .count(),
            TRIANGLES
        );
    }
    const {
        // Preserve the frozen lower-only63MiB diagnostic, separately from the
        // current full-wood94MiB shape partition.
        assert!(65_995_872 + 2 * (45 * 48 + 64 * 256 + 4096) <= 63 * 1024 * 1024);
        assert!(65_995_872 + 4 * SHAPE_BYTES <= 94 * 1024 * 1024);
    }
    // Frozen R110 records plus exactly two inline node arrays/work counters.
    // The existing Scene record reservation sees the complete new size before
    // Trunks::prepare allocates; no vertices, shapes or per-frame Vec added.
    assert_eq!(std::mem::size_of::<UpperNode>(), 64);
    let historical=10_984 + 2 * (VERTICES - 45) * std::mem::size_of::<Vertex>() + CAPACITY*std::mem::size_of::<usize>() + 2*(UPPER_NODES*64+std::mem::size_of::<usize>());
    let room_delta=(STORAGE_CAPACITY-CAPACITY)*(std::mem::size_of::<Option<Installed>>()+std::mem::size_of::<Option<Contact>>()+std::mem::size_of::<Option<TreeKnock>>());
    // Frozen bank alignment before Collider preparation moved into records.
    let metadata=(std::mem::size_of::<usize>()+std::mem::size_of::<[usize;5]>()+std::mem::size_of::<bool>()).next_multiple_of(std::mem::align_of::<UpperNode>());
    assert_eq!(Trunks::records_bytes(),historical+room_delta+metadata+std::mem::size_of::<[Option<PreparedWood>;STORAGE_CAPACITY]>()+std::mem::size_of::<Option<CookingWood>>());
}
#[test]
fn actual_ujezd_startup_pair_accepts_authored_upper_wood_fitting(){
    let files=Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile=ready(TileBytes::fetch(&files,&index,TileId(2,1))).unwrap()
        .with_standing_request(sop_world::standing_trees::Request::Requested)
        .build_r1(index.clone(),Some(context),None,||false).unwrap();
    let models=Arc::new(PreparedTrees::prepare().unwrap());
    let templates=[Template::prepare(&models,4).unwrap(),Template::prepare(&models,5).unwrap()];
    let trees=&tile.world.standing.as_ref().unwrap().instances;
    let broadleaf=trees.count()-trees.big-trees.shrubs-trees.conifers;
    let mut reversed=0;let mut checked=[false;2];
    for (i,&matrix) in trees.matrices.iter().enumerate(){
        let unit=f64::from(matrix[5]);
        let crown=DVec3::new(f64::from(matrix[0]),f64::from(matrix[1]),f64::from(matrix[2])).length();
        if i>=broadleaf+trees.big||i<broadleaf&&crown<=3.2{continue;}
        let year=trees.yearly[i];let stem=(f64::from(year)/4.).floor()/128.;
        let top=((stem+0.52)*0.17).max(2.2/unit.max(0.1))-stem;
        let scale=(0.2-top)/1.5;
        reversed+=usize::from(scale<0.);
        let bounds=templates[usize::from(i>=broadleaf)].upper_bounds(matrix,year,trees.outlines[i])
            .unwrap_or_else(|e|panic!("actual Ujezd ordinal {i}, unit {unit}, year {year}, scale {scale}: {e:?}"));
        assert!(bounds.min.is_finite()&&bounds.max.is_finite()&&bounds.min.cmple(bounds.max).all());
        let local=templates[usize::from(i>=broadleaf)].upper;
        if scale<0. && local.min.y<0.2 && local.max.y>0.2 {
            // Endpoints alone miss the real minimum at the continuous join.
            let join=f64::from(matrix[13])+0.2*unit;
            assert!(bounds.min.y<=join && join<=bounds.max.y,"Source join omitted for actual row {i}");
        }
        let kind=usize::from(i>=broadleaf);
        if !checked[kind] {
            checked[kind]=true;
            let template=&templates[kind];
            let fit=WoodFit { matrix:DMat4::from_cols_array(&matrix.map(f64::from)),stem,rise:scale,outline:trees.outlines[i] };
            for node in &template.upper_nodes {
                if node.branches.min.x==f64::INFINITY {continue;}
                let bounds=fit.node_bounds(node,template);
                let first=template.wood_indices.start+usize::from(node.first)*3;
                let end=first+usize::from(node.count)*3;
                for tri in models.indices()[first..end].as_chunks::<3>().0 {
                    let v=tri.map(|id|models.vertices()[id as usize]);
                    if !v.iter().all(|v|v.part[0]>0.5)||!v.iter().any(|v|v.part[1]<0.) {continue;}
                    for p in v.map(|v|wood_point(v,&fit.matrix,stem,scale,&fit.outline)) {
                        assert!(bounds.min.cmple(p).all()&&p.cmple(bounds.max).all(),"real Source fitted wood escaped node at row{i}: {p:?} vs {:?}/{:?}",bounds.min,bounds.max);
                    }
                }
            }
            // Genuine authored upper faces supply touching and displaced
            // query boxes. Compare the hierarchy with the former full exact
            // scan: no geometry/tangency may disappear through pruning.
            for tri in models.indices()[template.wood_indices.clone()].as_chunks::<3>().0.iter().step_by(97) {
                let v=tri.map(|id|models.vertices()[id as usize]);
                if !v.iter().all(|v|v.part[0]>0.5)||!v.iter().any(|v|v.part[1]<0.) {continue;}
                let p=v.map(|v|wood_point(v,&fit.matrix,stem,scale,&fit.outline));
                let centre=(p[0]+p[1]+p[2])/3.;
                for centre in [centre,centre+DVec3::new(0.7,-0.4,0.2)] {
                    let body=Bounds {min:centre-DVec3::splat(0.01),max:centre+DVec3::splat(0.01)};
                    let brute=models.indices()[template.wood_indices.clone()].as_chunks::<3>().0.iter().any(|tri|{
                        let v=tri.map(|id|models.vertices()[id as usize]);
                        v.iter().all(|v|v.part[0]>0.5)&&v.iter().any(|v|v.part[1]<0.)&&triangle_box(v.map(|v|wood_point(v,&fit.matrix,stem,scale,&fit.outline)),body).unwrap()
                    });
                    let mut work=0;
                    let indexed=upper_contact(&models,template,matrix,year,fit.outline,body,&mut work).unwrap();
                    assert_eq!(indexed,brute,"actual Source upper contact differs at row{i}");
                }
            }
        }
    }
    assert!(reversed>0,"actual initial source contains a legitimate reversed upper fitting");
    assert!(checked.into_iter().any(|v|v),"actual canonical upper fits exercised");
    eprintln!("actual upper hierarchy: records={}B (delta={}B), cold construction={} reads/merges; no vertices/shapes allocated",Trunks::records_bytes(),2*(UPPER_NODES*64+std::mem::size_of::<usize>()),templates.iter().map(|t|t.construction_work).sum::<usize>());
}
#[test]
fn actual_row4_small_broadleaf_snaps_once_releases_only_itself_and_keeps_source_pose() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let prepare = || {
        ready(TileBytes::fetch(&files, &index, TileId(52, 60)))
            .unwrap()
            .with_standing_request(sop_world::standing_trees::Request::Requested)
            .build_r1(index.clone(), Some(context.clone()), None, || false)
            .unwrap()
    };
    let tile = prepare();
    let models = Arc::new(PreparedTrees::prepare().unwrap());
    let standing = tile.world.standing.as_ref().unwrap();
    let ordinal = 4;
    let original = standing.instances.matrices[ordinal];
    let rule = standing.breakable_broadleaf(ordinal).unwrap();
    assert_eq!((rule.tough, rule.give), (9., 0.45));
    let root = [f64::from(original[12]), -f64::from(original[14])];
    assert!(tile.world.standing_tree_blocked(root[0], root[1], 0));
    let contributions = standing.occupancy.contributions(root[0], root[1]);
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let mut scene = Scene::new(
        1,
        index.clone(),
        assets,
        Limits {
            shape_bytes: 94 * 1024 * 1024,
            ..Default::default()
        },
    )
    .unwrap();
    let ticket = Ticket {
        tile: TileId(52, 60),
        generation: 1,
    };
    scene.expect(1, ticket).unwrap();
    scene
        .install(
            1,
            ticket,
            Cooked::prepare(
                tile.physics.as_ref().unwrap().as_ref().unwrap(),
                CookLimits::default(),
                || false,
            )
            .unwrap(),
        )
        .unwrap();
    let mut car = sop_core::driving::Car::new(root[0] + 3.1, root[1], std::f64::consts::PI);
    car.vx = -12.;
    let mut support = sop_core::support::Support::default();
    support.track(&*tile.world, car.x, car.y);
    let mut matrix = sop_core::presentation::car_transform(&car, &support, &*tile.world)
        .unwrap()
        .render_matrix_f64()
        .to_cols_array_2d();
    let input = actors::Inputs::default();
    let mut snapped = None;
    for _ in 0..90 {
        assert_eq!(
            scene
                .prepare_r2_trunks(1, Some(&models), &car, matrix, &input)
                .unwrap(),
            None
        );
        scene.prepare_r2(1, &car, matrix, &input).unwrap();
        let step = scene
            .run_r2(
                1,
                &mut car,
                Some(Default::default()),
                &input,
                Default::default(),
            )
            .unwrap();
        let knocks = scene.take_tree_knocks(1).unwrap();
        scene.take_r2_prop_impacts(1).unwrap();
        scene.acknowledge_r2(1).unwrap();
        matrix = sop_core::presentation::Transform {
            origin: car.origin,
            axes: car.axes,
        }
        .render_matrix_f64()
        .to_cols_array_2d();
        if let Some(hit) = knocks.into_iter().flatten().next() {
            assert_eq!(hit.ordinal, ordinal);
            assert!(hit.speed > 9. * 0.8);
            assert_eq!(hit.give, 0.45);
            assert_eq!(hit.ticket, ticket);
            assert!(step.collisions > 0);
            snapped = Some(hit);
            break;
        }
    }
    if snapped.is_none() {
        eprintln!(
            "car {:?}, speed{} ground{} treeground{:?} status{}",
            [car.x, car.y, car.damage],
            car.speed(),
            tile.world.ground(car.x, car.y),
            standing.ground(ordinal),
            scene.r2_trunk_status()
        );
    }
    let hit =
        snapped.expect("genuine full-wood small-tree solver contact must snap at Source threshold");
    assert_eq!(scene.trunks.as_ref().unwrap().snapped, 1);
    assert!(standing.down(ordinal));
    assert_eq!(standing.instances.matrices[ordinal], original);
    assert_ne!(standing.matrix(ordinal).unwrap(), original);
    assert_eq!(
        standing.occupancy.contributions(root[0], root[1]),
        contributions - 1
    );
    assert_eq!(
        tile.world.standing_tree_blocked(root[0], root[1], 0),
        contributions > 1,
        "overlapping genuine mature tree stays blocked"
    );
    assert!(
        scene
            .trunks
            .as_ref()
            .unwrap()
            .slots
            .iter()
            .flatten()
            .find(|s| s.ordinal == ordinal)
            .unwrap()
            .collider
            .is_none()
    );
    assert!(
        scene
            .take_tree_knocks(1)
            .unwrap()
            .into_iter()
            .all(|n| n.is_none())
    );
    let angle = standing.matrix(ordinal);
    let steps = scene.steps();
    assert_eq!(
        scene
            .prepare_r2_trunks(1, Some(&models), &car, matrix, &input)
            .unwrap(),
        None
    );
    assert_eq!(standing.matrix(ordinal), angle);
    assert_eq!(
        scene.steps(),
        steps,
        "cold preparation cannot advance a fall"
    );
    let replacement = prepare();
    assert!(!replacement.world.standing.as_ref().unwrap().down(ordinal));
    let next = Ticket {
        generation: 2,
        ..ticket
    };
    scene.expect(1, next).unwrap();
    scene
        .install(
            1,
            next,
            Cooked::prepare(
                replacement.physics.as_ref().unwrap().as_ref().unwrap(),
                CookLimits::default(),
                || false,
            )
            .unwrap(),
        )
        .unwrap();
    let restored = replacement.world.standing.as_ref().unwrap();
    assert!(restored.down(ordinal));
    assert_eq!(
        restored.matrix(ordinal),
        angle,
        "same-source R1 replacement preserves exact current fall pose"
    );
    for _ in 0..80 {
        assert_eq!(
            scene
                .prepare_r2_trunks(1, Some(&models), &car, matrix, &input)
                .unwrap(),
            None
        );
        scene.prepare_r2(1, &car, matrix, &input).unwrap();
        scene
            .run_r2(
                1,
                &mut car,
                Some(sop_core::driving::Controls {
                    handbrake: true,
                    ..Default::default()
                }),
                &input,
                Default::default(),
            )
            .unwrap();
        assert!(
            scene
                .take_tree_knocks(1)
                .unwrap()
                .into_iter()
                .all(|n| n.is_none())
        );
        scene.take_r2_prop_impacts(1).unwrap();
        scene.acknowledge_r2(1).unwrap();
        matrix = sop_core::presentation::Transform {
            origin: car.origin,
            axes: car.axes,
        }
        .render_matrix_f64()
        .to_cols_array_2d();
    }
    assert_eq!(scene.trunks.as_ref().unwrap().snapped, 1);
    assert_eq!(
        replacement.world.standing_tree_blocked(root[0], root[1], 0),
        contributions > 1
    );
    assert_ne!(restored.matrix(ordinal).unwrap(), original);
    eprintln!(
        "actual row4 snap={}; Source retained={}B runtime={}B Scene={}B tree_records={}B shape={}B",
        hit.speed,
        restored.retained_bytes(),
        restored.runtime_bytes(),
        scene.status().owned_bytes,
        Trunks::records_bytes(),
        scene.status().shape_reservation_bytes
    );
}

#[cfg(not(target_arch="wasm32"))]
#[test]
fn native_tree_item_room_uses_existing_collider_domain_and_paid_records(){
    assert_eq!(BODY_CAPACITY,2+super::super::NATIVE_R2_PROP_CAPACITY+super::super::ridden::CAPACITY);
    let mut scratch=BodyScratch::new();for i in 0..BODY_CAPACITY{scratch.push(Bounds::points([DVec3::new(i as f64,0.,0.),DVec3::new(i as f64+0.5,1.,0.5)])).unwrap();}
    assert_eq!(scratch.push(UpperNode::EMPTY.branches),Err(Error::Limit));assert_eq!(scratch.len,BODY_CAPACITY);
    let mut work=0;let query=body_query(&mut scratch,&mut work).unwrap();assert_eq!(query.bodies.len(),BODY_CAPACITY);
    assert!(Trunks::scratch_bytes()>=std::mem::size_of::<[Option<Bounds>;BODY_CAPACITY]>());
    assert_eq!(STORAGE_CAPACITY,super::super::r2::STATIC_COLLIDERS);
    assert_eq!(CAPACITY,16);
    assert_eq!(STORAGE_CAPACITY,128);
    let source=Arc::new(PreparedTrees::prepare().unwrap());
    let shared=Trunks::prepare(&source,CAPACITY).unwrap();
    let native=Trunks::prepare(&source,STORAGE_CAPACITY).unwrap();
    assert_eq!((shared.capacity,native.capacity),(16,128));
    assert_eq!((shared.count(),native.count()),(0,0));
    assert_eq!(Trunks::records_bytes(),std::mem::size_of::<Trunks>());
    let billed=super::super::r2::records_capacity_bytes(super::super::Limits{colliders:128,..Default::default()});
    eprintln!("Native trunk storage={}B scratch={}B r2records={}B cap={}B",Trunks::records_bytes(),Trunks::scratch_bytes(),billed,super::super::R2_OWNER_RECORD_BYTES);
    assert!(billed+Trunks::records_bytes()<=super::super::R2_OWNER_RECORD_BYTES);
    assert!(native.slots.iter().all(Option::is_none));
    let source=super::super::tests::primitive_source();
    let assets=Arc::new(super::super::bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
    let mut scene=super::super::Scene::new(1,source.index().clone(),assets,super::super::Limits::default()).unwrap();
    let before=scene.status().owned_bytes;
    assert!(before+Trunks::records_bytes()+Trunks::scratch_bytes()<=super::super::OWNER_RECORD_BYTES);
    scene.trunks=Some(shared);
    assert_eq!(scene.trunks.as_ref().unwrap().capacity,16);
    assert_eq!(scene.status().owned_bytes-before,Trunks::records_bytes());
}

#[test]
fn spinning_car_sweep_encloses_each_transformed_corner_velocity() {
    let m = DMat4::from_rotation_x(0.7) * DMat4::from_rotation_y(1.2);
    let omega = DVec3::new(39., 12., -30.);
    let v = DVec3::new(6., 3., -10.);
    let mut car = sop_core::driving::Car::new(0.,0.,0.);
    car.external_motion = Some(sop_core::driving::ExternalMotion {
        owner:1, sequence:1, linear_velocity:[v.x,-v.z,v.y],
        angular_velocity:[omega.x,-omega.z,omega.y], wheel_rotation:[0.;4],
        wheel_steering:[0.;4], wheel_contact:[false;4], suspension_length:[0.;4],
        up:0., sleeping:false, wheel_count:4,
    });
    let d = car.dimensions();
    let bound = super::super::hatch::corner_speed(&car, m).unwrap();
    for x in [-d.length/2.,d.length/2.] {
        for y in [0.,d.height] {
            for z in [-d.width/2.,d.width/2.] {
                let r = m.transform_vector3(DVec3::new(x,y,z));
                assert!((v + omega.cross(r)).length() <= bound);
            }
        }
    }
    // Exercise a marginal radial refusal like the T15 approach without
    // substituting a smaller peer allowance or clipping the real sweep.
    let peer = ((5.024 - 0.05) / DT - bound) / 2.5;
    assert!(peer > 0.);
    let refined = car_sweep(&car,m,omega.length(),peer,0.);
    assert!(refined < 5.);
    assert!(refined >= super::super::hatch::corner_axis_travel(&car,m).unwrap()
        + 2.5 * peer * DT + 0.049999);
    assert!(car_sweep(&car,m,omega.length(),300.,0.) > 5.);
}
