//! ChristmasTree placements and stall rows in the map's own local projection.
use crate::MapIndex;
#[derive(Debug)]
pub struct Site {
    pub index: usize,
    pub centre: [f64; 2],
    pub height: f64,
    pub stalls: Vec<[f64; 3]>,
}
type Row = (f64, f64, f64, usize, f64);
const SITES: [([f64; 2], f64, &[Row]); 4] = [
    (
        [14.42154, 50.08739],
        22.,
        &[(5.7, 5.6, 165., 5, 75.), (13.4, 7.7, 165., 5, 255.)],
    ),
    (
        [14.43626, 50.07542],
        14.,
        &[(-7.8, 0.2, 45., 4, 135.), (4.2, -8.1, 30., 3, 300.)],
    ),
    (
        [14.42530, 50.08290],
        15.,
        &[(-7.8, 16.3, 135., 6, 45.), (0.7, 24.7, 135., 6, 225.)],
    ),
    (
        [14.44998, 50.07790],
        12.,
        &[(-8., -5.4, 0., 4, 90.), (8., -5.4, 0., 4, 270.)],
    ),
];
pub fn sites(map: &MapIndex) -> anyhow::Result<Vec<Site>> {
    let mut sites = Vec::new();
    let Some([west, south, east, north]) = map.bbox_wgs84 else {
        return Ok(sites);
    };
    let projection = map.projection()?;
    sites.try_reserve_exact(SITES.len())?;
    for (index, ([lon, lat], height, rows)) in SITES.into_iter().enumerate() {
        if lon <= west || lon >= east || lat <= south || lat >= north {
            continue;
        }
        let centre = projection.to_local(lon, lat)?;
        let mut stalls = Vec::new();
        stalls.try_reserve_exact(rows.iter().map(|r| r.3).sum())?;
        for &(x, y, bearing, count, facing) in rows {
            let (s, c) = (bearing * std::f64::consts::PI / 180.).sin_cos();
            for i in 0..count {
                stalls.push([x + s * 3.6 * i as f64, y + c * 3.6 * i as f64, facing]);
            }
        }
        sites.push(Site {
            index,
            centre,
            height,
            stalls,
        });
    }
    Ok(sites)
}
