//! Source plaques.ts. Partition the tablet into disjoint painted rectangles
//! so the whole face stays on the authored 12 mm plane, even at map scale.
use super::*;

impl Draw {
    pub(super) fn plaque(&mut self, at: DVec3, n: DVec3, right: DVec3, bronze: bool) -> Result<()> {
        ensure!(
            at.is_finite() && n.is_finite() && right.is_finite(),
            "invalid plaque mount"
        );
        let (ground, ink, edge) = if bronze {
            (0x6f5a33, 0xc7a25a, 0x4d3d22)
        } else {
            (0xc9c2b4, 0x4b443c, 0xa59d8e)
        };
        let start = self.vertices.len();
        let mut rect = |x0: f64, y0: f64, x1: f64, y1: f64, paint| {
            let point = |x: f64, y: f64| [(x - 128.) * (0.6 / 256.), (96. - y) * (0.44 / 192.)];
            let a = point(x0, y1);
            let b = point(x1, y1);
            let c = point(x1, y0);
            let d = point(x0, y0);
            self.push(&[a, b, c, a, c, d], at, n, right, 0.012, paint)
        };
        // Canvas strokeRect at (18,18) with lineWidth 2 covers [17,19].
        for (outer, inner, paint) in [(0., 10., edge), (10., 17., ground), (17., 19., ink)] {
            rect(outer, outer, 256. - outer, inner, paint)?;
            rect(outer, 192. - inner, 256. - outer, 192. - outer, paint)?;
            rect(outer, inner, inner, 192. - inner, paint)?;
            rect(256. - inner, inner, 256. - outer, 192. - inner, paint)?;
        }
        // The tablet texture uses a private Park-Miller sequence per variant.
        // Never advance the simulation RNG or invent inscription text.
        let mut state = if bronze { 8_u64 } else { 7 };
        let mut random = || {
            state = (state * 16807) % 2147483647;
            state as f64 / 2147483647.
        };
        let mut top = 19.;
        for y in [38., 64., 84., 104., 124., 144.] {
            rect(19., top, 237., y, ground)?;
            let (h, span) = if y == 38. {
                (9., 120.)
            } else {
                (5., 150. + random() * 40.)
            };
            let mut x = 128. - span / 2.;
            let end = 128. + span / 2.;
            let mut left = 19.;
            while x < end - 8. {
                let width = (10. + random() * 28.).min(end - x);
                rect(left, y, x, y + h, ground)?;
                rect(x, y, x + width, y + h, ink)?;
                left = x + width;
                x += width + 6.;
            }
            rect(left, y, 237., y + h, ground)?;
            top = y + h;
        }
        rect(19., top, 237., 173., ground)?;
        self.work += self.vertices.len() - start;
        self.peak_bytes = self
            .peak_bytes
            .max(self.vertices.capacity() * size_of::<PaintVertex>());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_tablets_cover_one_face_with_source_ink_and_outward_winding() {
        // fillRect counts and summed word areas from src/plaques.ts tablets().
        for (bronze, words, area, ink) in [
            (false, 33, 4340.654287994214, 0x4b443c),
            (true, 37, 4099.346749828826, 0xc7a25a),
        ] {
            let mut draw = Draw {
                panel_start: 0,
                scan_all_cells: false,
                vertices: vec![],
                texts: vec![],
                work: 0,
                peak_bytes: 0,
            };
            draw.plaque(DVec3::ZERO, DVec3::Z, DVec3::X, bronze)
                .unwrap();
            let mut total = 0.;
            let mut painted = 0.;
            let mut count = 0;
            for tri in draw.vertices.chunks_exact(3) {
                let p = |i: usize| DVec3::from_array(tri[i].position.map(f64::from));
                let a = (p(1) - p(0)).cross(p(2) - p(0)).z * 0.5;
                assert!(a > 0. && (p(0).z - 0.012).abs() < 1e-8);
                total += a;
                if tri[0].color == color(ink) {
                    painted += a;
                    count += 1;
                }
            }
            assert_eq!(count, (words + 4) * 2);
            assert!((total - 0.6 * 0.44).abs() < 1e-7);
            let pixels = painted * (256. * 192.) / (0.6 * 0.44);
            assert!((pixels - (area + 222. * 158. - 218. * 154.)).abs() < 0.01);
            assert!(draw.texts.is_empty());
        }
    }
}
