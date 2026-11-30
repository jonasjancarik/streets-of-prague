// Copyright 2006 The Android Open Source Project.
// Pinned SkAnalyticQuadraticEdge and configured fixed helpers, BSD:
// rust/third_party/skia/LICENSE. Private, not wired to Edge/scan yet.
use super::{Error, Point};
const ONE: i32 = 65536;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) struct Segment {
    pub x: i32,
    pub dx: i32,
    pub upper_x: i32,
    pub y: i32,
    pub upper_y: i32,
    pub lower_y: i32,
    pub dy: i32,
    pub winding: i32,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) struct QuadState {
    pub qx: i32,
    pub qy: i32,
    pub qdx: i32,
    pub qdy: i32,
    pub qddx: i32,
    pub qddy: i32,
    pub last_x: i32,
    pub last_y: i32,
    pub snapped_x: i32,
    pub snapped_y: i32,
    pub count: u8,
    pub shift: u8,
    // Original source type survives count==0; combineVertical must not treat
    // the final segment of a quadratic as an originally authored line.
    pub original_quad: bool,
}
const _: () = assert!(std::mem::size_of::<QuadState>() == 44);

fn snap(y: i32) -> i32 {
    ((y as u32).wrapping_add(8192) >> 14 << 14) as i32
}
fn mul(a: i32, b: i32) -> i32 {
    ((i64::from(a) * i64::from(b)) >> 16) as i32
}
fn inverse(x: i32) -> i32 {
    // The source table includes an explicit zero entry.
    if x == 0 { 0 } else { 4_194_304 / x }
}
fn div(a: i32, b: i32) -> i32 {
    if b.wrapping_abs() >= 8 && b.wrapping_abs() < 1024 && a.wrapping_abs() < 4096 {
        a.wrapping_mul(inverse(b)) >> 6
    } else {
        (i64::from(a) * i64::from(ONE) / i64::from(b))
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    }
}
fn distance(dx: i32, dy: i32) -> i32 {
    let dx = dx.wrapping_abs();
    let dy = dy.wrapping_abs();
    if dx > dy {
        dx.wrapping_add(dy >> 1)
    } else {
        dy.wrapping_add(dx >> 1)
    }
}
fn update_line(
    edge: &mut Segment,
    mut x0: i32,
    mut y0: i32,
    mut x1: i32,
    mut y1: i32,
    slope: i32,
) -> bool {
    if y0 > y1 {
        std::mem::swap(&mut x0, &mut x1);
        std::mem::swap(&mut y0, &mut y1);
        edge.winding = -edge.winding;
    }
    let dx = x1.wrapping_sub(x0) >> 10;
    let dy = y1.wrapping_sub(y0) >> 10;
    if dy == 0 {
        return false;
    }
    let abs_slope = (slope >> 10).wrapping_abs();
    edge.x = x0;
    edge.dx = slope;
    edge.upper_x = x0;
    edge.y = y0;
    edge.upper_y = y0;
    edge.lower_y = y1;
    edge.dy = if dx == 0 || slope == 0 {
        i32::MAX
    } else if abs_slope < 1024 {
        inverse(abs_slope)
    } else {
        div(dy, dx).wrapping_abs()
    };
    true
}

#[cfg(test)]
impl Segment {
    pub fn go(&mut self, y: i32) {
        if y == self.y.wrapping_add(ONE) {
            self.x = self.x.saturating_add(self.dx);
            self.y = y;
        } else if y != self.y {
            self.x = (i64::from(self.upper_x)
                + ((i64::from(self.dx) * i64::from(y.wrapping_sub(self.upper_y))) >> 16))
                .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
            self.y = y;
        }
    }
}

