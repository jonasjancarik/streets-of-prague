//! ground.ts deckLayers and railwayLayers. Runs only for tracks carried
//! by this level. No station file is injected into an ordinary map.
use super::{Kind, Meter, geometry::Geometry, paint::strips};
use anyhow::{Result, ensure};
type Point = [f64; 2];

fn sleepers(
    lines: &[&[Point]],
    m: &mut Meter<'_>,
    mut emit: impl FnMut([Point; 2]),
) -> Result<usize> {
    let mut total = 0;
    for line in lines {
        let mut next = 0.4;
        for pair in line.windows(2) {
            m.work(1)?;
            let [x, y] = pair[0];
            let dx = pair[1][0] - x;
            let dy = pair[1][1] - y;
            let len = dx.hypot(dy);
            ensure!(len.is_finite(), "station segment length");
            if len < 1e-6 {
                continue;
            }
            let ux = dx / len;
            let uy = dy / len;
            while next < len {
                m.work(1)?;
                total += 1;
                ensure!(total <= 8192, "station sleeper strip capacity");
                let cx = x + ux * next;
                let cy = y + uy * next;
                emit([
                    [cx - uy * 1.2, cy + ux * 1.2],
                    [cx + uy * 1.2, cy - ux * 1.2],
                ]);
                next += 0.85;
            }
            next -= len;
        }
    }
    Ok(total)
}

pub(super) fn layers(
    lines: &[&[Point]],
    station: bool,
    m: &mut Meter<'_>,
    mut append: impl FnMut(Geometry, Kind, &mut Meter<'_>) -> Result<()>,
) -> Result<()> {
    let base = m.external_bytes;
    if station {
        append(strips(lines, 1.6, false, m)?, Kind::StationBed, m)?;
        let n = sleepers(lines, m, |_| {})?;
        m.phase(n * size_of::<[Point; 2]>())?;
        let mut ties = Vec::new();
        ties.try_reserve_exact(n)?;
        m.external_bytes += ties.capacity() * size_of::<[Point; 2]>();
        sleepers(lines, m, |tie| ties.push(tie))?;
        let g = strips(&ties, 0.13, false, m)?;
        drop(ties);
        m.external_bytes = base;
        append(g, Kind::StationSleeper, m)?;
    }
    let count = lines.iter().map(|l| l.len()).sum::<usize>();
    m.work(2 * count as u64)?;
    m.phase(2 * (lines.len() * size_of::<Vec<Point>>() + count * size_of::<Point>()))?;
    let mut rails = Vec::new();
    rails.try_reserve_exact(2 * lines.len())?;
    for line in lines {
        for d in [0.72, -0.72] {
            rails.push(sop_core::network::offset_line(line, d));
        }
    }
    m.external_bytes += rails.capacity() * size_of::<Vec<Point>>()
        + rails
            .iter()
            .map(|r| r.capacity() * size_of::<Point>())
            .sum::<usize>();
    let (half, kind) = if station {
        (0.08, Kind::StationSteel)
    } else {
        (0.06, Kind::DeckSteel)
    };
    let g = strips(&rails, half, false, m)?;
    drop(rails);
    m.external_bytes = base;
    append(g, kind, m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::static_tram::{Budget, DeckRail, OUTPUT_BYTES, PREPARATION_BYTES};
    fn meter() -> Meter<'static> {
        Meter {
            budget: Budget {
                preparation_bytes: PREPARATION_BYTES,
                retained_bytes: OUTPUT_BYTES,
            },
            stats: Default::default(),
            profile: crate::ground_work::Profile::Shared,
            cancel: &|| false,
            external_bytes: 0,
        }
    }
    #[test]
    fn spacing_carries_over_bends_but_restarts_for_each_track() {
        let line = &[[0., 0.], [0.2, 0.], [0.2, 0.], [0.2, 1.1]][..];
        let mut ties = Vec::new();
        assert_eq!(
            sleepers(&[line, line], &mut meter(), |t| ties.push(t)).unwrap(),
            4
        );
        assert_eq!(ties[0], ties[2]);
        assert!((ties[1][0][1] - 1.05).abs() < 1e-10);
        assert!(sleepers(&[&[[0., 0.], [1e10, 0.]]], &mut meter(), |_| {}).is_err());
        let mut m = meter();
        m.cancel = &|| true;
        assert!(layers(&[line], true, &mut m, |_, _, _| panic!()).is_err());
    }
    #[test]
    #[ignore = "requires local Prague preview fixtures, raw geometry only"]
    fn all_preview_bridge_strips_match_typescript() {
        // Compare geometry in isolation. The preview build stamps differ
        // from the live index, so these are never applied to that map.
        for (station, file, expected) in [
            (false, "bridge-surfaces.json", (784, 2191519067u32)),
            (true, "station-tracks.json", (9510, 1490503206u32)),
        ] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../public/data/praha_now")
                .join(file);
            let root: serde_json::Value =
                serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            let tiles = root[if station { "tiles" } else { "tracks" }]
                .as_object()
                .unwrap();
            let mut keys = tiles.keys().collect::<Vec<_>>();
            keys.sort();
            let mut n = 0;
            let mut hash = 2166136261u32;
            for k in keys {
                let value = if station {
                    &tiles[k]["bridgeTracks"]
                } else {
                    &tiles[k]
                };
                let tracks: Vec<DeckRail> = serde_json::from_value(value.clone()).unwrap();
                for level in tracks
                    .iter()
                    .map(|t| t.level)
                    .collect::<std::collections::BTreeSet<_>>()
                {
                    let lines = tracks
                        .iter()
                        .filter(|t| t.level == level)
                        .map(|t| t.pts.as_slice())
                        .collect::<Vec<_>>();
                    let mut m = meter();
                    let mut order = Vec::new();
                    layers(&lines, station, &mut m, |g, kind, _| {
                        assert!(kind.railway());
                        order.push(kind);
                        n += g.indices.len() / 3;
                        for b in g
                            .positions
                            .iter()
                            .flatten()
                            .flat_map(|x| (*x as f32).to_le_bytes())
                            .chain(g.indices.iter().flat_map(|i| (*i as u32).to_le_bytes()))
                        {
                            hash = (hash ^ u32::from(b)).wrapping_mul(16777619);
                        }
                        Ok(())
                    })
                    .unwrap();
                    assert_eq!(m.external_bytes, 0);
                    if station {
                        assert_eq!(
                            order,
                            [Kind::StationBed, Kind::StationSleeper, Kind::StationSteel]
                        );
                    } else {
                        assert_eq!(order, [Kind::DeckSteel]);
                    }
                }
            }
            assert_eq!((n, hash), expected);
        }
    }
}
