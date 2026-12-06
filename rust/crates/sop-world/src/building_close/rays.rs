//! One conservative Source origin query, not a second ray caster. Every wall's
//! original20m origin rejection and all later predicates still run unchanged.
use super::{Vertex, context_charge};
use anyhow::{Context, Result, ensure};
use std::mem::size_of;
pub(crate) fn scratch_bytes(count: usize) -> Result<usize> {
    count
        .checked_mul(size_of::<usize>())
        .and_then(|b| b.checked_add(size_of::<Option<Vec<usize>>>()))
        .context("close ray ordinal scratch overflow")
}
/// All split vertices contain every eventual rayed wall, including authored
/// children. The existing per-wall bounds use these same f32 positions promoted
/// to f64. Taking a broader envelope can only retain extra candidate origins.
/// Empty/unknown/nonfinite bounds and unknown ray origins always fall through.
pub(super) fn candidates(
    vertices: &[Vertex],
    rays: &[[f64; 7]],
    work: &mut usize,
) -> Result<Vec<usize>> {
    let mut bounds = if vertices.is_empty() {
        None
    } else {
        Some([[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]])
    };
    for v in vertices {
        context_charge(work, 8)?; // conversions, finite checks, four extrema
        let p = [f64::from(v.position[0]), f64::from(v.position[2])];
        if !p.iter().all(|n| n.is_finite()) {
            bounds = None;
            break;
        }
        let b = bounds.as_mut().expect("nonempty finite envelope");
        for k in 0..2 {
            b[0][k] = b[0][k].min(p[k]);
            b[1][k] = b[1][k].max(p[k]);
        }
    }
    let bounds = bounds.map(|[lo, hi]| [[lo[0] - 20., lo[1] - 20.], [hi[0] + 20., hi[1] + 20.]]);
    context_charge(work, usize::from(bounds.is_some()) * 4)?;
    let mut out = Vec::new();
    out.try_reserve_exact(rays.len())?;
    ensure!(
        out.capacity() == rays.len(),
        "close exact ray ordinal scratch capacity"
    );
    for (ordinal, r) in rays.iter().enumerate() {
        if let Some([lo, hi]) = bounds {
            context_charge(work, 7)?; // negation, finite checks, four comparisons
            let x = r[0];
            let z = -r[1];
            if x.is_finite() && z.is_finite() && (x < lo[0] || x > hi[0] || z < lo[1] || z > hi[1])
            {
                continue;
            }
        } else {
            context_charge(work, 1)?;
        }
        context_charge(work,1)?; // the selected ordinal write, besides its query
        out.push(ordinal);
    }
    Ok(out)
}
