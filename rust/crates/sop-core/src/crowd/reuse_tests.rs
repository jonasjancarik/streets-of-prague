use super::*;

#[test]
fn actual_prague_steps_support_covers_every_source_probe_without_unused_corner_tiles(){
    use std::{cell::{Cell,RefCell},path::PathBuf};
    let data=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
    let tile:serde_json::Value=serde_json::from_slice(&std::fs::read(data.join("tiles/57_53.json")).unwrap()).unwrap();
    let raw=tile["walk"].as_array().unwrap().iter().find(|e|e["id"]=="3617116552>8561505014>0").unwrap().clone();
    let mut graph=WalkGraph::default();let _batch=graph.add_batch(serde_json::from_value(serde_json::json!([raw])).unwrap()).unwrap();
    let edge=graph.edges()[0].clone();assert_eq!(edge.raw().width,2.);assert_eq!(edge.side(),0.);
    assert_eq!(super::paths::side_measure_reach(&edge),7.);
    let expected=[[-2837.71,320.46],[-2737.59,429.71]];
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
    assert_eq!(count(legacy),4);assert_eq!(count(expected),2);assert!(46+count(expected)<=49);
    eprintln!("ACTUAL_STEPS_SOURCE queries={} full_vs_held_exact=true support_tiles={} legacy_tiles={}",reference.1.len(),count(expected),count(legacy));
}
struct Clear;
impl Environment for Clear {
    fn cell(&self,_:f64,_:f64)->Result<u8,Error>{Ok(0)}
    fn fence(&self,_:f64,_:f64,_:f64,_:f64)->Result<bool,Error>{Ok(false)}
    fn road(&self,_:f64,_:f64)->Result<Option<bool>,Error>{Ok(None)}
    fn obstacles(&self,_:f64,_:f64,_:f64,_:&mut dyn FnMut(Obstruction))->Result<(),Error>{Ok(())}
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
fn compact_spatial_index_keeps_original_bucket_ties_and_exact_stations() {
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
        buckets.entry(key).or_default().push((edge.clone(),p[0],p[1],start,length));start+=length;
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
