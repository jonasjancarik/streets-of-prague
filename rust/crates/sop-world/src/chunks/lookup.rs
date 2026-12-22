//! Exact chunk indexing. The slots point into the output already owned by
//! this batch. Never infer identity from the fingerprint alone.
use super::{MAX_CHUNK_TRIANGLES, Vertex, vertex_key};
use std::collections::HashMap;

const _: () = assert!(3 * MAX_CHUNK_TRIANGLES <= u16::MAX as usize);
const MAX_PROBES: usize = 32;

pub(super) enum Lookup {
    Exact(Vec<u32>),
    General(HashMap<[u32; 11], u32>),
}

// Mix the attribute bits independently of the vertex order. Positions and
// normals alone cannot distinguish adjacent paint, pavement and UV seams.
#[inline]
fn fingerprint(k: &[u32; 11]) -> u32 {
    let a = k[0] ^ k[3].rotate_left(11) ^ k[6].rotate_left(21) ^ k[9].rotate_left(5);
    let b = k[1] ^ k[4].rotate_left(17) ^ k[7].rotate_left(9) ^ k[10].rotate_left(25);
    let c = k[2] ^ k[5].rotate_left(13) ^ k[8].rotate_left(23);
    let h = a.wrapping_mul(0x9e3779b1) ^ b.wrapping_mul(0x85ebca77) ^ c.wrapping_mul(0xc2b2ae3d);
    let h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    h ^ (h >> 16)
}

impl Lookup {
    pub(super) fn new(corners: usize, normalize_zero: bool) -> Self {
        debug_assert!(corners <= 3 * MAX_CHUNK_TRIANGLES);
        if normalize_zero {
            Self::General(HashMap::new())
        } else {
            // At most four 32-bit slots per input corner. Half load or less.
            Self::Exact(vec![0; (corners * 2).next_power_of_two()])
        }
    }

    /// The caller immediately appends the vertex iff this returns output.len().
    #[inline]
    pub(super) fn index(&mut self, output: &[Vertex], v: &Vertex, normalize_zero: bool) -> u32 {
        if let Self::Exact(slots) = self {
            let hash = fingerprint(bytemuck::cast_ref(v));
            let mask = slots.len() - 1;
            let tag = hash & 0xffff_0000;
            for step in 0..MAX_PROBES {
                let slot = &mut slots[(hash as usize).wrapping_add(step) & mask];
                if *slot == 0 {
                    *slot = tag | (output.len() as u32 + 1);
                    return output.len() as u32;
                }
                if *slot & 0xffff_0000 == tag {
                    let i = (*slot & 0xffff) - 1;
                    if bytemuck::bytes_of(&output[i as usize]) == bytemuck::bytes_of(v) {
                        return i;
                    }
                }
            }
            // Bound work on clustered inputs. Drop the scratch table before
            // filling the original randomized lookup, preserving first use.
            *self = Self::General(HashMap::new());
            let Self::General(map) = self else {
                unreachable!()
            };
            for (i, old) in output.iter().enumerate() {
                map.insert(vertex_key(old, false), i as u32);
            }
        }
        let Self::General(map) = self else {
            unreachable!()
        };
        *map.entry(vertex_key(v, normalize_zero))
            .or_insert(output.len() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn vertex(n: u32) -> Vertex {
        Vertex {
            position: [1., -2., 3.],
            color: [0.2, 0.4, 0.8],
            normal: [0., 1., 0.],
            uv: [n as f32, 0.],
        }
    }

    #[test]
    fn exact_lookup_preserves_every_attribute_and_first_use() {
        let mut table = Lookup::new(3 * MAX_CHUNK_TRIANGLES, false);
        let mut reference = HashMap::new();
        let mut output = Vec::new();
        for n in 0..(3 * MAX_CHUNK_TRIANGLES) as u32 {
            let mut v = vertex(n % 2048);
            let bits: &mut [u32; 11] = bytemuck::cast_mut(&mut v);
            let i = (n / 2048 % 11) as usize;
            bits[i] ^= 1 << 31;
            let expected = *reference
                .entry(vertex_key(&v, false))
                .or_insert(output.len() as u32);
            let actual = table.index(&output, &v, false);
            assert_eq!(actual, expected);
            if actual as usize == output.len() {
                output.push(v);
            }
        }
        let v = vertex(0);
        let mut other = v;
        other.normal[0] = -0.;
        for normalize in [true, false] {
            let mut table = Lookup::new(3, normalize);
            assert_eq!(table.index(&[], &v, normalize), 0);
            assert_eq!(table.index(&[v], &other, normalize), u32::from(!normalize));
        }
    }

    #[test]
    fn probe_limit_rebuilds_from_the_previous_indices() {
        // Populate a real cluster of distinct keys with the same home slot.
        let mut table = Lookup::new(48, false);
        let mut output = Vec::new();
        for n in 0..100_000 {
            let v = vertex(n);
            if fingerprint(bytemuck::cast_ref(&v)) & 127 != 0 {
                continue;
            }
            let index = table.index(&output, &v, false);
            assert_eq!(index as usize, output.len());
            output.push(v);
            if output.len() > MAX_PROBES {
                break;
            }
        }
        assert!(matches!(table, Lookup::General(_)));
        for (i, v) in output.iter().enumerate() {
            assert_eq!(table.index(&output, v, false), i as u32);
        }
    }
}
