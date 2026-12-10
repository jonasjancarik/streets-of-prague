//! Actual double-precision floor corners immediately before the bore output
//! cast. Only the private cutter constructs these; the immutable World owns them.
#[derive(Default)]
pub(crate) struct Witness {
    pub(super) triangles: Vec<[[f64; 3]; 3]>,
}
impl Witness {
    pub(crate) fn retained_bytes(&self) -> usize {
        self.triangles.capacity() * std::mem::size_of::<[[f64; 3]; 3]>()
    }
    pub(crate) fn triangles(&self) -> &[[[f64; 3]; 3]] {
        &self.triangles
    }
}
