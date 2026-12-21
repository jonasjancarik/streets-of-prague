//! Triangle ordinals in the original insertion order, including ties on cell edges.
use super::*;

#[derive(Debug, PartialEq)]
pub(super) enum Cells {
    Sparse(BTreeMap<(i32, i32), Vec<u32>>),
    Dense {
        width: usize,
        height: usize,
        ends: Vec<u32>,
        ids: Vec<u32>,
    },
}

fn bounds(xy: &[[f64; 2]], tri: [u32; 3]) -> [i32; 4] {
    let [a, b, c] = tri.map(|v| xy[v as usize]);
    [
        a[0].min(b[0]).min(c[0]),
        a[1].min(b[1]).min(c[1]),
        a[0].max(b[0]).max(c[0]),
        a[1].max(b[1]).max(c[1]),
    ]
    .map(|v| (v / 4.).floor() as i32)
}

impl Cells {
    pub(super) fn build(
        xy: &[[f64; 2]],
        triangles: &[[u32; 3]],
        budget: &mut Option<&mut capture::Budget<'_>>,
    ) -> Result<(Self, usize)> {
        let limit = if budget.is_some() {
            capture::CAPTURE_REFERENCES
        } else {
            8_000_000
        };
        let mut refs = 0usize;
        let mut width = 0usize;
        let mut height = 0usize;
        let mut local = true;
        for &tri in triangles {
            let [x0, y0, x1, y1] = bounds(xy, tri);
            let count = (i64::from(x1) - i64::from(x0) + 1)
                .checked_mul(i64::from(y1) - i64::from(y0) + 1)
                .context("TIN lookup extent overflow")?;
            ensure!(
                (1..=1_000_000).contains(&count) && count as usize <= limit - refs,
                "TIN lookup exceeds cell budget"
            );
            capture::take(budget, 1)?;
            refs += count as usize;
            local &= x0 >= 0 && y0 >= 0;
            width = width.max(x1.max(0) as usize + 1);
            height = height.max(y1.max(0) as usize + 1);
        }
        // At most two u32s per reference plus one sentinel. Never pay for a
        // large empty rectangle, or shift negative/out-of-tile coordinates.
        let area = width.checked_mul(height).unwrap_or(usize::MAX);
        if !local || area == 0 || area > 16_384 || area > refs {
            let mut cells = BTreeMap::<_, Vec<u32>>::new();
            for (t, &tri) in triangles.iter().enumerate() {
                let [x0, y0, x1, y1] = bounds(xy, tri);
                capture::take(budget, ((x1 - x0 + 1) * (y1 - y0 + 1)) as usize)?;
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        cells.entry((x, y)).or_default().push(t as u32);
                    }
                }
            }
            return Ok((Self::Sparse(cells), refs));
        }
        capture::take(budget, area * 2 + refs)?;
        let mut ends = Vec::new();
        ends.try_reserve_exact(area + 1)?;
        ends.resize(area + 1, 0u32);
        for &tri in triangles {
            let [x0, y0, x1, y1] = bounds(xy, tri).map(|v| v as usize);
            capture::take(budget, (x1 - x0 + 1) * (y1 - y0 + 1))?;
            for y in y0..=y1 {
                for x in x0..=x1 {
                    ends[1 + y * width + x] += 1;
                }
            }
        }
        let mut total = 0;
        for count in &mut ends[1..] {
            let n = *count;
            *count = total;
            total += n;
        }
        ensure!(total as usize == refs, "TIN cell reference mismatch");
        let mut ids = Vec::new();
        ids.try_reserve_exact(refs)?;
        ids.resize(refs, 0u32);
        // Each cursor starts at the preceding cell's end. Filling it in
        // triangle order leaves the final offset table without a scratch copy.
        for (t, &tri) in triangles.iter().enumerate() {
            let [x0, y0, x1, y1] = bounds(xy, tri).map(|v| v as usize);
            capture::take(budget, (x1 - x0 + 1) * (y1 - y0 + 1))?;
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let end = &mut ends[1 + y * width + x];
                    ids[*end as usize] = t as u32;
                    *end += 1;
                }
            }
        }
        Ok((
            Self::Dense {
                width,
                height,
                ends,
                ids,
            },
            refs,
        ))
    }

    #[inline]
    pub(super) fn get(&self, cell: (i32, i32)) -> &[u32] {
        match self {
            Self::Sparse(m) => m.get(&cell).map_or(&[], Vec::as_slice),
            Self::Dense {
                width,
                height,
                ends,
                ids,
            } => {
                let (x, y) = (cell.0 as usize, cell.1 as usize);
                if x >= *width || y >= *height {
                    return &[];
                }
                let i = y * width + x;
                &ids[ends[i] as usize..ends[i + 1] as usize]
            }
        }
    }

    pub(super) fn bytes(&self) -> usize {
        match self {
            Self::Sparse(m) => m.values().map(|v| v.capacity() * 4 + 64).sum(),
            Self::Dense { ends, ids, .. } => (ends.capacity() + ids.capacity()) * 4,
        }
    }

    pub(super) fn map_nodes(&self) -> usize {
        match self {
            Self::Sparse(m) => m.len(),
            Self::Dense { .. } => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_praha_cell_lists_match_ordered_tree() {
        let root = std::env::var_os("SOP_NATIVE_PUBLIC")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public")
            })
            .join("data/praha_now");
        let index =
            crate::MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap();
        for (i, j) in [
            (52, 61),
            (51, 61),
            (27, 68),
            (52, 66),
            (61, 66),
            (64, 65),
            (64, 66),
            (65, 65),
            (65, 66),
            (59, 61),
            (62, 66),
        ] {
            let tile = crate::TileMetadata::decode(
                &std::fs::read(root.join(format!("tiles/{i}_{j}.json"))).unwrap(),
                &index,
                i,
                j,
            )
            .unwrap();
            let bytes = crate::unpack(
                &std::fs::read(root.join(format!("tiles/{i}_{j}.tin.bin.gz"))).unwrap(),
            )
            .unwrap();
            let tin = File::decode(&bytes, tile.r#box).unwrap().build().unwrap();
            let mut reference = BTreeMap::<_, Vec<u32>>::new();
            for (id, tri) in tin.triangles.iter().enumerate() {
                let p = tri.map(|v| tin.file.xy[v as usize]);
                let range = |axis: usize| {
                    let coords = p.map(|point| (point[axis] / 4.).floor() as i32);
                    *coords.iter().min().unwrap()..=*coords.iter().max().unwrap()
                };
                for y in range(1) {
                    for x in range(0) {
                        reference.entry((x, y)).or_default().push(id as u32);
                    }
                }
            }
            let count = match &tin.cells {
                Cells::Dense { ids, .. } => ids.len(),
                Cells::Sparse(m) => m.values().map(Vec::len).sum(),
            };
            assert_eq!(count, reference.values().map(Vec::len).sum::<usize>());
            for (key, ids) in reference {
                assert_eq!(tin.cells.get(key), ids, "{i}_{j} {key:?}");
            }
        }
    }

    #[test]
    fn exact_order_empty_cells_edges_and_sparse_fallback() {
        let xy = [
            [0., 0.],
            [4., 0.],
            [0., 4.],
            [12., 0.],
            [16., 4.],
            [12., 4.],
        ];
        let tris = [[0, 1, 2], [3, 4, 5], [2, 1, 0]];
        let (cells, refs) = Cells::build(&xy, &tris, &mut None).unwrap();
        assert_eq!(refs, 12);
        assert!(matches!(cells, Cells::Dense { .. }));
        for y in -1..=2 {
            for x in -1..=5 {
                let expected: &[u32] = match (x, y) {
                    (0..=1, 0..=1) => &[0, 2],
                    (3..=4, 0..=1) => &[1],
                    _ => &[],
                };
                assert_eq!(cells.get((x, y)), expected);
            }
        }
        let shifted = xy.map(|[x, y]| [x - 4., y]);
        let (sparse, _) = Cells::build(&shifted, &tris, &mut None).unwrap();
        assert!(matches!(sparse, Cells::Sparse(_)));
        for y in -1..=2 {
            for x in -1..=5 {
                assert_eq!(cells.get((x, y)), sparse.get((x - 1, y)));
            }
        }
        assert!(
            Cells::build(
                &[[-1e20, -1e20], [1e20, 1e20], [0., 0.]],
                &[[0, 1, 2]],
                &mut None
            )
            .is_err()
        );
    }
}
