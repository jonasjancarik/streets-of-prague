use super::*;

#[test]
fn actual_guide_world_and_metadata_walk_union_keeps_every_edge_and_segment() {
    // The daylight guide at step 590 held 43 Worlds and 63 metadata tiles,
    // with 78 distinct inputs. Preserve the graph's duplicate generation rules.
    let tiles = "54_62 54_63 55_59 55_60 55_62 55_64 56_59 56_60 56_61 56_62 56_63 56_64
        57_58 57_59 57_60 57_61 57_62 57_63 57_64 58_58 58_59 58_60 58_61 58_62 58_63 58_64
        59_58 59_59 59_60 59_61 59_62 59_63 59_64 60_59 60_60 60_61 60_62 60_63 60_64 60_65
        60_66 60_67 60_68 61_58 61_59 61_60 61_61 61_62 61_63 61_64 61_65 61_66 61_67 61_68
        61_69 62_59 62_61 62_62 62_63 62_64 62_65 62_66 62_67 63_61 63_62 63_63 63_64 63_65
        63_66 64_61 64_62 64_63 64_64 64_65 64_66 65_62 65_63 65_64";
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now/tiles");
    let mut graph = WalkGraph::default();
    let mut receipts = Vec::new();
    let mut crowd = Crowd::new(&graph, Limits::streamed(&graph, 2416)).unwrap();
    let before = crowd.retained_bytes();
    for tile in tiles.split_whitespace() {
        let bytes = std::fs::read(dir.join(format!("{tile}.json"))).unwrap();
        let mut data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        receipts.push(graph.add_batch(serde_json::from_value(data["walk"].take()).unwrap()).unwrap());
    }
    assert_eq!(receipts.len(), 78);
    assert_eq!(graph.edges().len(), 8210);
    assert!(matches!(Crowd::new(&graph, Limits::default()), Err(Error::Limit("crowd indexed edges"))));
    let used = graph.budget().usage().bytes;
    crowd.sync_graph(&graph).unwrap();
    assert_eq!(crowd.retained_bytes() - before, graph.budget().usage().bytes - used);
    assert_eq!(graph.edges().iter().map(|e| e.path().pts().len()-1).sum::<usize>(), 15382);
    assert_eq!(crowd.segments.len(), 19174); // includes long segment references
    assert_eq!(crowd.indexed.len(), graph.edges().len());
    assert!(crowd.indexed.iter().zip(graph.edges()).all(|(a,b)| Arc::ptr_eq(a,b)));
    assert!(crowd.segments.windows(2).all(|p| {
        let key = |s: &IndexedSegment| (s.cell, s.edge, s.point);
        key(&p[0]) < key(&p[1])
    }));
    let edge = graph.edges().last().unwrap();
    let p = edge.path().pts()[0];
    assert!(crowd.nearest(&Clear, p[0], p[1]).unwrap().is_some());
}

#[test]
fn graph_sync_expires_survivors_and_never_reuses_a_reloaded_street_measurement() {
    let mut graph = WalkGraph::default();
    let row = |id: &str| serde_json::from_value(serde_json::json!([
        {"id":id,"u":"a","v":"b","hw":"footway","width":4,"pts":[[0,0],[20,0]]}
    ])).unwrap();
    let old = graph.add_batch(row("old")).unwrap();
    let live = graph.add_batch(row("live")).unwrap();
    let mut crowd = Crowd::new(&graph, Limits::streamed(&graph, 1)).unwrap();
    for e in graph.edges() {
        assert!(crowd.sides(&Queries::new(&Clear, 100000), e, true));
    }
    let old_key = old.edges()[0].serial().0;
    let live_key = live.edges()[0].serial().0;
    let bytes = crowd.cache_bytes;
    graph.release(old).ok().unwrap();
    let fresh = graph.add_batch(row("old")).unwrap();
    let fresh_key = fresh.edges()[0].serial().0;
    assert!(old_key < live_key && live_key < fresh_key);
    crowd.sync_graph(&graph).unwrap();
    assert_eq!(crowd.sides.len(), 1);
    assert_eq!(crowd.sides[&live_key].at, f64::NEG_INFINITY);
    assert_eq!(crowd.cache_bytes * 2, bytes);
    assert!(crowd.sides(&Queries::new(&Clear, 100000), &fresh.edges()[0], true));
    assert!(crowd.sides.contains_key(&fresh_key));
    assert!(!crowd.sides.contains_key(&old_key));
}

