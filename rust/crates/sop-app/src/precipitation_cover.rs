//! Source retained precipitation cover and visual phase, shared by hosts.
//! No World queries, forecast, gameplay RNG or new geometry.
use anyhow::{Result, ensure};
pub const CELLS: usize = 36;
pub const COVER_BYTES: usize = CELLS * CELLS * 4;
pub struct State {
    pub time: f64,
    pub published: u64,
    pub pixels: [u8; COVER_BYTES],
    next: [u8; COVER_BYTES],
    pub cover: [f64; 4],
    target: [f64; 2],
    revision: u64,
    row: usize,
    pub pending: bool,
    pub samples: u64,
}
impl Default for State {
    fn default() -> Self {
        Self {
            time: 0.,
            published: 0,
            pixels: [0; COVER_BYTES],
            next: [0; COVER_BYTES],
            cover: [0., 0., 72., 0.],
            target: [0.; 2],
            revision: u64::MAX,
            row: CELLS,
            pending: false,
            samples: 0,
        }
    }
}
impl State {
    /// Source PrecipitationCover.sheltered: the same retained published grid as
    /// rain/snow, with map y converted to render-z. Unavailable/outside is false.
    pub fn umbrella_sheltered(&self, x: f64, y: f64, head: f64) -> bool {
        if self.cover[3] <= 0. {
            return false;
        }
        let i = ((x - self.cover[0]) / 2.).floor();
        let j = ((-y - self.cover[1]) / 2.).floor();
        if i < 0. || j < 0. || i >= CELLS as f64 || j >= CELLS as f64 {
            return false;
        }
        let k = (j as usize * CELLS + i as usize) * 4;
        let top = (f64::from(self.pixels[k]) * 256. + f64::from(self.pixels[k + 1])) / 16. - 1024.;
        top > head + 0.25
    }

