//! Cold exact-bit lookup. Stores only layer/vertex references into the actual
//! f64 positions; no coordinate quantization, topology welding or new faces.
use super::{Error, Layer, Result, vector};
use std::mem::size_of;
#[derive(Clone, Copy)]
pub(super) struct Entry {
    layer: u32,
    vertex: u32,
}
pub(crate) struct Index {
    slots: Vec<Entry>,
}
impl Index {
    pub fn bytes(vertices: usize) -> Result<usize> {
        vertices
            .checked_mul(2)
            .and_then(|n| n.max(2).checked_next_power_of_two())
            .and_then(|n| n.checked_mul(size_of::<Entry>()))
            .ok_or(Error::Limit("vertex index"))
    }
    pub fn new(vertices: usize) -> Result<Self> {
        let n = Self::bytes(vertices)? / size_of::<Entry>();
        let mut slots = vector(n)?;
        slots.resize(
            n,
            Entry {
                layer: u32::MAX,
                vertex: 0,
            },
        );
        Ok(Self { slots })
    }
    pub fn retained_bytes(&self) -> usize {
        self.slots.capacity() * size_of::<Entry>()
    }
    /// Returns an exact existing index or one empty slot, with every probe
    /// reported to the caller's existing work budget before any mutation.
    pub fn find(
        &self,
        layer: usize,
        bits: [u64; 3],
        layers: &[Layer],
        work: usize,
    ) -> Result<(usize, Option<u32>, usize)> {
        self.find_by(layer,bits,|layer,vertex|layers[layer].positions[vertex].map(f64::to_bits),work)
    }
    /// Same bounded hash/probe protocol over another actual f64 position owner.
    /// No coordinate conversion/quantization or second index implementation.
    pub(crate) fn find_by(&self,layer:usize,bits:[u64;3],position:impl Fn(usize,usize)->[u64;3],work:usize)->Result<(usize,Option<u32>,usize)>{
        let mut hash = (layer as u64).wrapping_add(0x9e3779b97f4a7c15);
        for word in bits {
            hash ^= word
                .wrapping_add(0x9e3779b97f4a7c15)
                .wrapping_add(hash << 6)
                .wrapping_add(hash >> 2);
            hash = (hash ^ (hash >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        }
        let mask = self.slots.len() - 1;
        let start = hash as usize & mask;
        for probes in 1..=self.slots.len().min(work) {
            let slot = (start + probes - 1) & mask;
            let entry = self.slots[slot];
            if entry.layer == u32::MAX {
                return Ok((slot, None, probes));
            }
            if entry.layer as usize == layer
                && position(layer,entry.vertex as usize) == bits
            {
                return Ok((slot, Some(entry.vertex), probes));
            }
        }
        Err(Error::Limit("vertex index probes"))
    }
    pub fn insert(&mut self, slot: usize, layer: usize, vertex: u32) {
        debug_assert_eq!(self.slots[slot].layer, u32::MAX);
        self.slots[slot] = Entry {
            layer: layer as u32,
            vertex,
        };
    }
}