#[test]
fn streamed_bucket_order_survives_more_than_a_u16_of_segments() {
    let mut graph = WalkGraph::default();
    let mut inputs = Vec::new();
    for i in 0..8 {
        let y = if i == 7 { 0 } else { i * 128 };
        let pts = (0..=8193).map(|x| [x, y]).collect::<Vec<_>>();
        inputs.push(serde_json::json!({"id":format!("row{i}"),"u":format!("a{i}"),
            "v":format!("b{i}"),"hw":"footway","width":4,"pts":pts}));
    }
    let _batch = graph.add_batch(serde_json::from_value(serde_json::Value::Array(inputs)).unwrap()).unwrap();
    let limits = Limits::streamed(&graph, 1);
    let mut crowd = Crowd::new(&graph, limits).unwrap();
    assert_eq!(crowd.segments.len(), 65544);
    let selected = crowd.nearest(&Clear, 8191.5, 0.).unwrap().unwrap();
    assert!(Arc::ptr_eq(&selected.edge, &graph.edges()[0]));
    assert_eq!(selected.station, 8191.5);
    assert!(matches!(Crowd::new(&graph, Limits { segments: 65543, ..limits }),
        Err(Error::Limit("crowd indexed segments"))));
}


#[test]
fn actual_prague_steps_support_covers_every_source_probe_without_unused_corner_tiles(){
    use std::{cell::{Cell,RefCell},path::PathBuf};
    let data=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
    let tile:serde_json::Value=serde_json::from_slice(&std::fs::read(data.join("tiles/57_53.json")).unwrap()).unwrap();
    let raw=tile["walk"].as_array().unwrap().iter().find(|e|e["id"]=="3617116552>8561505014>0").unwrap().clone();
    let mut graph=WalkGraph::default();let _batch=graph.add_batch(serde_json::from_value(serde_json::json!([raw])).unwrap()).unwrap();
    let edge=graph.edges()[0].clone();assert_eq!(edge.raw().width,2.);assert_eq!(edge.side(),0.);
    assert_eq!(super::paths::side_measure_reach(&edge),7.);
    // The projected footprint must stay inside the previous isotropic
    // envelope, still cover every real call and keep both required tiles.
    let radial = [[-2837.71, 320.46], [-2737.59, 429.71]];
    let expected = [
        [-2836.139847277966, 322.85562153912707],
        [-2737.9967332184506, 428.66567281481605],
    ];
    for axis in 0..2 {
        assert!(expected[0][axis] >= radial[0][axis]);
        assert!(expected[1][axis] <= radial[1][axis]);
    }
    let legacy=[[-2844.71,313.46],[-2730.59,436.71]];
    struct Trace { bounds:Option<[[f64;2];2]>,calls:RefCell<Vec<(u8,[u64;4])>> }
    impl Trace {
        fn record(&self,kind:u8,x:f64,y:f64,r:f64,up:f64){
            if let Some(b)=self.bounds{assert!(x-r>=b[0][0]&&x+r<=b[1][0]&&y-r>=b[0][1]&&y+r<=b[1][1],"every real query and radius must remain ready: {kind} {x} {y} {r}");}
            self.calls.borrow_mut().push((kind,[x,y,r,up].map(f64::to_bits)));
        }
    }
    impl Environment for Trace {
        fn cell(&self,x:f64,y:f64)->Result<u8,Error>{self.record(0,x,y,0.,0.);Ok(0)}
        fn fence(&self,x:f64,y:f64,r:f64,up:f64)->Result<bool,Error>{self.record(1,x,y,r,up);Ok(false)}
        fn road(&self,x:f64,y:f64)->Result<Option<bool>,Error>{self.record(2,x,y,0.,0.);Ok(None)}
        fn obstacles(&self,x:f64,y:f64,r:f64,_:&mut dyn FnMut(Obstruction))->Result<(),Error>{self.record(3,x,y,r,0.);Ok(())}
    }
    let run=|held:bool|{
        let env=Trace{bounds:held.then_some(expected),calls:RefCell::new(Vec::new())};
        let mut crowd=Crowd::new(&graph,Limits{people:2,..Default::default()}).unwrap();
        let mut cursor=crowd.begin_population_add(&graph,Spot{edge:edge.clone(),station:edge.path().length()*0.4}).unwrap();
        let draws=Cell::new(0);let mut random=||{draws.set(draws.get()+1);0.37};
        if held{
            assert_eq!(crowd.advance_spawn_at_cursor(&mut cursor,&env,Wardrobe::default(),&mut random,&mut |_|false).unwrap(),SpawnProgress::Support(expected));
            let before=draws.get();assert!(env.calls.borrow().is_empty());
            for _ in 0..3{assert_eq!(crowd.advance_spawn_at_cursor(&mut cursor,&env,Wardrobe::default(),&mut||panic!("held Source choice cannot draw again"),&mut |_|false).unwrap(),SpawnProgress::Support(expected));}
            assert_eq!(draws.get(),before);
        }
        assert_eq!(crowd.advance_spawn_at_cursor(&mut cursor,&env,Wardrobe::default(),&mut random,&mut |bounds|{assert_eq!(bounds,expected);true}).unwrap(),SpawnProgress::Ready);
        let p=crowd.pending().unwrap();
        let result=([p.x,p.y,p.heading,p.station].map(f64::to_bits),p.serial,p.appearance,draws.get(),cursor.work());
        (result,env.calls.into_inner())
    };
    let reference=run(false);let streamed=run(true);assert_eq!(streamed,reference,"all Source cell/fence/road/obstacle calls, results and RNG remain in exact order");
    assert!(reference.1.len()>1000,"actual full side scan exercised");
    let index:serde_json::Value=serde_json::from_slice(&std::fs::read(data.join("index.json")).unwrap()).unwrap();
    let origin=[index["origin"][0].as_f64().unwrap(),index["origin"][1].as_f64().unwrap()];let size=index["tile"].as_f64().unwrap();
    let count=|b:[[f64;2];2]|{let lo=[((b[0][0]+origin[0])/size).floor()as i32,((b[0][1]+origin[1])/size).floor()as i32];let hi=[((b[1][0]+origin[0])/size).floor()as i32,((b[1][1]+origin[1])/size).floor()as i32];(hi[0]-lo[0]+1)*(hi[1]-lo[1]+1)};
    assert_eq!(count(legacy),4);assert_eq!(count(radial),2);assert_eq!(count(expected),2);assert!(46+count(expected)<=49);
    eprintln!("ACTUAL_STEPS_SOURCE queries={} full_vs_held_exact=true support_tiles={} legacy_tiles={}",reference.1.len(),count(expected),count(legacy));
}
struct Clear;

