//! Finite cold cursors over one model's shared geometry and exact image bank.
use sop_world::models::landmarks::upload_budget;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Initialize,
    Vertices {
        first: usize,
        count: usize,
    },
    Indices {
        offset: usize,
        bytes: usize,
    },
    Rgb {
        image: usize,
        row: u32,
        rows: u32,
    },
    Mip {
        image: usize,
        level: u32,
        row: u32,
        rows: u32,
    },
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Step {
    pub part: Part,
    pub bytes: usize,
}
#[derive(Clone)]
pub(super) struct Plan {
    vertices: usize,
    index_bytes: usize,
    sizes: [[u32; 2]; 8],
    images: usize,
    image: usize,
    initialized: bool,
    vertex: usize,
    index: usize,
    row: u32,
    level: u32,
    mip_row: u32,
    pub debited: usize,
}
impl Plan {
    pub fn new(vertices: usize, index_bytes: usize, sizes: &[[u32; 2]]) -> Option<Self> {
        if vertices == 0
            || vertices > sop_world::models::landmarks::MAX_VERTICES
            || index_bytes == 0
            || index_bytes > 200000 * 12
            || !index_bytes.is_multiple_of(12)
            || sizes.is_empty()
            || sizes.len() > 8
            || !sizes.iter().flatten().all(|n| (256..=4096).contains(n))
        {
            return None;
        }
        let mut bank = [[0; 2]; 8];
        bank[..sizes.len()].copy_from_slice(sizes);
        Some(Self {
            vertices,
            index_bytes,
            sizes: bank,
            images: sizes.len(),
            image: 0,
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
            && self.image == self.images
    }
    fn levels(&self) -> u32 {
        32 - self.sizes[self.image][0]
            .max(self.sizes[self.image][1])
            .leading_zeros()
    }
    pub fn dimensions(&self, level: u32) -> [u32; 2] {
        self.sizes[self.image].map(|n| (n >> level).max(1))
    }
    pub fn next(&self, budget: usize) -> Option<Step> {
        if !self.initialized {
            let bytes = 16 * self.images + upload_budget::MIP_UNIFORM_BYTES;
            return (budget >= bytes).then_some(Step {
                part: Part::Initialize,
                bytes,
            });
        }
        if self.vertex < self.vertices {
            let count = (budget / 40).min(self.vertices - self.vertex);
            return (count > 0).then_some(Step {
                part: Part::Vertices {
                    first: self.vertex,
                    count,
                },
                bytes: count * 40,
            });
        }
        if self.index < self.index_bytes {
            let rest = self.index_bytes - self.index;
            let bytes = if rest <= budget { rest } else { budget / 8 * 8 };
            return (bytes > 0).then_some(Step {
                part: Part::Indices {
                    offset: self.index,
                    bytes,
                },
                bytes,
            });
        }
        if self.image == self.images {
            return None;
        }
        let size = self.sizes[self.image];
        if self.row < size[1] {
            let stride = size[0] as usize * 8;
            let rows = (budget / stride).min(upload_budget::max_rows(size[0])?).min((size[1] - self.row) as usize) as u32;
            return (rows > 0).then_some(Step {
                part: Part::Rgb {
                    image: self.image,
                    row: self.row,
                    rows,
                },
                bytes: rows as usize * stride,
            });
        }
        if self.level < self.levels() {
            let [w, h] = self.dimensions(self.level);
            let stride = w as usize * 4;
            let rows = (budget / stride).min((h - self.mip_row) as usize) as u32;
            return (rows > 0).then_some(Step {
                part: Part::Mip {
                    image: self.image,
                    level: self.level,
                    row: self.mip_row,
                    rows,
                },
                bytes: rows as usize * stride,
            });
        }
        None
    }
    pub fn texture_batch(
        &self, first: Step, room: usize,
        encode: impl FnMut(usize, u32, std::ops::Range<u32>, [u32; 2]),
    ) -> Self {
        if matches!(first.part, Part::Rgb { .. }) {
            let mut written = self.clone();
            written.commit(first);
            written.mip_batch(room - first.bytes, encode)
        } else {
            self.mip_batch(room, encode)
        }
    }
    /// Build a tentative cursor. It cannot consume the next image's RGB
    /// credit or move the published cursor before submission acknowledgement.
    pub fn mip_batch(
        &self,
        mut room: usize,
        mut encode: impl FnMut(usize, u32, std::ops::Range<u32>, [u32; 2]),
    ) -> Self {
        let mut after = self.clone();
        while let Some(step) = after.next(room) {
            let Part::Mip {image, level, row, rows} = step.part else {break};
            encode(image, level, row..row + rows, after.dimensions(level));
            after.commit(step);
            room -= step.bytes;
        }
        after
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
                    if self.level == self.levels() {
                        self.image += 1;
                        self.row = 0;
                        self.level = 1;
                    }
                }
            }
        }
        self.debited += step.bytes;
    }
    pub fn status(&self) -> (&'static str, usize, usize, usize) {
        if !self.initialized {
            ("initialize", 0, 16 * self.images + upload_budget::MIP_UNIFORM_BYTES, self.image)
        } else if self.vertex < self.vertices {
            ("vertices", self.vertex, self.vertices, self.image)
        } else if self.index < self.index_bytes {
            ("indices", self.index, self.index_bytes, self.image)
        } else if self.complete() {
            ("complete", self.debited, self.debited, self.image)
        } else if self.row < self.sizes[self.image][1] {
            (
                "rgb_rows",
                self.row as usize,
                self.sizes[self.image][1] as usize,
                self.image,
            )
        } else {
            (
                "mip_rows",
                self.mip_row as usize,
                self.dimensions(self.level)[1] as usize,
                self.image,
            )
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mip_batch_keeps_unacknowledged_cursor_and_stops_before_next_image() {
        let mut p = Plan::new(1728, 1383 * 12, &[[1024, 1024], [512, 512]]).unwrap();
        let budget = upload_budget::FRAME_BYTES;
        while let Some(s) = p.next(budget) {
            if matches!(s.part, Part::Mip { .. }) {break;}
            p.commit(s);
        }
        let before = p.status();
        let partial = p.mip_batch(2048, |image, level, rows, dims| {
            assert_eq!((image, level, rows, dims), (0, 1, 0..1, [512, 512]));
        });
        assert_eq!(p.status(), before);
        assert_eq!(partial.debited, p.debited + 2048);
        let mut next_level = 1;
        let after = partial.mip_batch(budget, |image, level, rows, dims| {
            assert_eq!(image, 0);
            assert_eq!(next_level, level);
            assert_eq!(rows, u32::from(level == 1)..dims[1]);
            next_level += 1;
        });
        assert_eq!(next_level, 11);
        assert!(matches!(after.next(budget).unwrap().part, Part::Rgb {image: 1, row: 0, ..}));
        assert_eq!(p.status(), before);
        assert_eq!(after.debited - p.debited, (1024*1024-1)/3*4);
    }
    #[test]
    fn texture_submission_uses_only_paid_rows_and_precedes_next_image() {
        let mut p = Plan::new(1, 12, &[[512,512],[1024,1024]]).unwrap();
        let room = upload_budget::FRAME_BYTES;
        while let Some(step) = p.next(room) {
            if matches!(step.part, Part::Rgb {..}) {break;}
            p.commit(step);
        }
        let before = p.status();
        let first = p.next(room).unwrap();
        let split = p.next(first.bytes - 4096).unwrap();
        let partial = p.texture_batch(split, split.bytes, |_,_,_,_|panic!("premature mip"));
        assert_eq!(partial.debited, p.debited + split.bytes);
        let mut levels = 0;
        let done = p.texture_batch(first, room, |image, level, rows, size| {
            assert_eq!(image, 0);
            levels += 1;
            assert_eq!(level, levels);
            assert_eq!(rows, 0..size[1]);
        });
        assert_eq!(levels, 9);
        assert_eq!(p.status(), before);
        assert_eq!(done.debited - p.debited, first.bytes + (512*512-1)/3*4);
        let next = done.next(room).unwrap();
        assert!(matches!(next.part, Part::Rgb { image:1, row:0, rows:512 }));
        let full = done.texture_batch(next, room, |_,_,_,_|panic!("no credit left"));
        assert_eq!(full.debited - done.debited, room);
        assert!(matches!(full.next(room).unwrap().part, Part::Rgb { image:1, row:512, .. }));
    }
    fn drive(mut p: Plan, expected: usize) -> usize {
        let mut frames = 0;
        while !p.complete() {
            let mut left = 4 * 1024 * 1024;
            let before = p.debited;
            while let Some(step) = p.next(left) {
                assert!(step.bytes > 0 && step.bytes <= left);
                left -= step.bytes;
                p.commit(step);
            }
            assert!(p.debited > before);
            frames += 1;
            assert!(frames < 64);
        }
        assert_eq!(p.debited, expected);
        assert!(p.next(4 * 1024 * 1024).is_none());
        frames
    }
    #[test]
    fn actual_muzeum_upload_keeps_every_row_inside_frame_and_exact_whole_invoice() {
        assert!(
            drive(
                Plan::new(1728, 1383 * 12, &[[4096, 4096]]).unwrap(),
                156659272 + 1728 * 8
            ) > 32
        );
    }
    #[test]
    fn authored_vertex_mapping_and_short_budgets_resume_without_skipping() {
        let mut p = Plan::new(145115, 77236 * 12, &[[2048, 2048]]).unwrap();
        assert!(p.next(31).is_none());
        let step = p.next(32).unwrap();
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
    #[test]
    fn actual_dancing_seven_images_preserve_source_order_and_total() {
        let sizes = [
            [1024, 512],
            [1024, 512],
            [1024, 512],
            [1024, 1024],
            [1024, 512],
            [1024, 512],
            [512, 512],
        ];
        let mut p = Plan::new(42879, 42879 * 4, &sizes).unwrap();
        let (mut image, mut row) = (0, 0);
        while !p.complete() {
            let mut left = 4 * 1024 * 1024;
            while let Some(step) = p.next(left) {
                if let Part::Rgb {
                    image: at,
                    row: first,
                    rows,
                } = step.part
                {
                    if at != image {
                        assert_eq!(at, image + 1);
                        assert_eq!(row, sizes[image][1]);
                        image = at;
                        row = 0;
                    }
                    assert_eq!(first, row);
                    row += rows;
                }
                left -= step.bytes;
                p.commit(step);
            }
        }
        assert_eq!((image, row), (6, 512));
        assert_eq!(p.debited, 38243936 + 42879 * 8);
    }
    #[test]
    fn aligned_stripe_peak_survives_tiny_large_and_partial_row_budgets(){
        let sizes=[[257,4096],[4096,4096],[511,1024]];
        let mut p=Plan::new(394,273*12,&sizes).unwrap();
        assert!(p.next(31).is_none());
        let mut rows=[0;3];let mut mip_rows=[[0;13];3];
        while !p.complete(){
            let step=p.next(usize::MAX).unwrap();
            // An unacknowledged submitted step has not advanced this cursor.
            assert_eq!(p.next(usize::MAX).unwrap().part,step.part);
            match step.part{
                Part::Rgb{image,row,rows:count}=>{
                    assert_eq!(row,rows[image]);
                    let stride=upload_budget::row_stride(sizes[image][0]).unwrap();
                    assert!(stride*count as usize<=upload_budget::QUEUE_BYTES);
                    let raw=sizes[image][0] as usize*8;
                    assert!(p.next(raw-1).is_none());
                    assert!(matches!(p.next(raw).unwrap().part,Part::Rgb{rows:1,..}));
                    rows[image]+=count;
                }
                Part::Mip{image,level,row,rows:count}=>{
                    assert_eq!(row,mip_rows[image][level as usize]);
                    mip_rows[image][level as usize]+=count;
                }
                _=>{},
            }
            p.commit(step);
        }
        assert_eq!(rows,sizes.map(|s|s[1]));
        for (image,size) in sizes.iter().enumerate(){
            let levels=32-size[0].max(size[1]).leading_zeros();
            for level in 1..levels{assert_eq!(mip_rows[image][level as usize],(size[1]>>level).max(1));}
        }
    }

}
