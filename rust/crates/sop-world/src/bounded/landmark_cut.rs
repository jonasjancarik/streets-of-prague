//! Partial landmark cutouts in the solid grid. A bit represents one
//! cell centre. Crossings use the same direction, arithmetic and strict
//! comparison as bounded::in_ring, including at a shared vertex.
use super::Polygon;
use anyhow::{Result, ensure};

const LIMIT: usize = 16_777_216;

fn charge(work: &mut usize, amount: usize) -> Result<()> {
    ensure!(
        amount <= LIMIT - *work,
        "landmark partial raster work bound"
    );
    *work += amount;
    Ok(())
}

fn mask(n: usize) -> u64 {
    if n == 64 { u64::MAX } else { (1u64 << n) - 1 }
}

fn ring_bits(ring: &[[f64; 2]], xs: &[f64], y: f64, work: &mut usize) -> Result<u64> {
    charge(work, ring.len().max(1))?;
    if ring.len() < 3 {
        return Ok(0);
    }
    let mut bits = 0;
    let mut prev = ring[ring.len() - 1];
    for &[a, b] in ring {
        let [c, d] = prev;
        if (b > y) != (d > y) {
            // At most seven comparisons for a block of 64 sorted centres.
            charge(work, 7)?;
            let crossing = (c - a) * (y - b) / (d - b) + a;
            bits ^= mask(xs.partition_point(|&x| x < crossing));
        }
        prev = [a, b];
    }
    Ok(bits)
}

pub(super) fn paint<'a>(
    cells: &mut [u8],
    start: usize,
    west: f64,
    y: f64,
    cuts: impl Iterator<Item = &'a Polygon> + Clone,
    work: &mut usize,
) -> Result<()> {
    for (block, dst) in cells.chunks_mut(64).enumerate() {
        charge(work, dst.len())?;
        let mut centres = [0.; 64];
        let xs = &mut centres[..dst.len()];
        for (i, x) in xs.iter_mut().enumerate() {
            *x = west + ((start + block * 64 + i) as f64 + 0.5) / 2.;
        }
        let mut excluded = 0;
        for poly in cuts.clone() {
            charge(work, 1)?;
            let Some((outer, holes)) = poly.split_first() else {
                continue;
            };
            let mut inside = ring_bits(outer, xs, y, work)?;
            for hole in holes {
                if inside == 0 {
                    break;
                }
                inside &= !ring_bits(hole, xs, y, work)?;
            }
            excluded |= inside;
            if excluded == mask(xs.len()) {
                break;
            }
        }
        // A cut only suppresses this owner's contribution.
        for (i, cell) in dst.iter_mut().enumerate() {
            if excluded & (1u64 << i) == 0 {
                *cell = 1;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_scalar_overlaps_holes_ties_and_block_edges() {
        let rect = |x, f| vec![[x, -1.], [f, -1.], [f, 2.], [x, 2.]];
        let cuts = [
            vec![rect(-50., 48.), rect(-16., 12.), rect(0., 18.)],
            vec![vec![[-10., 0.], [48., -2.], [48., 3.], [-10., 0.]]],
            vec![rect(49., 50.)],
            vec![],
            vec![vec![[1., 2.]]],
        ];
        for n in [1, 63, 64, 65, 127, 128, 197] {
            for y in [-2., -1., -0.1, 0., 0.17, 1., 2., 3.] {
                let mut cells: Vec<u8> = (0..n).map(|i| if i % 9 == 0 { 2 } else { 0 }).collect();
                let mut expected = cells.clone();
                for (i, c) in expected.iter_mut().enumerate() {
                    let x = -48.75 + ((i + 1) as f64 + 0.5) / 2.;
                    if !cuts.iter().any(|p| super::super::in_polygon(p, x, y)) {
                        *c = 1;
                    }
                }
                paint(&mut cells, 1, -48.75, y, cuts.iter(), &mut 0).unwrap();
                assert_eq!(cells, expected);
            }
        }
    }

    #[test]
    fn refuses_exhausted_work_without_painting() {
        let mut cells = [0; 64];
        let mut work = LIMIT - 64;
        assert!(
            paint(
                &mut cells,
                0,
                0.,
                0.,
                [vec![vec![[0., 0.]; 3]]].iter(),
                &mut work
            )
            .is_err()
        );
        assert_eq!(cells, [0; 64]);
        assert_eq!(work, LIMIT);
    }
}
