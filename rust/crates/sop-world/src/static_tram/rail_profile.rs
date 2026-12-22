//! Source ground.ts carriedRails. Centimetre keys join only unambiguous
//! pairs. At switches every branch receives the highest endpoint grade.
use super::*;
use crate::source_math::hypot2;
use std::collections::{BTreeMap, VecDeque};
type P = [f64; 2];
type Line = Vec<P>;
#[derive(serde::Deserialize, Debug)]
pub struct Reach {
    pub pts: Vec<[f64; 3]>,
    #[serde(default)]
    pub deck: bool,
}
pub(super) struct Carried {
    pub pts: Line,
    pub h: Vec<f64>,
}
fn key([x, y]: P) -> [i64; 2] {
    [
        (x * 100. + 0.5).floor() as i64,
        (y * 100. + 0.5).floor() as i64,
    ]
}
fn dist(a: P, b: P) -> f64 {
    hypot2(a[0] - b[0], a[1] - b[1])
}
fn join(lines: &[Line]) -> Vec<Line> {
    let mut ends = BTreeMap::<_, Vec<usize>>::new();
    for (i, l) in lines.iter().enumerate() {
        for p in [l[0], l[l.len() - 1]] {
            ends.entry(key(p)).or_default().push(i)
        }
    }
    let mut used = vec![false; lines.len()];
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let mut run = VecDeque::from(l.clone());
        for front in [false, true] {
            loop {
                let p = key(if front { run[0] } else { run[run.len() - 1] });
                let [a, b] = ends[&p].as_slice() else { break };
                let j = if used[*a] { *b } else { *a };
                if a == b || used[j] {
                    break;
                }
                used[j] = true;
                let next = &lines[j];
                let from_start = key(next[0]) == p;
                for k in 1..next.len() {
                    let q = next[if from_start { k } else { next.len() - 1 - k }];
                    if front {
                        run.push_front(q)
                    } else {
                        run.push_back(q)
                    }
                }
            }
        }
        out.push(run.into());
    }
    out
}
struct Profile {
    pts: Line,
    z: Vec<f64>,
    top: Vec<f64>,
    lifted: Vec<bool>,
}
const REACH: f64 = 60.;
const GRADE: f64 = 0.035;
const EASE: f64 = 0.15;
const FADE: f64 = 0.1;
impl Profile {
    fn work(
        line: &[P],
        switch: [Option<f64>; 2],
        world: &World,
        spans: &[DeckRail],
        m: &mut Meter<'_>,
    ) -> Result<Self> {
        let t = &world.tiles[0].metadata;
        let beyond = |a: P| {
            t.rail_reach
                .iter()
                .find(|r| r.pts.first().is_some_and(|p| dist([p[0], p[1]], a) < 0.05))
        };
        let before = beyond(line[0]);
        let after = beyond(*line.last().unwrap());
        let mut all = Vec::new();
        let mut z = Vec::new();
        if let Some(r) = before {
            for &[x, y, h] in r.pts.iter().skip(1).rev() {
                all.push([x, y]);
                z.push(h - world.index.reference())
            }
        }
        let first = all.len();
        for pair in line.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let n = (dist(a, b) / 2.).ceil().max(1.) as usize;
            ensure!(n <= 131072 && all.len() + n <= 131072, "rail sample bound");
            m.work(n as u64)?;
            for k in 0..n {
                all.push(std::array::from_fn(|i| {
                    a[i] + (b[i] - a[i]) * k as f64 / n as f64
                }))
            }
        }
        all.push(*line.last().unwrap());
        let last = all.len() - 1;
        let height=crate::stations::grade(world);
        for &[x, y] in &all[first..] {
            z.push(height(x, y))
        }
        if let Some(r) = after {
            for &[x, y, h] in r.pts.iter().skip(1) {
                all.push([x, y]);
                z.push(h - world.index.reference())
            }
        }
        let n = all.len();
        ensure!(z.iter().all(|v| v.is_finite()), "rail sample coverage");
        let mut d = vec![0.; n];
        for i in 1..n {
            d[i] = d[i - 1] + dist(all[i], all[i - 1])
        }
        let mut from = z.clone();
        let mut anchor = vec![false; n];
        let mut endpoints = Vec::new();
        for (i, j, r) in [(0, 1, before), (n - 1, n - 2, after)] {
            if let Some(r) = r {
                anchor[i] = r.deck;
                continue;
            }
            if let Some(h) = super::rail_runs::deck(world, spans, all[i], all[j]) {
                if h - z[i] > EASE {
                    from[i] = h;
                    anchor[i] = true
                }
                endpoints.push((i, h));
            }
        }
        for (i, h) in [(first, switch[0]), (last, switch[1])] {
            if let Some(h) = h
                && h - z[i] > EASE
                && h > from[i]
            {
                from[i] = h;
                anchor[i] = true
            }
        }
        let mut top = from.clone();
        for i in 0..n {
            let a = d.partition_point(|v| d[i] - v > REACH);
            let b = d.partition_point(|v| v - d[i] <= REACH);
            m.work((b - a) as u64)?;
            for j in a..b {
                top[i] = top[i].max(from[j] - GRADE * (d[i] - d[j]).abs())
            }
        }
        for k in (0..n).filter(|&k| anchor[k]) {
            for i in 0..n {
                let far = (d[i] - d[k]).abs();
                if far <= 400. {
                    top[i] =
                        top[i].max(from[k] - GRADE * far.min(REACH) - FADE * (far - REACH).max(0.))
                }
            }
        }
        let reach = REACH.min(d[n - 1]);
        for (k, h) in endpoints {
            if top[k] <= h || h < z[k] - 0.45 || reach == 0. {
                continue;
            }
            let excess = top[k] - h.max(z[k]);
            for i in 0..n {
                let f = (1. - (d[i] - d[k]).abs() / reach).max(0.);
                top[i] = z[i].max(top[i] - excess * f * f * (3. - 2. * f))
            }
        }
        let mut eased = vec![false; n];
        for (start, stop, dir) in [(first, last, 1isize), (last, first, -1)] {
            let mut prev = start;
            for _ in 1..last - first {
                let i = prev.wrapping_add_signed(dir);
                let h = (top[prev] - FADE * (d[i] - d[prev]).abs())
                    .min(top[stop] + FADE * (d[stop] - d[i]).abs());
                if h > top[i] {
                    top[i] = h;
                    eased[i] = true
                }
                prev = i;
            }
        }
        let mut lifted = (0..n)
            .map(|i| top[i] - z[i] > 1.2 || anchor[i])
            .collect::<Vec<_>>();
        for forward in [true, false] {
            let mut up = false;
            for j in 0..n {
                let i = if forward { j } else { n - 1 - j };
                up = lifted[i] || up && top[i] - z[i] > if eased[i] { 0.03 } else { EASE };
                lifted[i] = up;
            }
        }
        Ok(Self {
            pts: all[first..=last].to_vec(),
            z: z[first..=last].to_vec(),
            top: top[first..=last].to_vec(),
            lifted: lifted[first..=last].to_vec(),
        })
    }
}

