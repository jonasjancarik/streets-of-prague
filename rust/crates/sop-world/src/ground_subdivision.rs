//! Exact source ground.ts subdivision, before adaptive height/cut/edge draping.
//! Consumes unpublished owned geometry; any failure drops all partial output.
use std::mem::size_of;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
mod bending;
mod conform;
mod cutting;
mod packing;
mod refinement;
mod step_index;
pub use bending::{BendSettings, BendSource, prepare_bent};
pub use conform::{Conformed, conform};
pub use cutting::{Cut, CutSource, prepare_cut, prepare_cut_controlled};
pub use packing::{Arrays, DrapeSource, pack_draped};
pub(crate) use refinement::kerb_samples;
pub use refinement::{Raster, RefinementSettings, RefinementSource, prepare_refined, prepare_refined_render};
pub use step_index::{IndexLimits, NearSteps, StepIndex, StepSegment};
#[derive(Clone, Copy)]
pub struct Limits {
    pub vertices: usize,
    pub indices: usize,
    pub bytes: usize,
    pub work: u64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            vertices: 1_048_576,
            indices: 6_291_456,
            bytes: 128 * 1024 * 1024,
            work: 100_000_000,
        }
    }
}
#[derive(Default)]
pub struct Geometry {
    /// Source render coordinates: new midpoints have y=0, even with nonzero input y.
    pub positions: Vec<[f64; 3]>,
    pub indices: Vec<usize>,
    /// Source optional per-vertex value. Nonfinite certified values stay numeric.
    pub extra: Option<Vec<f64>>,
}
impl Geometry {
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.positions.capacity() * 24
            + self.indices.capacity() * size_of::<usize>()
            + self.extra.as_ref().map_or(0, |v| v.capacity() * 8)
    }
}
pub struct Prepared {
    pub geometry: Geometry,
    pub work: u64,
    /// Logical requested-buffer bound; excludes caller's refinement owner and RSS.
    pub peak_bytes: usize,
    pub passes: u8,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Error<E> {
    Invalid,
    Limit,
    Allocation,
    Cancelled,
    Refine(E),
}
pub(crate) struct Budget {
    pub(crate) cancel: Option<Arc<AtomicBool>>,
    pub(crate) limits: Limits,
    pub(crate) bytes: usize,
    pub(crate) peak: usize,
    pub(crate) work: u64,
}
impl Budget {
    pub(crate) fn check_cancel<E>(&self) -> Result<(), Error<E>> {
        if self
            .cancel
            .as_ref()
            .is_some_and(|c| c.load(Ordering::Relaxed))
        {
            return Err(Error::Cancelled);
        }
        Ok(())
    }
    pub(crate) fn take<E>(&mut self, n: usize) -> Result<(), Error<E>> {
        let before = self.work;
        self.work = self.work.checked_add(n as u64).ok_or(Error::Limit)?;
        if before >> 10 != self.work >> 10 {
            self.check_cancel()?;
        }
        if self.work > self.limits.work {
            #[cfg(test)]
            eprintln!("ground work limit {}/{} on request of {n}", self.work, self.limits.work);
            return Err(Error::Limit);
        }
        Ok(())
    }
    pub(crate) fn add<E>(&mut self, n: usize) -> Result<(), Error<E>> {
        self.check_cancel()?;
        self.bytes = self.bytes.checked_add(n).ok_or(Error::Limit)?;
        if self.bytes > self.limits.bytes {
            #[cfg(test)]
            eprintln!("ground bytes limit {}/{} on request of {n}", self.bytes, self.limits.bytes);
            return Err(Error::Limit);
        }
        self.peak = self.peak.max(self.bytes);
        Ok(())
    }
    pub(crate) fn release(&mut self, n: usize) {
        self.bytes -= n;
    }
    pub(crate) fn reserve<T: Copy, E>(
        &mut self,
        v: &mut Vec<T>,
        needed: usize,
        count_limit: usize,
    ) -> Result<(), Error<E>> {
        if needed > count_limit {
            return Err(Error::Limit);
        }
        if needed <= v.capacity() {
            return Ok(());
        }
        let capacity = needed
            .max(v.capacity().max(8).saturating_mul(2))
            .min(count_limit);
        let old = v.capacity() * size_of::<T>();
        self.add(capacity.checked_mul(size_of::<T>()).ok_or(Error::Limit)?)?;
        let mut fresh = Vec::new();
        fresh
            .try_reserve_exact(capacity)
            .map_err(|_| Error::Allocation)?;
        let actual = fresh.capacity() * size_of::<T>();
        self.add(actual.saturating_sub(capacity * size_of::<T>()))?;
        self.take(v.len())?;
        fresh.extend_from_slice(v);
        *v = fresh;
        self.release(old);
        Ok(())
    }
}
#[derive(Clone, Copy)]
struct Entry {
    key: u64,
    vertex: usize,
}

const EMPTY: u64 = u64::MAX;
struct Midpoints {
    entries: Vec<Entry>,
    len: usize,
}
impl Midpoints {
    fn slot<E>(&self, key: u64, b: &mut Budget) -> Result<usize, Error<E>> {
        let mask = self.entries.len() - 1;
        let mixed = (key ^ (key >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        let mut at = ((mixed ^ (mixed >> 31)) as usize) & mask;
        loop {
            b.take(1)?;
            if self.entries[at].key == EMPTY || self.entries[at].key == key {
                return Ok(at);
            }
            at = (at + 1) & mask;
        }
    }
    /// `most` is how many keys the table may be asked to hold.
    fn grow<E>(&mut self, most: usize, b: &mut Budget) -> Result<(), Error<E>> {
        let n = self
            .entries
            .len()
            .max(8)
            .checked_mul(2)
            .ok_or(Error::Limit)?;
        // At <=50% load, every lookup finds an empty slot. Each probe is metered.
        if n > (most.saturating_mul(2))
            .next_power_of_two()
            .max(16)
        {
            return Err(Error::Limit);
        }
        b.add(n.checked_mul(size_of::<Entry>()).ok_or(Error::Limit)?)?;
        let mut fresh = Vec::new();
        fresh.try_reserve_exact(n).map_err(|_| Error::Allocation)?;
        b.add((fresh.capacity() - n) * size_of::<Entry>())?;
        b.take(n)?;
        fresh.resize(
            n,
            Entry {
                key: EMPTY,
                vertex: 0,
            },
        );
        let old = std::mem::replace(&mut self.entries, fresh);
        b.take(old.len())?;
        for entry in old.iter().filter(|e| e.key != EMPTY) {
            let at = self.slot(entry.key, b)?;
            self.entries[at] = *entry;
        }
        let bytes = old.capacity() * size_of::<Entry>();
        drop(old);
        b.release(bytes);
        Ok(())
    }
    fn midpoint<E>(
        &mut self,
        i: usize,
        j: usize,
        g: &mut Geometry,
        b: &mut Budget,
    ) -> Result<usize, Error<E>> {
        // Source numeric key is exact over this admitted (<2^20 vertex) domain.
        let key = i.min(j) as u64 * 4_194_304 + i.max(j) as u64;
        if !self.entries.is_empty() {
            let at = self.slot(key, b)?;
            if self.entries[at].key == key {
                return Ok(self.entries[at].vertex);
            }
        }
        let index = g.positions.len();
        if index >= b.limits.vertices {
            return Err(Error::Limit);
        }
        if self.len * 2 >= self.entries.len() {
            self.grow(b.limits.vertices, b)?;
        }
        b.reserve(&mut g.positions, index + 1, b.limits.vertices)?;
        if let Some(extra) = &mut g.extra {
            b.reserve(extra, index + 1, b.limits.vertices)?;
        }
        b.take(1)?;
        let a = g.positions[i];
        let z = g.positions[j];
        g.positions
            .push([(a[0] + z[0]) / 2., 0., (a[2] + z[2]) / 2.]);
        if let Some(extra) = &mut g.extra {
            extra.push((extra[i] + extra[j]) / 2.);
        }
        let at = self.slot(key, b)?;
        self.entries[at] = Entry { key, vertex: index };
        self.len += 1;
        Ok(index)
    }
}
/// Optional refinement observes the current source positions in exact edge order,
/// only when length alone does not split. It must supply a bounded ready pure
/// provider; its own data/cache work is a separate caller admission until the
/// complete adaptive height/cut/edge pipeline is prepared together.
pub fn prepare<E>(
    g: Geometry,
    max: f64,
    also: Option<impl FnMut(&[[f64; 3]], usize, usize, f64) -> Result<bool, E>>,
    limits: Limits,
) -> Result<Prepared, Error<E>> {
    let also = also.map(|mut f| {
        move |p: &[[f64; 3]], i, j, d2, _: &mut Budget| f(p, i, j, d2).map_err(Error::Refine)
    });
    prepare_with(g, max, also, limits, 0, 0)
}
fn prepare_with<E>(
    g: Geometry,
    max: f64,
    also: Option<impl FnMut(&[[f64; 3]], usize, usize, f64, &mut Budget) -> Result<bool, Error<E>>>,
    limits: Limits,
    extra_bytes: usize,
    extra_work: usize,
) -> Result<Prepared, Error<E>> {
    prepare_state(
        g,
        max,
        &mut (),
        |_, _| Ok(()),
        also.map(|mut f| {
            move |_: &mut (), p: &[[f64; 3]], i, j, d2, b: &mut Budget| f(p, i, j, d2, b)
        }),
        limits,
        extra_bytes,
        extra_work,
        false,
        |_| Ok(()),
    )
}
/// Constant-spacing subdivision on the native deck worker. Keep the same
/// midpoint table and face order across cooperative cancellation points.
pub(crate) fn prepare_uniform<E>(
    geometry: Geometry,
    max: f64,
    limits: Limits,
    checkpoint: impl FnMut(u64) -> Result<(), Error<E>>,
) -> Result<Prepared, Error<E>> {
    type Refine<E> = fn(&mut (), &[[f64; 3]], usize, usize, f64, &mut Budget) -> Result<bool, Error<E>>;
    prepare_state(geometry, max, &mut (), |_, _| Ok(()), None::<Refine<E>>,
        limits, 0, 0, false, checkpoint)
}

#[allow(clippy::too_many_arguments)]
fn prepare_state<S, E>(
    mut g: Geometry,
    max: f64,
    state: &mut S,
    initialize: impl FnOnce(&mut S, &mut Budget) -> Result<(), Error<E>>,
    mut also: Option<
        impl FnMut(&mut S, &[[f64; 3]], usize, usize, f64, &mut Budget) -> Result<bool, Error<E>>,
    >,
    limits: Limits,
    extra_bytes: usize,
    extra_work: usize,
    cache_settled:bool,
    mut checkpoint: impl FnMut(u64) -> Result<(), Error<E>>,
) -> Result<Prepared, Error<E>> {
    let hard = Limits::default();
    if limits.vertices > hard.vertices
        || limits.indices > hard.indices
        || limits.bytes > hard.bytes
        || limits.work > hard.work
        || g.positions.len() > limits.vertices
        || g.indices.len() > limits.indices
    {
        return Err(Error::Limit);
    }
    if !max.is_finite()
        || max <= 0.
        || max > 1e6
        || !g.indices.len().is_multiple_of(3)
        || g.extra
            .as_ref()
            .is_some_and(|v| v.len() != g.positions.len())
    {
        return Err(Error::Invalid);
    }
    let mut b = Budget {
        cancel: None,
        limits,
        bytes: 0,
        peak: 0,
        work: 0,
    };
    b.add(
        g.retained_bytes()
            + size_of::<Prepared>()
            + size_of::<Budget>()
            + size_of::<Midpoints>()
            + size_of::<Vec<usize>>()
            + extra_bytes
            + if cache_settled{2*size_of::<Vec<u8>>()}else{0},
    )?;
    b.take(g.positions.len() + g.indices.len() + extra_work)?;
    if !g
        .positions
        .iter()
        .flatten()
        .all(|v| v.is_finite() && v.abs() <= 1e6)
        || !g.indices.iter().all(|&i| i < g.positions.len())
    {
        return Err(Error::Invalid);
    }
    initialize(state, &mut b)?;
    #[cfg(test)] let(mut settled_hits,initial_faces)=(0usize,g.indices.len()/3);
    let mut settled=Vec::<u8>::new();
    if cache_settled{let n=g.indices.len()/3;b.reserve(&mut settled,n,limits.indices/3)?;b.take(n)?;settled.resize(n,0);}
    let max2 = max * max;
    let mut passes = 0;
    for _ in 0..12 {
        passes += 1;
        let mut mids = Midpoints {
            entries: Vec::new(),
            len: 0,
        };
        let mut out = Vec::new();
        let mut next_settled=Vec::<u8>::new();
        let mut split = false;
        for t in (0..g.indices.len()).step_by(3) {
            if (t / 3).is_multiple_of(1024) {
                checkpoint(b.work)?;
            }
            let [a, c, d] = [g.indices[t], g.indices[t + 1], g.indices[t + 2]];
            b.take(1)?;
            if cache_settled{
                b.take(1)?;
                if settled[t/3]!=0{
                    #[cfg(test)] {settled_hits+=1;}
                    // Existing endpoints never change; every provider value
                    // read by this all-false decision is already cached in the
                    // same Refinement. No new neighbor/midpoint lookup exists
                    // on this source branch. Later cut/conform still see all
                    // faces, in their original order.
                    let needed=out.len().checked_add(3).ok_or(Error::Limit)?;
                    b.reserve(&mut out,needed,limits.indices)?;b.take(3)?;
                    out.extend_from_slice(&[a,c,d]);
                    let needed=next_settled.len().checked_add(1).ok_or(Error::Limit)?;b.reserve(&mut next_settled,needed,limits.indices/3)?;b.take(1)?;next_settled.push(1);
                    continue;
                }
            }
            let mut s = [false; 3];
            for (slot, (i, j)) in [(a, c), (c, d), (d, a)].into_iter().enumerate() {
                b.take(1)?;
                let dx = g.positions[i][0] - g.positions[j][0];
                let dz = g.positions[i][2] - g.positions[j][2];
                let d2 = dx * dx + dz * dz;
                s[slot] = if d2 > max2 {
                    true
                } else if let Some(refine) = &mut also {
                    b.take(1)?;
                    refine(state, &g.positions, i, j, d2, &mut b)?
                } else {
                    false
                };
            }
            // All three long() decisions precede any mid() call in the source.
            let m0 = if s[0] {
                mids.midpoint(a, c, &mut g, &mut b)?
            } else {
                0
            };
            let m1 = if s[1] {
                mids.midpoint(c, d, &mut g, &mut b)?
            } else {
                0
            };
            let m2 = if s[2] {
                mids.midpoint(d, a, &mut g, &mut b)?
            } else {
                0
            };
            split |= s.into_iter().any(|v| v);
            let (face, n) = match s {
                [true, true, true] => ([a, m0, m2, m0, c, m1, m2, m1, d, m0, m1, m2], 12),
                [true, true, false] => ([m0, c, m1, a, m0, m1, a, m1, d, 0, 0, 0], 9),
                [false, true, true] => ([m1, d, m2, a, c, m1, a, m1, m2, 0, 0, 0], 9),
                [true, false, true] => ([a, m0, m2, m0, c, d, m0, d, m2, 0, 0, 0], 9),
                [true, false, false] => ([a, m0, d, m0, c, d, 0, 0, 0, 0, 0, 0], 6),
                [false, true, false] => ([a, c, m1, a, m1, d, 0, 0, 0, 0, 0, 0], 6),
                [false, false, true] => ([a, c, m2, m2, c, d, 0, 0, 0, 0, 0, 0], 6),
                [false, false, false] => ([a, c, d, 0, 0, 0, 0, 0, 0, 0, 0, 0], 3),
            };
            let needed = out.len().checked_add(n).ok_or(Error::Limit)?;
            b.reserve(&mut out, needed, limits.indices)?;
            b.take(n)?;
            out.extend_from_slice(&face[..n]);
            if cache_settled{
                let count=n/3;let needed=next_settled.len().checked_add(count).ok_or(Error::Limit)?;
                b.reserve(&mut next_settled,needed,limits.indices/3)?;b.take(count)?;
                // Split children always recompute; only this exact unchanged
                // all-false face can carry its immutable result forward.
                next_settled.resize(needed,u8::from(!s.into_iter().any(|v|v)));
            }
        }
        let old = std::mem::replace(&mut g.indices, out);
        let old_settled=std::mem::replace(&mut settled,next_settled);
        let bytes =
            old.capacity() * size_of::<usize>() + mids.entries.capacity() * size_of::<Entry>()+old_settled.capacity();
        drop(old_settled);
        drop(old);
        drop(mids);
        b.release(bytes);
        if !split {
            break;
        }
    }
    #[cfg(test)] if cache_settled{eprintln!("ground settled refinement input_faces={initial_faces},passes={passes},skipped_faces={settled_hits},work={},peak={}",b.work,b.peak);}
    Ok(Prepared {
        geometry: g,
        work: b.work,
        peak_bytes: b.peak,
        passes,
    })
}

#[cfg(test)]
#[test]
fn uniform_deck_yields_inside_a_pass_without_changing_midpoint_order() {
    let source = || Geometry {
        positions: vec![[0.,0.,0.],[128.,0.,0.],[128.,0.,128.],[0.,0.,128.]],
        indices: vec![0,1,2,2,3,0],
        extra: Some(vec![0.,1.,2.,3.]),
    };
    let ordinary=prepare::<()>(source(),2.,None::<fn(&[[f64;3]],usize,usize,f64)->Result<bool,()>>,Limits::default()).unwrap();
    let mut checkpoints=Vec::new();
    let sliced=prepare_uniform::<()>(source(),2.,Limits::default(),|at|{checkpoints.push(at);Ok(())}).unwrap();
    assert!(checkpoints.len()>sliced.passes as usize);
    assert!(checkpoints.windows(2).all(|p|p[0]<p[1]));
    assert_eq!(ordinary.geometry.positions,sliced.geometry.positions);
    assert_eq!(ordinary.geometry.indices,sliced.geometry.indices);
    assert_eq!(ordinary.geometry.extra,sliced.geometry.extra);
    assert_eq!(ordinary.work,sliced.work);
    let cancel_at=checkpoints[checkpoints.len()-2];
    let result=prepare_uniform::<()>(source(),2.,Limits::default(),|at|{
        if at>=cancel_at {Err(Error::Cancelled)} else {Ok(())}
    });
    assert!(matches!(result,Err(Error::Cancelled)));
}

#[cfg(test)]
mod budget_tests {
    use super::*;
    #[test]
    fn cancellation_is_polled_before_growth_at_work_boundaries_and_publication() {
        let flag = Arc::new(AtomicBool::new(false));
        let mut budget = Budget {
            cancel: Some(flag.clone()),
            limits: Limits::default(),
            bytes: 0,
            peak: 0,
            work: 0,
        };
        budget.take::<()>(1023).unwrap();
        flag.store(true, Ordering::Relaxed);
        assert_eq!(budget.take::<()>(1), Err(Error::Cancelled));
        assert_eq!(budget.add::<()>(1), Err(Error::Cancelled));
        assert_eq!(budget.bytes, 0);
        assert_eq!(budget.check_cancel::<()>(), Err(Error::Cancelled));
        flag.store(false, Ordering::Relaxed);
        budget.take::<()>(2048).unwrap();
        flag.store(true, Ordering::Relaxed);
        assert_eq!(budget.take::<()>(2048), Err(Error::Cancelled));
    }
}