impl QuadState {
    pub fn setup(
        points: [Point; 3],
        work: &mut impl FnMut(usize) -> Result<(), Error>,
    ) -> Result<Option<(Segment, Self)>, Error> {
        work(1)?;
        if points.iter().flatten().any(|v| !v.is_finite()) {
            return Err(Error::Invalid);
        }
        // Quadratic setup follows source clipping to the bounded canvas. This
        // private scalar admission prevents float->int and coefficient overflow
        // outside the intended future 4096px canvas domain.
        if points.iter().flatten().any(|v| v.abs() > 8192.0) {
            return Err(Error::Limit);
        }
        let [[mut x0, mut y0], [x1, y1], [mut x2, mut y2]] =
            points.map(|p| p.map(|v| (v * 256.0) as i32));
        // Source conic float operations can drift a control by less than one
        // FDot6 quantum outside the original oval bound. Validate the actual
        // source integer conversion; do not insert a float clamp/epsilon.
        if [x0, y0, x1, y1, x2, y2]
            .iter()
            .any(|v| *v < 0 || *v > 4096 * 256)
        {
            return Err(Error::Limit);
        }
        let mut edge = Segment {
            winding: 1,
            ..Segment::default()
        };
        if y0 > y2 {
            std::mem::swap(&mut x0, &mut x2);
            std::mem::swap(&mut y0, &mut y2);
            edge.winding = -1;
        }
        if y0 > y1 || y1 > y2 {
            return Err(Error::Invalid);
        }
        if (y0 + 32) >> 6 == (y2 + 32) >> 6 {
            return Ok(None);
        }
        let dx = (x1.wrapping_shl(1).wrapping_sub(x0).wrapping_sub(x2)) >> 2;
        let dy = (y1.wrapping_shl(1).wrapping_sub(y0).wrapping_sub(y2)) >> 2;
        let dist = distance(dx, dy).wrapping_add(16) >> 5;
        let shift = ((32 - dist.leading_zeros()) >> 1).clamp(1, 6);
        let a = x0
            .wrapping_sub(x1)
            .wrapping_sub(x1)
            .wrapping_add(x2)
            .wrapping_shl(9);
        let b = x1.wrapping_sub(x0).wrapping_shl(10);
        let qdx = b.wrapping_add(a >> shift) >> 2;
        let qddx = (a >> (shift - 1)) >> 2;
        let a = y0
            .wrapping_sub(y1)
            .wrapping_sub(y1)
            .wrapping_add(y2)
            .wrapping_shl(9);
        let b = y1.wrapping_sub(y0).wrapping_shl(10);
        let qdy = b.wrapping_add(a >> shift) >> 2;
        let qddy = (a >> (shift - 1)) >> 2;
        let qx = x0.wrapping_shl(10) >> 2;
        let qy = snap(y0.wrapping_shl(10) >> 2);
        let mut state = Self {
            qx,
            qy,
            qdx,
            qdy,
            qddx,
            qddy,
            last_x: x2.wrapping_shl(10) >> 2,
            last_y: snap(y2.wrapping_shl(10) >> 2),
            snapped_x: qx,
            snapped_y: qy,
            count: (1 << shift) as u8,
            shift: (shift - 1) as u8,
            original_quad: true,
        };
        if state.update(&mut edge, work)? {
            Ok(Some((edge, state)))
        } else {
            Ok(None)
        }
    }

    /// Source generic walker calls this after advancing the current segment;
    /// convex update deliberately does not call it.
    pub fn keep_continuous(&mut self, edge: &Segment) {
        self.snapped_x = edge.x;
        self.snapped_y = edge.y;
    }

    pub fn smooth(&self) -> bool {
        self.count > 0
            && self.qdx.wrapping_abs() >> 1 >= self.qddx.wrapping_abs()
            && self.qdy.wrapping_abs() >> 1 >= self.qddy.wrapping_abs()
            && self.qdy.wrapping_sub(self.qddy) >> self.shift >= ONE
    }

    pub fn update(
        &mut self,
        edge: &mut Segment,
        work: &mut impl FnMut(usize) -> Result<(), Error>,
    ) -> Result<bool, Error> {
        if self.count == 0 {
            return Ok(false);
        }
        let (mut oldx, mut oldy, mut dx, mut dy) = (self.qx, self.qy, self.qdx, self.qdy);
        let mut count = self.count;
        let (newx, newy, snapped_x, snapped_y, success) = loop {
            work(1)?;
            count -= 1;
            let (newx, newy, new_snap_x, new_snap_y, slope) = if count > 0 {
                let newx = oldx.wrapping_add(dx >> self.shift);
                let newy = oldy.wrapping_add(dy >> self.shift);
                let (new_snap_x, new_snap_y, slope) = if (dy >> self.shift).wrapping_abs()
                    >= ONE * 2
                    && (i64::from(dy.wrapping_abs()) << 6) > i64::from(dx.wrapping_abs())
                {
                    let diff_y = newy.wrapping_sub(self.snapped_y) >> 10;
                    let slope = if diff_y != 0 {
                        div(newx.wrapping_sub(self.snapped_x) >> 10, diff_y)
                    } else {
                        i32::MAX
                    };
                    let snap_y = self.last_y.min(newy.wrapping_add(32768) & !65535);
                    (
                        newx.wrapping_sub(mul(slope, newy.wrapping_sub(snap_y))),
                        snap_y,
                        slope,
                    )
                } else {
                    let snap_y = self.last_y.min(snap(newy));
                    let diff_y = snap_y.wrapping_sub(self.snapped_y) >> 10;
                    let slope = if diff_y != 0 {
                        div(newx.wrapping_sub(self.snapped_x) >> 10, diff_y)
                    } else {
                        i32::MAX
                    };
                    (newx, snap_y, slope)
                };
                dx = dx.wrapping_add(self.qddx);
                dy = dy.wrapping_add(self.qddy);
                (newx, newy, new_snap_x, new_snap_y, slope)
            } else {
                let diff_y = self.last_y.wrapping_sub(self.snapped_y) >> 10;
                let slope = if diff_y != 0 {
                    div(self.last_x.wrapping_sub(self.snapped_x) >> 10, diff_y)
                } else {
                    i32::MAX
                };
                (self.last_x, self.last_y, self.last_x, self.last_y, slope)
            };
            let success = slope < i32::MAX
                && update_line(
                    edge,
                    self.snapped_x,
                    self.snapped_y,
                    new_snap_x,
                    new_snap_y,
                    slope,
                );
            if count == 0 || success {
                break (newx, newy, new_snap_x, new_snap_y, success);
            }
            oldx = newx;
            oldy = newy;
        };
        self.qx = newx;
        self.qy = newy;
        self.qdx = dx;
        self.qdy = dy;
        self.snapped_x = snapped_x;
        self.snapped_y = snapped_y;
        self.count = count;
        Ok(success)
    }
}