pub(super) fn carried(
    lines: &[Line],
    world: &World,
    spans: &[DeckRail],
    m: &mut Meter<'_>,
) -> Result<(Vec<Line>, Vec<Carried>)> {
    let joined = join(lines);
    let mut profiles = Vec::new();
    let mut meet = BTreeMap::new();
    let mut bytes = 0;
    for line in &joined {
        let p = Profile::work(line, [None, None], world, spans, m)?;
        bytes += p.pts.capacity() * 16
            + p.z.capacity() * 8
            + p.top.capacity() * 8
            + p.lifted.capacity()
            + size_of::<Profile>();
        m.phase(bytes)?;
        for k in [0, p.pts.len() - 1] {
            let h = if p.lifted[k] { p.top[k] } else { p.z[k] };
            let entry = meet.entry(key(p.pts[k])).or_insert((0, h));
            entry.0 += 1;
            entry.1 = entry.1.max(h)
        }
        profiles.push(p)
    }
    let switch = |p| {
        meet.get(&key(p))
            .and_then(|&(count, h)| (count >= 3).then_some(h))
    };
    let mut on = Vec::new();
    let mut up = Vec::new();
    for (l, mut p) in joined.iter().zip(profiles) {
        let ends = [switch(l[0]), switch(*l.last().unwrap())];
        if ends.iter().any(Option::is_some) {
            p = Profile::work(l, ends, world, spans, m)?
        }
        let n = p.pts.len();
        let mut start = 0usize;
        for i in 1..=n {
            if i < n && p.lifted[start] == p.lifted[i] {
                continue;
            }
            if p.lifted[start] {
                let a = start.saturating_sub(1);
                let b = i.min(n - 1);
                if b > a {
                    let mut h = p.top[a..=b].to_vec();
                    if a < start {
                        h[0] = p.z[a]
                    }
                    if b == i {
                        h[b - a] = p.z[b]
                    }
                    up.push(Carried {
                        pts: p.pts[a..=b].to_vec(),
                        h,
                    });
                }
            } else if i - start > 1 {
                on.push(p.pts[start..i].to_vec())
            }
            start = i;
        }
    }
    Ok((on, up))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn join_unambiguous_pairs_but_preserve_switches() {
        let a = [0., 0.];
        let b = [1., 0.];
        let c = [2., 0.];
        let d = [2., 1.];
        assert_eq!(join(&[vec![a, b], vec![c, b]]), vec![vec![a, b, c]]);
        let fork = [vec![a, b], vec![c, b], vec![b, d]];
        assert_eq!(join(&fork), fork);
    }
}