#[test]
fn live_surveys_match_scalar_probes_across_six_long_streets() {
    struct Street(Cell<usize>);
    impl Environment for Street {
        fn cell(&self, x:f64, y:f64)->Result<u8,Error>{
            self.0.set(self.0.get()+1);
            Ok(u8::from((x as i32)%43==1 && y>4.))
        }
        fn fence(&self,x:f64,y:f64,_:f64,_:f64)->Result<bool,Error>{
            self.0.set(self.0.get()+1);
            Ok(x<9. && y< -3.)
        }
        fn road(&self,_:f64,y:f64)->Result<Option<bool>,Error>{
            self.0.set(self.0.get()+1);
            Ok(Some(y.abs()<3.))
        }
        fn obstacles(&self,_:f64,_:f64,_:f64,_:&mut dyn FnMut(Obstruction))->Result<(),Error>{panic!()}
    }
    let mut graph=WalkGraph::default();
    let rows: Vec<_>=(0..6).map(|i|serde_json::json!({"id":format!("e{i}"),"u":format!("a{i}"),
        "v":format!("b{i}"),"hw":"footway","width":4,"pts":[[0,i],[600,i]]})).collect();
    let _batch=graph.add_batch(serde_json::from_value(serde_json::Value::Array(rows)).unwrap()).unwrap();
    let crowd=Crowd::new(&graph,Limits::default()).unwrap();
    let meter=Street(Cell::new(0));
    let live=Queries::live(&meter,crowd.limits);
    let scalar=Street(Cell::new(0));
    let mut total=0;
    for edge in graph.edges() {
        let q=Queries::new(&scalar,crowd.limits.work);
        let expected=crowd.measure_sides(&q,edge).unwrap();
        let got=crowd.measure_sides(&live,edge).unwrap();
        total+=q.spent(crowd.limits.work);
        assert_eq!((got.wall,got.kerb,got.from,got.inside),(expected.wall,expected.kerb,expected.from,expected.inside));
        assert_eq!(meter.0.get(),scalar.0.get());
    }
    assert!(total>crowd.limits.work);
    assert_eq!(live.spent(crowd.limits.work),total+6*201);
    assert!(live.fault.get().is_none());
}

