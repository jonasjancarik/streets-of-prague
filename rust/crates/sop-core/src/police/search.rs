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
    _memory: GraphMemory,
}
pub struct Look {
    pub point: Point,
    pub left: f64,
    node: Option<Arc<str>>,
    generation: u64,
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
        let memory = budget
            .reserve_memory(2 * 1024 * 1024 + 3000 * std::mem::size_of::<Arc<str>>() + 1024)?;
        Ok(Self {
            point: [0.; 2],
            headed: [0.; 2],
            elapsed: 0.,
            checked: false,
            active: false,
            generation: 0,
            been: Vec::with_capacity(3000),
            name_bytes: 0,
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
        self.been.push(node.clone());
        self.name_bytes = bytes;
        Ok(())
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
            || !search.active
            || others.len() > 16
            || !dt.is_finite()
            || !(0. ..=0.05).contains(&dt)
        {
            return Err(NetworkError::Invalid("police lookout owner"));
        }
        self.work.set(0);
        if let Some(l) = look {
            if l.generation != search.generation {
                *look = None
            } else {
                l.left -= dt;
                if l.left < 0. {
                    *look = None
                } else if (l.point[0] - car[0]).hypot(l.point[1] - car[1]) < 14. {
                    if let Some(n) = &l.node {
                        search.visited(n)?;
                    } else {
                        search.checked = true;
                    }
                    *look = None;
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
                let mut scratch = Scratch::new(
                    drive.budget(),
                    SearchLimits {
                        nodes: 6002,
                        heap_entries: 12004,
                        bytes: 3 * 1024 * 1024,
                        ..Default::default()
                    },
                )?;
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
            *look = Some(Look {
                point,
                node,
                left,
                generation: search.generation,
            });
        }
        Ok(Lookout {
            point: look.as_ref().unwrap().point,
            replan,
        })
    }
}
