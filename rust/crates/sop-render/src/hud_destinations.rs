//! Source marker.ts edge arrow and distance. No hit regions or new rows.
//! The owned HUD allocation pays for both symbols and all glyphs.
use super::{MAX_VERTICES, Vertex, typeface::Font};
use crate::navigation_indicators::destinations::{Distance, Edge};
use std::io::Write;

pub(super) fn append(out: &mut Vec<Vertex>, edges: [Option<Edge>; 2], street: Option<[f32;2]>) {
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
        let label = std::str::from_utf8(&bytes[..n]).expect("ASCII distance");
        let font = Font::display(16.);
        let required = 12 + n * 12; // arrow and type, including shadow
        if out.len() + required > MAX_VERTICES {
            continue;
        }
        let [right,bottom] = street.map_or([0.,0.],|[r,b]| [r*w+50.,b*h+24.]);
        if x < right && y < bottom {
            if bottom <= h - 24. && (x <= 54. || right > w - 50.) {
                y = bottom;
            } else if right <= w - 50. {
                x = right;
            }
        }
        // Keep both arrows readable when the player picks a nearby job site.
        if let Some([a, b]) = previous
            && f32::abs(a - x) < 98.
            && f32::abs(b - y) < 56.
        {
            if x <= 54. || x >= w - 54. {
                y += if y > h * 0.5 && (x >= right || y-60. >= bottom) { -60. } else { 60. };
            } else {
                x += if x > w * 0.5 && (y >= bottom || x-104. >= right) { -104. } else { 104. };
            }
        }
        previous = Some([x, y]);
        // CSS #5ee6a8 and #6cc4ff in the linear HUD pipeline.
        let color = if index == 0 { [0.112, 0.791, 0.392] } else { [0.15, 0.552, 1.] };
        let (sin, cos) = (e.degrees as f32).to_radians().sin_cos();
        // Source marker.ts centres the 24px icon, 2px gap and 16px label
        // as a group. Keep the shadow behind both elements.
        for (shift, ink) in [(1., [0.007, 0.004, 0.004]), (0., color)] {
            for [u, v] in [
                [0., -9.], [-8., 9.], [0., 4.5],
                [0., -9.], [0., 4.5], [8., 9.],
            ] {
                let px = x + shift + 1.2 * (u * cos - v * sin);
                let py = y - 9. + shift + 1.2 * (u * sin + v * cos);
                out.push(Vertex {
                    position: [2. * px / w - 1., 1. - 2. * py / h, 0.],
                    normal: [0., 1., 0.],
                    color: ink,
                    uv: [0.; 2],
                });
            }
            let mut left = x + shift - font.width(label) * 0.5;
            for ch in label.chars() {
                if ch != ' ' {
                    font.draw_scaled(out, [2. / w, 2. / h],
                        ch, [left, y + 19. + shift], ink);
                }
                left += font.advance(ch);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_route_confirmation_keeps_the_turn_marker_clear() {
        let mut hud = super::super::State::new();
        let mut rows = ["Route"; 16];
        rows[6] = "TUE 13:02   10,000 Kč   36 KM/H";
        rows[14] = "Opatovská · Háje";
        rows[15] = "730 m to go";
        hud.stage_street(10, 5);
        let arrow = Edge { viewport: [960,640], pixel: [54,285],
            degrees: -90, distance: Distance::Metres(320) };
        hud.edges([None,Some(arrow)]);
        hud.stage_street(10, 5);
        hud.update_gameplay(rows[0], &rows[1..], 960, 640, true).unwrap();
        let slice = hud.vertices();
        let marker = &slice[slice.len() - (12 + 12 * 4)..];
        assert!(marker.iter().all(|v| (1. - v.position[1]) * 320. >= 330.));
    }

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