#[test]
fn bounded_station_batches_preserve_first_fault_and_reject_excess_work() {
    let limits=Limits{stations:129,work:200,..Default::default()};
    let q=Queries::live(&Clear,limits);
    let mut next=0;
    q.stations(129,|i,p|{assert_eq!(i,next);next+=1;assert!(p.charge());}).unwrap();
    assert_eq!(next,129);
    assert!(q.stations(1,|_,_|panic!()).is_none());
    assert_eq!(q.fault.get(),Some(Error::Limit("crowd frame survey stations")));
    let q=Queries::live(&Clear,limits);
    assert!(q.stations(2,|i,p|{assert_eq!(i,0);for _ in 0..201{p.charge();}}).is_none());
    assert_eq!(q.fault.get(),Some(Error::Limit("crowd step work")));
    let q=Queries::live(&Clear,limits);
    assert!(q.stations(129,|i,p|{assert!(i<=64);if i==64{p.fault.set(Some(Error::Invalid("failed survey")));}}).is_none());
    assert_eq!(q.fault.get(),Some(Error::Invalid("failed survey")));
}
#[test]
fn first_moving_threat_wins_in_source_order_including_the_scalar_tail() {
    fn run(leading:usize, invert:bool)->([f64;4],usize) {
        let mut graph=WalkGraph::default();
        let _batch=graph.add_batch(serde_json::from_value(serde_json::json!([
            {"id":"a","u":"l","v":"r","hw":"footway","width":4,"pts":[[0,0],[20,0]]}
        ])).unwrap()).unwrap();
        let ids=CityIds::new(graph.budget(),2).unwrap();
        let mut crowd=Crowd::new(&graph,Limits{people:2,..Default::default()}).unwrap();
        let edge=graph.edges()[0].clone();
        crowd.prepare_at(&graph,&Clear,Spot{edge,station:10.},Wardrobe::default(),&mut||0.4).unwrap();
        crowd.admit(&ids,&mut |_|true).unwrap().unwrap();
        let p=crowd.people()[0].person();
        let mut threats=vec![Threat{x:p.x,y:p.y,vx:1.499,vy:0.};leading];
        let first=Threat{x:p.x-2.,y:p.y,vx:8.,vy:0.};
        let second=Threat{x:p.x,y:p.y-2.,vx:0.,vy:8.};
        threats.extend(if invert{[second,first]}else{[first,second]});
        let mut draws=0;
        crowd.update(&graph,&Clear,1./60.,&threats,None,1.,&mut||{draws+=1;0.35},&mut |_|true,&mut |_,_|true).unwrap();
        let p=crowd.people()[0].person();
        assert_eq!(p.state,State::Flee);
        ([p.x,p.y,p.vx,p.vy],draws)
    }
    let a=run(0,false);
    let b=run(0,true);
    assert_eq!((a.1,b.1),(1,1));
    assert_ne!(a.0,b.0);
    for leading in [1,127,128,129,1023] {
        assert_eq!(run(leading,false),a);
        assert_eq!(run(leading,true),b);
    }
}
impl Environment for Clear {
    fn cell(&self,_:f64,_:f64)->Result<u8,Error>{Ok(0)}
    fn fence(&self,_:f64,_:f64,_:f64,_:f64)->Result<bool,Error>{Ok(false)}
    fn road(&self,_:f64,_:f64)->Result<Option<bool>,Error>{Ok(None)}
    fn obstacles(&self,_:f64,_:f64,_:f64,_:&mut dyn FnMut(Obstruction))->Result<(),Error>{Ok(())}
}
#[test]
fn ambient_scatter_preserves_an_unassigned_patient_until_rescan() {
    let fixture:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json")).unwrap();
    let mut graph=WalkGraph::default();let _batch=graph.add_batch(serde_json::from_value(fixture["cases"][0]["definition"]["edges"].clone()).unwrap()).unwrap();
    let ids=CityIds::new(graph.budget(),2).unwrap();
    let mut crowd=Crowd::new(&graph,Limits{people:2,..Default::default()}).unwrap();
    crowd.set_source_room(1).unwrap();
    let edge = graph.edges()[0].clone();
    crowd.prepare_at(&graph,&Clear,Spot{edge,station:2.},Wardrobe::default(),&mut||0.4).unwrap();
    let id=crowd.admit(&ids,&mut |_|true).unwrap().unwrap();
    let p = &mut crowd.people[0].data;
    p.state = State::Down;
    p.hurt = Some(62.65);
    let at = [p.x, p.y];
    let edge = p.edge.clone();
    let pass = |crowd: &Crowd, distance: f64| {
        let sampler = population::Sampler::new(&graph, &[edge.clone()], |_| Ok(1.)).unwrap();
        population::Pass::new(&graph, crowd, sampler, 1, true, [at[0] + distance, at[1]]).unwrap()
    };
    let mut pending = pass(&crowd, 445.);
    assert!(matches!(pending.next(&crowd, &mut || panic!("patient drew relocation"),
        &mut |_| true, &|_| false).unwrap(), population::Action::Complete));
    let relocated = |crowd: &Crowd, distance| matches!(
        pass(crowd, distance).next(crowd, &mut || 0.4, &mut |_| true, &|_| false).unwrap(),
        population::Action::Relocate(moved, _) if moved == id
    );
    assert!(relocated(&crowd, crate::ambulance::PATIENT_REACH + 1.));
    crowd.people[0].data.hurt = None;
    crowd.people[0].data.state = State::Walk;
    assert!(relocated(&crowd, 445.));
}

