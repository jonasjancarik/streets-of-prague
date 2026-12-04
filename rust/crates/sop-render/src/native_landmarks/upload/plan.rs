//! Finite cold upload cursors. No pixel, geometry or source-owner copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Initialize,
    Vertices { first: usize, count: usize },
    Indices { offset: usize, bytes: usize },
    Rgb { row: u32, rows: u32 },
    Mip { level: u32, row: u32, rows: u32 },
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Step {
    pub part: Part,
    pub bytes: usize,
}
pub(super) struct Plan {
    vertices: usize,
    index_bytes: usize,
    size: [u32; 2],
    initialized: bool,
    vertex: usize,
    index: usize,
    row: u32,
    level: u32,
    mip_row: u32,
    pub debited: usize,
}
impl Plan {
    pub fn new(vertices: usize, index_bytes: usize, size: [u32; 2]) -> Option<Self> {
        (vertices > 0
            && vertices <= 200000
            && index_bytes > 0
            && index_bytes <= 200000 * 12
            && index_bytes.is_multiple_of(12)
            && size.into_iter().all(|n| (256..=4096).contains(&n)))
        .then_some(Self {
            vertices,
            index_bytes,
            size,
            initialized: false,
            vertex: 0,
            index: 0,
            row: 0,
            level: 1,
            mip_row: 0,
            debited: 0,
        })
    }
    pub fn complete(&self) -> bool {
        self.initialized
            && self.vertex == self.vertices
            && self.index == self.index_bytes
            && self.row == self.size[1]
            && self.level == self.levels()
    }
    fn levels(&self) -> u32 {
        32 - self.size[0].max(self.size[1]).leading_zeros()
    }
    pub fn dimensions(&self, level: u32) -> [u32; 2] {
        self.size.map(|n| (n >> level).max(1))
    }
    pub fn next(&self, budget: usize) -> Option<Step> {
        if !self.initialized {
            return (budget >= 20).then_some(Step {
                part: Part::Initialize,
                bytes: 20,
            });
        }
        if self.vertex < self.vertices {
            let count = (budget / 32).min(self.vertices - self.vertex);
            return (count > 0).then_some(Step {
                part: Part::Vertices {
                    first: self.vertex,
                    count,
                },
                bytes: count * 32,
            });
        }
        if self.index < self.index_bytes {
            let remaining = self.index_bytes - self.index;
            // Every nonfinal mapped offset remains aligned to eight bytes.
            let bytes = if remaining <= budget {
                remaining
            } else {
                budget / 8 * 8
            };
            return (bytes > 0).then_some(Step {
                part: Part::Indices {
                    offset: self.index,
                    bytes,
                },
                bytes,
            });
        }
        if self.row < self.size[1] {
            // Destination level0 and its simultaneously pending Queue copy.
            let stride = self.size[0] as usize * 8;
            let rows = (budget / stride).min((self.size[1] - self.row) as usize) as u32;
            return (rows > 0).then_some(Step {
                part: Part::Rgb {
                    row: self.row,
                    rows,
                },
                bytes: rows as usize * stride,
            });
        }
        if self.level < self.levels() {
            let [width, height] = self.dimensions(self.level);
            let stride = width as usize * 4;
            let rows = (budget / stride).min((height - self.mip_row) as usize) as u32;
            return (rows > 0).then_some(Step {
                part: Part::Mip {
                    level: self.level,
                    row: self.mip_row,
                    rows,
                },
                bytes: rows as usize * stride,
            });
        }
        None
    }
    pub fn commit(&mut self, step: Step) {
        match step.part {
            Part::Initialize => self.initialized = true,
            Part::Vertices { count, .. } => self.vertex += count,
            Part::Indices { bytes, .. } => self.index += bytes,
            Part::Rgb { rows, .. } => self.row += rows,
            Part::Mip { rows, .. } => {
                self.mip_row += rows;
                if self.mip_row == self.dimensions(self.level)[1] {
                    self.level += 1;
                    self.mip_row = 0;
                }
            }
        }
        self.debited += step.bytes;
    }
    pub fn status(&self) -> (&'static str, usize, usize) {
        if !self.initialized {
            ("initialize", 0, 20)
        } else if self.vertex < self.vertices {
            ("vertices", self.vertex, self.vertices)
        } else if self.index < self.index_bytes {
            ("indices", self.index, self.index_bytes)
        } else if self.row < self.size[1] {
            ("rgb_rows", self.row as usize, self.size[1] as usize)
        } else if !self.complete() {
            (
                "mip_rows",
                self.mip_row as usize,
                self.dimensions(self.level)[1] as usize,
            )
        } else {
            ("complete", self.debited, self.debited)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_muzeum_upload_keeps_every_row_inside_frame_and_exact_whole_invoice() {
        let mut p = Plan::new(1728, 1383 * 12, [4096, 4096]).unwrap();
        let mut frames = 0;
        let mut level0 = 0;
        let mut last_level = 1;
        while !p.complete() {
            let mut left = 4 * 1024 * 1024;
            let before = p.debited;
            while let Some(step) = p.next(left) {
                assert!(step.bytes > 0 && step.bytes <= left);
                match step.part {
                    Part::Rgb { row, rows } => {
                        assert_eq!(row, level0);
                        level0 += rows;
                    }
                    Part::Mip { level, .. } => {
                        assert!(level == last_level || level == last_level + 1);
                        last_level = level;
                    }
                    _ => {}
                }
                left -= step.bytes;
                p.commit(step);
            }
            assert!(p.debited > before);
            frames += 1;
            assert!(frames < 64);
        }
        assert_eq!(level0, 4096);
        assert_eq!(p.debited, 156659260);
        assert!(frames > 32);
        assert!(p.next(4 * 1024 * 1024).is_none());
    }
    #[test]
    fn authored_vertex_mapping_and_short_budgets_resume_without_skipping() {
        let mut p = Plan::new(145115, 77236 * 12, [2048, 2048]).unwrap();
        assert!(p.next(19).is_none());
        let step = p.next(20).unwrap();
        p.commit(step);
        assert!(p.next(31).is_none());
        let mut vertex = 0;
        while vertex < 145115 {
            let step = p.next(4 * 1024 * 1024).unwrap();
            let Part::Vertices { first, count } = step.part else {
                panic!("actual large Mala vertex span")
            };
            assert_eq!(first, vertex);
            vertex += count;
            p.commit(step);
        }
        assert_eq!(vertex, 145115);
    }
}
