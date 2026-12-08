//! Native full-content Graph category, independent of the Source CPU Cache.
//! Current GraphMemory leases still admit/refund every real owner. The extra
//! scope is the existing single metadata worker and a concurrent World join;
//! it is not free Cache credit, an actor count, or a process-memory promise.
pub(crate) const LEGACY_BYTES:usize=128*1024*1024;
pub(crate) const WORKER_BYTES:usize=32*1024*1024;
pub(crate) const FINGERPRINT_BYTES:usize=16*1024*1024;
pub(crate) const INPUT_BYTES:usize=16*1024*1024;
pub(crate) fn full_city_bytes(map_pin:usize)->Option<usize>{
    LEGACY_BYTES.checked_add(WORKER_BYTES)?.checked_add(FINGERPRINT_BYTES)?.checked_add(INPUT_BYTES)?.checked_add(map_pin)
}
