// Copyright 2006 The Android Open Source Project; Copyright 2011 Google Inc.
// Copyright 2025 Google LLC.
// Pinned SkPathPriv::Convexicator/IsRectContour and SkBlitter rectangle fast path.
// BSD license: rust/third_party/skia/LICENSE.
use super::{Error, Point, Polygon, Work, blit::Blitter};
pub(super) fn bounds(p: &Polygon) -> [f32; 4] {
    let mut b = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for v in p.iter().flatten() {
        b[0] = b[0].min(v[0]);
        b[1] = b[1].min(v[1]);
        b[2] = b[2].max(v[0]);
        b[3] = b[3].max(v[1]);
    }
    b
}
fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
#[derive(Default)]
struct Convex {
    first: Point,
    last: Point,
    first_vec: Point,
    last_vec: Point,
    expected: i8,
    reversals: u32,
}
impl Convex {
    fn vector(&mut self, v: Point) -> bool {
        let cross = self.last_vec[0] * v[1] - self.last_vec[1] * v[0];
        if !cross.is_finite() {
            return false;
        }
        if cross == 0. {
            if self.last_vec[0] * v[0] + self.last_vec[1] * v[1] < 0. {
                self.last_vec = v;
                self.reversals += 1;
                return self.reversals < 3;
            }
        } else {
            let direction = if cross > 0. { 1 } else { -1 };
            if self.expected == 0 {
                self.expected = direction;
            } else if direction != self.expected {
                return false;
            }
            self.last_vec = v;
        }
        true
    }
    fn add(&mut self, p: Point) -> bool {
        if self.last == p {
            return true;
        }
        let v = sub(p, self.last);
        if self.first == self.last && self.expected == 0 && self.last_vec == [0., 0.] {
            self.last_vec = v;
            self.first_vec = v;
        } else if !self.vector(v) {
            return false;
        }
        self.last = p;
        true
    }
}
pub(super) fn convex(polygon: &Polygon, work: &mut Work) -> Result<bool, Error> {
    let mut rings = polygon.iter().filter(|r| !r.is_empty());
    let Some(r) = rings.next() else {
        return Ok(true);
    };
    if rings.next().is_some() {
        return Ok(false);
    }
    // IsConcaveBySign uses x<0/y<0 (zero belongs to the positive group).
    if r.len() > 3 {
        let mut changes = [0, 0];
        let mut last_sign = [2, 2];
        let mut current = r[0];
        for p in r.iter().skip(1).chain(std::iter::once(&r[0])) {
            work.take(1)?;
            let v = sub(*p, current);
            if v != [0., 0.] {
                for axis in 0..2 {
                    let sign = (v[axis] < 0.) as i32;
                    changes[axis] += (sign != last_sign[axis]) as i32;
                    last_sign[axis] = sign;
                    if changes[axis] > 3 {
                        return Ok(false);
                    }
                }
            }
            current = *p;
        }
    }
    let mut c = Convex {
        first: r[0],
        last: r[0],
        ..Convex::default()
    };
    for p in r.iter().skip(1).chain(std::iter::once(&r[0])) {
        work.take(1)?;
        if !c.add(*p) {
            return Ok(false);
        }
    }
    Ok(c.vector(c.first_vec) && c.reversals < 3)
}
pub(super) fn rectangle(
    polygon: &[super::Ring],
    work: &mut Work,
) -> Result<Option<[f32; 4]>, Error> {
    let mut rings = polygon.iter().filter(|r| !r.is_empty());
    let Some(r) = rings.next() else {
        return Ok(None);
    };
    if rings.next().is_some() || r.len() < 4 {
        return Ok(None);
    }
    // Source closed line-only IsRectContour, including collinear/duplicate points.
    let mut directions = [-1i32; 5];
    let mut corners = 0usize;
    let mut start = r[0];
    let mut first_corner = [0., 0.];
    let mut third_corner = [0., 0.];
    for (i, end) in r.iter().skip(1).chain(std::iter::once(&r[0])).enumerate() {
        work.take(1)?;
        let delta = sub(*end, start);
        if delta[0] != 0. && delta[1] != 0. {
            return Ok(None);
        }
        if start == *end {
            continue;
        }
        let direction = (delta[0] != 0.) as i32 | (((delta[0] > 0. || delta[1] > 0.) as i32) << 1);
        let closing = i == r.len() - 1;
        if corners == 0 {
            directions[0] = direction;
            corners = 1;
            start = *end;
            continue;
        }
        if closing && direction == directions[0] {
            break;
        }
        if directions[corners - 1] == direction {
            if corners == 3 && !closing {
                third_corner = *end;
            }
            start = *end;
            continue;
        }
        directions[corners] = direction;
        corners += 1;
        match corners {
            2 => first_corner = start,
            3 => {
                if directions[0] ^ directions[2] != 2 {
                    return Ok(None);
                }
                third_corner = *end;
            }
            4 => {
                if directions[1] ^ directions[3] != 2 {
                    return Ok(None);
                }
            }
            _ => return Ok(None),
        }
        start = *end;
    }
    let delta = sub(r[0], *r.last().unwrap());
    if !(3..=4).contains(&corners) || (delta[0] != 0. && delta[1] != 0.) {
        return Ok(None);
    }
    Ok(Some([
        first_corner[0].min(third_corner[0]),
        first_corner[1].min(third_corner[1]),
        first_corner[0].max(third_corner[0]),
        first_corner[1].max(third_corner[1]),
    ]))
}
pub(super) fn fat_rect(polygon: &Polygon, b: &mut Blitter<'_>) -> Result<bool, Error> {
    let Some(mut rect) = rectangle(polygon, b.work)? else {
        return Ok(false);
    };
    rect[0] = rect[0].max(0.);
    rect[1] = rect[1].max(0.);
    rect[2] = rect[2].min(b.width as f32);
    rect[3] = rect[3].min(b.height as f32);
    if rect[0] >= rect[2] || rect[1] >= rect[3] {
        return Ok(true);
    }
    let ir = [
        rect[0].floor() as i32,
        rect[1].floor() as i32,
        rect[2].ceil() as i32,
        rect[3].ceil() as i32,
    ];
    let w = ir[2] - ir[0];
    let h = ir[3] - ir[1];
    if w < 3 {
        return Ok(false);
    }
    if h == 0 {
        return Ok(true);
    }
    let alpha = |f: f32| {
        let a = (f * 255.) as u8;
        if a > 247 {
            255
        } else if a < 8 {
            0
        } else {
            a
        }
    };
    let left = ir[0] as f32 + 1. - rect[0];
    let right = rect[2] - (ir[2] - 1) as f32;
    let top = if h == 1 {
        rect[3] - rect[1]
    } else {
        ir[1] as f32 + 1. - rect[1]
    };
    let bot = rect[3] - (ir[3] - 1) as f32;
    for i in 0..w {
        let f = if i == 0 {
            left * top
        } else if i == w - 1 {
            right * top
        } else {
            top
        };
        b.direct(ir[0] + i, ir[1], alpha(f))?;
    }
    for y in ir[1] + 1..ir[3] - 1 {
        for i in 0..w {
            let a = if i == 0 {
                alpha(left)
            } else if i == w - 1 {
                alpha(right)
            } else {
                255
            };
            b.direct(ir[0] + i, y, a)?;
        }
    }
    if h > 1 {
        for i in 0..w {
            let f = if i == 0 {
                left * bot
            } else if i == w - 1 {
                right * bot
            } else {
                bot
            };
            b.direct(ir[0] + i, ir[3] - 1, alpha(f))?;
        }
    }
    Ok(true)
}
