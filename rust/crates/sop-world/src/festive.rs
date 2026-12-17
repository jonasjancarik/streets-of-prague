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

#[cfg(not(target_arch = "wasm32"))]
pub const GEOMETRY_BYTES: usize = 33_090_024;
#[derive(serde::Deserialize)]
pub struct Catalogue {
    #[serde(rename="crownSeed")]
    pub crown_seed:u32,
    pub ranges: Vec<[u32; 5]>,
    pub flues: Vec<[f64; 5]>,
    pub count: usize,
}
#[cfg(not(target_arch = "wasm32"))]
pub fn geometry() -> anyhow::Result<(Catalogue, Vec<u8>)> {
    use std::io::Read;
    let meta: Catalogue =
        serde_json::from_slice(include_bytes!("../../../assets/festive-v1.json"))?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(GEOMETRY_BYTES + 1)?;
    flate2::read::GzDecoder::new(&include_bytes!("../../../assets/festive-v1.bin.gz")[..])
        .take((GEOMETRY_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    anyhow::ensure!(
        bytes.len() == GEOMETRY_BYTES
            && crate::asset_hash::sha256(&bytes)
                == [
                    0x3d, 0x91, 0x95, 0x01, 0xca, 0x65, 0x1c, 0x92, 0x2b, 0x68, 0xa4, 0x89, 0xe1,
                    0x82, 0x15, 0x38, 0x68, 0xcc, 0xc5, 0x9a, 0x16, 0xfa, 0x87, 0x80, 0x7b, 0x4a,
                    0x58, 0x65, 0x42, 0xb7, 0x15, 0xc7
                ],
        "Source festive mesh"
    );
    let mut cursor = 0;
    for &[site, anchor, kind, start, count] in &meta.ranges {
        anyhow::ensure!(
            site < 4 && anchor <= 12 && kind <= 6 && start == cursor && count > 0 && count % 3 == 0,
            "Source festive range"
        );
        cursor = cursor
            .checked_add(count)
            .ok_or_else(|| anyhow::anyhow!("Source festive vertex overflow"))?;
    }
    anyhow::ensure!(
        cursor as usize == meta.count && meta.count * 44 == bytes.len() && meta.flues.len() == 9,
        "Source festive vertex and flue count"
    );
    Ok((meta, bytes))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Tent,
    Hut,
    Fence(f64),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obstacle {
    pub ticket: crate::streaming::Ticket,
    pub pose: [f64; 4],
    pub shape: Shape,
}
