//! Static source masonry0, display9, atlas1/5 and metal6/8/15. No guessed UVs/tags.
use super::*;
/// One cold8192-triangle batch only. Includes full-word hash table, unique source
/// ordinals and indices while final exact-capacity streams are constructed.
pub(super) const INDEX_SCRATCH_BYTES: usize = 8 * 1024 * 1024;
fn pair(
    source: &building_stone::CompleteFacade,
    i: usize,
) -> (Vertex, building_stone::FacadeVertex) {
    (
        Vertex {
            position: source.positions()[i],
            normal: source.normals()[i],
            color: source.colors()[i],
            uv: [0.; 2],
        },
        building_stone::FacadeVertex {
            facade: source.facades()[i],
            detail: source.details()[i],
            sky: source.input().sky[i],
        },
    )
}
fn words(v: &Vertex, a: &building_stone::FacadeVertex) -> [u32; 20] {
    let mut key = [0; 20];
    for (out, value) in key.iter_mut().zip(
        v.position
            .iter()
            .chain(&v.normal)
            .chain(&v.color)
            .chain(&v.uv)
            .chain(&a.facade)
            .chain(&a.detail)
            .chain(std::iter::once(&a.sky)),
    ) {
        *out = value.to_bits();
    }
    key
}
pub(super) fn partition(
    source: &building_stone::CompleteFacade,
    family: FacadeFamily,
) -> Result<Vec<StoneChunk>> {
    partition_range(source, family, 0..source.positions().len())
}

pub(super) fn partition_range(
    source: &building_stone::CompleteFacade,
    family: FacadeFamily,
    vertices: std::ops::Range<usize>,
) -> Result<Vec<StoneChunk>> {
    ensure!(vertices.start.is_multiple_of(3) && vertices.end.is_multiple_of(3)
        && vertices.start <= vertices.end && vertices.end <= source.positions().len(),
        "complete facade partition range");
    let selected = |kind: f32| match family {
        FacadeFamily::Display => kind == 9.,
        FacadeFamily::Atlas => kind == 1. || kind == 5.,
        FacadeFamily::Masonry => kind == 0.,
        FacadeFamily::Paint => kind == 11. || kind == 12.,
        FacadeFamily::Finish => matches!(kind, 7. | 10. | 14. | 16.),
        FacadeFamily::ShopSign => kind == 13.,
        FacadeFamily::Metal => kind == 6. || kind == 8. || kind == 15.,
        FacadeFamily::Stone | FacadeFamily::Shell |FacadeFamily::Shelter|FacadeFamily::RoofClutter|FacadeFamily::OsmBuilding|FacadeFamily::FlatEquipment|FacadeFamily::RoofSurface|FacadeFamily::RoofFitting(_)=> false,
    };
    let n = source.positions().len() / 3;
    ensure!(n <= building_stone::MAX_PRIMARY_VERTICES / 3, "display source triangle cap");
    let count = source
        .details()[vertices.clone()]
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|t| selected(t[0][2]))
        .count();
    let mut order = Vec::new();
    order.try_reserve_exact(count)?;
    for (offset, p) in source.positions()[vertices.clone()].as_chunks::<3>().0.iter().enumerate() {
        let t = offset + vertices.start / 3;
        if !selected(source.details()[t * 3][2]) {
            continue;
        }
        let c = [
            (p[0][0] + p[1][0] + p[2][0]) / 3.,
            (p[0][2] + p[1][2] + p[2][2]) / 3.,
        ];
        order.push((
            [(c[0] / 64.).floor() as i32, (c[1] / 64.).floor() as i32],
            t,
        ));
    }
    ensure!(
        count.saturating_mul(usize::BITS as usize + 16 + 60) <= MAX_WORK,
        "display partition work cap"
    );
    order.sort_unstable();
    let mut out = Vec::new();
    let mut chunks = 0;
    let mut at = 0;
    while at < order.len() {
        let cell = order[at].0;
        let mut end = at + 1;
        while end < order.len() && order[end].0 == cell {
            end += 1;
        }
        chunks += (end - at).div_ceil(8192);
        at = end;
    }
    out.try_reserve_exact(chunks)?;
    let mut start = 0;
    while start < order.len() {
        let cell = order[start].0;
        let mut end = start + 1;
        while end < order.len() && order[end].0 == cell && end - start < 8192 {
            end += 1;
        }
        let len = (end - start) * 3;
        // Preflight the worst bucket/growth envelope before any table allocation.
        // No position-only weld or signed-zero normalization is permitted.
        ensure!(
            len <= 8192 * 3 && len.next_power_of_two() * 2 * 96 + len * 12 <= INDEX_SCRATCH_BYTES,
            "typed facade index scratch bound"
        );
        let mut lookup = HashMap::<[u32; 20], u32>::new();
        lookup.try_reserve(len)?;
        ensure!(lookup.capacity() <= len * 2, "typed facade index capacity");
        let mut unique = Vec::<usize>::new();
        unique.try_reserve_exact(len)?;
        let mut chunk = StoneChunk {
            vertices: Vec::new(),
            attributes: Vec::new(),
            indices: Vec::new(),
            bounds: [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]],
            visibility: street(),
        };
        chunk.indices.try_reserve_exact(len)?;
        for &(_, t) in &order[start..end] {
            for i in t * 3..t * 3 + 3 {
                let (v, a) = pair(source, i);
                // Retain original corner-order bounds operations as well.
                for (axis, &p) in v.position.iter().enumerate() {
                    chunk.bounds[0][axis] = chunk.bounds[0][axis].min(p);
                    chunk.bounds[1][axis] = chunk.bounds[1][axis].max(p);
                }
                let next = unique.len() as u32;
                let index = *lookup.entry(words(&v, &a)).or_insert_with(|| {
                    unique.push(i);
                    next
                });
                chunk.indices.push(index);
            }
        }
        drop(lookup);
        chunk.vertices.try_reserve_exact(unique.len())?;
        chunk.attributes.try_reserve_exact(unique.len())?;
        for &i in &unique {
            let (v, a) = pair(source, i);
            chunk.vertices.push(v);
            chunk.attributes.push(a);
        }
        #[cfg(test)]
        for (&index, i) in chunk
            .indices
            .iter()
            .zip(order[start..end].iter().flat_map(|(_, t)| t * 3..t * 3 + 3))
        {
            let (v, a) = pair(source, i);
            assert_eq!(
                words(
                    &chunk.vertices[index as usize],
                    &chunk.attributes[index as usize]
                ),
                words(&v, &a)
            );
        }
        out.push(chunk);
        start = end;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_pair_key_contains_every_fallback_and_sidecar_word() {
        let mut v = Vertex {
            position: [1., 2., 3.],
            normal: [4., 5., 6.],
            color: [7., 8., 9.],
            uv: [10., 11.],
        };
        let a = building_stone::FacadeVertex {
            facade: [12., 13., 14., 15.],
            detail: [16., 17., 18., 19.],
            sky: 20.,
        };
        assert_eq!(
            words(&v, &a),
            std::array::from_fn(|i| ((i + 1) as f32).to_bits())
        );
        v.uv[0] = 0.;
        let positive = words(&v, &a);
        v.uv[0] = -0.;
        assert_ne!(words(&v, &a), positive, "signed zero is source data");
    }
}
