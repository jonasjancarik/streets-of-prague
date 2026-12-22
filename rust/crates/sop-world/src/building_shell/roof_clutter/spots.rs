//! Room between the things on a roof: none may come within 0.4 m of another.
use super::*;
pub(in crate::building_shell) const GAP: f64 = 0.4;

/// A footprint seen from above: middle, direction of the first half size, half sizes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spot {
    pub at: V,
    pub axis: [f64; 2],
    pub half: [f64; 2],
}
impl Spot {
    pub fn touches(&self, o: &Spot, gap: f64) -> bool {
        if (self.at[1] - o.at[1]).abs() > 4. {
            return false;
        }
        let d = [o.at[0] - self.at[0], o.at[2] - self.at[2]];
        let sides = |s: &Spot| [s.axis, [-s.axis[1], s.axis[0]]];
        let on = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
        let reach = |s: &Spot, a| (0..2).map(|k| on(sides(s)[k], a).abs() * s.half[k]).sum::<f64>();
        sides(self).into_iter().chain(sides(o)).all(|a| on(d, a).abs() < reach(self, a) + reach(o, a) + gap)
    }
}

/// The city model's chimneys (20 triangles each) and roof windows (2 each) that keep their
/// place, and the triangles of those that stand too near an earlier one. Chimneys go first.
pub(super) fn standing(vertices: &[Vertex], codes: &[u8], hidden: &[u32]) -> (Vec<Spot>, Vec<u32>) {
    let (mut spots, mut crowded) = (Vec::<Spot>::new(), Vec::new());
    let kept = |t: usize| hidden.binary_search(&(t as u32)).is_err();
    let p = |t: usize, k: usize| vertices[t * 3 + k].position.map(f64::from);
    for (code, size) in [(11, 20), (10, 2)] {
        let mut t = 0;
        while t + size <= codes.len() {
            if !(t..t + size).all(|i| codes[i] & 15 == code && kept(i)) {
                t += 1;
                continue;
            }
            let top = if size == 20 { t + 18 } else { t };
            let (a, b, c) = (p(top, 0), p(top, 1), p(top, 2));
            let (e, f) = ([b[0] - a[0], b[2] - a[2]], [c[0] - b[0], c[2] - b[2]]);
            let (w, d) = (e[0].hypot(e[1]), f[0].hypot(f[1]));
            if w > 0.05 && d > 0.05 {
                let spot = Spot { at: scale(add(a, c), 0.5), axis: e.map(|v| v / w), half: [w * 0.5, d * 0.5] };
                if spots.iter().any(|o| o.touches(&spot, GAP)) {
                    crowded.extend(t as u32..(t + size) as u32);
                } else {
                    spots.push(spot);
                }
            }
            t += size;
        }
    }
    crowded.sort_unstable();
    (spots, crowded)
}

/// Sinks what stands too near its neighbour into the attic, where nobody sees it, and
/// returns its triangles. It keeps its area and order, so the shell's bookkeeping holds.
pub(in crate::building_shell) fn thin_out(vertices: &mut [Vertex], codes: &[u8], hidden: &[u32]) -> Vec<u32> {
    let (_, crowded) = standing(vertices, codes, hidden);
    for &t in &crowded {
        for v in &mut vertices[t as usize * 3..t as usize * 3 + 3] {
            v.position[1] -= 5.;
        }
    }
    crowded
}

#[cfg(test)]
mod tests {
    use super::*;
    fn window(x: f64, z: f64, turn: f64) -> [Vertex; 6] {
        let (s, c) = turn.sin_cos();
        let q = [[-0.4, -0.5], [0.4, -0.5], [0.4, 0.5], [-0.4, 0.5]];
        [0, 1, 2, 0, 2, 3].map(|k: usize| {
            let [a, b] = q[k];
            let mut v: Vertex = bytemuck::Zeroable::zeroed();
            v.position = [(x + a * c - b * s) as f32, 10., (z + a * s + b * c) as f32];
            v
        })
    }
    #[test]
    fn the_later_of_two_windows_too_close_together_goes() {
        // The second overlaps the first at an angle, the third is 0.3 m off, the fourth 0.6 m.
        let mut v = [window(0., 0., 0.), window(0.5, 0.6, 0.4), window(-1.1, 0., 0.), window(1.4, 0., 0.)].concat();
        let codes = [10; 8];
        let gone = thin_out(&mut v, &codes, &[]);
        assert_eq!(gone, [2, 3, 4, 5]);
        assert!(v.iter().enumerate().all(|(i, v)| v.position[1] == if (6..18).contains(&i) { 5. } else { 10. }));
        // Sunk and hidden, they no longer count.
        let (spots, again) = standing(&v, &codes, &gone);
        assert!(spots.len() == 2 && again.is_empty());
    }
}