#[test]
fn full_source_room_reuses_same_person_after_eight_protected_retries_without_constructor_draws(){
    let fixture:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json")).unwrap();
    let mut graph=WalkGraph::default();let _batch=graph.add_batch(serde_json::from_value(fixture["cases"][0]["definition"]["edges"].clone()).unwrap()).unwrap();
    let ids=CityIds::new(graph.budget(),2).unwrap();
    let mut crowd=Crowd::new(&graph,Limits{people:2,..Default::default()}).unwrap();
    crowd.set_source_room(1).unwrap();
    let edge=graph.edges()[0].clone();let at=edge.path().at(2.);
    crowd.prepare_at(&graph,&Clear,Spot{edge,station:2.},Wardrobe::default(),&mut||0.4).unwrap();
    let id=crowd.admit(&ids,&mut |_|true).unwrap().unwrap();
    // Real authored kept flags and the caller's independent mission lease both
    // protect the SAME person in Source retire and relocate, without RNG draws.
    for authored in [true,false]{
        crowd.people[0].data.kept=authored;crowd.people[0].data.state=State::Walk;
        let edge=crowd.people[0].person().edge.clone();let sampler=population::Sampler::new(&graph,&[edge],|_|Ok(1.)).unwrap();
        let mut pass=population::Pass::new(&graph,&crowd,sampler,0,false,[at.x,at.y]).unwrap();
        assert!(matches!(pass.next(&crowd,&mut||panic!("kept person drew relocation"),&mut |_|panic!("whole pass has no offscreen filter"),&|actual|!authored&&actual==id).unwrap(),population::Action::Complete));
        assert_eq!(crowd.people()[0].id(),id);
    }
    crowd.people[0].data.kept=true;crowd.people[0].data.state=State::Hold;
    crowd.people[0].data.hurt=Some(1.);crowd.people[0].data.grave=true;
    let original=crowd.people[0].data.clone();let revision=crowd.people[0].pose_revision();let serial=crowd.serial;
    let before=ids.available();let mut count=0;
    let mut cursor=crowd.begin_spawn_at_cursor(&graph,[at.x,at.y],None).unwrap();
    assert!(matches!(crowd.advance_spawn_at_cursor(&mut cursor,&Clear,Wardrobe::default(),&mut||{count+=1;0.4},&mut |_|false).unwrap(),SpawnProgress::Support(_)));
    assert_eq!(count,9);assert_eq!(crowd.people[0].pose_revision(),revision);
    for _ in 0..3{assert!(matches!(crowd.advance_spawn_at_cursor(&mut cursor,&Clear,Wardrobe::default(),&mut||panic!("held choice rerolled"),&mut |_|false).unwrap(),SpawnProgress::Support(_)));}
    assert_eq!(crowd.advance_spawn_at_cursor(&mut cursor,&Clear,Wardrobe::default(),&mut||panic!("reuse constructed"),&mut |_|true).unwrap(),SpawnProgress::Ready);
    assert_eq!(crowd.admit(&ids,&mut |_|false).unwrap(),None);
    assert_eq!(crowd.people[0].pose_revision(),revision);assert_eq!(ids.available(),before);
    assert_eq!(crowd.admit(&ids,&mut |_|true).unwrap(),Some(id));
    let p=crowd.people[0].person();assert_eq!(p.appearance,original.appearance);assert_eq!(p.serial,original.serial);
    assert_eq!(crowd.serial,serial);assert_eq!(crowd.people().len(),1);assert_eq!(ids.available(),before);
    assert!(!p.kept&&p.hurt.is_none()&&!p.grave&&p.hold.is_none());assert_eq!(p.state,State::Walk);
    assert_ne!(crowd.people[0].pose_revision(),revision);
}

