//! Immutable per-borrow broad phase for parked vehicles and swept props.
//! Each bit covers a contiguous group, preserving the original traversal
//! order for both early contacts and backend failures.
use super::super::{NATIVE_R2_PROP_CAPACITY as CAP, backend::Body};
use super::{Backend, Error, Vector, prop_bounds};

const GROUP: usize = CAP.div_ceil(64);
const MAX_RADIUS: f64 = 8.;
const PAD: f64 = MAX_RADIUS + 1.;
type Bounds = Result<(Vector, Vector), Error>;

pub(super) struct ParkedSweeps {
    bounds: [Bounds; CAP],
    len: usize,
    groups: [u64; 256],
    always: u64,
}

fn cell(v: f64) -> i32 {
    (v / 16.).floor() as i32
}
fn bucket(x: i32, z: i32) -> usize {
    ((x.wrapping_mul(73) ^ z.wrapping_mul(151)) & 255) as usize
}

impl ParkedSweeps {
    fn new() -> Self {
        Self {
            bounds: [Err(Error::Invalid); CAP],
            len: 0,
            groups: [0; 256],
            always: 0,
        }
    }

    pub(super) fn capture(backend: &Backend, bodies: impl Iterator<Item = Body>) -> Option<Self> {
        let mut out = Self::new();
        for body in bodies {
            if backend.world.bodies[body.body].is_fixed() {
                continue;
            }
            out.push(prop_bounds(backend, body.collider))?;
        }
        Some(out)
    }

    fn push(&mut self, bounds: Bounds) -> Option<()> {
        *self.bounds.get_mut(self.len)? = bounds;
        let bit = 1u64 << (self.len / GROUP);
        self.len += 1;
        if let Ok((lo, hi)) = bounds
            && lo.abs().max_element() <= 1e7
            && hi.abs().max_element() <= 1e7
            && lo.is_finite()
            && hi.is_finite()
            && lo.cmple(hi).all()
        {
            let [x0, x1, z0, z1] = [lo.x - PAD, hi.x + PAD, lo.z - PAD, hi.z + PAD].map(cell);
            if x1 - x0 <= 8 && z1 - z0 <= 8 {
                for z in z0..=z1 {
                    for x in x0..=x1 {
                        self.groups[bucket(x, z)] |= bit;
                    }
                }
                return Some(());
            }
        }
        // Never skip an error or loop over an unbounded swept footprint.
        self.always |= bit;
        Some(())
    }

    pub(super) fn relevant(&self, centre: Vector, radius: f64) -> Result<bool, Error> {
        if self.len == 0 {
            return Ok(false);
        }
        if self.len <= GROUP
            || !(0. ..=MAX_RADIUS).contains(&radius)
            || !centre.is_finite()
            || centre.abs().max_element() > 1e7
        {
            return exact(&self.bounds[..self.len], centre, radius);
        }
        let mut bits = self.always | self.groups[bucket(cell(centre.x), cell(centre.z))];
        while bits != 0 {
            let start = bits.trailing_zeros() as usize * GROUP;
            if exact(
                &self.bounds[start..self.len.min(start + GROUP)],
                centre,
                radius,
            )? {
                return Ok(true);
            }
            bits &= bits - 1;
        }
        Ok(false)
    }
}

fn exact(bounds: &[Bounds], centre: Vector, radius: f64) -> Result<bool, Error> {
    for &entry in bounds {
        let (min, max) = entry?;
        if (centre - centre.clamp(min, max)).length_squared() <= radius * radius {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_prop_roster_matches_scalar_at_edges_aliases_and_large_sweeps() {
        let mut sweep = ParkedSweeps::new();
        for i in 0..CAP {
            let at = Vector::new(
                (i as f64 - 80.) * 16.,
                (i % 5) as f64,
                (i as f64 - 62.) * -32.,
            );
            let extent = if i == 42 {
                200.
            } else {
                (i % 9) as f64 * 0.125
            };
            sweep
                .push(Ok((at - Vector::splat(extent), at + Vector::splat(extent))))
                .unwrap();
        }
        assert!(sweep.push(Err(Error::Limit)).is_none());
        for row in sweep.bounds.iter().copied() {
            let (lo, hi) = row.unwrap();
            for point in [lo, hi, lo + Vector::X * 4096., hi + Vector::Y * 64.] {
                for radius in [0., 2.4, MAX_RADIUS, 16.] {
                    for d in [Vector::X, -Vector::X, Vector::Z, -Vector::Z] {
                        let query = point + d * radius;
                        assert_eq!(
                            sweep.relevant(query, radius),
                            exact(&sweep.bounds, query, radius)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn first_contact_and_error_remain_in_source_order() {
        for failed in [0, GROUP, CAP - 1] {
            let mut sweep = ParkedSweeps::new();
            for i in 0..CAP {
                let v = Vector::X * (i as f64 * 40.);
                sweep
                    .push(if i == failed {
                        Err(Error::Backend)
                    } else {
                        Ok((v, v))
                    })
                    .unwrap();
            }
            for i in 0..CAP {
                let p = Vector::X * (i as f64 * 40.);
                assert_eq!(sweep.relevant(p, 1.), exact(&sweep.bounds, p, 1.));
            }
        }
    }
}
