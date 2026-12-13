//! Cold allocation plan over the authenticated packet, before its field copies.
use super::*;
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    /// Includes borrowed encoded packet plus conservative metadata/scan records.
    pub prepare_peak: usize,
    /// Owned decoded facade buffers/metadata, excluding encoded input.
    pub retained_bound: usize,
    /// Includes retained facade, replacement streams and sorting/hash scratch.
    pub apply_peak: usize,
    pub normal_vertices: usize,
    pub typed_bytes_bound: usize,
    pub primary_triangles: usize,
}
pub fn plan(bytes: &[u8], index: &MapIndex, tile: &TileMetadata, ipr: &[u8]) -> Result<Plan> {
    let (p, records) = scan(bytes, index, tile, ipr)?;
    let scan_bytes =
        word(bytes, 12)? * 8 + records.capacity() * size_of::<Record>() + p.ipr_triangles + 8192;
    let mut retained = word(bytes, 12)? * 8 + p.groups * size_of::<Group>() + 8192;
    let mut peak = bytes.len() + scan_bytes;
    let mut primary = 0;
    let mut normal = p.ipr_triangles * 3;
    let mut typed = 0;
    let mut scratch = 0;
    for r in &records {
        let n = r.fields[0].len() / 12;
        ensure!(
            n > 0
                && n <= building_stone::MAX_PRIMARY_VERTICES
                && n.is_multiple_of(3)
                && r.fields[0].len() == n * 12
                && r.fields[5].len() == n * 16,
            "facade plan attribute counts"
        );
        let borrowed = r.fields.iter().map(|r| r.len()).sum::<usize>();
        let mut stone = 0;
        let mut typed_n = 0;
        let mut cells = BTreeMap::<(u8, i32, i32), usize>::new();
        for (tri, at) in (r.fields[5].start..r.fields[5].end).step_by(48).enumerate() {
            let k = f32::from_le_bytes(bytes[at + 8..at + 12].try_into()?);
            ensure!(
                k.is_finite() && k.fract() == 0. && (0. ..=16.).contains(&k),
                "facade plan kind"
            );
            if (2. ..=4.).contains(&k) {
                stone += 3;
            }
            if typed_kind(k as usize, true) {
                typed_n += 3;
                let family = match k as usize {
                    2..=4 => 0,
                    9 => 1,
                    1 | 5 => 2,
                    0 => 3,
                    6 | 8 | 15 => 4,
                    13 => 5,
                    11 | 12 => 6,
                    _ => 7,
                };
                let mut centre = [0f32; 2];
                for (j, axis) in [0, 2].into_iter().enumerate() {
                    let mut values = [0f32; 3];
                    for (v, value) in values.iter_mut().enumerate() {
                        let at = r.fields[0].start + ((tri * 3 + v) * 3 + axis) * 4;
                        *value = f32::from_le_bytes(bytes[at..at + 4].try_into()?);
                        ensure!(value.is_finite(), "facade plan position");
                    }
                    // Same f32 centroid operation as each actual partitioner.
                    centre[j] = if family == 0 {
                        values[0] / 3. + values[1] / 3. + values[2] / 3.
                    } else {
                        (values[0] + values[1] + values[2]) / 3.
                    };
                }
                *cells
                    .entry((
                        family,
                        (centre[0] / 64.).floor() as i32,
                        (centre[1] / 64.).floor() as i32,
                    ))
                    .or_default() += 1;
            } else {
                normal += 3;
            }
        }
        let current = borrowed * 2 + stone * 176 + 4096;
        ensure!(current <= building_stone::DEFAULT_PEAK_BYTES, "facade plan group peak");
        peak = peak.max(bytes.len() + scan_bytes + retained + current);
        retained += borrowed + stone * 84 + 4096 + r.parents.len();
        primary += n / 3;
        let chunks = cells.values().map(|n| n.div_ceil(8192)).sum::<usize>();
        // Full-pair indexed families cannot exceed expanded exact streams.
        // Stone's deduplicated output
        // uses growing Vecs: cover2x stream capacity without assuming dedup.
        // The aggregate chunk Vec may grow2x; count real source family/cells.
        typed += (typed_n - stone) * 84 + stone * 168 + chunks * 2 * size_of::<FacadeChunk>();
        scratch = scratch.max(n * 48 + 4096);
    }
    ensure!(
        retained <= MAX_RETAINED_BYTES && peak <= MAX_PREPARATION_BYTES,
        "facade plan preparation budget"
    );
    let apply = retained
        + display::INDEX_SCRATCH_BYTES
        + (primary * (3 * 84 + 16 + size_of::<FacadeChunk>()) + p.ipr_triangles * 3 * 44)
            .max(typed + normal * 44 + scratch + p.ipr_triangles * 64 + 8192);
    ensure!(apply <= MAX_PREPARATION_BYTES, "facade plan apply budget");
    Ok(Plan {
        prepare_peak: peak,
        retained_bound: retained,
        apply_peak: apply,
        normal_vertices: normal,
        typed_bytes_bound: typed,
        primary_triangles: primary,
    })
}
