use serde::Deserialize;
use sop_world::tree_instances::{
    Canopy, DecodedCanopy, Error, Geo, Limits, Random, Raster, Young, conifer, value_noise,
};
use std::io::Read;
#[derive(Deserialize)]
struct Golden {
    random: Vec<RandomCase>,
    noise: Vec<NoiseCase>,
    grids: Vec<GridCase>,
    canopies: Vec<CanopyCase>,
}
#[derive(Deserialize)]
struct RandomCase {
    seed: u32,
    values: Vec<f64>,
}
#[derive(Deserialize)]
struct NoiseCase {
    x: f64,
    y: f64,
    cell: f64,
    salt: u32,
    value: f64,
    pine: f64,
    conifer: bool,
}
#[derive(Deserialize)]
struct Data {
    size: [f64; 2],
    origin: [f64; 2],
}
impl Data {
    fn geo(&self) -> Geo {
        Geo {
            size: self.size,
            origin: self.origin,
        }
    }
}
#[derive(Deserialize)]
struct GridCase {
    data: Data,
    width: usize,
    height: usize,
    points: Vec<GridPoint>,
}
#[derive(Deserialize)]
struct GridPoint {
    x: f64,
    y: f64,
    value: u8,
}
#[derive(Deserialize)]
struct CanopyCase {
    geo: Data,
    input: Canopy,
    cells: Vec<u8>,
    points: Vec<CanopyPoint>,
}
#[derive(Deserialize)]
struct CanopyPoint {
    x: f64,
    y: f64,
    band: i8,
}
fn load() -> Golden {
    const CAP: usize = 8 * 1024 * 1024;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(
        &include_bytes!("../../../tests/fixtures/tree-helpers.json.gz")[..],
    )
    .take(CAP as u64 + 1)
    .read_to_end(&mut bytes)
    .unwrap();
    assert!(bytes.len() <= CAP);
    serde_json::from_slice(&bytes).unwrap()
}
#[test]
fn actual_source_random_noise_res1_raster_and_canopy_helpers() {
    let fixture = load();
    assert_eq!(fixture.random.len(), 6);
    assert_eq!(fixture.noise.len(), 384);
    assert_eq!(fixture.grids.len(), 3);
    assert_eq!(fixture.canopies.len(), 48);
    for c in fixture.random {
        let mut r = Random::new(c.seed);
        for value in c.values {
            assert_eq!(r.next_unit().to_bits(), value.to_bits());
        }
    }
    for c in fixture.noise {
        assert_eq!(
            value_noise(c.x, c.y, c.cell, c.salt).unwrap().to_bits(),
            c.value.to_bits()
        );
        assert_eq!(conifer(c.x, c.y, c.pine).unwrap(), c.conifer);
    }
    for c in fixture.grids {
        let cells: Vec<_> = (0..c.width * c.height).map(|i| (i % 256) as u8).collect();
        let raster = Raster::new(c.data.geo(), &cells, Young::Absent, Limits::default()).unwrap();
        assert_eq!(raster.dimensions(), [c.width, c.height]);
        for p in c.points {
            assert_eq!(raster.at(p.x, p.y).unwrap(), p.value);
            assert!(!raster.is_young(p.x, p.y).unwrap());
        }
    }
    for c in fixture.canopies {
        let canopy = DecodedCanopy::decode(c.geo.geo(), &c.input, Limits::default()).unwrap();
        assert_eq!(canopy.cells(), c.cells);
        for p in c.points {
            assert_eq!(canopy.standing(p.x, p.y).unwrap(), p.band);
        }
    }
}
#[test]
fn missing_rasters_malformed_canopy_and_limits_fail_explicitly() {
    let geo = Geo {
        size: [4., 4.],
        origin: [0., 0.],
    };
    assert!(matches!(
        Raster::new(geo, &[], Young::Absent, Limits::default()),
        Err(Error::Invalid)
    ));
    assert!(matches!(
        Raster::new(geo, &[2; 16], Young::Cells(&[0; 15]), Limits::default()),
        Err(Error::Invalid)
    ));
    let r = Raster::new(geo, &[2; 16], Young::Cells(&[128; 16]), Limits::default()).unwrap();
    assert!(r.is_young(1., 1.).unwrap());
    assert!(matches!(r.at(f64::NAN, 0.), Err(Error::Invalid)));
    for runs in ["1", "x01", "101x00", "2!1"] {
        assert!(matches!(
            DecodedCanopy::decode(
                geo,
                &Canopy {
                    w: 2,
                    h: 2,
                    runs: runs.into()
                },
                Limits::default()
            ),
            Err(Error::Invalid)
        ));
    }
    let input = Canopy {
        w: 2,
        h: 2,
        runs: "101200".into(),
    };
    let good = DecodedCanopy::decode(geo, &input, Limits::default()).unwrap();
    assert_eq!(good.cells(), [1, 0, 0, 0]);
    assert_eq!(good.standing(0., 0.).unwrap(), -1);
    for limits in [
        Limits {
            cells: 3,
            ..Default::default()
        },
        Limits {
            bytes: 3,
            ..Default::default()
        },
        Limits {
            work: good.work() - 1,
            ..Default::default()
        },
    ] {
        assert!(matches!(
            DecodedCanopy::decode(geo, &input, limits),
            Err(Error::Limit)
        ));
    }
    assert_eq!(
        DecodedCanopy::decode(
            geo,
            &input,
            Limits {
                work: good.work(),
                ..Default::default()
            }
        )
        .unwrap()
        .cells(),
        good.cells()
    );
    assert!(matches!(value_noise(0., 0., 0., 0), Err(Error::Invalid)));
    assert!(matches!(value_noise(1e6, 1e6, 1e-20, 0), Err(Error::Limit)));
}
