use sop_core::{
    network::*,
    police::{Nearby, Network},
};
use std::sync::Arc;
struct Actual<'a> {
    drive: &'a DriveGraph,
    walk: &'a WalkGraph,
}
impl Nearby for Actual<'_> {
    fn drive(
        &mut self,
        _: [f64; 2],
        _: f64,
        v: &mut dyn FnMut(&Arc<DriveEdge>),
    ) -> Result<(), NetworkError> {
        for e in self.drive.edges() {
            v(e)
        }
        Ok(())
    }
    fn walk(
        &mut self,
        _: [f64; 2],
        _: f64,
        v: &mut dyn FnMut(&Arc<WalkEdge>),
    ) -> Result<(), NetworkError> {
        for e in self.walk.edges() {
            v(e)
        }
        Ok(())
    }
}
fn edge(id: &str, u: &str, v: &str, a: Point, b: Point, hw: &str) -> RawStreetEdge {
    serde_json::from_value(
        serde_json::json!({"id":id,"u":u,"v":v,"pts":[a,b],"hw":hw,"width":5.,"oneway":true}),
    )
    .unwrap()
}
#[test]
fn emergency_routes_keep_source_raw_mid_reverse_and_path_cost_with_real_leases() {
    let budget = GraphBudget::new(GraphLimits{bytes:512*1024,..Default::default()});
    let mut d = DriveGraph::with_budget(budget.clone());
    let mut w = WalkGraph::with_budget(budget.clone());
    let receipt = d
        .add_batch(vec![
            edge("ab", "a", "b", [0., 0.], [100., 0.], "residential"),
            edge("bc", "b", "c", [100., 0.], [100., 100.], "residential"),
        ])
        .unwrap();
    let foot = w
        .add_batch(vec![edge(
            "cf",
            "c",
            "f",
            [100., 100.],
            [100., 200.],
            "pedestrian",
        )])
        .unwrap();
    let baseline = budget.usage().bytes;
    let mut near = Actual {
        drive: &d,
        walk: &w,
    };
    let n = Network::prepare(&d, &w, &mut near).unwrap();
    let reverse = n
        .route(&d, &w, [99., 100.], [0., 0.], None, &mut near)
        .unwrap()
        .unwrap();
    assert_eq!(reverse.line().pts().first(), Some(&[99., 100.]));
    assert_eq!(reverse.line().pts().last(), Some(&[0., 0.]));
    assert!(reverse.line().pts().contains(&[100., 0.]));
    assert!(reverse.foot().is_empty());
    let route = n
        .route(&d, &w, [0., 0.], [100., 200.], Some([0, 0]), &mut near)
        .unwrap()
        .unwrap();
    assert_eq!(route.foot().len(), 1);
    let (a, b) = route.foot()[0];
    assert!((b - a - 100.).abs() < 1e-10);
    assert!(route.valid(&d, &w));
    let paid=budget.usage().bytes;
    let hold=budget.reserve_memory(budget.limits().bytes-paid).unwrap();
    assert!(matches!(n.route(&d,&w,[0.,0.],[100.,200.],Some([0,0]),&mut near),Err(NetworkError::Limit("retained graph budget"))));
    drop(hold);assert_eq!(budget.usage().bytes,paid);assert!(route.valid(&d,&w));assert_eq!(route.line().pts().last(),Some(&[100.,200.]));
    let own_bytes = budget.usage().bytes;
    assert!(own_bytes > baseline);
    let foreign_d = DriveGraph::with_budget(budget.clone());
    assert!(!route.valid(&foreign_d, &w));
    assert!(
        n.route(&foreign_d, &w, [0., 0.], [100., 200.], None, &mut near)
            .is_err()
    );
    w.release(foot).unwrap();
    assert!(!n.valid(&d, &w));
    assert!(!route.valid(&d, &w));
    drop(route);
    drop(reverse);
    drop(n);
    d.release(receipt).unwrap();
    assert_eq!(budget.usage().bytes, 0);
}
#[test]
fn compact_ordered_police_candidates_preserve_duplicate_ties_and_replacement_owners(){
    struct Repeated<'a>{walk:&'a WalkGraph,reverse:bool,calls:usize}
    impl Nearby for Repeated<'_>{
        fn drive(&mut self,_:Point,_:f64,_:&mut dyn FnMut(&Arc<DriveEdge>))->Result<(),NetworkError>{Ok(())}
        fn walk(&mut self,_:Point,_:f64,visit:&mut dyn FnMut(&Arc<WalkEdge>))->Result<(),NetworkError>{
            let order=if self.reverse{[1,0,1]}else{[0,1,0]};
            for i in order{self.calls+=1;visit(&self.walk.edges()[i]);}Ok(())
        }
    }
    let budget=GraphBudget::new(GraphLimits::default());
    let drive=DriveGraph::with_budget(budget.clone());let mut walk=WalkGraph::with_budget(budget.clone());
    let receipt=walk.add_batch(vec![edge("upper","a","b",[0.,1.],[20.,1.],"pedestrian"),edge("lower","c","d",[0.,-1.],[20.,-1.],"pedestrian")]).unwrap();
    let mut near=Repeated{walk:&walk,reverse:true,calls:0};
    let before=budget.usage().bytes;let first=Network::prepare(&drive,&walk,&mut near).unwrap();
    assert_eq!(budget.usage().bytes,before+first.retained_bytes());
    assert_eq!(first.retained_bytes(),Network::preparation_bytes(&drive,&walk).unwrap(),"no absent candidate bank is charged");
    let hold=budget.reserve_memory(budget.limits().bytes-budget.usage().bytes).unwrap();
    assert!(matches!(first.roadside(&drive,&walk,[5.,0.],true,0,&mut near),Err(NetworkError::Limit("retained graph budget"))));
    assert_eq!(first.retained_bytes(),Network::preparation_bytes(&drive,&walk).unwrap(),"refused query leaves no allocation or paid prefix");
    drop(hold);near.calls=0;
    assert_eq!(Network::candidate_storage_bytes(),500_000,"the full250k callback ceiling remains");
    assert_eq!(first.roadside(&drive,&walk,[5.,0.],true,0,&mut near).unwrap(),Some([5.,-1.]));assert_eq!(near.calls,3);
    near.reverse=false;near.calls=0;
    assert_eq!(first.roadside(&drive,&walk,[5.,0.],true,0,&mut near).unwrap(),Some([5.,1.]));assert_eq!(near.calls,3);
    let paid=budget.usage().bytes;
    let hold=budget.reserve_memory(budget.limits().bytes-paid).unwrap();
    assert!(matches!(Network::refresh(Some(&first),&drive,&walk,&mut near),Err(NetworkError::Limit("retained graph budget"))));
    drop(hold);assert_eq!(budget.usage().bytes,paid,"refused replacement preserves all old graph/candidate owners");
    assert_eq!(first.roadside(&drive,&walk,[5.,0.],true,0,&mut near).unwrap(),Some([5.,1.]));
    let second=Network::refresh(Some(&first),&drive,&walk,&mut near).unwrap();
    assert_eq!(budget.usage().bytes,before+first.retained_bytes()+second.retained_bytes(),"old and new actual snapshots remain paid together");
    assert_eq!(second.roadside(&drive,&walk,[5.,0.],true,0,&mut near).unwrap(),Some([5.,1.]));
    let mut foreign=WalkGraph::with_budget(budget.clone());
    let foreign_receipt=foreign.add_batch(vec![edge("foreign-a","a","b",[0.,1.],[20.,1.],"pedestrian"),edge("foreign-b","c","d",[0.,-1.],[20.,-1.],"pedestrian")]).unwrap();
    let mut wrong=Repeated{walk:&foreign,reverse:false,calls:0};
    assert!(second.roadside(&drive,&walk,[5.,0.],true,0,&mut wrong).is_err());
    assert_eq!(second.roadside(&drive,&walk,[5.,0.],true,0,&mut near).unwrap(),Some([5.,1.]));
    drop((first,second));walk.release(receipt).unwrap();foreign.release(foreign_receipt).unwrap();assert_eq!(budget.usage().bytes,0);
}
#[test]
fn missing_receipts_and_budget_are_errors_not_source_exhausted_null() {
    struct Missing;
    impl Nearby for Missing {
        fn drive(
            &mut self,
            _: Point,
            _: f64,
            _: &mut dyn FnMut(&Arc<DriveEdge>),
        ) -> Result<(), NetworkError> {
            Err(NetworkError::Invalid("actual tile not prepared"))
        }
        fn walk(
            &mut self,
            _: Point,
            _: f64,
            _: &mut dyn FnMut(&Arc<WalkEdge>),
        ) -> Result<(), NetworkError> {
            unreachable!()
        }
    }
    let budget = GraphBudget::new(GraphLimits::default());
    let mut d = DriveGraph::with_budget(budget.clone());
    let w = WalkGraph::with_budget(budget.clone());
    let receipt = d
        .add_batch(vec![edge(
            "ab",
            "a",
            "b",
            [0., 0.],
            [100., 0.],
            "residential",
        )])
        .unwrap();
    let mut near = Actual {
        drive: &d,
        walk: &w,
    };
    let n = Network::prepare(&d, &w, &mut near).unwrap();
    assert!(
        n.route(&d, &w, [0., 0.], [10., 0.], None, &mut Missing)
            .is_err()
    );
    assert!(
        n.route(&d, &w, [500., 500.], [600., 600.], None, &mut near)
            .unwrap()
            .is_none()
    );
    let memory = budget
        .reserve_memory(budget.limits().bytes - budget.usage().bytes)
        .unwrap();
    assert!(matches!(
        n.route(&d, &w, [0., 0.], [10., 0.], None, &mut near),
        Err(NetworkError::Limit(_))
    ));
    drop(memory);
    drop(n);
    d.release(receipt).unwrap();
    assert_eq!(budget.usage().bytes, 0);
}

