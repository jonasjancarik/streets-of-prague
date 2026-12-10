//! The four Source height rings share two exact XY outlines. Retain those
//! outlines once, below the original 256 DVec3 storage-byte limit. Expanded
//! probes are still visited in Source order and fully charged by rim_query_bound.
use super::{RimError, V};
use crate::vehicle::Dimensions;
const MAX_BYTES: usize = 256 * std::mem::size_of::<V>();
#[derive(Clone, Debug)]
pub(super) struct Perimeter {
    xy: Vec<[f64; 4]>,
    heights: [f64; 4],
    height: f64,
}
fn layout(d: Dimensions) -> Result<(usize, usize, usize), RimError> {
    if ![d.length, d.width, d.height]
        .into_iter()
        .all(|v| v.is_finite() && v > 0.)
    {
        return Err(RimError::Invalid);
    }
    let along = (d.length / 0.35).ceil();
    let across = (d.width / 0.35).ceil();
    if along < 1. || across < 1. {
        return Err(RimError::Invalid);
    }
    let ring = 2. * (along + 1.) + 2. * (across - 1.);
    if !ring.is_finite() || ring * std::mem::size_of::<[f64; 4]>() as f64 > MAX_BYTES as f64 {
        return Err(RimError::Limit);
    }
    Ok((along as usize, across as usize, ring as usize))
}
impl Perimeter {
    pub(super) fn sample_count(d: Dimensions) -> Result<usize, RimError> {
        Ok(layout(d)?.2 * 4)
    }
    pub(super) fn new(d: Dimensions) -> Result<Self, RimError> {
        let (along, across, ring) = layout(d)?;
        let (l, w) = (d.length / 2., d.width / 2.);
        let (rl, rw) = (l * 0.55, w * 0.86);
        let mut xy = Vec::with_capacity(ring);
        if xy.capacity() * std::mem::size_of::<[f64; 4]>() > MAX_BYTES {
            return Err(RimError::Limit);
        }
        for i in 0..=along {
            let x = -l + 2. * l * i as f64 / along as f64;
            let rx = -rl + 2. * rl * i as f64 / along as f64;
            xy.push([x, w, rx, rw]);
            xy.push([x, -w, rx, -rw]);
        }
        for i in 1..across {
            let y = -w + 2. * w * i as f64 / across as f64;
            let ry = -rw + 2. * rw * i as f64 / across as f64;
            xy.push([l, y, rl, ry]);
            xy.push([-l, y, -rl, ry]);
        }
        let floor = (d.height * 0.12).clamp(0.15, 0.26);
        Ok(Self {
            xy,
            heights: [floor, floor + 0.3, d.height * 0.6, d.height],
            height: d.height,
        })
    }
    pub(super) fn len(&self) -> usize {
        self.xy.len() * 4
    }
    pub(super) fn at(&self, i: usize) -> V {
        let z = self.heights[i / self.xy.len()];
        let p = self.xy[i % self.xy.len()];
        let k = if z == self.height { 2 } else { 0 };
        V::new(p[k], p[k + 1], z)
    }
    pub(super) fn points(&self) -> impl Iterator<Item = V> + '_ {
        (0..self.len()).map(|i| self.at(i))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_rings_preserve_every_source_word_and_storage_budget() {
        for d in [
            Dimensions {
                length: 4.2,
                width: 1.75,
                height: 1.45,
            },
            Dimensions {
                length: 8.5,
                width: 2.5,
                height: 3.2,
            },
        ] {
            let p = Perimeter::new(d).unwrap();
            let (l, w) = (d.length / 2., d.width / 2.);
            let floor = (d.height * 0.12).clamp(0.15, 0.26);
            let (along, across) = (
                (d.length / 0.35).ceil() as usize,
                (d.width / 0.35).ceil() as usize,
            );
            let mut original = Vec::new();
            for z in [floor, floor + 0.3, d.height * 0.6, d.height] {
                let (wide, long) = if z == d.height {
                    (w * 0.86, l * 0.55)
                } else {
                    (w, l)
                };
                for i in 0..=along {
                    let x = -long + 2. * long * i as f64 / along as f64;
                    original.push(V::new(x, wide, z));
                    original.push(V::new(x, -wide, z));
                }
                for i in 1..across {
                    let y = -wide + 2. * wide * i as f64 / across as f64;
                    original.push(V::new(long, y, z));
                    original.push(V::new(-long, y, z));
                }
            }
            assert_eq!(p.len(), original.len());
            assert_eq!(Perimeter::sample_count(d).unwrap(), original.len());
            assert!(p.xy.capacity() * std::mem::size_of::<[f64; 4]>() <= MAX_BYTES);
            for (a, b) in p.points().zip(original) {
                assert_eq!(
                    a.to_array().map(f64::to_bits),
                    b.to_array().map(f64::to_bits)
                );
            }
        }
        let d = Dimensions {
            length: 8.5,
            width: 2.5,
            height: 3.2,
        };
        assert_eq!(Perimeter::sample_count(d), Ok(264));
        assert_eq!(
            Perimeter::sample_count(Dimensions { length: 1e6, ..d }),
            Err(RimError::Limit)
        );
        assert_eq!(
            Perimeter::sample_count(Dimensions {
                height: f64::NAN,
                ..d
            }),
            Err(RimError::Invalid)
        );
    }
}