#[test]
fn live_walk_graph_refresh_keeps_held_cursor_and_admits_new_indoor_scatter_edge() {
    let mut graph=WalkGraph::default();
    let first=graph.add_batch(serde_json::from_value(serde_json::json!([
        {"id":"first","u":"a","v":"b","hw":"footway","width":4,"pts":[[0,0],[20,0]]}
    ])).unwrap()).unwrap();
    let mut crowd=Crowd::new(&graph,Limits{people:2,..Default::default()}).unwrap();
    let ids=CityIds::new(graph.budget(),2).unwrap();
    let original=first.edges()[0].clone();
    let mut cursor=crowd.begin_population_add(&graph,Spot{edge:original.clone(),station:5.}).unwrap();
    let mut draws=0;
    assert!(matches!(crowd.advance_spawn_at_cursor(&mut cursor,&Clear,Wardrobe::default(),&mut||{draws+=1;0.4},&mut |_|false).unwrap(),SpawnProgress::Support(_)));
    let before=draws;
    let second=graph.add_batch(serde_json::from_value(serde_json::json!([
        {"id":"second","u":"c","v":"d","hw":"footway","width":4,"pts":[[100,0],[120,0]]}
    ])).unwrap()).unwrap();
    let before_index=crowd.retained_bytes();
    let index_quote=2*std::mem::size_of::<IndexedSegment>()+2*std::mem::size_of::<Arc<WalkEdge>>()+2*std::mem::size_of::<f64>()+256;
    let remaining=graph.budget().limits().bytes-graph.budget().usage().bytes;
    let blocker=graph.budget().reserve_memory(remaining-index_quote+1).unwrap();
    assert_eq!(crowd.sync_graph(&graph),Err(Error::Limit("retained graph budget")));
    assert_eq!(crowd.retained_bytes(),before_index,"refusal retains the complete old index");
    assert!(Arc::ptr_eq(&crowd.nearest(&Clear,10.,0.).unwrap().unwrap().edge,&original));
    drop(blocker);
    crowd.sync_graph(&graph).unwrap();
    let found=crowd.nearest(&Clear,110.,0.).unwrap().unwrap();
    assert!(Arc::ptr_eq(&found.edge,&second.edges()[0]));assert_eq!(found.station,10.);
    assert_eq!(crowd.advance_spawn_at_cursor(&mut cursor,&Clear,Wardrobe::default(),&mut||{draws+=1;0.4},&mut |_|true).unwrap(),SpawnProgress::Ready);
    assert_eq!(draws,before,"resuming the original constructor does not draw again");
    assert!(Arc::ptr_eq(&crowd.pending().unwrap().edge,&original));
    let id=crowd.admit(&ids,&mut |_|true).unwrap().unwrap();
    struct IndoorNew;
    impl Environment for IndoorNew {
        fn cell(&self,x:f64,_:f64)->Result<u8,Error>{Ok(if x>90.{255}else{0})}
        fn fence(&self,_:f64,_:f64,_:f64,_:f64)->Result<bool,Error>{Ok(false)}
        fn road(&self,_:f64,_:f64)->Result<Option<bool>,Error>{Ok(None)}
        fn obstacles(&self,_:f64,_:f64,_:f64,_:&mut dyn FnMut(Obstruction))->Result<(),Error>{Ok(())}
    }
    let mut relocate=crowd.begin_population_relocate(&graph,id,Spot{edge:second.edges()[0].clone(),station:5.}).unwrap();
    assert_eq!(crowd.advance_spawn_at_cursor(&mut relocate,&IndoorNew,Wardrobe::default(),&mut||0.1,&mut |_|true).unwrap(),SpawnProgress::Ready);
    assert_eq!(crowd.people()[0].id(),id);
    assert!(Arc::ptr_eq(&crowd.people()[0].person().edge,&original),"actual indoor fallback uses the refreshed same graph cohort");
}