#[test]
fn officer_target_uses_real_wall_gap_and_missing_ground_cannot_draw_a_random_retry() {
    use sop_core::police::{FootRoute, footway, walkable};
    let budget = GraphBudget::new(GraphLimits::default());
    let mut wall = |p: Point| Ok(p[0] > 1. && p[0] < 2. && p[1].abs() < 3.);
    assert!(!walkable([0., 0.], [5., 0.], &mut wall).unwrap());
    let path = footway(&budget, [0., 0.], [5., 0.], &mut wall)
        .unwrap()
        .unwrap();
    assert_eq!(path.points().last(), Some(&[5., 0.]));
    assert!(path.points().iter().any(|p| p[1].abs() >= 3.));
    assert!(path.points().iter().all(|p| !wall(*p).unwrap()));
    let retained = budget.usage().bytes;
    assert!(retained > 0 && retained < 1024 * 1024);
    let mut route = FootRoute::default();
    let mut draws = 0;
    let error = route.towards(
        &budget,
        [0., 0.],
        [5., 0.],
        1. / 60.,
        &mut |_| Err(NetworkError::Invalid("actual support missing")),
        &mut || {
            draws += 1;
            0.5
        },
    );
    assert!(error.is_err());
    assert_eq!(draws, 0);
    let target = route
        .towards(
            &budget,
            [0., 0.],
            [5., 0.],
            1. / 60.,
            &mut wall,
            &mut || {
                draws += 1;
                0.5
            },
        )
        .unwrap();
    assert_eq!(draws, 1);
    assert!(walkable([0., 0.], target, &mut wall).unwrap());
    drop(route);
    drop(path);
    assert_eq!(budget.usage().bytes, 0);
}

