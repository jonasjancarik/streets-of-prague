//! A Source start is WGS84, projected by the actual selected map, not a tile
//! origin offset. The initial local street pose is chosen later by road_startup.
use anyhow::{Context, Result, ensure};
use sop_world::{MapIndex, streaming::Coverage};

pub(crate) fn start(index: &MapIndex, request: Option<&str>) -> Result<[f64; 2]> {
    ensure!(matches!(index.area.as_str(), "ujezd" | "praha"), "unsupported Source browser area");
    // Keep the accepted foundation start exactly. Source's linked ?start uses
    // the same real geographic coordinates with the Praha projection below.
    if index.area == "ujezd" && request.is_none() { return Ok([2.7, -184.]); }
    let lon_lat = if let Some(raw) = request {
        ensure!(raw.len() <= 80, "Source start coordinate length");
        let (lon, lat) = raw.split_once(',').context("Source start expects longitude,latitude")?;
        [lon.trim().parse::<f64>()?, lat.trim().parse::<f64>()?]
    } else {
        // src/main.ts STARTS[0], the ordinary Újezd start on the full map.
        [14.40455, 50.08105]
    };
    let point = index.projection()?.to_local(lon_lat[0], lon_lat[1])?;
    ensure!(Coverage::new(index).at(point).is_some(), "Source start outside selected map coverage");
    Ok(point)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_praha_start_projects_the_real_station_area_without_ujezd_aliasing(){
        let map=MapIndex::decode(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../../public/data/praha_now/index.json"))).unwrap();
        let point=start(&map,Some("14.4030,50.0883")).unwrap();
        assert!(point[0]< -3000.&&point[1]>2000.);
        assert!(Coverage::new(&map).at(point).is_some());
        assert!(start(&map,Some("0,0")).is_err());assert!(start(&map,Some("NaN,50.0883")).is_err());
        let small=MapIndex::decode(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../../public/data/ujezd_now/index.json"))).unwrap();
        assert_eq!(start(&small,None).unwrap(),[2.7,-184.]);
        assert!(start(&small,Some("14.4030,50.0883")).is_err());
    }
}