#[test]
fn compact_spatial_index_keeps_bucket_ties_and_exact_stations() {
    let mut graph=WalkGraph::default();
    let _batch=graph.add_batch(serde_json::from_value(serde_json::json!([
        {"id":"first","u":"a","v":"b","hw":"footway","width":4,"pts":[[-20,0],[0,0],[20,0],[40,20]]},
        {"id":"tie","u":"c","v":"d","hw":"footway","width":4,"pts":[[-20,0],[0,0],[20,0],[40,20]]},
        {"id":"other","u":"e","v":"f","hw":"footway","width":4,"pts":[[-35,-30],[3,-7],[30,45]]}
    ])).unwrap()).unwrap();
    let mut crowd=Crowd::new(&graph,Limits::default()).unwrap();
    type ReferenceSegment=(Arc<WalkEdge>,[f64;2],[f64;2],f64,f64);
    let mut buckets=BTreeMap::<(i32,i32),Vec<ReferenceSegment>>::new();
    for edge in graph.edges(){let mut start=0.;for p in edge.path().pts().windows(2){
        let length=distance(p[1][0]-p[0][0],p[1][1]-p[0][1]);
        let key=(((p[0][0]+p[1][0])/2./16.).floor() as i32,((p[0][1]+p[1][1])/2./16.).floor() as i32);
        // Independently enumerated cells for the two long diagonals.
        let cells: &[_] = match (edge.raw().id.as_str(), start == 0.) {
            ("other", true) => &[(-2,-2), (-1,-1)],
            ("other", false) => &[(0,0), (1,1), (1,2)],
            _ => std::slice::from_ref(&key),
        };
        for &cell in cells {
            buckets.entry(cell).or_default().push((edge.clone(),p[0],p[1],start,length));
        }
        start+=length;
    }}
    for x in (-50..=60).step_by(5){for y in (-50..=60).step_by(5){
        let (x,y)=(f64::from(x),f64::from(y));let mut best=None;let mut best_d=f64::INFINITY;let mut work=0;
        let (cx,cy)=((x/16.).floor() as i32,(y/16.).floor() as i32);
        for radius in 1..=4{if best.is_some(){break;}for i in -radius..=radius{for j in -radius..=radius{
            if let Some(rows)=buckets.get(&(cx+i,cy+j)){for (edge,a,b,start,length) in rows{
                work+=1;let (dx,dy)=(b[0]-a[0],b[1]-a[1]);let den=dx*dx+dy*dy;
                let t=clamp(((x-a[0])*dx+(y-a[1])*dy)/if den==0.{1.}else{den},0.,1.);
                let d=distance(x-a[0]-dx*t,y-a[1]-dy*t);
                if d<best_d{best_d=d;best=Some((edge,start+t*length));}
            }}
        }}}
        let actual=crowd.nearest(&Clear,x,y).unwrap();
        match (actual,best){(Some(a),Some((e,s)))=>{assert!(Arc::ptr_eq(&a.edge,e));assert_eq!(a.station.to_bits(),s.to_bits());},(None,None)=>{},_=>panic!("nearest presence changed")}
        assert_eq!(crowd.last_work(),work);
    }}
    assert_eq!(std::mem::size_of::<IndexedSegment>(),24);
    assert!(u16::try_from(65_535usize).is_ok());assert!(u16::try_from(65_536usize).is_err());
    // Source anywhere(): the same edge as its sequential subtraction, at
    // logarithmic charged work, including draws landing on exact boundaries.
    let mut many=WalkGraph::default();
    let rows:Vec<_>=(0..2048).map(|i:usize|{let (x,y)=((i%64) as f64*100.,(i/64) as f64*10.);let length=0.5+((i*37)%97) as f64*0.731;
        serde_json::json!({"id":format!("e{i}"),"u":format!("a{i}"),"v":format!("b{i}"),"hw":"footway","width":4,"pts":[[x,y],[x+length,y]]})}).collect();
    let _many=many.add_batch(serde_json::from_value(serde_json::Value::Array(rows)).unwrap()).unwrap();
    for (graph,crowd) in [(&graph,&crowd),(&many,&Crowd::new(&many,Limits::default()).unwrap())]{
        let total=graph.edges().iter().map(|e|e.path().length()).sum::<f64>();
        let source=|u:f64|{let mut x=u*total;for e in graph.edges(){x-=e.path().length();if x<0.{return e.clone();}}graph.edges()[0].clone()};
        let probes=usize::BITS as usize-graph.edges().len().leading_zeros() as usize;
        let mut draws:Vec<f64>=(0..1000).map(|i|(f64::from(i)+0.5)/1000.).collect();
        let grid=draws.len();
        let mut running=0.;
        for e in graph.edges(){running+=e.path().length();let u=running/total;
            for step in -3i64..=3{let v=f64::from_bits((u.to_bits() as i64+step) as u64);if (0. ..1.).contains(&v){draws.push(v);}}}
        for (i,u) in draws.into_iter().enumerate(){
            let q=Queries::new(&Clear,100_000);
            let chosen=crowd.anywhere(&q,&mut||u).unwrap();
            assert!(Arc::ptr_eq(&chosen,&source(u)),"anywhere draw {u}");
            if i<grid{assert!(100_000-q.left.get()<=2+probes,"logarithmic anywhere work");}
        }
    }
}