#[test]
fn actual_officer_doorway_then_one_random_reload_and_one_grip_callback() {
    use sop_core::{
        arrest::Officer, city_identity::CityIds, driving::Car, player::AnimationState, police::*,
    };
    struct Street;
    impl FootScene for Street {
        fn blocked(&mut self, _: Point) -> Result<bool, NetworkError> {
            Ok(false)
        }
        fn clear(&mut self, _: Point, _: Point) -> Result<bool, NetworkError> {
            Ok(true)
        }
        fn body_at(
            &mut self,
            _: Point,
            _: f64,
            _: Option<sop_core::city_identity::CityActorId>,
        ) -> Result<bool, NetworkError> {
            Ok(false)
        }
        fn officers(&self, _: &mut dyn FnMut(OtherOfficer)) {}
        fn offscreen(&self, _: Point) -> bool {
            false
        }
    }
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new(&budget, 2).unwrap();
    let lease = ids.allocate().unwrap();
    let car = Car::from_profile(
        sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Police, None).unwrap(),
        5.,
        0.,
        0.,
    )
    .unwrap();
    let mut actor = Officer {
        point: [1.2, 0.],
        heading: 0.,
        velocity: [0., 0.],
        led: false,
        animation: AnimationState::default(),
    };
    let mut state = FootState::new(0, 1).unwrap();
    let mut randoms = 0;
    let mut busted = 0;
    for step in 0..180 {
        let frame = FootFrame {
            me: Target {
                point: [0., 0.],
                z: 0.,
                level: 0,
                velocity: [0., 0.],
                speed: 0.,
                in_car: false,
                air: false,
                riding: false,
                armed:false, duty: false,
            },
            goal: [0., 0.],
            live: true,
            target_car: None,
            own_car: &car,
            own_key: lease.id(),
            own_ride: true,
            height: 0.,
            heat: 1.,
            moved: 0.,
            arresting: false,
        };
        let out = walk_officer(
            &mut state,
            &mut actor,
            &budget,
            frame,
            1. / 60.,
            &mut Street,
            &mut || {
                randoms += 1;
                0.5
            },
        )
        .unwrap();
        if step < 30 {
            assert_eq!(actor.point, [1.2, 0.]);
            assert_eq!(randoms, 0);
        }
        if out.busted.is_some() {
            assert_eq!(out.busted, Some(false));
            busted += 1;
            actor.led = true;
        }
    }
    assert_eq!(randoms, 1);
    assert_eq!(busted, 1);
    assert!(actor.point[0] >= 0.85 && actor.point[0] < 1.2);
    state.knock(&mut actor, [4., -2.]).unwrap();
    assert_eq!(state.down, 3.);
    assert_eq!(actor.velocity, [4., -2.]);
    assert_eq!(actor.animation.name, sop_core::player::Clip::Fall);
    assert!(ids.is_live(lease.id()));
}

