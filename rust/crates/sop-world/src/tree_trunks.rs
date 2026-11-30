//! Source tileWorker.ts stampTrunks. An off-thread preparation boundary, not a
//! replacement for treeInstances, furniture stamping or native tile readiness.
use sop_core::{
    network::GraphBudget,
    tree_escape::{Shape, Trunk},
};
use std::collections::BTreeMap;

pub const TREE_OWNER: u32 = 1 << 21;
pub type LooseCells = BTreeMap<usize, Vec<u32>>;
const RES: f64 = 2.;

#[derive(Clone, Copy)]
pub struct Raster<'a> {
    pub geo: Geo,
    pub width: usize,
    pub height: usize,
    pub cells: &'a [u8],
    pub loose: &'a LooseCells,
}

#[derive(Clone, Copy, Debug)]
pub struct Geo {
    pub size: [f64; 2],
    pub origin: [f64; 2],
}
#[derive(Clone, Copy, Debug)]
pub struct Trees<'a> {
    /// Retained source Float32 matrices, in broadleaf/big/shrub/conifer order.
    pub matrices: &'a [[f32; 16]],
    pub big: usize,
    pub shrubs: usize,
    pub conifers: usize,
}
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub cells: usize,
    pub trees: usize,
    pub work: usize,
    /// Conservative map-node allowance and vector capacities; excludes inputs
    /// and the separately leased core Trunk objects.
    pub bytes: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            cells: 16 * 1024 * 1024,
            trees: 65_536,
            work: 50_000_000,
            bytes: 128 * 1024 * 1024,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Limit,
    Ground,
    Identity,
}

pub struct Stamped {
    pub width: usize,
    pub height: usize,
    pub cells: Vec<u8>,
    pub loose: LooseCells,
    /// Actual worker return is a Float32Array of six values per breakable tree.
    pub breakable: Vec<f32>,
    owners: BTreeMap<usize, Trunk>,
}
impl Stamped {
    /// A borrowed identity survives aliases but is never recycled between builds.
    pub fn trunk_at(&self, cell: usize) -> Option<&Trunk> {
        self.owners.get(&cell)
    }
    pub fn owners(&self) -> impl Iterator<Item = (usize, &Trunk)> {
        self.owners.iter().map(|(&i, t)| (i, t))
    }
    pub fn retained_bytes(&self) -> usize {
        self.cells.capacity()
            + self.breakable.capacity() * 4
            + (self.loose.len() + self.owners.len()) * 128
            + self.loose.values().map(|v| v.capacity() * 4).sum::<usize>()
    }
}

fn add(a: usize, b: usize) -> Result<usize, Error> {
    a.checked_add(b).ok_or(Error::Limit)
}
fn mul(a: usize, b: usize) -> Result<usize, Error> {
    a.checked_mul(b).ok_or(Error::Limit)
}
fn memory(
    cells: usize,
    breakable: usize,
    owners: usize,
    loose: &LooseCells,
) -> Result<usize, Error> {
    let mut n = add(cells, mul(breakable, 4)?)?;
    n = add(n, mul(add(owners, loose.len())?, 128)?)?;
    for v in loose.values() {
        n = add(n, mul(v.capacity(), 4)?)?;
    }
    Ok(n)
}

