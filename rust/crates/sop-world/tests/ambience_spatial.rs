use serde_json::Value;
use sop_core::network::{DriveGraph, RawStreetEdge};
use sop_world::ambience_spatial::{self as spatial, Beyond, Error, FootfallMap, FootfallMeta};
fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/ambience-spatial-audio.json"
    ))
    .unwrap()
}
fn number(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn point(v: &Value) -> [f64; 2] {
    [number(&v[0]), number(&v[1])]
}
fn map(v: &Value) -> FootfallMap {
    let meta = FootfallMeta::decode(&serde_json::to_vec(&v["meta"]).unwrap()).unwrap();
    let size = [
        v["png_size"][0].as_u64().unwrap() as usize,
        v["png_size"][1].as_u64().unwrap() as usize,
    ];
    let red = v["red"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_u64().unwrap() as u8)
        .collect::<Vec<_>>();
    FootfallMap::from_red(meta, size, &red).unwrap()
}
fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-12 * expected.abs().max(1.0),
        "{actual} vs source {expected}"
    )
}
#[test]
fn actual_source_canvas_bilinear_crop_pad_beyond_and_real_patches() {
    let f = fixture();
    for c in f["datasets"].as_array().unwrap() {
        if c["name"] == "actual-praha" {
            for p in c["patches"].as_array().unwrap() {
                let m = map(p);
                let [x, y] = point(&p["position"]);
                close(m.at_clamped(x, y).unwrap(), number(&p["at"]));
                close(m.around_clamped_150(x, y).unwrap(), number(&p["around"]));
                assert_eq!(m.sample_count(), 113);
            }
            continue;
        }
        let m = map(c);
        for s in c["share_samples"].as_array().unwrap() {
            if let Some(expected) = s["value"].as_f64() {
                assert_eq!(
                    m.shares().unwrap()[s["i"].as_u64().unwrap() as usize],
                    expected as f32
                );
            }
        }
        for q in c["queries"].as_array().unwrap() {
            let [x, y] = point(&q["position"]);
            let mode = q["mode"].as_str().unwrap();
            let beyond = |_, _| match mode {
                "built_up" => Beyond::BuiltUp(0.23),
                "absent" => Beyond::CheckedSourceAbsent,
                _ => Beyond::Missing,
            };
            let result = if q["op"] == "at" {
                if mode == "clamped" {
                    m.at_clamped(x, y)
                } else {
                    m.at(x, y, beyond)
                }
            } else if mode == "clamped" {
                m.around_clamped_150(x, y)
            } else {
                m.around_150(x, y, beyond)
            };
            if q["error"].is_string() {
                assert_eq!(result, Err(Error::MissingBeyond));
            } else {
                close(result.unwrap(), number(&q["output"]));
            }
        }
    }
    let fallback = FootfallMap::source_failed_load();
    assert!(fallback.source_fallback());
    close(
        fallback.at(0.0, 0.0, |_, _| panic!()).unwrap(),
        number(&f["failed_load"]["at"]),
    );
    close(
        fallback.around_150(0.0, 0.0, |_, _| panic!()).unwrap(),
        number(&f["failed_load"]["around"]),
    );
    close(
        fallback.busy_150(0.0, 0.0, |_, _| panic!()).unwrap(),
        0.036 / 0.2,
    );
}
#[test]
fn actual_source_raw_road_geometry_weights_boundaries_and_duplicates() {
    for c in fixture()["roads"].as_array().unwrap() {
        let raw: Vec<RawStreetEdge> = serde_json::from_value(c["raw"].clone()).unwrap();
        let mut g = DriveGraph::default();
        let batch = g.add_batch(raw).unwrap();
        let [x, y] = point(&c["position"]);
        close(
            spatial::road_noise(batch.edges().iter().map(AsRef::as_ref), x, y).unwrap(),
            number(&c["output"]),
        );
        if c["name"] == "raw-centerline-not-offset" {
            assert_ne!(
                batch.edges()[0].path().pts(),
                batch.edges()[0].raw().pts.as_slice()
            );
        }
    }
}
#[test]
fn street_receipt_road_noise_equals_the_graph_query() {
    for c in fixture()["roads"].as_array().unwrap() {
        let raw: Vec<RawStreetEdge> = serde_json::from_value(c["raw"].clone()).unwrap();
        let [x, y] = point(&c["position"]);
        // The same receipt named twice: the second copy resolves to the first.
        let tiles = [Some(raw.as_slice()), Some(raw.as_slice())];
        close(
            spatial::road_noise_streets(&tiles, x, y).unwrap(),
            number(&c["output"]),
        );
        assert_eq!(
            spatial::road_noise_streets(&[Some(raw.as_slice()), None], x, y),
            Err(Error::MissingGraph)
        );
        assert_eq!(
            spatial::road_noise_streets(&tiles, f64::NAN, y),
            Err(Error::InvalidPoint)
        );
    }
    assert_eq!(spatial::road_noise_streets(&[], 0.0, 0.0), Ok(0.0));
}
#[test]
fn bounded_readiness_and_source_refresh_cadence() {
    let f = fixture();
    let mut cadence = spatial::RefreshCadence::new();
    assert_eq!(
        number(&f["source_initial"]["busy"]),
        spatial::SOURCE_INITIAL_BUSY
    );
    assert_eq!(
        number(&f["source_initial"]["road"]),
        spatial::SOURCE_INITIAL_ROAD
    );
    let mut calls = 0;
    for c in f["cadence"].as_array().unwrap() {
        if cadence.advance(number(&c["dt"])).unwrap() {
            calls += 1;
        }
        assert_eq!(calls, c["refreshes"].as_u64().unwrap());
        close(cadence.remaining(), number(&c["busyT"]));
    }
    let before = cadence.remaining();
    assert!(cadence.advance(f64::NAN).is_err());
    assert_eq!(cadence.remaining(), before);
    assert!(matches!(
        FootfallMeta::new([spatial::MAX_CELLS + 1, 1], [0.0; 4], 1.0),
        Err(Error::Limit)
    ));
    assert!(matches!(
        FootfallMeta::decode(&vec![b' '; spatial::MAX_META_BYTES + 1]),
        Err(Error::Limit)
    ));
    let meta = FootfallMeta::new([1, 1], [0.0; 4], 25.0).unwrap();
    assert!(matches!(
        FootfallMap::from_red(meta.clone(), [2, 2], &[0]),
        Err(Error::InvalidRaster)
    ));
    assert!(matches!(
        FootfallMap::from_red(
            FootfallMeta::new([1, 1], [0.0; 4], 500.0).unwrap(),
            [1, 1],
            &[0]
        ),
        Err(Error::NoSamples)
    ));
    let m = FootfallMap::from_red(meta, [1, 1], &[255]).unwrap();
    assert_eq!(
        m.at(2.0, 2.0, |_, _| Beyond::Missing),
        Err(Error::MissingBeyond)
    );
    assert_eq!(
        m.at(2.0, 2.0, |_, _| Beyond::BuiltUp(f64::NAN)),
        Err(Error::InvalidBeyond)
    );
    assert_eq!(m.at_clamped(f64::NAN, 0.0), Err(Error::InvalidPoint));
    let raw: RawStreetEdge = serde_json::from_value(f["roads"][0]["raw"][0].clone()).unwrap();
    let mut g = DriveGraph::default();
    let batch = g.add_batch(vec![raw]).unwrap();
    assert_eq!(
        spatial::road_noise(
            std::iter::repeat_n(batch.edges()[0].as_ref(), spatial::ROAD_QUERY_WORK + 1),
            1e7,
            1e7
        ),
        Err(Error::Limit)
    );
}
