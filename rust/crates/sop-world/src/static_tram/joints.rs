//! A map line can end at a change of paving, a switch or a tile cut.
//! Use the same transverse axis on all continuations. Offsetting each
//! polyline along its own tangent leaves a wedge on the outside rail.
use super::{Meter, Result, ensure};
type P = [f64; 2];
const ALIGNMENT: f64 = 0.8;

struct End {
    point: P,
    across: P,
    embedded: bool,
}

pub(super) struct Joints(Vec<End>);

impl Joints {
    pub fn bytes(&self) -> usize {
        self.0.capacity() * size_of::<End>()
    }

    pub fn new(
        formed: &[Vec<P>],
        embedded: &[Vec<P>],
        halo: &[Vec<P>],
        decks: &[Vec<Vec<P>>],
        m: &mut Meter<'_>,
    ) -> Result<Self> {
        let n = 2
            * (formed.len()
                + embedded.len()
                + halo.len()
                + decks.iter().map(Vec::len).sum::<usize>());
        ensure!(n <= 65536, "tram joint endpoints");
        m.work((n * (1 + n.max(1).ilog2() as usize)) as u64)?;
        m.phase(n * size_of::<End>())?;
        let mut ends = Vec::new();
        ends.try_reserve_exact(n)?;
        for (tracks, embedded) in [(formed, false), (embedded, true), (halo, false)]
            .into_iter()
            .chain(decks.iter().map(|runs| (runs.as_slice(), true)))
        {
            for line in tracks {
                if line.len() < 2 {
                    continue;
                }
                let last = line.len() - 1;
                for (p, q) in [(line[0], line[1]), (line[last], line[last - 1])] {
                    let (u, v) = (q[1] - p[1], p[0] - q[0]);
                    let len = u.hypot(v);
                    if len > 0.001 {
                        ends.push(End {
                            point: p,
                            across: [u / len, v / len],
                            embedded,
                        });
                    }
                }
            }
        }
        ends.sort_unstable_by_key(|e| e.point.map(f64::to_bits));
        // With exactly two ends the bisector can share the bend. Require
        // each half to meet the usual angular limit. A switch, a crossing
        // or two ends pointing back along the same road get no extra reach.
        m.work(ends.len() as u64)?;
        for group in ends.chunk_by_mut(|a, b| a.point == b.point) {
            let [a, b] = group else { continue };
            let dot = a.across[0] * b.across[0] + a.across[1] * b.across[1];
            // Normals point out from the joint, so cos(bend) = -dot.
            if dot <= -ALIGNMENT || -dot < 2. * ALIGNMENT * ALIGNMENT - 1. {
                continue;
            }
            let (x, y) = (a.across[0] - b.across[0], a.across[1] - b.across[1]);
            let len = x.hypot(y);
            a.across = [x / len, y / len];
            b.across = [-a.across[0], -a.across[1]];
        }
        m.external_bytes += ends.capacity() * size_of::<End>();
        Ok(Self(ends))
    }

    /// The sign follows the caller's orientation, including reversed map
    /// lines. Perpendicular crossings and nearby parallel tracks stay apart.
    pub fn at(&self, p: P, lateral: P, m: &mut Meter<'_>) -> Result<(P, bool)> {
        let key = p.map(f64::to_bits);
        let first = self.0.partition_point(|e| e.point.map(f64::to_bits) < key);
        m.work(1 + u64::from(self.0.len().max(1).ilog2()))?;
        let mut sum = [0., 0.];
        let mut embedded = false;
        for e in &self.0[first..] {
            if e.point != p {
                break;
            }
            m.work(1)?;
            let dot = e.across[0] * lateral[0] + e.across[1] * lateral[1];
            if dot.abs() < ALIGNMENT {
                continue;
            }
            sum[0] += e.across[0] * dot.signum();
            sum[1] += e.across[1] * dot.signum();
            embedded |= e.embedded;
        }
        let length = sum[0].hypot(sum[1]);
        Ok((
            if length > 0. {
                [sum[0] / length, sum[1] / length]
            } else {
                lateral
            },
            embedded,
        ))
    }
}