/// Builds fresh unpublished output. Failure does not mutate caller-owned cells,
/// loose owners or published trunk identities. Ground must be a pure, qualified
/// provider; its errors are explicit, never replaced with zero/earth guesses.
pub fn stamp(
    raster: Raster<'_>,
    trees: Trees<'_>,
    budget: &GraphBudget,
    limits: Limits,
    mut ground: impl FnMut(f64, f64) -> Result<f64, Error>,
) -> Result<Stamped, Error> {
    let Raster {
        geo,
        width,
        height,
        cells,
        loose,
    } = raster;
    let count = trees.matrices.len();
    let kinds = add(add(trees.big, trees.shrubs)?, trees.conifers)?;
    if kinds > count
        || !geo
            .size
            .into_iter()
            .all(|v| v.is_finite() && v > 0. && v <= 2048.)
        || !geo
            .origin
            .into_iter()
            .all(|v| v.is_finite() && v.abs() <= 1e6)
        || width != (geo.size[0] * RES).ceil() as usize
        || height != (geo.size[1] * RES).ceil() as usize
        || cells.len() != mul(width, height)?
        || trees
            .matrices
            .iter()
            .flatten()
            .any(|v| !v.is_finite() || v.abs() > 1e6)
        || loose
            .iter()
            .any(|(&i, v)| i >= cells.len() || v.len() < 2 || v[0] > 255)
    {
        return Err(Error::Invalid);
    }
    let hard = Limits::default();
    if limits.cells > hard.cells
        || limits.trees > hard.trees
        || limits.work > hard.work
        || limits.bytes > hard.bytes
        || cells.len() > limits.cells
        || count > limits.trees
        || count > (u32::MAX - TREE_OWNER) as usize
    {
        return Err(Error::Limit);
    }
    let shape_bytes = mul(count, std::mem::size_of::<Shape>())?;
    if add(memory(cells.len(), 0, 0, loose)?, shape_bytes)? > limits.bytes {
        return Err(Error::Limit);
    }
    let mut work = 0;
    for e in trees.matrices {
        let crown = source_hypot([f64::from(e[0]), f64::from(e[1]), f64::from(e[2])]);
        let r = ((0.35 + crown * 0.06) * RES).ceil() as usize;
        let side = add(mul(r, 2)?, 1)?;
        work = add(work, mul(side, side)?)?;
        if work > limits.work {
            return Err(Error::Limit);
        }
    }
    let mut output = Stamped {
        width,
        height,
        cells: cells.to_vec(),
        loose: loose.clone(),
        breakable: Vec::new(),
        owners: BTreeMap::new(),
    };
    let broadleaf = count - kinds;
    // Temporary cell->matrix index. No Arc is cloned per cell while stamping.
    let mut owners = BTreeMap::new();
    let mut shapes = Vec::with_capacity(count);
    let scratch = mul(shapes.capacity(), std::mem::size_of::<Shape>())?;
    let mut loose_bytes = output
        .loose
        .values()
        .map(|v| v.capacity() * 4)
        .sum::<usize>();
    for (i, e) in trees.matrices.iter().enumerate() {
        let x = f64::from(e[12]);
        let y = -f64::from(e[14]);
        // Source Math.hypot uses scaled summation, not chained hypot calls.
        let crown = source_hypot([f64::from(e[0]), f64::from(e[1]), f64::from(e[2])]);
        let rad = 0.35 + crown * 0.06;
        let snap = if crown < 0.5 {
            None
        } else if i < broadleaf && crown <= 3.2 {
            Some(if crown < 2.2 {
                [5.5, 0.25, 0.]
            } else {
                [9., 0.45, 0.]
            })
        } else if i >= count - trees.conifers {
            if crown <= 2. {
                Some([6., 0.3, 0.])
            } else {
                None
            }
        } else if i >= broadleaf + trees.big {
            Some([2.5, 0.15, 1.])
        } else {
            None
        };
        if let Some(s) = snap {
            let next_capacity = if output.breakable.capacity() - output.breakable.len() < 6 {
                output
                    .breakable
                    .capacity()
                    .saturating_mul(2)
                    .max(output.breakable.len() + 6)
                    .max(4)
            } else {
                output.breakable.capacity()
            };
            if add(
                add(
                    add(output.cells.capacity(), mul(next_capacity, 4)?)?,
                    add(
                        mul(add(owners.len(), output.loose.len())?, 128)?,
                        loose_bytes,
                    )?,
                )?,
                scratch,
            )? > limits.bytes
            {
                return Err(Error::Limit);
            }
            let h = ground(x, y)?;
            if !h.is_finite() || !((h as f32).is_finite()) {
                return Err(Error::Ground);
            }
            output.breakable.extend([
                i as f32,
                h as f32,
                s[0] as f32,
                s[1] as f32,
                (rad + 0.4) as f32,
                s[2] as f32,
            ]);
        }
        let col = ((x + geo.origin[0]) * RES).floor() as i64;
        let row = ((geo.size[1] - (y + geo.origin[1])) * RES).floor() as i64;
        shapes.push(Shape {
            x: (col as f64 + 0.5) / RES - geo.origin[0],
            y: geo.size[1] - (row as f64 + 0.5) / RES - geo.origin[1],
            radius: rad + std::f64::consts::FRAC_1_SQRT_2 / RES,
        });
        let r = (rad * RES).ceil() as i64;
        for j in -r..=r {
            for k in -r..=r {
                if source_hypot2(j as f64, k as f64) > rad * RES {
                    continue;
                }
                let cu = col + k;
                let cv = row + j;
                if cu < 0 || cv < 0 || cu >= width as i64 || cv >= height as i64 {
                    continue;
                }
                let cell = cv as usize * width + cu as usize;
                let was = output.cells[cell];
                // Check conservative map growth/vector doubling before mutation. A
                // running capacity total keeps preparation linear in visited cells.
                let future_owners = add(
                    owners.len(),
                    usize::from(was == 0 && !owners.contains_key(&cell)),
                )?;
                let future_loose = add(
                    output.loose.len(),
                    usize::from(snap.is_some() && was == 0 && !output.loose.contains_key(&cell)),
                )?;
                let grow = output.loose.get(&cell).map_or(8, |v| {
                    if v.len() == v.capacity() {
                        v.capacity().max(4) * 4
                    } else {
                        0
                    }
                });
                let prospective = add(
                    add(
                        add(
                            output.cells.capacity(),
                            mul(output.breakable.capacity(), 4)?,
                        )?,
                        mul(add(future_owners, future_loose)?, 128)?,
                    )?,
                    add(add(loose_bytes, grow)?, scratch)?,
                )?;
                if prospective > limits.bytes {
                    return Err(Error::Limit);
                }
                if was == 0 {
                    owners.insert(cell, i);
                } else {
                    owners.remove(&cell);
                }
                let old_bytes = output.loose.get(&cell).map_or(0, |v| v.capacity() * 4);
                if snap.is_some() && was == 0 {
                    output.loose.insert(cell, vec![0, TREE_OWNER + i as u32]);
                } else if snap.is_some()
                    && let Some(shared) = output.loose.get_mut(&cell)
                {
                    shared.push(TREE_OWNER + i as u32);
                } else {
                    output.loose.remove(&cell);
                }
                loose_bytes = loose_bytes - old_bytes
                    + output.loose.get(&cell).map_or(0, |v| v.capacity() * 4);
                output.cells[cell] = 255;
            }
        }
    }
    // Shape vector and index map are bounded preparation scratch, released before
    // publication. One immutable core object per surviving source trunk identity.
    let mut identities = BTreeMap::new();
    // During conversion both cell maps and one small identity map overlap.
    let peak = add(
        memory(
            output.cells.capacity(),
            output.breakable.capacity(),
            owners.len(),
            &output.loose,
        )?,
        add(
            scratch,
            mul(add(owners.len(), count.min(owners.len()))?, 128)?,
        )?,
    )?;
    if peak > limits.bytes {
        return Err(Error::Limit);
    }
    for (&cell, &i) in &owners {
        if let std::collections::btree_map::Entry::Vacant(v) = identities.entry(i) {
            v.insert(Trunk::new(shapes[i], budget).map_err(|_| Error::Identity)?);
        }
        output.owners.insert(cell, identities[&i].clone());
    }
    if output.retained_bytes() > limits.bytes {
        return Err(Error::Limit);
    }
    Ok(output)
}

// Finite two/three-argument FastMathHypot arithmetic from Node v24.22.3's
// deps/v8/src/builtins/math.tq. Copyright 2019 the V8 project authors.
// See rust/third_party/v8/LICENSE and README.md for the retained BSD license.
// Input validation above excludes the JS coercion/non-finite branches.
fn source_hypot2(a: f64, b: f64) -> f64 {
    let max = a.abs().max(b.abs());
    if max == 0. {
        return 0.;
    }
    let a = a.abs() / max;
    let b = b.abs() / max;
    (a * a + b * b).sqrt() * max
}
fn source_hypot(values: [f64; 3]) -> f64 {
    let max = values.into_iter().map(f64::abs).fold(0., f64::max);
    if max == 0. {
        return 0.;
    }
    let [a, b, c] = values.map(|v| v.abs() / max);
    let pa = a * a;
    let pb = b * b;
    let compensation = (pa + pb) - pa - pb;
    let pc = c * c - compensation;
    (pa + pb + pc).sqrt() * max
}