#[test]
fn turn_weights_use_source_exponent_order_and_dead_end_draw() {
    let mut graph=WalkGraph::default();
    let _batch=graph.add_batch(serde_json::from_value(serde_json::json!([
        {"id":"enter","u":"a","v":"b","hw":"footway","width":4,"pts":[[0,0],[20,0]]},
        {"id":"quiet","u":"b","v":"c","hw":"footway","width":4,"pts":[[20,0],[40,0]]},
        {"id":"busy","u":"b","v":"d","hw":"footway","width":4,"pts":[[20,0],[20,20]]}
    ])).unwrap()).unwrap();
    let ids=CityIds::new(graph.budget(),2).unwrap();
    let mut crowd=Crowd::new(&graph,Limits{people:2,..Default::default()}).unwrap();
    let edge=graph.edges()[0].clone();
    crowd.prepare_at(&graph,&Clear,Spot{edge,station:2.},Wardrobe::default(),&mut||0.4).unwrap();
    crowd.admit(&ids,&mut |_|true).unwrap().unwrap();
    let mut p=crowd.people[0].data.clone();
    p.station=p.edge.path().length();
    let queries=Queries::new(&Clear,100_000);
    let visits=Cell::new(0);
    let pull=|edge:&WalkEdge| {
        let i=visits.get()+1;
        assert!(std::ptr::eq(edge,graph.edges()[i].as_ref()));
        visits.set(i);
        Ok(i as f64)
    };
    let mut draws=0;
    // 0.3 picks the second edge with 1:2^1.75, the first with 1:2 or 1:1.
    let mut draw=||{assert_eq!(visits.get(),2);draws+=1;0.3};
    crowd.turn(&graph,&queries,&mut p,&mut draw,Some(&pull));
    assert!(Arc::ptr_eq(&p.edge,&graph.edges()[2]));
    p.station=p.edge.path().length();
    crowd.turn(&graph,&queries,&mut p,&mut draw,Some(&pull));
    assert_eq!(draws,2);
    assert_eq!(p.pause,0.6);
    assert!(!p.forward);
    assert!(queries.fault.get().is_none());
}
