//! Source fences.ts. Material decisions consume a physical contact, never move a car.
use super::{KINDS, Kind, Section, Vertex};
use anyhow::{Context, Result, ensure};

#[derive(Clone, Copy, Debug)]
pub struct Material {
    pub radius: f64,
    pub tough: f64,
    pub give: f64,
}
impl Kind {
    pub fn material(self) -> Material {
        let (radius, tough, give) = match self {
            Kind::Hedge => (0.4, 5., 0.2),
            Kind::GuardRail => (0.15, 14., 0.5),
            Kind::Fence | Kind::Railing | Kind::Chain => (0.12, 1.5, 0.04),
        };
        Material {
            radius,
            tough,
            give,
        }
    }

    pub fn vertices(self) -> usize {
        match self {
            Kind::Fence | Kind::GuardRail => 12,
            Kind::Hedge => 8 * 18,
            Kind::Railing => 4 * 6 * 6 + 2 * 6 * 3,
            Kind::Chain => 2 * (8 * 6 * 3 + 8 * 3) + 8 * 2 * 6,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fall {
    Positive,
    Negative,
}

impl Section {
    pub fn source_kind(&self) -> Result<Kind> {
        KINDS
            .get(self.kind as usize)
            .copied()
            .context("mapped fence kind")
    }
    pub fn fall(&self, [vx, vy]: [f64; 2]) -> Fall {
        let [a, b, c, d] = self.endpoints.map(f64::from);
        if vx * (d - b) - vy * (c - a) < 0. {
            Fall::Negative
        } else {
            Fall::Positive
        }
    }

    /// The caller supplies exactly one section copied from the immutable base mesh.
    pub fn lay(&self, side: Fall, vertices: &mut [Vertex]) -> Result<()> {
        let kind = self.source_kind()?;
        ensure!(vertices.len() == kind.vertices(), "fence vertex range");
        let [a, b, c, d] = self.endpoints.map(f64::from);
        let (dx, dy) = (c - a, d - b);
        let len = match dx.hypot(dy) {
            0. => 1.,
            v => v,
        };
        let sign = if side == Fall::Positive { 1. } else { -1. };
        let (ax, az) = (dx / len, -dy / len);
        let (nx, nz) = (dy / len * sign, dx / len * sign);
        let along = |[x, _, z]: [f64; 3]| (((x - a) * ax + (z + b) * az) / len).clamp(0., 1.);
        let mut low = [f64::INFINITY; 2];
        for v in vertices.iter() {
            let p = v.position.map(f64::from);
            let half = usize::from(along(p) >= 0.5);
            low[half] = low[half].min(p[1]);
        }
        if low[0].is_infinite() {
            low[0] = low[1];
        }
        if low[1].is_infinite() {
            low[1] = low[0];
        }
        for v in vertices {
            let p = v.position.map(f64::from);
            let [x, y, z] = p;
            let t = along(p);
            let ground = low[0] + (low[1] - low[0]) * t;
            let up = y - ground;
            if kind == Kind::Hedge {
                v.position[1] = (ground + up * 0.15) as f32;
                continue;
            }
            let out = (x - (a + dx * t)) * nx + (z + (b + dy * t)) * nz;
            v.position = [
                x + nx * (up - out),
                ground + 0.04 - out,
                z + nz * (up - out),
            ]
            .map(|v| v as f32);
            v.normal = if matches!(kind, Kind::Fence | Kind::GuardRail) {
                [0., 1., 0.]
            } else {
                let [mx, my, mz] = v.normal.map(f64::from);
                let mo = mx * nx + mz * nz;
                [mx + nx * (my - mo), -mo, mz + nz * (my - mo)].map(|v| v as f32)
            };
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_directions_match_source_lay_on_sloping_ground() {
        // Rolling hash of the position then normal f32 bits from src/fences.ts lay.
        let expected = [
            [1056595269, 3691713635],
            [670057655, 670057655],
            [1056595269, 3691713635],
            [2396450368, 2914988992],
            [32812031, 2910208003],
        ];
        for kind in KINDS {
            let s = Section {
                endpoints: [-3., -4., -1., -3.],
                height: 1.3,
                ground: 7.5,
                kind: kind as u32,
                first: 0,
            };
            for (i, vy) in [-3., 3.].into_iter().enumerate() {
                let mut vs = (0..kind.vertices())
                    .map(|j| {
                        let t = (j % 5) as f64 / 4.;
                        Vertex {
                            position: [
                                -3. + 2. * t + 0.06,
                                7. + t + (j % 3) as f64 * 0.65,
                                4. - t + 0.12,
                            ]
                            .map(|x| x as f32),
                            normal: [0.25, 0.5, -0.75],
                            uv: [1., 2.],
                        }
                    })
                    .collect::<Vec<_>>();
                s.lay(s.fall([1., vy]), &mut vs).unwrap();
                let hash = vs
                    .iter()
                    .flat_map(|v| v.position)
                    .chain(vs.iter().flat_map(|v| v.normal))
                    .fold(0u32, |h, x| h.wrapping_mul(31).wrapping_add(x.to_bits()));
                assert_eq!(hash, expected[kind as usize][i], "{kind:?} vy={vy}");
                assert!(vs.iter().all(|v| v.uv == [1., 2.]));
                assert!(s.lay(Fall::Positive, &mut vs[1..]).is_err());
            }
        }
    }
    #[test]
    fn hedge_ranges_follow_patch_local_buffers() {
        let rows = [0., 52., 2.].map(|x| Section {
            endpoints: [x, 0., x + 2., 0.],
            height: 1.5,
            ground: 0.,
            kind: Kind::Hedge as u32,
            first: 0,
        });
        let p = super::super::close::build(&rows, 32 << 20, 10_000_000, &|| false).unwrap();
        assert_eq!(p.sprays.len(), 3);
        let [a, b, c] = p.sprays[..] else {
            unreachable!()
        };
        assert_eq!([a.section, b.section, c.section], [0, 2, 1]);
        for ranges in [[a.skin, b.skin, c.skin], [a.leaves, b.leaves, c.leaves]] {
            assert_eq!(
                [ranges[0][0], ranges[1][0], ranges[2][0]],
                [0, ranges[0][1], 0]
            );
            assert!(ranges.iter().all(|r| r[1] > 0));
        }
    }
}
