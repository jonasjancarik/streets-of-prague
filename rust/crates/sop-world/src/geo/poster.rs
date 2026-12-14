//! Source startmap.ts outside fill. The same projected rings used for the
//! outline cut holes in a sheet covering all supported Prague map views.
//! CPU only and independent of currently streamed city tiles.
use super::LocalProjection;
use anyhow::{Result, ensure};

pub fn exterior(projection: &LocalProjection, rings: &[Vec<f64>]) -> Result<Vec<[f32; 2]>> {
    // The pinned prague.json has 981 vertices. This bounds triangulation
    // work and temporary storage even if the embedded source changes.
    ensure!(
        (1..=32).contains(&rings.len())
            && rings
                .iter()
                .all(|r| (6..=2048).contains(&r.len()) && r.len() % 2 == 0),
        "Prague map ring extent"
    );
    let len = rings.iter().map(Vec::len).sum::<usize>();
    ensure!(len <= 2048, "Prague boundary vertex budget");
    let mut points = Vec::with_capacity(len + 8);
    const R: f64 = 1_000_000.;
    points.extend([-R, -R, R, -R, R, R, -R, R]);
    let mut holes = Vec::with_capacity(rings.len());
    for r in rings {
        holes.push(points.len() / 2);
        for &[lon, lat] in r.as_chunks::<2>().0 {
            let at = projection.to_local(lon, lat)?;
            ensure!(
                at.iter().all(|v| v.is_finite() && v.abs() < R),
                "outside poster map"
            );
            points.extend(at);
        }
    }
    let indices = earcutr::earcut(&points, &holes, 2)?;
    ensure!(
        !indices.is_empty()
            && indices.len() % 3 == 0
            && indices.len() <= 3 * (points.len() / 2 + 2 * holes.len() - 2),
        "Prague map outside faces"
    );
    let mut vertices = Vec::new();
    vertices.try_reserve_exact(indices.len())?;
    for i in indices {
        let p = points
            .as_chunks::<2>()
            .0
            .get(i)
            .ok_or_else(|| anyhow::anyhow!("Prague outside index"))?;
        vertices.push(p.map(|v| v as f32));
    }
    Ok(vertices)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_mask_preserves_the_city_and_shades_outside() {
        #[derive(serde::Deserialize)]
        struct Prague {
            rings: Vec<Vec<f64>>,
        }
        let city: Prague =
            serde_json::from_slice(include_bytes!("../../../../../src/prague.json")).unwrap();
        let projection = LocalProjection::new([14.2244, 49.9419, 14.7068, 50.1774]).unwrap();
        let vertices = exterior(&projection, &city.rings).unwrap();
        let covered = |p: [f64; 2]| {
            vertices.as_chunks::<3>().0.iter().any(|tri| {
                let side = |a: [f32; 2], b: [f32; 2]| {
                    let [x, y] = a.map(f64::from);
                    (f64::from(b[0]) - x) * (p[1] - y) - (f64::from(b[1]) - y) * (p[0] - x)
                };
                let [a, b, c] = *tri;
                let edges = [side(a, b), side(b, c), side(c, a)];
                edges.iter().all(|&d| d >= 0.) || edges.iter().all(|&d| d <= 0.)
            })
        };
        let ring = &city.rings[0];
        let mut inside_count = 0;
        for i in -23..24 {
            for j in -17..18 {
                let p = [i as f64 * 842. + 0.7, j as f64 * 887. + 0.4];
                let [x, y] = projection.to_lon_lat(p[0], p[1]).unwrap();
                let mut odd = false;
                for a in (0..ring.len()).step_by(2) {
                    let b = (a + 2) % ring.len();
                    if (ring[a + 1] > y) != (ring[b + 1] > y)
                        && x < ring[a]
                            + (ring[b] - ring[a]) * (y - ring[a + 1]) / (ring[b + 1] - ring[a + 1])
                    {
                        odd = !odd;
                    }
                }
                inside_count += usize::from(odd);
                assert_ne!(covered(p), odd, "{p:?}");
            }
        }
        assert!((400..1000).contains(&inside_count));
        assert!(exterior(&projection, &[vec![0.; 2050]]).is_err());
    }
}
