//! Cast ribs on Prague's tapered iron posts. The ribs and turned collar
//! stay inside the foot's existing bounds and travel with the solid body.
use super::detail::Writer;
use anyhow::{Result, ensure};
use sop_world::models::{furniture_benches::PreparedBenches, furniture_solids::Family};
use std::f32::consts::TAU;

const PANELS: usize = 12;
pub(crate) const EXTRA_BYTES: usize = PANELS * (6 + 3 * 2) * 3 * 44;

pub(crate) fn street(model: &PreparedBenches) -> Result<Vec<u8>> {
    let source = Family::Bollard.bytes(model, true);
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(source.len() + EXTRA_BYTES)?;
    bytes.extend_from_slice(source);
    let mut w = Writer(&mut bytes);
    for i in 0..PANELS {
        let step = TAU / PANELS as f32;
        let a = i as f32 * step;
        let (s, c) = (a + step * 0.5).sin_cos();
        let (sin, cos) = (0.5 * step).sin_cos();
        // The source is faceted, so measure out from the plane of each
        // panel. The raised centreline narrows into the foot and shoulder.
        let rib = |across: f32, y: f32, lift: f32| {
            let radius = 0.078 - 0.016 * (y - 0.120);
            let d = radius * cos + lift;
            let u = radius * sin * across;
            [d * s + u * c, y, d * c - u * s]
        };
        let left = rib(-0.45, 0.122, -0.0004);
        let right = rib(0.45, 0.122, -0.0004);
        let top_left = rib(-0.45, 0.618, -0.0004);
        let top_right = rib(0.45, 0.618, -0.0004);
        let foot = rib(0., 0.149, 0.0058);
        let head = rib(0., 0.596, 0.0058);
        w.triangle(0x29302e, left, right, foot);
        w.quad(0x39413e, [left, foot, head, top_left]);
        w.quad(0x39413e, [foot, right, top_right, head]);
        w.triangle(0x505751, top_left, head, top_right);

        // A narrow, aged brass ferrule follows the existing flare under
        // the dome. Its two chamfers catch light at different angles.
        let rim = |angle: f32, r: f32, y: f32| [r * angle.sin(), y, r * angle.cos()];
        for (r, y, q, h, colour) in [
            (0.085, 0.648, 0.090, 0.652, 0x645336),
            (0.090, 0.652, 0.092, 0.672, 0xa38852),
            (0.092, 0.672, 0.088, 0.676, 0xc0ad7a),
        ] {
            w.quad(
                colour,
                [
                    rim(a, r, y),
                    rim(a + step, r, y),
                    rim(a + step, q, h),
                    rim(a, q, h),
                ],
            );
        }
    }
    ensure!(
        bytes.len() == source.len() + EXTRA_BYTES,
        "bollard street mesh extent"
    );
    Ok(bytes)
}

#[test]
fn street_bollard_keeps_the_source_and_fits_its_original_bounds() {
    let model = PreparedBenches::prepare().unwrap();
    let source = Family::Bollard.bytes(&model, true);
    let bytes = street(&model).unwrap();
    let detail = bytes.strip_prefix(source).unwrap();
    assert_eq!(detail.len(), EXTRA_BYTES);
    let [low, high] = model.bounds(Family::Bollard, true);
    for v in detail.chunks_exact(44) {
        let p = bytemuck::pod_read_unaligned::<[f32; 11]>(v);
        assert!(p.iter().all(|n| n.is_finite()));
        for k in 0..3 {
            assert!((low[k]..=high[k]).contains(&p[k]));
        }
        assert!(
            p[0] * p[3] + p[2] * p[5] > 0.,
            "inward-facing rib or collar"
        );
    }
}
