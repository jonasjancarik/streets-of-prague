//! Source hung-light wall anchors and sagging spans. No timer, substitute wall
//! or terrain is admitted. CPU ownership survives GPU recreation.
use super::native_street_lamps::{Environment, charge};
use anyhow::{Context, Result, ensure};
use sop_world::{
    bounded::World,
    street_lamps::{CablePartner, Row, Source},
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
pub const CONTRIBUTIONS: usize = 8192;
pub const VERTICES: usize = 800 * 2 * 5 * 2;
#[derive(Clone, Copy)]
struct Contribution {
    id: u32,
    owner: u8,
    order: u64,
    points: [[f64; 2]; 2],
}
const _: () = assert!(size_of::<Contribution>() == 48);
#[derive(Clone, Copy, Default, serde::Serialize)]
pub struct Status {
    pub contributions: usize,
    pub rows: usize,
    pub owners: usize,
    pub ready: usize,
    pub paired: usize,
    pub pending: usize,
    pub clipped: usize,
    pub segments: usize,
    pub bytes: usize,
    pub work: u64,
}
#[derive(Default)]
pub struct State {
    contributions: Vec<Contribution>,
    owners: Vec<Weak<World>>,
    serial: u64,
    pub status: Status,
    sample_origin: [f64; 2],
    samples: [Option<Sample>; 8],
}
#[derive(Clone, Copy, serde::Serialize)]
pub struct Sample {
    pub id: u32,
    pub point: [f64; 2],
    pub ground: f64,
    pub anchors: [[f64; 2]; 2],
    pub partner: Option<u32>,
    pub owners: u32,
    pub vertices: [usize; 2],
    pub distance: f64,
}
impl State {
    pub fn new() -> Result<Self> {
        let mut contributions = Vec::new();
        contributions.try_reserve_exact(CONTRIBUTIONS)?;
        let mut owners = Vec::new();
        owners.try_reserve_exact(sop_world::streaming::NATIVE_CPU_WORLDS)?;
        ensure!(
            contributions.capacity() == CONTRIBUTIONS && owners.capacity() == sop_world::streaming::NATIVE_CPU_WORLDS,
            "cable exact retained capacities"
        );
        owners.resize_with(sop_world::streaming::NATIVE_CPU_WORLDS, Weak::new);
        let bytes = size_of::<Self>()
            + contributions.capacity() * size_of::<Contribution>()
            + owners.capacity() * size_of::<Weak<World>>();
        Ok(Self {
            contributions,
            owners,
            serial: 0,
            status: Status {
                bytes,
                ..Default::default()
            },
            sample_origin: [0.; 2],
            samples: [None; 8],
        })
    }
    pub fn clear(&mut self) {
        self.contributions.clear();
        self.owners.iter_mut().for_each(|o| *o = Weak::new());
        self.serial = 0;
        self.status = Status {
            bytes: self.status.bytes,
            ..Default::default()
        };
        self.samples = [None; 8];
    }
    pub fn sync(&mut self, source: &Source, worlds: &[Weak<World>], point: [f64; 2]) -> Result<()> {
        self.sample_origin = point;
        self.samples = [None; 8];
        let mut current = 0u128;
        let mut work = 0;
        for (i, old) in self.owners.iter_mut().enumerate() {
            if old.strong_count() > 0 && worlds.iter().any(|w| w.ptr_eq(old)) {
                current |= 1u128 << i;
            } else {
                *old = Weak::new();
            }
        }
        self.contributions
            .retain(|c| current & (1u128 << c.owner) != 0);
        for world in worlds {
            if self
                .owners
                .iter()
                .any(|w| w.strong_count() > 0 && w.ptr_eq(world))
            {
                continue;
            }
            let Some(world) = world.upgrade() else {
                continue;
            };
            ensure!(source.owns(&world.index), "cable actual map owner");
            let owner = self
                .owners
                .iter()
                .position(|o| o.strong_count() == 0)
                .context("cable resident owner cap")? as u8;
            if let Err(e) = self.fill(source, &world, owner, &mut work) {
                self.contributions.retain(|c| c.owner != owner);
                return Err(e);
            }
            self.owners[owner as usize] = Arc::downgrade(&world);
        }
        self.contributions.sort_unstable_by_key(|c| (c.id, c.order));
        self.status.contributions = self.contributions.len();
        self.status.rows = self
            .contributions
            .iter()
            .enumerate()
            .filter(|(i, c)| *i == 0 || self.contributions[*i - 1].id != c.id)
            .count();
        self.status.owners = self.owners.iter().filter(|w| w.strong_count() > 0).count();
        self.status.work = work;
        self.status.ready = 0;
        self.status.paired = 0;
        self.status.pending = 0;
        self.status.clipped = 0;
        self.status.segments = 0;
        Ok(())
    }
    fn fill(&mut self, source: &Source, world: &World, owner: u8, work: &mut u64) -> Result<()> {
        for tile in &world.tiles {
            let lines = tile.metadata.drive.iter().map(|e| e.pts.as_slice()).chain(
                tile.metadata
                    .rails
                    .iter()
                    .flatten()
                    .filter(|r| r.kind == "tram")
                    .map(|r| r.pts.as_slice()),
            );
            for line in lines {
                for pair in line.windows(2) {
                    let [a, b] = [pair[0], pair[1]];
                    ensure!(
                        a.into_iter()
                            .chain(b)
                            .all(|v| v.is_finite() && v.abs() < 200_000.),
                        "cable actual segment coordinates"
                    );
                    let ex = b[0] - a[0];
                    let ey = b[1] - a[1];
                    let len = ex.hypot(ey);
                    let len = if len == 0. { 1. } else { len };
                    for x in ((a[0].min(b[0]) - 8.) / 100.).floor() as i64
                        ..=((a[0].max(b[0]) + 8.) / 100.).floor() as i64
                    {
                        for y in ((a[1].min(b[1]) - 8.) / 100.).floor() as i64
                            ..=((a[1].max(b[1]) + 8.) / 100.).floor() as i64
                        {
                            charge(work)?;
                            for row in source.cell_rows(x, y)? {
                                charge(work)?;
                                if row.kind != 7 {
                                    continue;
                                }
                                let mut seen = false;
                                for c in &self.contributions {
                                    charge(work)?;
                                    if c.id == row.id && c.owner == owner {
                                        seen = true;
                                        break;
                                    }
                                }
                                if seen {
                                    continue;
                                }
                                let partner = match source.cable_partner(row.id) {
                                    CablePartner::Follower => continue,
                                    CablePartner::Leader(id) => Some(source.rows()[id as usize]),
                                    CablePartner::Single => None,
                                };
                                if partner.is_some_and(|p| p.kind != 7) {
                                    continue;
                                }
                                let p = partner.map_or(row.point, |p| {
                                    [
                                        (p.point[0] + row.point[0]) / 2.,
                                        (p.point[1] + row.point[1]) / 2.,
                                    ]
                                });
                                let t = ((p[0] - a[0]) * ex + (p[1] - a[1]) * ey) / (len * len);
                                if !(0. ..=1.).contains(&t)
                                    || ((p[0] - a[0]) * ey - (p[1] - a[1]) * ex).abs() / len > 8.
                                {
                                    continue;
                                }
                                let across = if partner.is_some() {
                                    (row.point[0] - p[0]).hypot(row.point[1] - p[1])
                                } else {
                                    len
                                };
                                ensure!(across > 0., "cable distinct paired Source heads");
                                let normal = if partner.is_some() {
                                    [
                                        (row.point[0] - p[0]) / across,
                                        (row.point[1] - p[1]) / across,
                                    ]
                                } else {
                                    [-ey / len, ex / len]
                                };
                                let left = super::native_generated_lamps::cast(
                                    &tile.metadata.buildings,
                                    p,
                                    normal,
                                    work,
                                )?;
                                let right = super::native_generated_lamps::cast(
                                    &tile.metadata.buildings,
                                    p,
                                    [-normal[0], -normal[1]],
                                    work,
                                )?;
                                if if partner.is_some() {
                                    !left.is_finite() && !right.is_finite()
                                } else {
                                    !left.is_finite() || !right.is_finite()
                                } {
                                    continue;
                                }
                                ensure!(
                                    self.contributions.len() < CONTRIBUTIONS,
                                    "cable source contribution cap"
                                );
                                self.serial = self
                                    .serial
                                    .checked_add(1)
                                    .context("cable owner insertion order")?;
                                self.contributions.push(Contribution {
                                    id: row.id,
                                    owner,
                                    order: self.serial,
                                    points: [
                                        [p[0] + normal[0] * left, p[1] + normal[1] * left],
                                        [p[0] - normal[0] * right, p[1] - normal[1] * right],
                                    ],
                                });
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
    fn walls(&self, id: u32) -> Option<[[f64; 2]; 2]> {
        let first = self.contributions.partition_point(|c| c.id < id);
        let mut points = [[f64::NAN; 2]; 2];
        for c in self.contributions[first..]
            .iter()
            .take_while(|c| c.id == id)
        {
            for (side, p) in points.iter_mut().enumerate() {
                if !p[0].is_finite() && c.points[side][0].is_finite() {
                    *p = c.points[side];
                }
            }
        }
        points
            .iter()
            .flatten()
            .all(|v| v.is_finite())
            .then_some(points)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual row, owned walls and selected real support remain explicit"
    )]
    pub fn append(
        &mut self,
        source: &Source,
        row: Row,
        generated: Option<([[f64; 2]; 2], u32)>,
        ground: f64,
        head_height: f64,
        replaced: bool,
        mut partner_replaced: impl FnMut(Row, f64) -> Result<bool>,
        env: &impl Environment,
        vertices: &mut Vec<[f32; 3]>,
    ) -> Result<()> {
        if row.kind != 7 {
            return Ok(());
        }
        let partner = if generated.is_some() {
            None
        } else {
            match source.cable_partner(row.id) {
                CablePartner::Follower => return Ok(()),
                CablePartner::Leader(id) => Some(source.rows()[id as usize]),
                CablePartner::Single => None,
            }
        };
        if replaced && partner.is_none() {
            return Ok(());
        }
        let walls = generated.map(|g| g.0).or_else(|| self.walls(row.id));
        let Some(walls) = walls else {
            self.status.pending += 1;
            return Ok(());
        };
        let head = (row.point, ground + head_height + 0.1);
        let other = if let Some(partner) = partner {
            let Some(z) = env.terrain(partner.point) else {
                self.status.pending += 1;
                return Ok(());
            };
            if partner_replaced(partner, z + head_height)? {
                None
            } else {
                Some((partner.point, z + head_height + 0.1))
            }
        } else {
            None
        };
        // A shared cable still has to support the surviving circular head.
        let Some(first) = (!replaced).then_some(head).or(other) else { return Ok(()) };
        let paired = !replaced && other.is_some();
        let spans = if paired { 3 } else { 2 };
        if vertices.len() + spans * 5 * 2 > VERTICES {
            self.status.clipped += 1;
            return Ok(());
        }
        ensure!(
            ground.is_finite()
                && head_height.is_finite()
                && walls.iter().flatten().all(|v| v.is_finite()),
            "cable finite actual support and walls"
        );
        let start = vertices.len();
        let last = other.unwrap_or(first);
        span(vertices, (walls[0], ground + 7.4), first);
        if paired {
            span(vertices, first, last);
            self.status.paired += 1;
        }
        span(vertices, (walls[1], ground + 7.4), last);
        self.status.ready += 1;
        self.status.segments = vertices.len() / 2;
        let distance =
            (row.point[0] - self.sample_origin[0]).hypot(row.point[1] - self.sample_origin[1]);
        let sample = Sample {
            id: row.id,
            point: row.point,
            ground,
            anchors: walls,
            partner: partner.map(|p| p.id),
            owners: generated.map_or_else(
                || self.contributions.iter().filter(|c| c.id == row.id).count() as u32,
                |g| g.1,
            ),
            vertices: [start, vertices.len()],
            distance,
        };
        if let Some(i) = self
            .samples
            .iter()
            .position(|v| v.is_none_or(|v| distance < v.distance))
        {
            for j in (i + 1..8).rev() {
                self.samples[j] = self.samples[j - 1];
            }
            self.samples[i] = Some(sample);
        }
        Ok(())
    }
    pub fn samples(&self) -> [Option<Sample>; 8] {
        self.samples
    }
}
fn span(out: &mut Vec<[f32; 3]>, a: ([f64; 2], f64), b: ([f64; 2], f64)) {
    let at = |u: f64| {
        [
            (a.0[0] + (b.0[0] - a.0[0]) * u) as f32,
            (a.1 + (b.1 - a.1) * u - 0.3 * 4. * u * (1. - u)) as f32,
            -(a.0[1] + (b.0[1] - a.0[1]) * u) as f32,
        ]
    };
    for i in 0..5 {
        out.push(at(f64::from(i) / 5.));
        out.push(at(f64::from(i + 1) / 5.));
    }
}
