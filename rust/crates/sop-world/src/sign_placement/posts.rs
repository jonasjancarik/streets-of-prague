use super::{Budget, Catalogue, Error, Limits, Point, Style, style};
use crate::source_math::hypot2;
use serde::Serialize;
use std::mem::size_of;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderError {
    Unready,
    Invalid,
    Limit,
}
/// Required actual immutable worker collider/height receipt. It owns separately
/// bounded complete geometry/height storage and readiness; no empty/default
/// callback stands in for a missing tile, source layer or current revision.
pub trait Environment {
    fn on_road(&mut self, x: f64, y: f64) -> Result<bool, ProviderError>;
    fn inside(&mut self, x: f64, y: f64) -> Result<bool, ProviderError>;
    fn height(&mut self, x: f64, y: f64) -> Result<f64, ProviderError>;
    /// A rail detour may only use ground covered by the same road,
    /// building and height queries as the original sign.
    fn covers_relocation(&self, _x: f64, _y: f64) -> bool {
        true
    }
    /// Street-level clearance, for providers that have tram tracks.
    fn on_tracks(&mut self, _x: f64, _y: f64) -> Result<bool, ProviderError> {
        Ok(false)
    }
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub struct Standing {
    pub x: f64,
    pub y: f64,
    pub wall: bool,
}
#[derive(Debug, Serialize)]
pub struct Post {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub angle: f64,
    pub wall: bool,
    pub signs: Vec<u32>,
    pub from: Vec<f64>,
}
pub struct PreparedPosts {
    pub posts: Vec<Post>,
    pub work: u64,
    pub queries: usize,
}
impl PreparedPosts {
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.posts.capacity() * size_of::<Post>()
            + self
                .posts
                .iter()
                .map(|p| p.signs.capacity() * 4 + p.from.capacity() * 8)
                .sum::<usize>()
    }
    /// Numeric data check only. Asset/catalogue/mesh/range/world readiness is a
    /// separate host gate; source indices refer to its pinned name snapshot.
    pub fn validate_native_data(&self) -> Result<(), Error> {
        for p in &self.posts {
            if [p.x, p.y, p.z, p.angle]
                .into_iter()
                .any(|v| !v.is_finite() || (v as f32).is_infinite())
                || p.signs.len() != p.from.len()
                || p.from.iter().any(|v| !v.is_finite())
            {
                return Err(Error::Invalid);
            }
        }
        Ok(())
    }
}
fn valid(v: f64) -> bool {
    v.is_finite() && v.abs() <= 1e6
}
fn query(b: &mut Budget) -> Result<(), Error> {
    b.take(1)?;
    b.queries = b.queries.checked_add(1).ok_or(Error::Limit)?;
    if b.queries > b.limits.queries {
        return Err(Error::Limit);
    }
    Ok(())
}
pub(super) fn road(
    e: &mut impl Environment,
    x: f64,
    y: f64,
    b: &mut Budget,
) -> Result<bool, Error> {
    query(b)?;
    e.on_road(x, y).map_err(Error::Provider)
}
pub(super) fn inside(
    e: &mut impl Environment,
    x: f64,
    y: f64,
    b: &mut Budget,
) -> Result<bool, Error> {
    query(b)?;
    e.inside(x, y).map_err(Error::Provider)
}
pub(super) fn height(
    e: &mut impl Environment,
    x: f64,
    y: f64,
    b: &mut Budget,
) -> Result<f64, Error> {
    query(b)?;
    e.height(x, y).map_err(Error::Provider)
}
pub(super) fn on_tracks(
    e: &mut impl Environment,
    x: f64,
    y: f64,
    b: &mut Budget,
) -> Result<bool, Error> {
    query(b)?;
    e.on_tracks(x, y).map_err(Error::Provider)
}

