use super::{
    Budget, Catalogue, Environment, Error, Limits, Point, PreparedPosts,
    direction_posts::{self, PreparedDirections},
    directions::{self, DirectionSign},
    posts,
};
use crate::solid_stamp::Solid;
pub const POST_OWNER: u32 = 1 << 20;
use serde::Serialize;
use std::mem::size_of;
pub struct WorkerInput<'a> {
    pub catalogue: Option<&'a Catalogue>,
    pub points: &'a [Point],
    pub directions: &'a [DirectionSign],
}
#[derive(Debug, Serialize)]
pub struct WorkerPost {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub mesh: u8,
    pub part: i32,
}
pub struct PostGroup {
    pub mesh: u8,
    pub part: i32,
    pub posts: Vec<u32>,
    pub owners: Vec<u32>,
}
pub struct PreparedWorker {
    pub traffic: Option<PreparedPosts>,
    pub directions: PreparedDirections,
    pub posts: Vec<WorkerPost>,
    pub sign_post_list: Vec<[f32; 5]>,
    pub solids: Vec<Solid>,
    pub groups: Vec<PostGroup>,
    pub work: u64,
    pub queries: usize,
}
fn push(out: &mut Vec<WorkerPost>, p: WorkerPost, b: &mut Budget) -> Result<(), Error> {
    b.take(1)?;
    b.grow(out, b.limits.posts)?;
    out.push(p);
    Ok(())
}
pub fn prepare_worker(
    input: WorkerInput<'_>,
    e: &mut impl Environment,
    limits: Limits,
) -> Result<PreparedWorker, Error> {
    let mut b = Budget::new(limits)?;
    prepare_in(input, e, &mut b)
}
pub(super) fn prepare_in(
    input: WorkerInput<'_>,
    e: &mut impl Environment,
    b: &mut Budget,
) -> Result<PreparedWorker, Error> {
    b.bytes(size_of::<PreparedWorker>() + std::mem::size_of_val(input.points))?;
    if let Some(c) = input.catalogue {
        b.take(c.names.len())?;
        b.bytes(c.retained_bytes())?;
        posts::inspect(c, input.points, b)?;
    } else if !input.points.is_empty() {
        return Err(Error::Invalid);
    }
    directions::inspect(input.directions, b)?;
    let traffic = if let Some(c) = input.catalogue {
        Some(posts::prepare_ready(c, input.points, e, b)?)
    } else {
        None
    };
    let mut posts = Vec::new();
    if let Some(t) = &traffic {
        for (i, p) in t.posts.iter().enumerate() {
            b.take(1)?;
            if !p.wall {
                push(
                    &mut posts,
                    WorkerPost {
                        x: p.x,
                        y: p.y,
                        z: p.z,
                        mesh: 0,
                        part: i as i32,
                    },
                    b,
                )?;
            }
        }
    }
    let layout = directions::layout_in(input.directions, b)?;
    let directions = direction_posts::place(layout, e, b)?;
    // AFTER every direction has been placed and its post metadata quantized.
    for (row, &part) in directions.posts.iter().zip(&directions.post_parts) {
        b.take(1)?;
        if row[2] != 0. {
            continue;
        }
        let (x, y) = (row[0] as f64, row[1] as f64);
        let z = posts::height(e, x, y, b)?;
        push(
            &mut posts,
            WorkerPost {
                x,
                y,
                z,
                mesh: 1,
                part,
            },
            b,
        )?;
    }
    let mut packed = b.reserve(posts.len())?;
    let mut solids = b.reserve(posts.len())?;
    let mut groups = Vec::<PostGroup>::new();
    for (k, p) in posts.iter().enumerate() {
        b.take(1)?;
        packed.push([
            p.x as f32,
            p.y as f32,
            p.z as f32,
            p.mesh as f32,
            p.part as f32,
        ]);
        let owner = if p.part < 0 {
            -1
        } else {
            POST_OWNER.checked_add(k as u32).ok_or(Error::Limit)? as i32
        };
        solids.push(Solid {
            x: p.x,
            y: p.y,
            angle: 0.,
            size: [0.06, 0.06],
            spot: owner,
        });
        if p.part < 0 {
            continue;
        }
        // Generated source parts are monotone, including omitted wall/fixed parts.
        // Therefore equal SignFalls Map keys are adjacent; no substitute IDs.
        let key = (p.mesh, p.part);
        if let Some(last) = groups.last()
            && key < (last.mesh, last.part)
        {
            return Err(Error::Invalid);
        }
        if groups.last().is_none_or(|g| (g.mesh, g.part) != key) {
            b.grow(&mut groups, b.limits.posts)?;
            groups.push(PostGroup {
                mesh: p.mesh,
                part: p.part,
                posts: Vec::new(),
                owners: Vec::new(),
            });
        }
        let g = groups.last_mut().ok_or(Error::Invalid)?;
        b.grow(&mut g.posts, b.limits.posts)?;
        b.grow(&mut g.owners, b.limits.posts)?;
        g.posts.push(k as u32);
        g.owners.push(owner as u32);
    }
    Ok(PreparedWorker {
        traffic,
        directions,
        posts,
        sign_post_list: packed,
        solids,
        groups,
        work: b.work,
        queries: b.queries,
    })
}
/// Actual explicitly absent ground branch. It is never an unready/error fallback.
pub fn source_ground_absent(limits: Limits) -> Result<PreparedWorker, Error> {
    let mut b = Budget::new(limits)?;
    absent_in(&mut b)
}
pub(super) fn absent_in(b: &mut Budget) -> Result<PreparedWorker, Error> {
    b.bytes(size_of::<PreparedWorker>())?;
    let layout = directions::layout_in(&[], b)?;
    Ok(PreparedWorker {
        traffic: None,
        directions: PreparedDirections {
            layout,
            bodies: Vec::new(),
            posts: Vec::new(),
            post_parts: Vec::new(),
            work: 0,
            queries: 0,
        },
        posts: Vec::new(),
        sign_post_list: Vec::new(),
        solids: Vec::new(),
        groups: Vec::new(),
        work: b.work,
        queries: 0,
    })
}
impl PreparedWorker {
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() - size_of::<PreparedDirections>()
            + self.directions.retained_bytes()
            + self
                .traffic
                .as_ref()
                .map_or(0, |t| t.retained_bytes() - size_of::<PreparedPosts>())
            + self.posts.capacity() * size_of::<WorkerPost>()
            + self.sign_post_list.capacity() * size_of::<[f32; 5]>()
            + self.solids.capacity() * size_of::<Solid>()
            + self.groups.capacity() * size_of::<PostGroup>()
            + self
                .groups
                .iter()
                .map(|g| g.posts.capacity() * 4 + g.owners.capacity() * 4)
                .sum::<usize>()
    }
    pub fn validate_native_data(&self) -> Result<(), Error> {
        if let Some(t) = &self.traffic {
            t.validate_native_data()?;
        }
        self.directions.validate_native_data()?;
        for p in &self.sign_post_list {
            if p.iter().any(|v| !v.is_finite()) {
                return Err(Error::Invalid);
            }
        }
        Ok(())
    }
}
