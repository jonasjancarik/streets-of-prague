//! Static source masonry0, display9, atlas1/5 and metal6/8/15. No guessed UVs/tags.
use super::*;
pub(super) fn partition(
    source: &building_stone::CompleteFacade,
    family: FacadeFamily,
) -> Result<Vec<StoneChunk>> {
    let selected = |kind: f32| match family {
        FacadeFamily::Display => kind == 9.,
        FacadeFamily::Atlas => kind == 1. || kind == 5.,
        FacadeFamily::Masonry => kind == 0.,
        FacadeFamily::Paint => kind == 11. || kind == 12.,
        FacadeFamily::Finish => matches!(kind, 7. | 10. | 14. | 16.),
        FacadeFamily::ShopSign => kind == 13.,
        FacadeFamily::Metal => kind == 6. || kind == 8. || kind == 15.,
        FacadeFamily::Stone => false,
    };
    let f = source.input();
    let n = source.positions().len() / 3;
    ensure!(n <= 131070 / 3, "display source triangle cap");
    let count = source
        .details()
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|t| selected(t[0][2]))
        .count();
    let mut order = Vec::new();
    order.try_reserve_exact(count)?;
    for (t, p) in source.positions().as_chunks::<3>().0.iter().enumerate() {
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
        count.saturating_mul(usize::BITS as usize + 16) <= MAX_WORK,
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
        let mut chunk = StoneChunk {
            vertices: Vec::new(),
            attributes: Vec::new(),
            indices: Vec::new(),
            bounds: [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]],
            visibility: street(),
        };
        chunk.vertices.try_reserve_exact(len)?;
        chunk.attributes.try_reserve_exact(len)?;
        chunk.indices.try_reserve_exact(len)?;
        // Expanded sequential identity deliberately preserves every bit from
        // BOTH streams, including coincident vertices with different sidecars.
        for &(_, t) in &order[start..end] {
            for (i, &sky) in f.sky.iter().enumerate().skip(t * 3).take(3) {
                let p = source.positions()[i];
                for (axis, &v) in p.iter().enumerate() {
                    chunk.bounds[0][axis] = chunk.bounds[0][axis].min(v);
                    chunk.bounds[1][axis] = chunk.bounds[1][axis].max(v);
                }
                chunk.indices.push(chunk.vertices.len() as u32);
                chunk.vertices.push(Vertex {
                    position: p,
                    normal: source.normals()[i],
                    color: source.colors()[i],
                    uv: [0.; 2],
                });
                chunk.attributes.push(building_stone::FacadeVertex {
                    facade: source.facades()[i],
                    detail: source.details()[i],
                    sky,
                });
            }
        }
        out.push(chunk);
        start = end;
    }
    Ok(out)
}