// A reserved track can look like a perfectly good verge to the road
// polygon search. Try the approach side of the junction first, then
// further out to the right. Keep the sign facing the original traffic.
fn clear_tracks(
    at: Standing,
    angle: f64,
    e: &mut impl Environment,
    b: &mut Budget,
) -> Result<Option<Standing>, Error> {
    if !on_tracks(e, at.x, at.y, b)? {
        return Ok(Some(at));
    }
    let z = height(e, at.x, at.y, b)?;
    let (dy, dx) = angle.sin_cos();
    let diagonal = std::f64::consts::FRAC_1_SQRT_2;
    for step in 1..=16 {
        let d = step as f64 * 0.5;
        // At a median the nearest clear verge may be just beyond
        // the original position, away from both tracks. Limit the
        // search in that direction to two metres along the kerb.
        let directions = [
            (dy, -dx),
            (dx, dy),
            ((dx + dy) * diagonal, (dy - dx) * diagonal),
            (-dy, dx),
            ((dx - dy) * diagonal, (dy + dx) * diagonal),
        ];
        let count = if d <= 2. { directions.len() } else { 3 };
        for &(u, v) in &directions[..count] {
            let (x, y) = (at.x + d * u, at.y + d * v);
            b.take(1)?;
            if e.covers_relocation(x, y)
                && !on_tracks(e, x, y, b)?
                && !road(e, x, y, b)?
                && !inside(e, x, y, b)?
                && (height(e, x, y, b)? - z).abs() <= 0.4 + 0.12 * d
            {
                return Ok(Some(Standing { x, y, wall: false }));
            }
        }
    }
    Ok(None)
}

