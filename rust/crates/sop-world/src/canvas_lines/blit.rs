// Copyright 2006, 2016 The Android Open Source Project.
// Copyright 2015 Google Inc.
// Pinned SkScan_AAAPath/SkBlitter/SkColorData arithmetic; BSD license in rust/third_party/skia.
use super::{
    Error, Output, Paint, Work,
    edge::{ONE, ceil, mul, round},
};
pub(super) fn partial(a: u8, height: i32) -> u8 {
    round(a as i32 * height) as u8
}
fn scaled(a: u8, full: u8) -> u8 {
    ((a as u32 * full as u32) >> 8) as u8
}
pub(super) fn fixed_alpha(f: i32) -> u8 {
    partial(255, f)
}
fn trap(a: i32, b: i32) -> u8 {
    (((a + b) / 2) >> 8) as u8
}
fn triangle(a: i32, b: i32) -> u8 {
    (((a >> 11).wrapping_mul(a >> 11).wrapping_mul(b >> 11)) >> 8) as u8
}
pub(super) struct Blitter<'a> {
    pub width: i32,
    pub height: i32,
    /// Clipped integer path bounds used by the additive alpha store. Direct
    /// real-blitter writes can drift outside it and use the Canvas clip instead.
    pub dirty: [usize; 4],
    pub output: &'a mut [u8],
    pub alpha: &'a mut [u8],
    pub row: &'a mut [u8],
    pub temp: &'a mut [u8],
    pub small: bool,
    pub clipped: bool,
    pub mode: Output,
    pub work: &'a mut Work,
}
impl Blitter<'_> {
    fn coverage_index(&self, x: i32, y: i32, a: u8) -> Result<Option<usize>, Error> {
        let index = self.index(x, y);
        if a != 0 && index.is_some() {
            let [left, top, right, bottom] = self.dirty;
            if !self.small && (x < left as i32 || x >= right as i32) {
                // Pinned RunBased/SafeRLEAdditiveBlitter checks scalar writes
                // against fLeft/fWidth and clips array/span writes to that IR.
                return Ok(None);
            }
            if x < left as i32 || x >= right as i32 || y < top as i32 || y >= bottom as i32 {
                // Small-mask and vertical walker bounds remain checked. No
                // unqualified coverage is dropped to satisfy the dirty region.
                return Err(Error::Invalid);
            }
        }
        Ok(index)
    }
    fn index(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && x < self.width && y >= 0 && y < self.height)
            .then_some((y as i64 * self.width as i64 + x as i64) as usize)
    }
    pub fn clear(&mut self) -> Result<(), Error> {
        let [left, top, right, bottom] = self.dirty;
        self.work.take((right - left) * (bottom - top))?;
        for y in top..bottom {
            self.alpha[y * self.width as usize + left..y * self.width as usize + right].fill(0);
        }
        Ok(())
    }
    pub fn finish(&mut self) -> Result<(), Error> {
        let [left, top, right, bottom] = self.dirty;
        self.work.take((right - left) * (bottom - top))?;
        let threshold = if self.small { 1 } else { 8 };
        for y in top..bottom {
            let row = y * self.width as usize;
            for (a, out) in self.alpha[row + left..row + right]
                .iter()
                .zip(self.output[row + left..row + right].iter_mut())
            {
                if *a >= threshold {
                    let a = if !self.small && *a > 247 { 255 } else { *a };
                    Self::ordinary(self.mode, out, a);
                }
            }
        }
        Ok(())
    }
    pub fn direct(&mut self, x: i32, y: i32, a: u8) -> Result<(), Error> {
        self.work.take(1)?;
        if a != 0
            && let Some(i) = self.index(x, y)
        {
            Self::ordinary(self.mode, &mut self.output[i], a);
        }
        Ok(())
    }
    fn ordinary(mode: Output, dst: &mut u8, a: u8) {
        match mode {
            Output::Mask => {
                if a != 0 {
                    *dst = 255;
                }
            }
            Output::Opaque(paint) => {
                // Pinned Color32/blitV/AntiH and Sk4px A8 mask use separate
                // truncations: src*(a+1)/256 + dst*(256-a)/256. This is not
                // interpolation with one division, nor rounded division by255.
                let source = match paint {
                    Paint::Black => 0,
                    Paint::White => a as u32,
                    Paint::Red(red) => (red as u32 * (a as u32 + 1)) >> 8,
                };
                *dst = (source + ((*dst as u32 * (256 - a as u32)) >> 8)) as u8;
            }
        }
    }
    fn h2(&mut self, x: i32, y: i32, a: u8) -> Result<(), Error> {
        self.work.take(1)?;
        if let Some(i) = self.index(x, y) {
            match self.mode {
                Output::Mask => {
                    if ((255u32 * (a as u32 + (a as u32 >> 7))) >> 8) != 0 {
                        self.output[i] = 255;
                    }
                }
                Output::Opaque(Paint::Black | Paint::Red(0)) => {
                    Self::ordinary(self.mode, &mut self.output[i], a)
                }
                Output::Opaque(paint) => {
                    let red = match paint {
                        Paint::White => 255,
                        Paint::Red(red) => red as u32,
                        Paint::Black => unreachable!(),
                    };
                    let scale = a as u32 + (a as u32 >> 7);
                    self.output[i] =
                        ((red * scale + self.output[i] as u32 * (256 - scale)) >> 8) as u8;
                }
            }
        }
        Ok(())
    }
    pub fn add(&mut self, x: i32, y: i32, a: u8) -> Result<(), Error> {
        self.work.take(1)?;
        if let Some(i) = self.coverage_index(x, y, a)? {
            self.alpha[i] = self.alpha[i].saturating_add(a);
        }
        Ok(())
    }
    fn set(&mut self, x: i32, y: i32, a: u8) -> Result<(), Error> {
        self.work.take(1)?;
        if let Some(i) = self.coverage_index(x, y, a)? {
            self.alpha[i] = a;
        }
        Ok(())
    }
    pub fn add_span(&mut self, x: i32, y: i32, n: i32, a: u8) -> Result<(), Error> {
        for i in 0..n {
            self.add(x + i, y, a)?;
        }
        Ok(())
    }
    pub fn real_v(&mut self, x: i32, y: i32, n: i32, a: u8) -> Result<(), Error> {
        if a == 0 {
            return Ok(());
        }
        for j in 0..n {
            if self.small {
                self.set(x, y + j, a)?;
            } else {
                self.direct(x, y + j, a)?;
            }
        }
        Ok(())
    }
    pub fn real_h(&mut self, x: i32, y: i32, n: i32) -> Result<(), Error> {
        for i in 0..n {
            if self.small {
                self.set(x + i, y, 255)?;
            } else {
                self.direct(x + i, y, 255)?;
            }
        }
        Ok(())
    }
    pub fn anti_rect(&mut self, x: i32, y: i32, w: i32, h: i32, a: u8, b: u8) -> Result<(), Error> {
        self.real_v(x, y, h, a)?;
        self.real_v(x + w + 1, y, h, b)?;
        for j in 0..h {
            self.real_h(x + 1, y + j, w)?;
        }
        Ok(())
    }
    fn single(&mut self, x: i32, y: i32, a: u8, full: u8, no_real: bool) -> Result<(), Error> {
        if self.small {
            if full == 255 && !no_real {
                self.set(x, y, a)
            } else {
                self.add(x, y, scaled(a, full))
            }
        } else if full == 255 && !no_real {
            self.real_v(x, y, 1, a)
        } else {
            self.add(x, y, scaled(a, full))
        }
    }
    fn two(&mut self, x: i32, y: i32, a: u8, b: u8, full: u8, no_real: bool) -> Result<(), Error> {
        if !self.small && full == 255 && !no_real {
            // SkRectClipBlitter does not override blitAntiH2: the base
            // implementation dispatches ordinary blitAntiH, preserving alpha1.
            if self.clipped {
                self.direct(x, y, a)?;
                return self.direct(x + 1, y, b);
            }
            // Opaque_Blitter::blitAntiH2 uses SkFastFourByteInterp, a+(a>>7),
            // unlike ordinary blitV/AntiH's a+1. White alpha1 truncates to0.
            self.h2(x, y, a)?;
            self.h2(x + 1, y, b)
        } else {
            self.add(x, y, a)?;
            self.add(x + 1, y, b)
        }
    }
    fn full(&mut self, x: i32, y: i32, n: i32, full: u8, no_real: bool) -> Result<(), Error> {
        if !self.small && full == 255 && !no_real {
            self.real_h(x, y, n)
        } else {
            self.add_span(x, y, n, full)
        }
    }
    fn above(&mut self, offset: usize, l: i32, r: i32, dy: i32, full: u8) -> Result<(), Error> {
        let end = ceil(r);
        self.work.take(end.max(0) as usize)?;
        if end == 0 {
            return Ok(());
        }
        if end == 1 {
            self.temp[offset] = scaled((((end << 17) - l - r) >> 9) as u8, full);
        } else {
            let first = ONE - l;
            let last = r - ((end - 1) << 16);
            let first_h = mul(first, dy);
            self.temp[offset] = (mul(first, first_h) >> 9) as u8;
            let mut a = first_h.saturating_add(dy >> 1);
            for i in 1..end - 1 {
                self.temp[offset + i as usize] = (a >> 8) as u8;
                a = a.saturating_add(dy);
            }
            self.temp[offset + end as usize - 1] = full.wrapping_sub(triangle(last, dy));
        }
        Ok(())
    }
    fn below(&mut self, offset: usize, l: i32, r: i32, dy: i32, full: u8) -> Result<(), Error> {
        let end = ceil(r);
        self.work.take(end.max(0) as usize)?;
        if end == 0 {
            return Ok(());
        }
        if end == 1 {
            self.temp[offset] = scaled(trap(l, r), full);
        } else {
            let first = ONE - l;
            let last = r - ((end - 1) << 16);
            let last_h = mul(last, dy);
            self.temp[offset + end as usize - 1] = (mul(last, last_h) >> 9) as u8;
            let mut a = last_h.saturating_add(dy >> 1);
            for i in (1..end - 1).rev() {
                self.temp[offset + i as usize] = (a >> 8) as u8;
                a = a.saturating_add(dy);
            }
            self.temp[offset] = full.wrapping_sub(triangle(first, dy));
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn aaa(
        &mut self,
        y: i32,
        ul: i32,
        ur: i32,
        ll: i32,
        lr: i32,
        ldy: i32,
        rdy: i32,
        full: u8,
        no_real: bool,
    ) -> Result<(), Error> {
        let left = ul >> 16;
        let right = ceil(lr);
        let n = right - left;
        if n <= 0 {
            return Ok(());
        }
        if n == 1 {
            return self.single(left, y, trap(ur - ul, lr - ll), full, no_real);
        }
        if n as usize > self.row.len() {
            return Err(Error::Invalid);
        }
        self.work.take(n as usize)?;
        self.row[..n as usize].fill(full);
        let (upper_l, lower_l, upper_r, lower_r) = (ul >> 16, ceil(ll), ur >> 16, ceil(lr));
        if upper_l + 2 == lower_l {
            let first = (upper_l + 1) * ONE - ul;
            let second = ll - ul - first;
            let a = full.wrapping_sub(triangle(first, ldy));
            let b = triangle(second, ldy);
            self.row[0] = self.row[0].saturating_sub(a);
            self.row[1] = self.row[1].saturating_sub(b);
        } else {
            self.below(
                (upper_l - left) as usize,
                ul - upper_l * ONE,
                ll - upper_l * ONE,
                ldy,
                full,
            )?;
            for i in upper_l..lower_l {
                self.work.take(1)?;
                self.row[(i - left) as usize] =
                    self.row[(i - left) as usize].saturating_sub(self.temp[(i - left) as usize]);
            }
        }
        if upper_r + 2 == lower_r {
            let first = (upper_r + 1) * ONE - ur;
            let second = lr - ur - first;
            let a = triangle(first, rdy);
            let b = full.wrapping_sub(triangle(second, rdy));
            self.row[n as usize - 2] = self.row[n as usize - 2].saturating_sub(a);
            self.row[n as usize - 1] = self.row[n as usize - 1].saturating_sub(b);
        } else {
            self.above(
                (upper_r - left) as usize,
                ur - upper_r * ONE,
                lr - upper_r * ONE,
                rdy,
                full,
            )?;
            for i in upper_r..lower_r {
                self.work.take(1)?;
                self.row[(i - left) as usize] =
                    self.row[(i - left) as usize].saturating_sub(self.temp[(i - left) as usize]);
            }
        }
        for i in 0..n {
            let a = self.row[i as usize];
            if !self.small && full == 255 && !no_real {
                self.direct(left + i, y, a)?;
            } else {
                self.add(left + i, y, a)?;
            }
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn trapezoid(
        &mut self,
        y: i32,
        mut ul: i32,
        mut ur: i32,
        mut ll: i32,
        mut lr: i32,
        ldy: i32,
        rdy: i32,
        full: u8,
        no_real: bool,
    ) -> Result<(), Error> {
        self.work.take(1)?;
        if ul > ur {
            return Ok(());
        }
        if ll > lr {
            let (l1, r1) = (ul.min(ll), ul.max(ll));
            let (l2, r2) = (ur.min(lr), ur.max(lr));
            ll = (l1.max(l2) + r1.min(r2)) / 2;
            lr = ll;
        }
        if ul == ur && ll == lr {
            return Ok(());
        }
        if ul > ll {
            std::mem::swap(&mut ul, &mut ll);
        }
        if ur > lr {
            std::mem::swap(&mut ur, &mut lr);
        }
        let (join_l, join_r) = (ceil(ll) * ONE, (ur >> 16) * ONE);
        if join_l <= join_r {
            if ul < join_l {
                match ceil(join_l - ul) {
                    1 => self.single(ul >> 16, y, trap(join_l - ul, join_l - ll), full, no_real)?,
                    2 => {
                        let first = join_l - ONE - ul;
                        let second = ll - ul - first;
                        self.two(
                            ul >> 16,
                            y,
                            triangle(first, ldy),
                            full.wrapping_sub(triangle(second, ldy)),
                            full,
                            no_real,
                        )?;
                    }
                    _ => self.aaa(y, ul, join_l, ll, join_l, ldy, i32::MAX, full, no_real)?,
                }
            }
            if join_l < join_r {
                self.full(join_l >> 16, y, (join_r - join_l) >> 16, full, no_real)?;
            }
            if lr > join_r {
                match ceil(lr - join_r) {
                    1 => self.single(
                        join_r >> 16,
                        y,
                        trap(ur - join_r, lr - join_r),
                        full,
                        no_real,
                    )?,
                    2 => {
                        let first = join_r + ONE - ur;
                        let second = lr - ur - first;
                        self.two(
                            join_r >> 16,
                            y,
                            full.wrapping_sub(triangle(first, rdy)),
                            triangle(second, rdy),
                            full,
                            no_real,
                        )?;
                    }
                    _ => self.aaa(y, join_r, ur, join_r, lr, i32::MAX, rdy, full, no_real)?,
                }
            }
        } else {
            self.aaa(y, ul, ur, ll, lr, ldy, rdy, full, no_real)?;
        }
        Ok(())
    }
}
