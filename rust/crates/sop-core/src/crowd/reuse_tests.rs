use super::*;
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