pub(super) fn standing(
    mut x: f64,
    mut y: f64,
    angle: f64,
    e: &mut impl Environment,
    b: &mut Budget,
) -> Result<Option<Standing>, Error> {
    let dx = angle.cos();
    let dy = angle.sin();
    let mut wall = false;
    if road(e, x, y, b)? {
        let mut moved = 0.;
        while moved < 8. && road(e, x, y, b)? {
            x += dx * 0.25;
            y += dy * 0.25;
            moved += 0.25;
        }
        if road(e, x, y, b)? {
            return Ok(None);
        }
        x += dx * 0.5;
        y += dy * 0.5;
    } else {
        let mut moved = 0.;
        while moved < 4. && !road(e, x - dx * 0.25, y - dy * 0.25, b)? {
            x -= dx * 0.25;
            y -= dy * 0.25;
            moved += 0.25;
        }
        if moved < 4. {
            x += dx * 0.5;
            y += dy * 0.5;
        }
    }
    if inside(e, x, y, b)? {
        let mut moved = 0.;
        while moved < 8. && inside(e, x, y, b)? {
            x -= dx * 0.25 / 2.;
            y -= dy * 0.25 / 2.;
            moved += 0.25 / 2.;
        }
        if inside(e, x, y, b)? {
            return Ok(None);
        }
        let (mut lo, mut hi) = (0., 0.25 / 2.);
        while hi - lo > 0.01 {
            let m = (lo + hi) / 2.;
            if inside(e, x + dx * m, y + dy * m, b)? {
                hi = m;
            } else {
                lo = m;
            }
        }
        x += dx * lo;
        y += dy * lo;
        wall = true;
    }
    clear_tracks(Standing { x, y, wall }, angle, e, b)
}
pub fn stand(
    x: f64,
    y: f64,
    angle: f64,
    e: &mut impl Environment,
    limits: Limits,
) -> Result<Option<Standing>, Error> {
    let mut b = Budget::new(limits)?;
    if ![x, y, angle].into_iter().all(valid) {
        return Err(Error::Invalid);
    }
    standing(x, y, angle, e, &mut b)
}
fn point_style(c: &Catalogue, p: &Point, b: &mut Budget) -> Result<Option<Style>, Error> {
    let index = p[0];
    if !index.is_finite() || index < 0. || index.fract() != 0. {
        return Ok(None);
    }
    let Some(s) = c.names.get(index as usize) else {
        return Ok(None);
    };
    b.take(s.len())?;
    Ok(style(s))
}
fn known_style(c: &Catalogue, index: u32, b: &mut Budget) -> Result<Style, Error> {
    let s = c.names.get(index as usize).ok_or(Error::Invalid)?;
    b.take(s.len())?;
    style(s).ok_or(Error::Invalid)
}
fn turn(a: f64, b: f64) -> f64 {
    (((a - b) % (std::f64::consts::PI * 2.) + std::f64::consts::PI * 3.)
        % (std::f64::consts::PI * 2.)
        - std::f64::consts::PI)
        .abs()
}
fn has_sign(p: &Post, sign: u32, b: &mut Budget) -> Result<bool, Error> {
    for &s in &p.signs {
        b.take(1)?;
        if s == sign {
            return Ok(true);
        }
    }
    Ok(false)
}
fn has_from(p: &Post, src: f64, b: &mut Budget) -> Result<bool, Error> {
    for &s in &p.from {
        b.take(1)?;
        if s == src {
            return Ok(true);
        }
    }
    Ok(false)
}
/// Actual signPosts. Complete Float32 rows and pinned catalogue are borrowed only
/// while preparing fresh output. Provider errors never publish a partial list.
pub fn prepare_posts(
    catalogue: &Catalogue,
    points: &[Point],
    e: &mut impl Environment,
    limits: Limits,
) -> Result<PreparedPosts, Error> {
    let mut b = Budget::new(limits)?;
    b.take(catalogue.names.len())?;
    b.bytes(catalogue.retained_bytes() + std::mem::size_of_val(points))?;
    prepare_in(catalogue, points, e, &mut b)
}
/// Actual half-open source ownership, after the asset's Float32 conversion.
/// This scans only during tile preparation. A missing global receipt is not an
/// empty slice, and exceeding the local cap fails rather than truncating rows.
pub fn select_points(
    points: &[Point],
    box_: [f64; 4],
    limits: Limits,
) -> Result<Vec<Point>, Error> {
    let mut b = Budget::new(limits)?;
    b.bytes(std::mem::size_of_val(points))?;
    select_in(points, box_, &mut b)
}
fn select_in(points: &[Point], box_: [f64; 4], b: &mut Budget) -> Result<Vec<Point>, Error> {
    if points.len() > 262144 {
        return Err(Error::Limit);
    }
    if !box_.into_iter().all(valid) || box_[2] <= box_[0] || box_[3] <= box_[1] {
        return Err(Error::Invalid);
    }
    b.take(points.len())?;
    if points.iter().flatten().any(|v| !valid(*v as f64)) {
        return Err(Error::Invalid);
    }
    let [x0, y0, x1, y1] = box_;
    let mut out = Vec::new();
    for &p in points {
        b.take(1)?;
        let x = p[1] as f64;
        let y = p[2] as f64;
        if x >= x0 && x < x1 && y >= y0 && y < y1 {
            b.grow(&mut out, b.limits.points)?;
            out.push(p);
        }
    }
    Ok(out)
}
/// Whole selection + placement job: no reset of budget while the global input,
/// immutable catalogue, selected capacity and post/sort buffers overlap.
pub fn prepare_tile_posts(
    catalogue: &Catalogue,
    points: &[Point],
    box_: [f64; 4],
    e: &mut impl Environment,
    limits: Limits,
) -> Result<PreparedPosts, Error> {
    let mut b = Budget::new(limits)?;
    b.take(catalogue.names.len())?;
    b.bytes(catalogue.retained_bytes() + std::mem::size_of_val(points))?;
    let selected = select_in(points, box_, &mut b)?;
    prepare_in(catalogue, &selected, e, &mut b)
}
pub(super) fn prepare_in(
    catalogue: &Catalogue,
    points: &[Point],
    e: &mut impl Environment,
    b: &mut Budget,
) -> Result<PreparedPosts, Error> {
    inspect(catalogue, points, b)?;
    prepare_ready(catalogue, points, e, b)
}
pub(super) fn inspect(
    catalogue: &Catalogue,
    points: &[Point],
    b: &mut Budget,
) -> Result<(), Error> {
    let limits = b.limits;
    if catalogue.names.len() > limits.names || points.len() > limits.points {
        return Err(Error::Limit);
    }
    for name in &catalogue.names {
        b.take(1 + name.len())?;
        b.text = b.text.checked_add(name.len()).ok_or(Error::Limit)?;
        if b.text > limits.text {
            return Err(Error::Limit);
        }
    }
    b.take(points.len())?;
    if points.iter().flatten().any(|v| !valid(*v as f64)) {
        return Err(Error::Invalid);
    }
    Ok(())
}
pub(super) fn prepare_ready(
    catalogue: &Catalogue,
    points: &[Point],
    e: &mut impl Environment,
    b: &mut Budget,
) -> Result<PreparedPosts, Error> {
    let limits = b.limits;
    let mut order = b.reserve::<(u8, usize)>(points.len())?;
    for (i, p) in points.iter().enumerate() {
        b.take(1)?;
        order.push((point_style(catalogue, p, b)?.map_or(u8::MAX, |s| s.rank), i));
    }
    b.sort(order.len())?;
    order.sort_unstable();
    let mut posts = Vec::<Post>::new();
    for &(_, i) in &order {
        b.take(1)?;
        let p = points[i];
        let Some(style) = point_style(catalogue, &p, b)? else {
            continue;
        };
        let sign = p[0] as u32;
        let angle = p[3] as f64;
        // Z 4a is anchored at the island nose. Keep its finite source coordinates
        // and explicitly exclude this post from every merge, including plates.
        let alone=catalogue.names()[sign as usize]=="keep right board";
        let at=if alone{
            let (x, y) = (p[1] as f64, p[2] as f64);
            // An island marker can't be moved off its traffic island.
            if on_tracks(e, x, y, b)? { continue; }
            Standing{x,y,wall:false}
        }
            else if let Some(at)=standing(p[1] as f64,p[2] as f64,angle,e,b)?{at}
            else{continue};
        let z = height(e, at.x, at.y, b)?;
        if !z.is_finite() {
            continue;
        }
        let plate = style.rank == 9;
        let src = p[1] as f64 * 1e5 + p[2] as f64;
        let mut found = None;
        for (k, post) in posts.iter().enumerate() {
            b.take(1)?;
            if alone{break}
            if post.signs.first().is_some_and(|&s|catalogue.names()[s as usize]=="keep right board"){continue}
            if plate {
                if has_from(post, src, b)? && !has_sign(post, sign, b)? {
                    found = Some(k);
                    break;
                }
            } else if post.wall == at.wall {
                let mut signs = 0;
                for &s in &post.signs {
                    b.take(1)?;
                    if known_style(catalogue, s, b)?.rank != 9 {
                        signs += 1;
                    }
                }
                if signs < 2
                    && hypot2(post.x - at.x, post.y - at.y) < 1.2
                    && turn(post.angle, angle) < 0.5
                    && !has_sign(post, sign, b)?
                {
                    found = Some(k);
                    break;
                }
            }
        }
        if found.is_none() && plate {
            continue;
        }
        if b.slots >= limits.slots {
            return Err(Error::Limit);
        }
        b.slots += 1;
        if let Some(k) = found {
            let post = &mut posts[k];
            b.grow(&mut post.signs, limits.slots)?;
            b.grow(&mut post.from, limits.slots)?;
            post.signs.push(sign);
            post.from.push(src);
        } else {
            b.grow(&mut posts, limits.posts)?;
            let mut signs = b.reserve(1)?;
            let mut from = b.reserve(1)?;
            signs.push(sign);
            from.push(src);
            posts.push(Post {
                x: at.x,
                y: at.y,
                z,
                angle,
                wall: at.wall,
                signs,
                from,
            });
        }
    }
    b.bytes -= order.capacity() * size_of::<(u8, usize)>();
    drop(order);
    for post in &mut posts {
        let mut keys = b.reserve::<f64>(post.signs.len())?;
        for (k, &s) in post.signs.iter().enumerate() {
            b.take(1)?;
            let rank = known_style(catalogue, s, b)?.rank;
            if rank != 9 {
                keys.push(rank as f64 * 100. + k as f64);
                continue;
            }
            let mut parent = None;
            for (j, &o) in post.signs.iter().enumerate() {
                b.take(1)?;
                if j != k && post.from[j] == post.from[k] && known_style(catalogue, o, b)?.rank != 9
                {
                    parent = Some(j);
                    break;
                }
            }
            keys.push(if let Some(parent) = parent {
                known_style(catalogue, post.signs[parent], b)?.rank as f64 * 100.
                    + parent as f64
                    + 0.5
            } else {
                1e4 + k as f64
            });
        }
        let mut order = b.reserve::<usize>(post.signs.len())?;
        order.extend(0..post.signs.len());
        b.sort(order.len())?;
        order.sort_unstable_by(|a, b| keys[*a].total_cmp(&keys[*b]).then_with(|| a.cmp(b)));
        let mut signs = b.reserve(post.signs.len())?;
        let mut from = b.reserve(post.from.len())?;
        for &i in &order {
            b.take(1)?;
            signs.push(post.signs[i]);
            from.push(post.from[i]);
        }
        b.bytes -= post.signs.capacity() * 4
            + post.from.capacity() * 8
            + keys.capacity() * 8
            + order.capacity() * size_of::<usize>();
        post.signs = signs;
        post.from = from;
    }
    Ok(PreparedPosts {
        posts,
        work: b.work,
        queries: b.queries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Crossing {
        closed: bool,
        ready: bool,
    }
    impl Environment for Crossing {
        fn on_road(&mut self, x: f64, _: f64) -> Result<bool, ProviderError> {
            Ok(x < 0.)
        }
        fn inside(&mut self, x: f64, _: f64) -> Result<bool, ProviderError> {
            Ok(self.closed || x > 2.)
        }
        fn height(&mut self, _: f64, _: f64) -> Result<f64, ProviderError> {
            Ok(0.)
        }
        fn on_tracks(&mut self, _: f64, y: f64) -> Result<bool, ProviderError> {
            self.ready.then_some(y.abs() < 2.).ok_or(ProviderError::Unready)
        }
    }

    #[test]
    fn track_detour_does_not_use_unknown_ground_past_a_tile_edge() {
        struct Edge { visible: bool }
        impl Environment for Edge {
            fn on_road(&mut self, _: f64, _: f64) -> Result<bool, ProviderError> { Ok(false) }
            fn inside(&mut self, _: f64, _: f64) -> Result<bool, ProviderError> { Ok(false) }
            fn height(&mut self, _: f64, _: f64) -> Result<f64, ProviderError> { Ok(0.) }
            fn on_tracks(&mut self, _: f64, y: f64) -> Result<bool, ProviderError> {
                Ok(y.abs() < 2.)
            }
            fn covers_relocation(&self, x: f64, y: f64) -> bool {
                x.abs() < 1. && y > -1. && (self.visible || y < 1.)
            }
        }
        let mut edge = Edge { visible: false };
        let find = |e: &mut Edge| {
            let at = Standing { x: 0., y: 0., wall: false };
            clear_tracks(at, 0., e, &mut Budget::new(Limits::default()).unwrap()).unwrap()
        };
        assert_eq!(find(&mut edge), None);
        edge.visible = true;
        assert_eq!(find(&mut edge), Some(Standing { x: 0., y: 2., wall: false }));
    }

    #[test]
    fn roadside_post_moves_back_from_a_crossing() {
        let mut env = Crossing { closed: false, ready: true };
        let post = stand(-1., 0., 0., &mut env, Limits::default()).unwrap().unwrap();
        assert_eq!(post, Standing { x: 0.5, y: -2., wall: false });
        // A clear post keeps the usual half-metre setback.
        let post = stand(-1., 3., 0., &mut env, Limits::default()).unwrap().unwrap();
        assert_eq!(post, Standing { x: 0.5, y: 3., wall: false });
        env.closed = true;
        assert!(stand(-1., 0., 0., &mut env, Limits::default()).unwrap().is_none());
        env.closed = false;
        env.ready = false;
        assert!(matches!(stand(-1., 0., 0., &mut env, Limits::default()),
            Err(Error::Provider(ProviderError::Unready))));
    }
}