#[test]
fn sync_only_subset_is_provisional_and_refresh_retries_actual_neighbor_receipts() {
    struct LearnedSubset<'a> { actual: Actual<'a>, complete: bool }
    impl Nearby for LearnedSubset<'_> {
        fn learned_drive(&mut self, at: Point, radius: f64, visit: &mut dyn FnMut(&Arc<DriveEdge>)) -> Result<bool, NetworkError> {
            self.actual.drive(at, radius, visit)?;
            Ok(self.complete)
        }
        fn drive(&mut self, at: Point, radius: f64, visit: &mut dyn FnMut(&Arc<DriveEdge>)) -> Result<(), NetworkError> {
            if !self.complete { return Err(NetworkError::Invalid("neighbor receipt unavailable")); }
            self.actual.drive(at, radius, visit)
        }
        fn walk(&mut self, at: Point, radius: f64, visit: &mut dyn FnMut(&Arc<WalkEdge>)) -> Result<(), NetworkError> {
            self.actual.walk(at, radius, visit)
        }
    }
    let budget = GraphBudget::new(GraphLimits::default());
    let mut d = DriveGraph::with_budget(budget.clone());
    let mut w = WalkGraph::with_budget(budget.clone());
    let road = d.add_batch(vec![edge("ab", "a", "b", [0., 0.], [100., 0.], "residential")]).unwrap();
    let foot = w.add_batch(vec![edge("bc", "b", "c", [100., 0.], [200., 0.], "footway")]).unwrap();
    let mut near = LearnedSubset { actual: Actual { drive: &d, walk: &w }, complete: false };
    let provisional = Network::prepare(&d, &w, &mut near).unwrap();
    assert_eq!(provisional.incomplete_edges(), 1);
    // Route/endpoint queries do not inherit sync's relaxed scope.
    assert!(provisional.route(&d, &w, [0., 0.], [190., 0.], None, &mut near).is_err());
    near.complete = true;
    let complete = Network::refresh(Some(&provisional), &d, &w, &mut near).unwrap();
    assert_eq!(complete.incomplete_edges(), 0);
    assert!(complete.route(&d, &w, [0., 0.], [190., 0.], None, &mut near).unwrap().is_some());
    drop(complete); drop(provisional); d.release(road).unwrap(); w.release(foot).unwrap();
    assert_eq!(budget.usage().bytes, 0);
}

/// An ambulance crossed a path whose middle lay in a tile that wasn't loaded.
#[test]
fn a_path_with_unknown_streets_beside_it_is_slow_and_no_error() {
    struct Hole<'a>(Actual<'a>);
    impl Nearby for Hole<'_> {
        fn learned_drive(&mut self, at: Point, radius: f64, visit: &mut dyn FnMut(&Arc<DriveEdge>)) -> Result<bool, NetworkError> {
            self.0.drive(at, radius, visit)?;
            Ok(!(110. ..190.).contains(&at[0]))
        }
        fn drive(&mut self, at: Point, radius: f64, visit: &mut dyn FnMut(&Arc<DriveEdge>)) -> Result<(), NetworkError> {
            if (110. ..190.).contains(&at[0]) { return Err(NetworkError::Invalid("tile not loaded")); }
            self.0.drive(at, radius, visit)
        }
        fn walk(&mut self, at: Point, radius: f64, visit: &mut dyn FnMut(&Arc<WalkEdge>)) -> Result<(), NetworkError> {
            self.0.walk(at, radius, visit)
        }
    }
    let budget = GraphBudget::new(GraphLimits::default());
    let mut d = DriveGraph::with_budget(budget.clone());
    let mut w = WalkGraph::with_budget(budget.clone());
    let roads = d.add_batch(vec![
        edge("ab", "a", "b", [0., 0.], [100., 0.], "residential"),
        edge("cd", "c", "d", [200., 0.], [300., 0.], "residential"),
    ]).unwrap();
    let foot = w.add_batch(vec![edge("bc", "b", "c", [100., 0.], [200., 0.], "footway")]).unwrap();
    let mut near = Hole(Actual { drive: &d, walk: &w });
    let n = Network::prepare(&d, &w, &mut near).unwrap();
    assert_eq!(n.incomplete_edges(), 1);
    assert!(n.route(&d, &w, [5., 0.], [295., 0.], None, &mut near).unwrap().is_some());
    // A start or an end in the hole is still an error, so the caller asks for the tile.
    assert!(n.route(&d, &w, [5., 0.], [150., 0.], None, &mut near).is_err());
    drop(n); d.release(roads).unwrap(); w.release(foot).unwrap();
}

