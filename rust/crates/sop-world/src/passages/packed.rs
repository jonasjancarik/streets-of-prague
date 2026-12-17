//! Cold Source bank. Revisit the authenticated compressed bytes in bounded
//! records for ground matching, physical capture and mesh publication.
use super::*;
use std::io::BufReader;
#[derive(Deserialize)]
pub(super) struct Packed {
    pub samples: usize,
    pub faces: usize,
    pub portals: usize,
    pub runs: usize,
    pub solid: usize,
    pub digest: String,
    pub bytes: usize,
    #[serde(skip)]
    pub data: Vec<u8>,
}
pub(crate) struct Face {
    pub finish: u8,
    pub position: [f64; 9],
    pub color: [f32; 9],
    pub uv: [f32; 6],
}
pub(super) const SCRATCH: usize = 256 * 1024;
impl Packed {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.samples <= 524288
                && self.faces <= 1048576
                && self.portals <= 1048576
                && self.faces + self.portals <= 1048576
                && self.solid <= self.faces + self.portals
                && self.runs <= self.faces + self.portals
                && self.digest.len() == 64
                && self.bytes <= PACKED_LIMIT,
            "passage stream domain"
        );
        Ok(())
    }
    fn reader(&self) -> Result<impl Read + '_> {
        ensure!(
            self.data.len() == self.bytes && !self.data.is_empty(),
            "passage stream missing"
        );
        Ok(BufReader::with_capacity(
            64 * 1024,
            flate2::read::GzDecoder::new(self.data.as_slice()),
        ))
    }
    pub fn support(&self, world: &World) -> Result<()> {
        let mut r = self.reader()?;
        for _ in 0..self.samples {
            let mut bytes = [0; 24];
            r.read_exact(&mut bytes)?;
            let [x, y, h] = std::array::from_fn(|i| {
                f64::from_le_bytes(bytes[8 * i..8 * i + 8].try_into().unwrap())
            });
            ensure!(
                [x, y, h].iter().all(|n| n.is_finite() && n.abs() < 1e6),
                "passage stream support point"
            );
            let actual = world.capture_height(x, y);
            ensure!(
                (actual - h).abs() < 0.001,
                "passage worker ground differs at [{x},{y}]: actual={actual} prepared={h} kerb_drop={}", world.tram_depth(x, y, false)
            );
        }
        Ok(())
    }
    fn visit(&self, mut emit: impl FnMut(Face) -> Result<()>) -> Result<()> {
        let mut r = self.reader()?;
        let skip = (self.samples * 24) as u64;
        ensure!(
            std::io::copy(&mut r.by_ref().take(skip), &mut std::io::sink())? == skip,
            "short passage support"
        );
        let (mut last, mut runs, mut solid) = (255, 0, 0);
        for i in 0..self.faces + self.portals {
            let mut buf = [0; 133];
            r.read_exact(&mut buf)?;
            let finish = buf[0];
            ensure!(
                if i < self.faces {
                    finish <= 24
                } else {
                    finish == 25
                },
                "streamed finish"
            );
            if finish != last {
                runs += 1;
                last = finish;
                ensure!(runs <= self.runs, "streamed finish count");
            }
            if finish != 2 {
                solid += 1;
                ensure!(solid <= self.solid, "passage contact count");
            }
            let at = |j: usize| f32::from_le_bytes(buf[j..j + 4].try_into().unwrap());
            let face = Face {
                finish,
                position: std::array::from_fn(|j| {
                    f64::from_le_bytes(buf[1 + 8 * j..9 + 8 * j].try_into().unwrap())
                }),
                color: std::array::from_fn(|j| at(73 + 4 * j)),
                uv: std::array::from_fn(|j| at(109 + 4 * j)),
            };
            ensure!(
                face.position.iter().all(|n| n.is_finite() && n.abs() < 1e6)
                    && face
                        .color
                        .iter()
                        .chain(&face.uv)
                        .all(|n| n.is_finite() && n.abs() < 1e6),
                "nonfinite passage face"
            );
            emit(face)?;
        }
        ensure!(
            runs == self.runs && solid == self.solid && r.read(&mut [0])? == 0,
            "passage geometry extent"
        );
        Ok(())
    }
}
impl Prepared {
    pub(crate) fn solid_faces(&self) -> usize {
        self.packed.as_ref().map_or(0, |p| p.solid)
    }
    pub(crate) fn release_stream(&mut self) {
        if let Some(p) = &mut self.packed {
            p.data = Vec::new();
        }
    }
    pub(crate) fn packed_bytes(&self) -> usize {
        self.packed.as_ref().map_or(0, |p| p.data.capacity())
    }
    pub(crate) fn visit_lining(&self, mut emit: impl FnMut(Face) -> Result<()>) -> Result<()> {
        if let Some(p) = &self.packed {
            return p.visit(emit);
        }
        if let Some(l) = &self.lining {
            for (i, t) in l.position.as_chunks::<9>().0.iter().enumerate() {
                emit(Face {
                    finish: l.finish[i * 3] as u8,
                    position: *t,
                    color: std::array::from_fn(|j| l.color[i * 9 + j] as f32),
                    uv: std::array::from_fn(|j| l.uv[i * 6 + j] as f32),
                })?;
            }
            for (i, t) in l.portal_position.as_chunks::<9>().0.iter().enumerate() {
                emit(Face {
                    finish: 25,
                    position: *t,
                    color: std::array::from_fn(|j| l.portal_color[i * 9 + j] as f32),
                    uv: [0.; 6],
                })?;
            }
        }
        Ok(())
    }
    pub(crate) fn lining_counts(&self) -> (usize, usize) {
        if let Some(p) = &self.packed {
            return (p.faces + p.portals, p.runs);
        }
        let n = self
            .lining
            .as_ref()
            .map_or(0, |l| (l.position.len() + l.portal_position.len()) / 9);
        (n, n)
    }
}
