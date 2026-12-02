//! Source police.ts footway/towards. These choose real walking targets only;
//! the existing officer controller still owns velocity, collision and animation.
use crate::network::{GraphBudget, NetworkError, OwnedAllocation, Point};
const CELL: f64 = 0.7;
const MARGIN: f64 = 30.;
const POPS: usize = 9000;
const HEAP: usize = POPS * 8 + 1;
#[derive(Debug)]
pub struct Footway {
    points: Vec<Point>,
    _memory: OwnedAllocation,
}
impl Footway {
    pub fn points(&self) -> &[Point] {
        &self.points
    }
}
fn valid(p: Point) -> Result<(), NetworkError> {
    if p.iter().all(|v| v.is_finite() && v.abs() < 1e7) {
        Ok(())
    } else {
        Err(NetworkError::Invalid("officer foot point"))
    }
}
/// Actual Source officer radius probes, shared by walking and host correction.
pub fn foot_samples(at: Point) -> [Point; 5] {
    [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]].map(|d| [at[0] + d[0], at[1] + d[1]])
}
pub fn walkable(
    from: Point,
    to: Point,
    blocked: &mut impl FnMut(Point) -> Result<bool, NetworkError>,
) -> Result<bool, NetworkError> {
    valid(from)?;
    valid(to)?;
    let n = ((to[0] - from[0]).hypot(to[1] - from[1]) / 0.4).ceil() as usize;
    if n > 25_000 {
        return Err(NetworkError::Limit("officer direct path work"));
    }
    for i in 1..n {
        if blocked([
            from[0] + (to[0] - from[0]) * i as f64 / n as f64,
            from[1] + (to[1] - from[1]) * i as f64 / n as f64,
        ])? {
            return Ok(false);
        }
    }
    Ok(true)
}
/// Genuine Source null is returned only after the actual source cell/pop limit
/// or a complete search. Missing ground/body data remains a typed error.
pub fn footway(
    budget: &GraphBudget,
    from: Point,
    to: Point,
    blocked: &mut impl FnMut(Point) -> Result<bool, NetworkError>,
) -> Result<Option<Footway>, NetworkError> {
    valid(from)?;
    valid(to)?;
    let origin = [from[0].min(to[0]) - MARGIN, from[1].min(to[1]) - MARGIN];
    let width = ((from[0].max(to[0]) + MARGIN - origin[0]) / CELL).ceil() as usize;
    let height = ((from[1].max(to[1]) + MARGIN - origin[1]) / CELL).ceil() as usize;
    let Some(cells) = width.checked_mul(height).filter(|n| *n <= 250_000) else {
        return Ok(None);
    };
    let bytes = cells
        .checked_mul(9)
        .and_then(|n| n.checked_add(HEAP * 24 + (POPS + 2) * 32 + 4096))
        .ok_or(NetworkError::Limit("officer foot scratch"))?;
    let mut memory = budget.reserve_owned(0, bytes)?;
    let mut state = vec![0u8; cells];
    let mut costs = vec![f32::INFINITY; cells];
    let mut previous = vec![-1i32; cells];
    let centre = |i: usize| {
        [
            origin[0] + ((i % width) as f64 + 0.5) * CELL,
            origin[1] + ((i / width) as f64 + 0.5) * CELL,
        ]
    };
    let cell = |p: Point| {
        ((p[1] - origin[1]) / CELL).floor() as usize * width
            + ((p[0] - origin[0]) / CELL).floor() as usize
    };
    let start = cell(from);
    let goal = cell(to);
    if start >= cells || goal >= cells {
        return Err(NetworkError::Invalid("officer foot cell"));
    }
    let gx = goal % width;
    let gy = goal / width;
    let estimate = |i: usize| {
        let dx = (i % width).abs_diff(gx);
        let dy = (i / width).abs_diff(gy);
        dx.max(dy) as f64 + 0.414 * dx.min(dy) as f64
    };
    let mut free = |i: usize| -> Result<bool, NetworkError> {
        if state[i] == 0 {
            state[i] = if blocked(centre(i))? { 2 } else { 1 };
        }
        Ok(state[i] == 1)
    };
    // Same cost-only comparisons and array swaps as the Source cell heap.
    let mut heap: Vec<(usize, f64)> = Vec::with_capacity(HEAP);
    let push = |heap: &mut Vec<(usize, f64)>, i: usize, k: f64| -> Result<(), NetworkError> {
        if heap.len() == HEAP {
            return Err(NetworkError::Limit("officer foot heap"));
        }
        heap.push((i, k));
        let mut n = heap.len() - 1;
        while n > 0 {
            let p = (n - 1) >> 1;
            if heap[p].1 <= heap[n].1 {
                break;
            }
            heap.swap(p, n);
            n = p;
        }
        Ok(())
    };
    costs[start] = 0.;
    push(&mut heap, start, estimate(start))?;
    let mut end = None;
    for _ in 0..POPS {
        if heap.is_empty() {
            break;
        }
        let top = heap[0].0;
        let last = heap.pop().unwrap();
        if !heap.is_empty() {
            heap[0] = last;
            let mut n = 0;
            loop {
                let l = 2 * n + 1;
                let r = l + 1;
                let mut m = n;
                if l < heap.len() && heap[l].1 < heap[m].1 {
                    m = l
                }
                if r < heap.len() && heap[r].1 < heap[m].1 {
                    m = r
                }
                if m == n {
                    break;
                }
                heap.swap(m, n);
                n = m;
            }
        }
        let x = top % width;
        let y = top / width;
        if top == goal || (x.abs_diff(gx).max(y.abs_diff(gy)) <= 1 && !free(goal)?) {
            end = Some(top);
            break;
        }
        for dy in -1isize..=1 {
            for dx in -1isize..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let nx = x as isize + dx;
                let ny = y as isize + dy;
                if nx < 0 || ny < 0 || nx >= width as isize || ny >= height as isize {
                    continue;
                }
                let nx = nx as usize;
                let ny = ny as usize;
                let j = ny * width + nx;
                if !free(j)? && j != goal {
                    continue;
                }
                if dx != 0 && dy != 0 && (!free(y * width + nx)? || !free(ny * width + x)?) {
                    continue;
                }
                // JS reads the previously rounded Float32 g, computes in double,
                // then writes a new Float32. The heap receives the unrounded c.
                let cost = f64::from(costs[top]) + if dx != 0 && dy != 0 { 1.414 } else { 1. };
                if cost >= f64::from(costs[j]) {
                    continue;
                }
                costs[j] = cost as f32;
                previous[j] = top as i32;
                push(&mut heap, j, cost + estimate(j))?;
            }
        }
    }
    let Some(end) = end else { return Ok(None) };
    let mut points = Vec::with_capacity(POPS + 2);
    points.push(to);
    let mut i = previous[end];
    while i >= 0 && i as usize != start {
        if points.len() > POPS {
            return Err(NetworkError::Limit("officer foot backtrace"));
        }
        points.push(centre(i as usize));
        i = previous[i as usize];
    }
    points.reverse();
    if end != goal {
        points.insert(0, centre(end));
    }
    drop(heap);
    drop(previous);
    drop(costs);
    drop(state);
    memory.retain_owned(
        0,
        points.capacity() * std::mem::size_of::<Point>() + std::mem::size_of::<Footway>(),
    )?;
    Ok(Some(Footway {
        points,
        _memory: memory,
    }))
}
#[derive(Debug, Default)]
pub struct FootRoute {
    way: Option<Footway>,
    goal: Option<Point>,
    left: f64,
}
impl FootRoute {
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn towards(
        &mut self,
        budget: &GraphBudget,
        from: Point,
        to: Point,
        dt: f64,
        blocked: &mut impl FnMut(Point) -> Result<bool, NetworkError>,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Point, NetworkError> {
        if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
            return Err(NetworkError::Invalid("officer path dt"));
        }
        if walkable(from, to, blocked)? {
            self.clear();
            return Ok(to);
        }
        self.left -= dt;
        if self
            .goal
            .is_none_or(|old| (old[0] - to[0]).hypot(old[1] - to[1]) > 3.)
            || self.left < 0.
        {
            let way = footway(budget, from, to, blocked)?;
            let r = random();
            if !r.is_finite() || !(0. ..1.).contains(&r) {
                return Err(NetworkError::Invalid("officer path random"));
            }
            self.left = if way.is_some() { 1.5 } else { 4. } + r * 0.5;
            self.goal = Some(to);
            self.way = way;
        }
        let Some(way) = &mut self.way else {
            return Ok(to);
        };
        for i in (0..way.points.len()).rev() {
            if i > 0 && !walkable(from, way.points[i], blocked)? {
                continue;
            }
            way.points.drain(..i);
            return Ok(way.points[0]);
        }
        Ok(to)
    }
}
