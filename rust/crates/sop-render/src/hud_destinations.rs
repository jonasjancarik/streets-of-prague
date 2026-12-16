//! Source marker.ts edge arrow and distance. No hit regions or new rows.
//! The owned HUD allocation pays for both symbols and all glyphs.
use super::{MAX_VERTICES, Vertex, glyph};
use crate::navigation_indicators::destinations::{Distance, Edge};
use std::io::Write;

pub(super) fn append(out: &mut Vec<Vertex>, edges: [Option<Edge>; 2]) {
    let mut previous: Option<[f32; 2]> = None;
    for (index, edge) in edges.into_iter().enumerate() {
        let Some(e) = edge else { continue };
        // CSS arrow, label and collision offsets share the same logical
        // viewport, independently of the swapchain and 3D render scale.
        let [w, h] = e.viewport.map(|v| v as f32);
        let [mut x, mut y] = e.pixel.map(|v| v as f32);
        let mut bytes = [0u8; 16];
        let mut text = &mut bytes[..];
        match e.distance {
            Distance::Metres(d) => write!(text, "{d} m"),
            Distance::TenthsKm(d) => write!(text, "{}.{} km", d / 10, d % 10),
        }
        .expect("u32 distance fits fixed label");
        let n = 16 - text.len();
        let pixels = bytes[..n]
            .iter()
            .map(|&ch| {
                glyph(ch as char)
                    .rows()
                    .iter()
                    .map(|v| v.count_ones() as usize)
                    .sum::<usize>()
            })
            .sum::<usize>();
        let required = 12 + pixels * 6;
        if out.len() + required > MAX_VERTICES {
            continue;
        }
        // Keep both arrows readable when the player picks a nearby job site.
        if let Some([a, b]) = previous
            && f32::abs(a - x) < 98.
            && f32::abs(b - y) < 56.
        {
            if x <= 54. || x >= w - 54. {
                y += if y > h * 0.5 { -60. } else { 60. };
            } else {
                x += if x > w * 0.5 { -104. } else { 104. };
            }
        }
        previous = Some([x, y]);
        let color = if index == 0 {
            [94. / 255., 230. / 255., 168. / 255.]
        } else {
            [108. / 255., 196. / 255., 1.]
        };
        let mut vertex = |u: f32, v: f32, color| {
            out.push(Vertex {
                position: [2. * u / w - 1., 1. - 2. * v / h, 0.],
                normal: [0., 1., 0.],
                color,
                uv: [0.; 2],
            })
        };
        let half = (n as f32 * 6. + 4.).max(17.);
        for [u, v] in [
            [-half, -16.],
            [-half, 35.],
            [half, -16.],
            [half, -16.],
            [-half, 35.],
            [half, 35.],
        ] {
            vertex(x + u, y + v, [0.012, 0.018, 0.024]);
        }
        let (sin, cos) = (e.degrees as f32).to_radians().sin_cos();
        // Source HEAD viewBox 20x20 scaled to 24px, clockwise in screen space.
        for [u, v] in [
            [0., -9.],
            [-8., 9.],
            [0., 4.5],
            [0., -9.],
            [0., 4.5],
            [8., 9.],
        ] {
            vertex(
                x + 1.2 * (u * cos - v * sin),
                y + 1.2 * (u * sin + v * cos),
                color,
            );
        }
        for (i, &ch) in bytes[..n].iter().enumerate() {
            for (row, bits) in glyph(ch as char).rows().into_iter().enumerate() {
                for col in 0..5 {
                    if bits & (1 << (4 - col)) == 0 {
                        continue;
                    }
                    let left = x - 6. * n as f32 + 1. + i as f32 * 12. + col as f32 * 2.;
                    let top = y + 13. + row as f32 * 2.;
                    for [u, v] in [[0., 0.], [0., 2.], [2., 0.], [2., 0.], [0., 2.], [2., 2.]] {
                        vertex(left + u, top + v, color);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coexisting_navigation_goals_preserve_hud_cells_and_retained_storage() {
        let mut hud = super::super::State::new();
        let rows = ["WALK".to_owned()];
        hud.update(&rows, 800, 600).unwrap();
        let count = hud.vertices().len();
        let cost = hud.retained_bytes();
        let e = Some(Edge {
            viewport: [800, 600],
            pixel: [54, 300],
            degrees: -90,
            distance: Distance::Metres(12),
        });
        hud.edges([e, e]);
        assert!(hud.update(&rows, 800, 600).unwrap());
        let points = &hud.vertices()[count..];
        assert!(
            !points.is_empty()
                && points
                    .iter()
                    .all(|v| v.position.iter().all(|x| x.abs() <= 1.))
        );
        assert_eq!(hud.layout().unwrap().rows, 1);
        assert_eq!(hud.retained_bytes(), cost);
        hud.edges([e, e]);
        assert!(!hud.update(&rows, 800, 600).unwrap());
        // Same pixels in a 2x swapchain. Only the logical viewport changed.
        let first = hud.vertices()[count].position;
        let scaled = e.map(|edge| Edge {
            viewport: [400, 300],
            pixel: [54, 150],
            ..edge
        });
        hud.edges([scaled, scaled]);
        assert!(hud.update(&rows, 800, 600).unwrap());
        let next = hud.vertices()[count].position;
        assert!(((next[0] + 1.) - 2. * (first[0] + 1.)).abs() < 1e-6);
        assert!(
            hud.vertices()[count..]
                .iter()
                .all(|v| v.position.iter().all(|n| n.abs() <= 1.))
        );
        assert_eq!(hud.retained_bytes(), cost);
        hud.edges([None; 2]);
        assert!(hud.update(&rows, 800, 600).unwrap());
        assert_eq!(hud.vertices().len(), count);
    }
}
