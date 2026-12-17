//! Source main.ts initialStart / testkit.ts PLACES. Resolve against the
//! launch index once, including its selected countryside provider.
use anyhow::{Context, Result};
use sop_world::{MapIndex, geo::LocalProjection, streaming::TileId};

#[derive(Debug, Clone, Copy, clap::Args, Default)]
pub(super) struct Location {
    /// Source start link, longitude then latitude (WGS84).
    #[arg(long, requires="stream", conflicts_with="at", value_parser=parse_link, allow_hyphen_values=true)]
    start: Option<Point>,
    /// Source situation link, latitude,longitude[,compass heading in degrees].
    #[arg(long, requires="stream", conflicts_with_all=["at","start","foundation"], value_parser=parse_spot, allow_hyphen_values=true)]
    spot: Option<Spot>,
    /// A named Source testkit location, e.g. staromak, ujezd or petrin.
    #[arg(long, requires="stream", conflicts_with="at", value_parser=parse_place)]
    place: Option<Point>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Point([f64; 2]);

fn parse_link(value: &str) -> Result<Point, String> {
    let (a, b) = value.split_once(',').ok_or("expected longitude,latitude")?;
    let (a, b) = (a.trim(), b.trim());
    let lon = sop_core::money::number_from_string(a);
    let lat = sop_core::money::number_from_string(b);
    if !a.is_empty() && !b.is_empty() && lon.abs() <= 180. && lat.abs() <= 90. {
        Ok(Point([lon, lat]))
    } else {
        Err("expected WGS84 longitude,latitude".into())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Spot {
    point: Point,
    heading: Option<f64>,
}

fn parse_spot(value: &str) -> Result<Spot, String> {
    let mut parts = value.split(',');
    let lat = parts.next().unwrap_or_default();
    let lon = parts
        .next()
        .ok_or("expected latitude,longitude[,heading]")?;
    let point = parse_link(&format!("{lon},{lat}"))?;
    let heading = parts
        .next()
        .map(|s| sop_core::money::number_from_string(s.trim()));
    if parts.next().is_some() || heading.is_some_and(|h| !h.is_finite()) {
        return Err("expected latitude,longitude[,heading]".into());
    }
    Ok(Spot {
        point,
        heading: heading.map(|h| (90. - h).to_radians()),
    })
}

fn parse_place(value: &str) -> Result<Point, String> {
    Ok(Point(match value {
        "staromak" => [14.4206, 50.0873],
        "ujezd" => [14.4052, 50.0808],
        "vodickova" => [14.4245, 50.0808],
        "karlova" => [14.4170, 50.0862],
        "karlak" => [14.4185, 50.0760],
        "mustek" => [14.4235, 50.0835],
        "most" => [14.4125, 50.0862],
        "petrin" => [14.3965, 50.0830],
        "letna" => [14.4275, 50.0930],
        "malostranske" => [14.4030, 50.0883],
        _ => return Err(format!("unknown Source place {value}")),
    }))
}

impl Point {
    fn project(self, map: &MapIndex) -> Result<[f64; 2]> {
        Ok(self.surveyed(map, false)?.unwrap_or([0.; 2]))
    }
    fn surveyed(self, map: &MapIndex, exact: bool) -> Result<Option<[f64; 2]>> {
        let bbox = map
            .bbox_wgs84
            .context("geographic start requires map bounds")?;
        let [w, s, e, n] = bbox;
        let [lon, lat] = self.0;
        let projection = LocalProjection::new(bbox)?;
        let inside = lon > w && lon < e && lat > s && lat < n;
        let local = match projection.to_local(lon, lat) {
            Ok(p) => p,
            Err(_) if !inside => return Ok(None),
            Err(error) => return Err(error),
        };
        let tile = TileId(
            ((local[0] + map.origin[0]) / map.tile).floor() as i32,
            ((local[1] + map.origin[1]) / map.tile).floor() as i32,
        );
        // An exact link cannot wait for an unindexed hole or the trimmed
        // portion of an outer tile. Ordinary street selection may start
        // nearby and still choose a surveyed street.
        if exact
            && (!map.contains_tile(tile)
                || !map
                    .tile_bounds(tile)
                    .is_some_and(|b| (0..2).all(|a| local[a] >= b[a] && local[a] < b[a + 2])))
        {
            return Ok(None);
        }
        // main.ts hasAt includes country outside the survey rectangle.
        Ok((inside || map.contains_tile(tile)).then_some(local))
    }
}

#[derive(Default, Clone, Copy)]
pub(super) struct Targets {
    pub link: Option<[f64; 2]>,
    pub named: Option<[f64; 2]>,
}
impl Location {
    pub fn linked(self) -> bool {
        self.start.is_some() || self.spot.is_some()
    }
    pub fn spot_heading(self) -> Option<Option<f64>> {
        self.spot.map(|s| s.heading)
    }
    pub fn resolve(self, map: Option<&MapIndex>) -> Result<Targets> {
        let project = |p: Point| p.project(map.context("geographic start index")?);
        Ok(Targets {
            link: match self.spot {
                Some(s) => Some(
                    s.point
                        .surveyed(map.context("geographic situation index")?, true)?
                        .context("situation outside the selected map")?,
                ),
                None => self.start.map(project).transpose()?,
            },
            named: self
                .place
                .filter(|_| self.spot.is_none())
                .map(project)
                .transpose()?,
        })
    }
}
impl Targets {
    pub fn initial(self, screen: bool) -> Option<[f64; 2]> {
        if screen {
            self.link.or(self.named)
        } else {
            self.named.or(self.link)
        }
    }
}

#[test]
fn source_locations_use_lon_lat_and_the_active_projection() -> Result<()> {
    assert_eq!(parse_place("ujezd"), parse_link("14.4052, 50.0808"));
    for s in ["1,", "1, 2,3", "-181,0", "NaN,0", "14,91"] {
        assert!(parse_link(s).is_err());
    }
    let map=MapIndex::decode(br#"{"format":2,"built":"test","area":"fixture","size":[250,250],"origin":[125,125],"tile":250,"cols":1,"rows":1,"tiles":[[0,0,0]],"bbox_wgs84":[14.4,50.07,14.42,50.09],"terrain":{"n":2,"step":250}}"#)?;
    let link = parse_link("14.411,50.08").unwrap();
    let named = parse_place("ujezd").unwrap();
    let targets = Location {
        start: Some(link),
        spot: None,
        place: Some(named),
    }
    .resolve(Some(&map))?;
    assert!(targets.initial(true).unwrap()[0] > 0.);
    assert!(targets.initial(false).unwrap()[0] < 0.);
    assert_eq!(Point([0., 0.]).project(&map)?, [0.; 2]);
    let east = parse_spot("50.08,14.411,90").unwrap();
    let location = Location {
        spot: Some(east),
        ..Default::default()
    };
    assert_eq!(location.resolve(Some(&map))?.link, targets.link);
    assert_eq!(east.heading, Some(0.));
    assert!(
        Location {
            spot: Some(parse_spot("50.08,14.419").unwrap()),
            ..Default::default()
        }
        .resolve(Some(&map))
        .is_err()
    );
    assert_eq!(
        parse_spot("50,14,0").unwrap().heading,
        Some(std::f64::consts::FRAC_PI_2)
    );
    assert_eq!(parse_spot("50,14").unwrap().heading, None);
    for s in ["91,14", "50,181", "50,14,NaN", "50,14,15,3"] {
        assert!(parse_spot(s).is_err());
    }
    Ok(())
}