    pub fn advance(&mut self, dt: f64) -> Result<()> {
        ensure!(
            dt.is_finite() && (0. ..=0.05).contains(&dt),
            "weather actual accepted frame dt"
        );
        self.time += dt;
        ensure!(self.time.is_finite(), "weather visual phase overflow");
        Ok(())
    }
    pub fn reset_cover(&mut self) {
        self.cover[3] = 0.;
        self.row = CELLS;
        self.revision = u64::MAX;
        self.pending = true;
    }
    fn snapped(eye:[f64;3])->[f64;2] {
        [(eye[0]/8.).floor()*8.-36., (eye[2]/8.).floor()*8.-36.]
    }
    fn distant(a:[f64;2],b:[f64;2])->bool {
        (a[0]-b[0]).abs()>=36. || (a[1]-b[1]).abs()>=36.
    }
    /// Authenticate the square being sampled. A small camera move during a
    /// nine-frame refresh does not change the remaining rows' world positions.
    pub fn sample_origin(&self,eye:[f64;3])->[f64;2] {
        let origin=Self::snapped(eye);
        if self.row==CELLS || Self::distant(origin,self.target) {origin} else {self.target}
    }
    /// A roof replacement invalidates only the unfinished rows. Unlike a
    /// teleport, it leaves a complete nearby exposure map usable meanwhile.
    pub fn refresh_owners(&mut self,eye:[f64;3],revision:u64) {
        self.target=self.sample_origin(eye);
        self.revision=revision;
        self.row=0;
    }
    /// Actual Source 36x36/2m, 4 rows per accepted picture preparation. A failed
    /// sample never publishes a partial square or invents an open roof.
    pub fn update_cover(
        &mut self,
        eye: [f64; 3],
        revision: u64,
        mut top: impl FnMut(f64, f64) -> Option<f64>,
    ) -> Result<()> {
        ensure!(eye.into_iter().all(f64::is_finite), "weather finite eye");
        let origin=Self::snapped(eye);
        if Self::distant(origin,[self.cover[0],self.cover[1]]) {
            self.cover[3]=0.;
        }
        if self.row==CELLS || Self::distant(origin,self.target) {
            if self.target == origin && self.revision == revision && self.cover[3] > 0. {
                self.pending = false;
                return Ok(());
            }
            self.target = origin;
            self.revision = revision;
            self.row = 0;
        }
        let end = (self.row + 4).min(CELLS);
        while self.row < end {
            for col in 0..CELLS {
                let x = self.target[0] + (col as f64 + 0.5) * 2.;
                let z = self.target[1] + (self.row as f64 + 0.5) * 2.;
                self.samples = self.samples.saturating_add(1);
                let Some(h) = top(x, -z).filter(|h| h.is_finite()) else {
                    // No new square can be published. Keep the last complete
                    // one only within the half-span checked above.
                    self.pending = true;
                    self.row = CELLS;
                    self.revision = u64::MAX;
                    return Ok(());
                };
                let bits = ((h + 1024.) * 16.).round().clamp(0., 65535.) as u16;
                let at = (self.row * CELLS + col) * 4;
                self.next[at] = (bits >> 8) as u8;
                self.next[at + 1] = bits as u8;
            }
            self.row += 1;
        }
        self.pending = self.cover[3] == 0.;
        if self.row == CELLS {
            self.pixels.copy_from_slice(&self.next);
            self.cover = [self.target[0], self.target[1], 72., 1.];
            self.published = self
                .published
                .checked_add(1)
                .ok_or_else(|| anyhow::anyhow!("weather cover generation overflow"))?;
            self.pending = false;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owner_change_restarts_only_the_unpublished_rows() {
        let mut s=State::default();
        let eye=[0.,2.,0.];
        for _ in 0..9 {s.update_cover(eye,1,|_,_|Some(7.)).unwrap();}
        let old=s.pixels;
        let next=[8.,2.,0.];
        s.update_cover(next,1,|_,_|Some(12.)).unwrap();
        let moving=[16.,2.,0.];
        assert_eq!(s.sample_origin(moving),[-28.,-36.]);
        s.refresh_owners(moving,1);
        for _ in 0..8 {
            s.update_cover(moving,1,|_,_|Some(1.)).unwrap();
            assert!(s.umbrella_sheltered(0.,0.,5.));
            assert_eq!(s.pixels,old);
        }
        s.update_cover(moving,1,|_,_|Some(1.)).unwrap();
        assert_eq!(s.cover,[-28.,-36.,72.,1.]);
        assert_eq!(s.published,2);
        assert!(s.pixels.chunks_exact(4).all(|p|p==[64,16,0,0]));
        s.update_cover(moving,1,|_,_|None).unwrap();
        assert!(s.pending);
        assert_eq!(s.cover[3],1.);
        s.refresh_owners([80.,2.,0.],1);
        s.update_cover([80.,2.,0.],1,|_,_|None).unwrap();
        assert_eq!(s.cover[3],0.);
    }
    #[test]
    fn complete_cover_and_missing_never_publish_open_roof() {
        let mut s = State::default();
        for _ in 0..8 {
            s.update_cover([0., 2., 0.], 1, |_, _| Some(5.)).unwrap();
            assert_eq!(s.published, 0);
        }
        s.update_cover([0., 2., 0.], 1, |_, _| Some(5.)).unwrap();
        assert_eq!(s.published, 1);
        assert_eq!(s.cover[3], 1.);
        assert!(s.umbrella_sheltered(0., 0., 4.));
        assert!(!s.umbrella_sheltered(0., 0., 5.));
        assert!(!s.umbrella_sheltered(1000., 0., 1.));
        assert_eq!(s.samples, 1296);
        let bytes = s.pixels;
        s.update_cover([100., 2., 0.], 2, |_, _| None).unwrap();
        assert_eq!(s.cover[3], 0.);
        assert!(s.pending);
        assert_eq!(s.pixels, bytes);
        assert_eq!(s.published, 1);
    }
}