/// Same actual25-tile Ujezd graph as the captured R135b browser route. Explicit
/// input path keeps local data optional; no network, fabricated geometry or
/// production path fallback is used by this affected integration case.
#[test]
#[ignore="requires actual Ujezd map via SOP_POLICE_ROUTE_DATA"]
fn actual_ujezd_network_two_snapshots_fit_captured_browser_headroom(){
    let path=std::env::var("SOP_POLICE_ROUTE_DATA").expect("actual Ujezd data path");
    let index:serde_json::Value=serde_json::from_slice(&std::fs::read(std::path::Path::new(&path).join("index.json")).unwrap()).unwrap();
    let budget=GraphBudget::new(GraphLimits::default());
    let mut drive=DriveGraph::with_budget(budget.clone());let mut walk=WalkGraph::with_budget(budget.clone());
    let mut receipts=Vec::new();
    for tile in index["tiles"].as_array().expect("actual indexed tile list"){
        let i=tile[0].as_i64().unwrap();let j=tile[1].as_i64().unwrap();
        let json:serde_json::Value=serde_json::from_slice(&std::fs::read(std::path::Path::new(&path).join(format!("tiles/{i}_{j}.json"))).unwrap()).unwrap();
        let d:Vec<RawStreetEdge>=serde_json::from_value(json.get("drive").cloned().unwrap_or_else(||serde_json::json!([]))).unwrap();
        let w:Vec<RawStreetEdge>=serde_json::from_value(json.get("walk").cloned().unwrap_or_else(||serde_json::json!([]))).unwrap();
        receipts.push((drive.add_batch(d).unwrap(),walk.add_batch(w).unwrap()));
    }
    assert_eq!((drive.edges().len(),walk.edges().len()),(352,1873),"actual captured edge cohort");
    let baseline=budget.usage().bytes;let mut near=Actual{drive:&drive,walk:&walk};
    let quote=Network::preparation_bytes(&drive,&walk).unwrap();
    let first=Network::prepare(&drive,&walk,&mut near).unwrap();
    assert_eq!(first.retained_bytes(),quote);
    // Cold speed-limit uses actual roads and does not allocate walk candidates.
    let speed=first.speed_limit(&drive,&walk,drive.edges()[0].raw().pts[0],&mut near).unwrap();
    assert!(speed.is_finite()&&speed>0.);assert_eq!(first.retained_bytes(),quote);
    let second=Network::refresh(Some(&first),&drive,&walk,&mut near).unwrap();
    assert_eq!(budget.usage().bytes-baseline,2*quote);
    println!("actual Ujezd Network: quote={quote}, old+new={}, captured wasm room=525503",2*quote);
    // The test can also run on64-bit hosts; wasm exact type sizes are smaller.
    if cfg!(target_pointer_width="32"){assert!(2*quote<=525_503,"actual old/new Network must fit the captured remaining room");}
    drop(second);
    let (a,b)=drive.edges().iter().find_map(|a|drive.edges().iter().find(|b|a.serial()!=b.serial()&&a.raw().v==b.raw().u).map(|b|(a,b))).expect("actual connected drive pair");
    let from=a.raw().pts[0];let to=*b.raw().pts.last().unwrap();
    let paid=budget.usage().bytes;
    let network_before=first.retained_bytes();
    let way=first.route(&drive,&walk,from,to,None,&mut near).unwrap().expect("actual connected Source route");
    assert_eq!(way.line().pts().first(),Some(&from));assert_eq!(way.line().pts().last(),Some(&to));assert!(way.valid(&drive,&walk));
    let candidate_growth=first.retained_bytes()-network_before;
    drop(way);assert_eq!(budget.usage().bytes,paid+candidate_growth,"only the actual retained Network candidate cache remains; route scratch and escaping Way refund completely");
    drop((first,near));
    for (d,w) in receipts{drive.release(d).unwrap();walk.release(w).unwrap();}
    assert_eq!(budget.usage().bytes,0);
}
