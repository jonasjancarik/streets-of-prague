// Copyright 2016 The Android Open Source Project.
// Indexed translation of pinned SkScan_AAAPath convex/generic walkers.
// BSD license: rust/third_party/skia/LICENSE.
use super::{
    Error, Rule, Work,
    blit::{Blitter, fixed_alpha, partial},
    edge::{self, Edge, ONE, ceil, ceil_fixed, mul},
};
/// Monomorphized hook: the established line entry points use a zero-sized
/// implementation, with no storage or additional work charges.
pub(super) trait CurveOps {
    #[inline(always)]
    fn update(
        &mut self,
        _edges: &mut [Edge],
        _index: usize,
        _continuous: bool,
        _work: &mut Work,
    ) -> Result<bool, Error> {
        Ok(false)
    }
    #[inline(always)]
    fn smooth(&self, edges: &[Edge], e: usize, n: usize) -> bool {
        edges[n].dx.saturating_sub(edges[e].dx).unsigned_abs() <= ONE as u32
            && edges[n].lower_y - edges[n].upper_y >= ONE
    }
}
pub(super) struct LineOnly;
impl CurveOps for LineOnly {}
fn update_y(y: i32, next: i32, next_next: &mut i32) {
    if y > next && y < *next_next {
        *next_next = y;
    }
}
fn intersection(edges: &[Edge], e: usize, y: i32, next: &mut i32) {
    let p = edges[e].prev;
    if edges[p].prev != p
        && edges[p].x.wrapping_add(edges[p].dx) > edges[e].x.wrapping_add(edges[e].dx)
    {
        *next = y + ONE / 4;
    }
}
fn intersection_forward(edges: &[Edge], e: usize, y: i32, next: &mut i32) {
    let n = edges[e].next;
    if edges[n].next != n
        && edges[e].x.wrapping_add(edges[e].dx) > edges[n].x.wrapping_add(edges[n].dx)
    {
        *next = y + ONE / 4;
    }
}
fn backward(edges: &[Edge], mut p: usize, x: i32, b: &mut Blitter<'_>) -> Result<usize, Error> {
    while edges[p].prev != p && edges[p].x > x {
        b.work.take(1)?;
        p = edges[p].prev;
    }
    Ok(p)
}
fn insert_new(
    edges: &mut [Edge],
    mut new: usize,
    y: i32,
    next: &mut i32,
    b: &mut Blitter<'_>,
) -> Result<(), Error> {
    if edges[new].upper_y > y {
        update_y(edges[new].upper_y, y, next);
        return Ok(());
    }
    let p = edges[new].prev;
    if edges[p].x <= edges[new].x {
        while edges[new].upper_y <= y {
            b.work.take(1)?;
            intersection(edges, new, y, next);
            update_y(edges[new].lower_y, y, next);
            new = edges[new].next;
        }
        update_y(edges[new].upper_y, y, next);
        return Ok(());
    }
    let mut start = backward(edges, p, edges[new].x, b)?;
    loop {
        b.work.take(1)?;
        let after_new = edges[new].next;
        loop {
            b.work.take(1)?;
            if edges[start].next == new {
                break;
            }
            let after = edges[start].next;
            if edges[after].x >= edges[new].x {
                edge::remove(edges, new);
                edge::insert_after(edges, new, start);
                break;
            }
            start = after;
        }
        intersection(edges, new, y, next);
        intersection_forward(edges, new, y, next);
        update_y(edges[new].lower_y, y, next);
        start = new;
        new = after_new;
        if edges[new].upper_y > y {
            break;
        }
    }
    update_y(edges[new].upper_y, y, next);
    Ok(())
}
fn close_edges(edges: &[Edge], p: usize, n: usize, y: i32) -> bool {
    edges[n].upper_y < y
        && edges[p].x.wrapping_add(ONE) >= edges[n].x.wrapping_sub(edges[n].dx.wrapping_abs())
}
#[allow(clippy::too_many_arguments)]
pub(super) fn general(
    edges: &mut [Edge],
    b: &mut Blitter<'_>,
    start: i32,
    stop: i32,
    left_clip: i32,
    right_clip: i32,
    skip_intersect: bool,
    rule: Rule,
) -> Result<(), Error> {
    general_with(
        edges,
        b,
        start,
        stop,
        left_clip,
        right_clip,
        skip_intersect,
        rule,
        &mut LineOnly,
    )
}
#[allow(clippy::too_many_arguments)]
pub(super) fn general_with<C: CurveOps>(
    edges: &mut [Edge],
    b: &mut Blitter<'_>,
    start: i32,
    stop: i32,
    left_clip: i32,
    right_clip: i32,
    skip_intersect: bool,
    rule: Rule,
    curves: &mut C,
) -> Result<(), Error> {
    let (head, tail) = (edges.len() - 2, edges.len() - 1);
    edges[head].x = left_clip;
    edges[head].upper_x = left_clip;
    edges[tail].x = right_clip;
    edges[tail].upper_x = right_clip;
    let mut y = edges[edges[head].next].upper_y.max(start * ONE);
    let mut next_next = i32::MAX;
    let mut e = edges[head].next;
    while edges[e].upper_y <= y {
        b.work.take(1)?;
        edges[e].go(y);
        update_y(edges[e].lower_y, y, &mut next_next);
        e = edges[e].next;
    }
    update_y(edges[e].upper_y, y, &mut next_next);
    loop {
        b.work.take(1)?;
        let (mut winding, mut inside, mut prev_x) = (0i32, false, edges[head].x);
        let mut next_y = next_next.min(ceil_fixed(y + 1));
        let mut curr = edges[head].next;
        let mut left_edge = head;
        let (mut left, mut left_dy, mut prev_right) = (left_clip, 0, left_clip >> 16);
        next_next = i32::MAX;
        let mut shift = 0;
        if (next_y - y) & (ONE / 4) != 0 {
            shift = 2;
            next_y = y + ONE / 4;
        } else if (next_y - y) & (ONE / 2) != 0 {
            shift = 1;
        }
        if next_y <= y {
            return Err(Error::Invalid);
        }
        let full = fixed_alpha(next_y - y);
        while edges[curr].upper_y <= y {
            b.work.take(1)?;
            winding += edges[curr].winding;
            let before = inside;
            inside = match rule {
                Rule::EvenOdd => winding & 1 != 0,
                Rule::NonZero => winding != 0,
            };
            let is_left = inside && !before;
            let is_right = !inside && before;
            if is_right {
                let right = edges[curr].x;
                edges[curr].step(next_y, shift);
                let next_left = left_clip.max(edges[left_edge].x);
                let right = right_clip.min(right);
                let next_right = right_clip.min(edges[curr].x);
                let no_real = full == 255
                    && (prev_right > (left >> 16)
                        || prev_right > (edges[left_edge].x >> 16)
                        || close_edges(edges, curr, edges[curr].next, next_y));
                b.trapezoid(
                    y >> 16,
                    left,
                    right,
                    next_left,
                    next_right,
                    left_dy,
                    edges[curr].dy,
                    full,
                    no_real,
                )?;
                prev_right = ceil(right.max(edges[curr].x));
            } else {
                if is_left {
                    left = edges[curr].x.max(left_clip);
                    left_dy = edges[curr].dy;
                    left_edge = curr;
                }
                edges[curr].step(next_y, shift);
            }
            let next = edges[curr].next;
            while edges[curr].lower_y <= next_y {
                if !curves.update(edges, curr, true, b.work)? {
                    break;
                }
            }
            if edges[curr].lower_y <= next_y {
                edge::remove(edges, curr);
            } else {
                update_y(edges[curr].lower_y, next_y, &mut next_next);
                let new_x = edges[curr].x;
                if new_x < prev_x {
                    let p = backward(edges, edges[curr].prev, new_x, b)?;
                    if edges[p].next != curr {
                        edge::remove(edges, curr);
                        edge::insert_after(edges, curr, p);
                    }
                } else {
                    prev_x = new_x;
                }
                if !skip_intersect {
                    intersection(edges, curr, next_y, &mut next_next);
                }
            }
            curr = next;
        }
        if inside {
            let no_real =
                full == 255 && close_edges(edges, edges[left_edge].prev, left_edge, next_y);
            b.trapezoid(
                y >> 16,
                left,
                right_clip,
                left_clip.max(edges[left_edge].x),
                right_clip,
                left_dy,
                0,
                full,
                no_real,
            )?;
        }
        y = next_y;
        if y >= stop * ONE {
            break;
        }
        insert_new(edges, curr, y, &mut next_next, b)?;
    }
    Ok(())
}
fn smooth_pair<C: CurveOps>(
    edges: &[Edge],
    left: usize,
    right: usize,
    mut curr: usize,
    stop: i32,
    curves: &C,
) -> bool {
    if edges[curr].upper_y >= stop * ONE {
        return false;
    }
    if edges[left].lower_y + ONE < edges[right].lower_y {
        return curves.smooth(edges, left, curr);
    }
    if edges[left].lower_y > edges[right].lower_y + ONE {
        return curves.smooth(edges, right, curr);
    }
    let mut next = edges[curr].next;
    if edges[next].upper_y >= stop * ONE {
        return false;
    }
    if edges[next].upper_x < edges[curr].upper_x {
        std::mem::swap(&mut curr, &mut next);
    }
    curves.smooth(edges, left, curr) && curves.smooth(edges, right, next)
}
#[allow(clippy::too_many_arguments)]
pub(super) fn convex(
    edges: &mut [Edge],
    b: &mut Blitter<'_>,
    _start: i32,
    stop: i32,
    left_bound: i32,
    right_bound: i32,
) -> Result<(), Error> {
    convex_with(
        edges,
        b,
        _start,
        stop,
        left_bound,
        right_bound,
        &mut LineOnly,
    )
}
#[allow(clippy::too_many_arguments)]
pub(super) fn convex_with<C: CurveOps>(
    edges: &mut [Edge],
    b: &mut Blitter<'_>,
    _start: i32,
    stop: i32,
    left_bound: i32,
    right_bound: i32,
    curves: &mut C,
) -> Result<(), Error> {
    let head = edges.len() - 2;
    let mut left_e = edges[head].next;
    let mut right_e = edges[left_e].next;
    let mut curr = edges[right_e].next;
    let mut y = edges[left_e].upper_y.max(edges[right_e].upper_y);
    loop {
        b.work.take(1)?;
        while edges[left_e].lower_y <= y || edges[right_e].lower_y <= y {
            while edges[left_e].lower_y <= y {
                b.work.take(1)?;
                if !curves.update(edges, left_e, false, b.work)? {
                    if edges[curr].upper_y >> 16 >= stop {
                        return Ok(());
                    }
                    left_e = curr;
                    curr = edges[curr].next;
                }
            }
            while edges[right_e].lower_y <= y {
                b.work.take(1)?;
                if !curves.update(edges, right_e, false, b.work)? {
                    if edges[curr].upper_y >> 16 >= stop {
                        return Ok(());
                    }
                    right_e = curr;
                    curr = edges[curr].next;
                }
            }
            y = y.max(edges[left_e].upper_y).max(edges[right_e].upper_y);
        }
        if y >> 16 >= stop {
            break;
        }
        edges[left_e].go(y);
        edges[right_e].go(y);
        if edges[left_e].x > edges[right_e].x
            || (edges[left_e].x == edges[right_e].x && edges[left_e].dx > edges[right_e].dx)
        {
            std::mem::swap(&mut left_e, &mut right_e);
        }
        let mut bottom = edges[left_e].lower_y.min(edges[right_e].lower_y);
        if smooth_pair(edges, left_e, right_e, curr, stop, curves) {
            bottom = ceil_fixed(bottom);
        }
        bottom = bottom.min(stop * ONE);
        let mut left = edges[left_e].x.clamp(left_bound, right_bound);
        let dl = edges[left_e].dx;
        let mut right = edges[right_e].x.clamp(left_bound, right_bound);
        let dr = edges[right_e].dx;
        if dl | dr == 0 {
            let (full_left, full_right) = (ceil(left), right >> 16);
            let (pl, pr) = (full_left * ONE - left, right - full_right * ONE);
            let (full_top, full_bot) = (ceil(y), bottom >> 16);
            let (mut pt, mut pb) = (full_top * ONE - y, bottom - full_bot * ONE);
            if full_top > full_bot {
                pt -= ONE - pb;
                pb = 0;
            }
            if full_right >= full_left {
                if pt > 0 {
                    if pl > 0 {
                        b.add(full_left - 1, full_top - 1, fixed_alpha(mul(pt, pl)))?;
                    }
                    b.add_span(
                        full_left,
                        full_top - 1,
                        full_right - full_left,
                        fixed_alpha(pt),
                    )?;
                    if pr > 0 {
                        b.add(full_right, full_top - 1, fixed_alpha(mul(pt, pr)))?;
                    }
                }
                if full_bot > full_top
                    && (full_right > full_left || fixed_alpha(pl) > 0 || fixed_alpha(pr) > 0)
                {
                    b.anti_rect(
                        full_left - 1,
                        full_top,
                        full_right - full_left,
                        full_bot - full_top,
                        fixed_alpha(pl),
                        fixed_alpha(pr),
                    )?;
                }
                if pb > 0 {
                    if pl > 0 {
                        b.add(full_left - 1, full_bot, fixed_alpha(mul(pb, pl)))?;
                    }
                    b.add_span(full_left, full_bot, full_right - full_left, fixed_alpha(pb))?;
                    if pr > 0 {
                        b.add(full_right, full_bot, fixed_alpha(mul(pb, pr)))?;
                    }
                }
            } else {
                let width = right - left;
                if width > 0 {
                    if pt > 0 {
                        b.add_span(full_left - 1, full_top - 1, 1, fixed_alpha(mul(pt, width)))?;
                    }
                    if full_bot > full_top {
                        b.real_v(
                            full_left - 1,
                            full_top,
                            full_bot - full_top,
                            fixed_alpha(width),
                        )?;
                    }
                    if pb > 0 {
                        b.add_span(full_left - 1, full_bot, 1, fixed_alpha(mul(pb, width)))?;
                    }
                }
            }
            y = bottom;
        } else {
            let snap_digit = ONE >> 4;
            let snap_half = snap_digit >> 1;
            let snap_mask = !(snap_digit - 1);
            left += snap_half;
            right += snap_half;
            let min_x = left_bound + snap_half;
            let max_x = right_bound + snap_half;
            let mut count = ceil(bottom) - (y >> 16);
            if count > 1 {
                if y & 65535 != 0 {
                    count -= 1;
                    let next_y = ceil_fixed(y + 1);
                    let dy = next_y - y;
                    let nl = left.saturating_add(mul(dl, dy)).clamp(min_x, max_x);
                    let nr = right.saturating_add(mul(dr, dy)).clamp(min_x, max_x);
                    b.trapezoid(
                        y >> 16,
                        left & snap_mask,
                        right & snap_mask,
                        nl & snap_mask,
                        nr & snap_mask,
                        edges[left_e].dy,
                        edges[right_e].dy,
                        partial(255, dy),
                        false,
                    )?;
                    left = nl;
                    right = nr;
                    y = next_y;
                }
                while count > 1 {
                    b.work.take(1)?;
                    count -= 1;
                    let next_y = y + ONE;
                    let nl = left.saturating_add(dl).clamp(min_x, max_x);
                    let nr = right.saturating_add(dr).clamp(min_x, max_x);
                    b.trapezoid(
                        y >> 16,
                        left & snap_mask,
                        right & snap_mask,
                        nl & snap_mask,
                        nr & snap_mask,
                        edges[left_e].dy,
                        edges[right_e].dy,
                        255,
                        false,
                    )?;
                    left = nl;
                    right = nr;
                    y = next_y;
                }
            }
            let dy = bottom - y;
            let nl = left.saturating_add(mul(dl, dy)).clamp(min_x, max_x);
            let nr = right.saturating_add(mul(dr, dy)).clamp(min_x, max_x);
            b.trapezoid(
                y >> 16,
                left & snap_mask,
                right & snap_mask,
                nl & snap_mask,
                nr & snap_mask,
                edges[left_e].dy,
                edges[right_e].dy,
                partial(255, dy),
                false,
            )?;
            left = nl - snap_half;
            right = nr - snap_half;
            y = bottom;
        }
        edges[left_e].x = left;
        edges[right_e].x = right;
        edges[left_e].y = y;
        edges[right_e].y = y;
    }
    Ok(())
}
