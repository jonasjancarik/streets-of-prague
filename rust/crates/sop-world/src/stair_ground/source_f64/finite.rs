//! Finite-footprint orchestration of the SAME retained half-plane splitter.
//! Remove accepted covered pieces before processing the next footprint; do not
//! construct the arrangement of unrelated infinite supporting-line extensions.
use super::*;

pub(super) fn needed(planes: usize, b: &Budget) -> bool {
    // n lines form at most 1+n(n+1)/2 regions with at most n+3 corners
    // each. Include old/new arenas and their bounded capacity-growth overlap.
    // This is a conservative algorithm choice, NOT an allocation or admission
    // quote: every actual allocation below is still charged by Budget.
    planes
        .checked_add(1)
        .and_then(|n| n.checked_mul(planes))
        .map(|n| n / 2 + 1)
        .and_then(|parts| planes.checked_add(3).and_then(|v| v.checked_mul(parts)))
        .and_then(|v| v.checked_mul(4 * size_of::<SourceVertex>()))
        .is_none_or(|bytes| bytes > b.limits.bytes.saturating_sub(b.bytes))
}
fn overlaps(m: &Footprint, part: &[SourceVertex], sign: f64, b: &mut Budget) -> Result<bool> {
    for i in 0..3 {
        let mut outside = true;
        for v in part {
            checked(b.take(1))?;
            if crate::bounded::cross(m.p[i], m.p[(i + 1) % 3], v.point()) * m.sign > 0. {
                outside = false;
                break;
            }
        }
        if outside {
            return Ok(false);
        }
    }
    for i in 0..part.len() {
        let mut outside = true;
        for &v in &m.p {
            checked(b.take(1))?;
            if crate::bounded::cross(part[i].point(), part[(i + 1) % part.len()].point(), v) * sign
                > 0.
            {
                outside = false;
                break;
            }
        }
        if outside {
            return Ok(false);
        }
    }
    Ok(true)
}
fn emit_fan(
    part: &[SourceVertex],
    b: &mut Budget,
    emit: &mut impl FnMut([SourceVertex; 3], &mut Budget) -> Result<()>,
) -> Result<()> {
    for i in 1..part.len() - 1 {
        checked(b.take(1))?;
        let t = [part[0], part[i], part[i + 1]];
        if crate::bounded::cross(t[0].point(), t[1].point(), t[2].point()).abs() > 1e-14 {
            emit(t, b)?;
        }
    }
    Ok(())
}
pub(super) fn select(
    original: [SourceVertex; 3],
    candidates: &[&Footprint],
    inside: bool,
    b: &mut Budget,
    cancel: Option<&dyn Fn() -> bool>,
    emit: &mut impl FnMut([SourceVertex; 3], &mut Budget) -> Result<()>,
) -> Result<()> {
    let baseline = b.bytes;
    let result = (|| {
        checked(b.add(size_of::<[&Edge; 3]>()))?;
        let sign = crate::bounded::cross(
            original[0].point(),
            original[1].point(),
            original[2].point(),
        )
        .signum();
        let mut current = checked(arrangement::Arrangement::new(b))?;
        checked(current.push_part(&original, b))?;
        for &m in candidates {
            ensure!(
                !cancel.is_some_and(|f| f()),
                "finite source coverage cancelled"
            );
            checked(b.take(1))?;
            let mut next = checked(arrangement::Arrangement::new(b))?;
            for part in current.parts() {
                ensure!(
                    !cancel.is_some_and(|f| f()),
                    "finite source region cancelled"
                );
                if !overlaps(m, part, sign, b)? {
                    checked(next.push_part(part, b))?;
                    continue;
                }
                let planes = [&m.edges[0], &m.edges[1], &m.edges[2]];
                let split = checked(arrangement::arrange_retained_polygon_in(part, &planes, b))?;
                for fragment in split.parts() {
                    checked(b.take(fragment.len() + 4))?;
                    let mid = [
                        fragment.iter().map(|v| v.point()[0]).sum::<f64>() / fragment.len() as f64,
                        fragment.iter().map(|v| v.point()[1]).sum::<f64>() / fragment.len() as f64,
                    ];
                    if m.contains(mid) {
                        // Accepted intersections leave the remaining set NOW,
                        // so overlap with later footprints cannot emit twice.
                        if inside {
                            emit_fan(fragment, b, emit)?;
                        }
                    } else {
                        checked(next.push_part(fragment, b))?;
                    }
                }
                let bytes = split.retained_bytes();
                drop(split);
                b.release(bytes);
            }
            let bytes = current.retained_bytes();
            drop(current);
            b.release(bytes);
            current = next;
        }
        if !inside {
            for part in current.parts() {
                emit_fan(part, b, emit)?;
            }
        }
        Ok(())
    })();
    // All private arenas have dropped on success/refusal. Preserve actual peak
    // and work; never recycle their cost or any already emitted output owner.
    b.bytes = baseline;
    result
}
