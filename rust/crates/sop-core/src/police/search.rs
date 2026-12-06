//! Source lost-sight search, using the SAME actual emergency network/heap.
use super::*;
pub struct Search {
    point: Point,
    headed: Point,
    elapsed: f64,
    checked: bool,
    active: bool,
    generation: u64,
    been: Vec<Arc<str>>,
    name_bytes: usize,
    // Full Source pays actual escaping names before retaining them. Their
    // original Network may retire while this same search still owns the Arc.
    name_credits: Option<Vec<GraphMemory>>,
    budget: GraphBudget,
    _memory: GraphMemory,
}
pub struct Look {
    pub point: Point,
    pub left: f64,
    node: Option<Arc<str>>,
    generation: u64,
    // The Arc can outlive Scratch, Network, Search's generation and Search.
    // Drop the actual name before returning its independent retained credit.
    _name_memory:Option<GraphMemory>,
}
impl Look {
    pub fn corner(&self) -> bool {
        self.node.is_some()
    }
}
pub struct Lookout {
    pub point: Point,
    pub replan: bool,
}
impl Search {
    pub fn new(budget: &GraphBudget) -> Result<Self, NetworkError> {
        Self::new_inner(budget,false)
    }
    /// Same 3000-corner/2MiB semantic limits, without charging absent names as
    /// cold resident payload. Both prepaid handle banks remain fixed at 3000.
    pub fn new_source(budget:&GraphBudget)->Result<Self,NetworkError>{
        Self::new_inner(budget,true)
    }
    fn new_inner(budget:&GraphBudget,source:bool)->Result<Self,NetworkError>{
        let bytes=if source {std::mem::size_of::<Self>()+3000*(std::mem::size_of::<Arc<str>>()+std::mem::size_of::<GraphMemory>())}
            else {2*1024*1024+3000*std::mem::size_of::<Arc<str>>()+1024};
        let memory=budget.reserve_memory(bytes)?;
        Ok(Self {
            point: [0.; 2],
            headed: [0.; 2],
            elapsed: 0.,
            checked: false,
            active: false,
            generation: 0,
            been: Vec::with_capacity(3000),
            name_bytes: 0,
            name_credits: source.then(||Vec::with_capacity(3000)),
            budget: budget.clone(),
            _memory: memory,
        })
    }
    pub fn update(
        &mut self,
        point: Point,
        headed: Option<Point>,
        dt: f64,
        active: bool,
    ) -> Result<(), NetworkError> {
        if point
            .into_iter()
            .chain(headed.into_iter().flatten())
            .chain([dt])
            .any(|v| !v.is_finite())
            || !(0. ..=0.05).contains(&dt)
        {
            return Err(NetworkError::Invalid("police search target"));
        }
        if active && (!self.active || point != self.point) {
            self.generation = self
                .generation
                .checked_add(1)
                .ok_or(NetworkError::Limit("police search generation"))?;
            self.point = point;
            self.headed = headed.unwrap_or([0.; 2]);
            self.elapsed = 0.;
            self.checked = false;
            self.been.clear();
            if let Some(credits)=&mut self.name_credits{credits.clear();}
            self.name_bytes = 0;
        }
        self.active = active;
        if active {
            self.elapsed += dt;
        }
        Ok(())
    }
    pub fn active(&self) -> bool {
        self.active
    }
    /// Same Source search sweep supplied to Helicopters.update, without a
    /// second search timer, observer target or random stream.
    pub fn air_target(&self, goal: crate::police::Target) -> crate::police::air::Target {
        if self.active {
            let sweep = (15. + self.elapsed * 4.).min(70.);
            crate::police::air::Target {
                point: [self.point[0] + (self.elapsed * 0.3).cos() * sweep,
                    self.point[1] + (self.elapsed * 0.3).sin() * sweep],
                velocity: goal.velocity,
            }
        } else {
            crate::police::air::Target { point: goal.point, velocity: goal.velocity }
        }
    }
    fn visited(&mut self, node: &Arc<str>) -> Result<(), NetworkError> {
        if self.been.iter().any(|n| n == node) {
            return Ok(());
        }
        let bytes = self
            .name_bytes
            .checked_add(node.len() + 32)
            .filter(|n| *n <= 2 * 1024 * 1024)
            .ok_or(NetworkError::Limit("police searched names"))?;
        if self.been.len() == 3000 {
            return Err(NetworkError::Limit("police searched corners"));
        }
        let credit=if self.name_credits.is_some(){
            // Arc header plus allocation alignment, not an arbitrary 2MiB
            // allowance. Reserving precedes both the clone and visited state.
            Some(self.budget.reserve_memory(Self::name_bytes(node.len())?)?)
        }else{None};
        self.been.push(node.clone());
        if let Some(credit)=credit{self.name_credits.as_mut().expect("Source name-credit bank").push(credit);}
        self.name_bytes = bytes;
        Ok(())
    }
    fn name_bytes(length:usize)->Result<usize,NetworkError>{
        let align=std::mem::align_of::<usize>();
        Ok(length.checked_add(2*std::mem::size_of::<usize>()+align-1)
            .ok_or(NetworkError::Limit("police searched name invoice"))? & !(align-1))
    }
    pub fn same(&self, look: &Look) -> bool {
        self.active && look.generation == self.generation
    }
}
impl Network {
    #[allow(clippy::too_many_arguments)]
    pub fn lookout(
        &self,
        drive: &DriveGraph,
        walk: &WalkGraph,
        search: &mut Search,
        look: &mut Option<Look>,
        car: Point,
        dt: f64,
        first: bool,
        others: &[Point],
        level: i32,
        near: &mut impl Nearby,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Lookout, NetworkError> {
        if !self.valid(drive, walk)
            || !search.budget.same_owner(drive.budget())
            || !search.active
            || others.len() > 16
            || !dt.is_finite()
            || !(0. ..=0.05).contains(&dt)
        {
            return Err(NetworkError::Invalid("police lookout owner"));
        }
        self.work.set(0);
        // Fund a possible escaping name BEFORE old-Look mutation or any route
        // RNG. This extent was measured from these same immutable node names
        // at Network construction, not a global string-limit allowance.
        let replan=look.as_ref().is_none_or(|l|l.generation!=search.generation||l.left-dt<0.||(l.point[0]-car[0]).hypot(l.point[1]-car[1])<14.);
        let checked=search.checked||look.as_ref().is_some_and(|l|l.generation==search.generation&&l.left-dt>=0.&&l.node.is_none()&&(l.point[0]-car[0]).hypot(l.point[1]-car[1])<14.);
        let mut name_memory=if replan&&(checked||!first)&&!self.nodes.is_empty(){Some(search.budget.reserve_memory(Search::name_bytes(self.maximum_node_len)?)?)}else{None};
        // Strict Dijkstra comparisons expand each actual directed link at most
        // once for a successful relaxation. Two start entries cover a same-node
        // start too. Fund this complete real cohort BEFORE old-Look mutation/RNG.
        let mut search_room=if replan&&(checked||!first){
            Some(Scratch::new_search(drive.budget(),SearchLimits{nodes:6002,heap_entries:12004,bytes:3*1024*1024,..Default::default()},
                self.nodes.len().checked_add(2).ok_or(NetworkError::Limit("police search nodes"))?,
                self.edges.len().checked_mul(2).and_then(|n|n.checked_add(2)).ok_or(NetworkError::Limit("police search heap"))?,self.maximum_node_len)?)
        }else{None};
        if let Some(l) = look {
            if l.generation != search.generation {
                *look = None
            } else {
                let left=l.left-dt;
                if left < 0. {
                    *look = None
                } else if (l.point[0] - car[0]).hypot(l.point[1] - car[1]) < 14. {
                    if let Some(n) = &l.node {
                        search.visited(n)?;
                    } else {
                        search.checked = true;
                    }
                    *look = None;
                }else{
                    l.left=left;
                }
            }
        }
        let replan = look.is_none();
        if replan {
            let (point, node, left) = if !search.checked && first {
                (
                    self.roadside(drive, walk, search.point, true, level, near)?
                        .unwrap_or(search.point),
                    None,
                    45.,
                )
            } else if let Some(st) = self.nearest(search.point, 60., false, None, near)? {
                let far = 360f64.min(70. + search.elapsed * 9.);
                let mut scratch=search_room.take().ok_or(NetworkError::Invalid("police search room absent"))?;
                let mut heap = Heap::default();
                let mut costs: HashMap<Arc<str>, f64> = HashMap::new();
                let edge = &self.edges[st.edge];
                for (n, d) in [
                    (&edge.owner.raw().u, st.s),
                    (&edge.owner.raw().v, edge.line().length() - st.s),
                ] {
                    scratch.node(costs.len(), n)?;
                    let key: Arc<str> = Arc::from(n.as_str());
                    costs.insert(key.clone(), d);
                    heap.push(d, key, &mut scratch)?;
                }
                let mut best = None;
                let mut top = f64::NEG_INFINITY;
                for _ in 0..3000 {
                    let Some((d, n)) = heap.pop() else { break };
                    if d > *costs.get(n.as_ref()).unwrap_or(&f64::INFINITY) {
                        continue;
                    }
                    let Some(at) = self.nodes.get(n.as_ref()) else {
                        continue;
                    };
                    if d > 25. {
                        let dx = at.at[0] - search.point[0];
                        let dy = at.at[1] - search.point[1];
                        let r = dx.hypot(dy);
                        let r = if r == 0. { 1. } else { r };
                        let mut score = -(d - far * 0.7).abs() / far
                            + 0.7 * (dx * search.headed[0] + dy * search.headed[1]) / r
                            + crate::police::sample(random)? * 0.35;
                        if search.been.iter().any(|old| old.as_ref() == n.as_ref()) {
                            score -= 1.;
                        }
                        for p in others {
                            if (p[0] - at.at[0]).hypot(p[1] - at.at[1]) < 50. {
                                score -= 0.8;
                            }
                        }
                        if score > top {
                            top = score;
                            best = Some((at.at, Some(n.clone()), 45.));
                        }
                    }
                    for link in &at.links {
                        self.charge(1)?;
                        let edge = &self.edges[link.edge];
                        if edge.foot() {
                            continue;
                        }
                        if !edge.owner.live() {
                            return Err(NetworkError::Invalid("retired police search edge"));
                        }
                        let next = d + edge.line().length();
                        if next > far || costs.get(link.to.as_ref()).is_some_and(|old| next >= *old)
                        {
                            continue;
                        }
                        let key = if let Some((key, _)) = costs.get_key_value(link.to.as_ref()) {
                            key.clone()
                        } else {
                            scratch.node(costs.len(), &link.to)?;
                            link.to.clone()
                        };
                        costs.insert(key.clone(), next);
                        heap.push(next, key, &mut scratch)?;
                    }
                }
                best.unwrap_or((search.point, None, 10.))
            } else {
                (search.point, None, 10.)
            };
            if let Some(node)=&node{
                name_memory.as_mut().ok_or(NetworkError::Invalid("police selected name prepayment"))?
                    .retain_bytes(Search::name_bytes(node.len())?)?;
            }else{drop(name_memory.take());}
            *look = Some(Look {
                point,
                node,
                left,
                generation: search.generation,
                _name_memory:name_memory,
            });
        }
        Ok(Lookout {
            point: look.as_ref().unwrap().point,
            replan,
        })
    }
}

#[cfg(test)]
mod retained_tests{
    use super::*;
    fn budget()->GraphBudget{GraphBudget::new(GraphLimits{bytes:512*1024,..Default::default()})}
    struct Actual<'a>{drive:&'a DriveGraph,walk:&'a WalkGraph}
    impl Nearby for Actual<'_>{
        fn drive(&mut self,_:Point,_:f64,visit:&mut dyn FnMut(&Arc<DriveEdge>))->Result<(),NetworkError>{for e in self.drive.edges(){visit(e);}Ok(())}
        fn walk(&mut self,_:Point,_:f64,visit:&mut dyn FnMut(&Arc<WalkEdge>))->Result<(),NetworkError>{for e in self.walk.edges(){visit(e);}Ok(())}
    }
    fn street()->RawStreetEdge{serde_json::from_value(serde_json::json!({"id":"25674673>25674684>0","u":"25674673","v":"25674684","pts":[[0.,0.],[100.,0.]],"hw":"residential","width":5.,"oneway":true})).unwrap()}
    #[test]
    fn active_look_keeps_exact_name_credit_across_generation_network_and_search_drop(){
        for source in [false,true]{
            let budget=GraphBudget::new(Default::default());let mut drive=DriveGraph::with_budget(budget.clone());let walk=WalkGraph::with_budget(budget.clone());
            let receipt=drive.add_batch(vec![street()]).unwrap();let mut near=Actual{drive:&drive,walk:&walk};
            let network=Network::prepare(&drive,&walk,&mut near).unwrap();
            let mut search=if source{Search::new_source(&budget)}else{Search::new(&budget)}.unwrap();search.update([2.,0.],None,0.,true).unwrap();
            let mut look=None;network.lookout(&drive,&walk,&mut search,&mut look,[2.,0.],0.,false,&[],0,&mut near,&mut||0.25).unwrap();
            let live=look.as_ref().unwrap();let node=live.node.as_ref().expect("actual chosen junction");let weak=Arc::downgrade(node);
            let name_bytes=Search::name_bytes(node.len()).unwrap();assert_eq!(live._name_memory.as_ref().unwrap().bytes(),name_bytes);
            search.visited(node).unwrap();search.update([3.,0.],None,0.,true).unwrap();assert!(!search.same(look.as_ref().unwrap()));
            drop(network);drive.release(receipt).unwrap();drop(search);
            assert!(weak.upgrade().is_some());assert_eq!(budget.usage().bytes,name_bytes,"only this still-live Look owns the actual escaping string");
            drop(look);assert!(weak.upgrade().is_none());assert_eq!(budget.usage().bytes,0);
        }
    }
    #[test]
    fn active_look_credit_refusal_precedes_timer_visited_and_rng_mutation(){
        let budget=GraphBudget::new(Default::default());let mut drive=DriveGraph::with_budget(budget.clone());let walk=WalkGraph::with_budget(budget.clone());
        let _receipt=drive.add_batch(vec![street()]).unwrap();let mut near=Actual{drive:&drive,walk:&walk};let network=Network::prepare(&drive,&walk,&mut near).unwrap();
        let mut search=Search::new_source(&budget).unwrap();search.update([2.,0.],None,0.,true).unwrap();let mut look=None;
        network.lookout(&drive,&walk,&mut search,&mut look,[2.,0.],0.,false,&[],0,&mut near,&mut||0.25).unwrap();
        let previous=look.as_ref().unwrap();let point=previous.point;let left=previous.left;let generation=previous.generation;let name=previous.node.as_ref().unwrap().clone();
        for allowance in [0,Search::name_bytes(network.maximum_node_len).unwrap()]{
            // The second pass permits the exact escaping-name loan but refuses
            // the complete actual search room. Both failures precede mutation.
            let paid=budget.usage().bytes;
            let hold=budget.reserve_memory(budget.limits().bytes-paid-allowance).unwrap();let mut draws=0;
            assert!(matches!(network.lookout(&drive,&walk,&mut search,&mut look,point,0.01,false,&[],0,&mut near,&mut||{draws+=1;0.25}),Err(NetworkError::Limit("retained graph budget"))));
            let retained=look.as_ref().unwrap();assert_eq!(retained.left,left);assert_eq!(retained.generation,generation);assert!(Arc::ptr_eq(retained.node.as_ref().unwrap(),&name));assert_eq!(draws,0);assert!(search.been.is_empty());
            drop(hold);assert_eq!(budget.usage().bytes,paid,"no failed name/search credit escapes");
        }
        network.lookout(&drive,&walk,&mut search,&mut look,point,0.01,false,&[],0,&mut near,&mut||0.25).unwrap();assert_eq!(search.been.len(),1);
    }
    #[test]
    fn source_search_pays_real_names_and_releases_them_after_same_search_reset(){
        let budget=budget();let mut search=Search::new_source(&budget).unwrap();
        let base=budget.usage().bytes;
        assert_eq!(base,std::mem::size_of::<Search>()+3000*(std::mem::size_of::<Arc<str>>()+std::mem::size_of::<GraphMemory>()));
        assert!(Search::new(&budget).is_err(),"historical whole-name reservation is unchanged");
        search.update([4.,5.],None,0.,true).unwrap();
        let name:Arc<str>=Arc::from("25674673>25674684>0");let weak=Arc::downgrade(&name);
        search.visited(&name).unwrap();assert!(Arc::ptr_eq(&name,&search.been[0]));
        let paid=budget.usage().bytes;assert!(paid>base);
        search.visited(&name).unwrap();assert_eq!(budget.usage().bytes,paid,"same name is not paid or retained twice");
        drop(name);assert!(weak.upgrade().is_some(),"actual name survives its original graph owner");
        search.update([6.,5.],None,0.,true).unwrap();
        assert!(weak.upgrade().is_none());assert_eq!(budget.usage().bytes,base);
        drop(search);assert_eq!(budget.usage().bytes,0);
    }
    #[test]
    fn source_search_credit_refusal_preserves_names_generation_and_cursor(){
        let budget=budget();let mut search=Search::new_source(&budget).unwrap();
        search.update([4.,5.],None,0.,true).unwrap();let generation=search.generation;
        let name:Arc<str>=Arc::from("25674673>25674684>0");
        let hold=budget.reserve_memory(budget.limits().bytes-budget.usage().bytes).unwrap();
        assert_eq!(search.visited(&name),Err(NetworkError::Limit("retained graph budget")));
        assert!(search.been.is_empty());assert_eq!(search.name_bytes,0);assert_eq!(search.generation,generation);assert_eq!(Arc::strong_count(&name),1);
        drop(hold);search.visited(&name).unwrap();assert_eq!(search.been.len(),1);
        search.name_bytes=2*1024*1024;
        assert_eq!(search.visited(&Arc::from("other actual corner")),Err(NetworkError::Limit("police searched names")));
        assert_eq!(search.been.len(),1,"semantic name ceiling remains distinct from retained credit");
    }
    #[test]
    fn source_search_keeps_the_existing_three_thousand_corner_limit(){
        let budget=budget();let mut search=Search::new_source(&budget).unwrap();
        for n in 0..3000{search.visited(&Arc::from(format!("{n}>0"))).unwrap();}
        let before=budget.usage().bytes;
        assert_eq!(search.visited(&Arc::from("3000>0")),Err(NetworkError::Limit("police searched corners")));
        assert_eq!(search.been.len(),3000);assert_eq!(budget.usage().bytes,before);
    }
}
