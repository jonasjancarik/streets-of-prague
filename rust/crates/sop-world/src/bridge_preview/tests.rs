use super::*;
use serde_json::json;

fn sample() -> Value {
    json!({"version":1,"area":"praha","built":"trial",
       "decks":{"1_2":{"3":[[[[1,2],[3,4],[5,6]]]]}},
       "tracks":{"1_2":[{"level":3,"pts":[[0,1],[2,3]]}]},
       "approaches":{"1_2":{"pads":[7],"ground":[[0,195.75],[0,241],[2,341],[4,202]],"decks":{"3":[[1,234.56],[4,500]]}}},
       "spans":{"A":[[0,0],[22.072,3]]}})
}
fn read(v: &Value) -> Option<Preview> {
    Preview::read(&serde_json::to_vec(v).unwrap(), "praha", "trial")
}

#[test]
fn worker_and_graph_use_one_preview_revision() -> Result<()> {
    use crate::{AssetSource, navigation::Input, streaming::TileId, tile_job::TileBytes};
    use std::{
        sync::Arc,
        task::{Context as Task, Poll, Waker},
    };
    struct Data(Vec<u8>);
    impl AssetSource for Data {
        async fn read(&self, path: &str) -> Result<Vec<u8>> {
            match path {
                "tiles/1_2.json" => Ok(self.0.clone()),
                "tiles/1_2.height.bin" => {
                    let mut h = vec![0; 27];
                    h[18] = 7;
                    h[19] = 6; // Keep a second, unaffected label in the compact grid.
                    Ok(h)
                }
                _ => anyhow::bail!("unexpected read {path}"),
            }
        }
    }
    let edge =
        json!({"id":"A","u":"10","v":"11","hw":"residential","width":4,"pts":[[10,20],[19,29]]});
    let data = Data(serde_json::to_vec(
        &json!({"i":1,"j":2,"box":[10,20,20,30],
        "rails":[],"drive":[edge],"walk":[edge],"terraces":[{"label":7,"polys":[]}]}),
    )?);
    let mut index: MapIndex = serde_json::from_value(
        json!({"area":"praha","built":"trial","format":2,"size":[20.,30.],"origin":[0.,0.],"tile":10.,"cols":2,"rows":3,"tiles":[[1,2]],"terrain":{"n":3,"step":5.,"unit":0.1}}),
    )?;
    let id = TileId(1, 2);
    let fetch = |index: &MapIndex| {
        let mut f = std::pin::pin!(TileBytes::fetch(&data, index, id));
        let Poll::Ready(tile) = f.as_mut().poll(&mut Task::from_waker(Waker::noop())) else {
            panic!()
        };
        tile
    };
    let plain = fetch(&index)?;
    let original = plain.source_digest();
    assert!(!Input::prepare_metadata(&index, id, &data.0, &|| false)?.drive[0].bridge);
    let mut v = sample();
    v["ground"] = json!([{"id":"trial","n":[3,3],"box":[14,24,16,26],
        "weights":[0,0,0,0,255,0,0,0,0],"z":[182,0,0,0,0,0],"tiles":["1_2"]}]);
    let preview = read(&v).unwrap();
    let base_cost = index.retained_bytes()?;
    let charge = preview.retained_bytes();
    index.bridge_preview = Some(Arc::new(preview));
    assert!(index.retained_bytes()? >= base_cost + charge);
    let index = Arc::new(index);
    assert!(plain.build(index.clone()).is_err());
    let bytes = fetch(&index)?;
    assert_ne!(original, bytes.source_digest());
    let graph = Input::prepare_metadata(&index, id, &data.0, &|| false)?;
    let built = bytes.build(index)?;
    let tile = &built.world.tiles[0];
    assert_eq!(&tile.grid.labels.as_ref().unwrap()[..2], &[0, 6]);
    assert!((tile.grid.heights[0] - 15.8).abs() < 0.0001);
    assert_eq!(built.world.ground(15., 25.), 2.);
    assert!(tile.metadata.terraces.as_ref().unwrap().is_empty());
    let full = Input::prepare(&tile.metadata)?;
    for (a, b) in [(&full.drive, &graph.drive), (&full.walk, &graph.walk)] {
        assert!(a[0].bridge && b[0].bridge);
        assert_eq!(a[0].levels, b[0].levels);
        assert_eq!(
            a[0].levels.as_deref(),
            Some([(0., 0), (22.072, 3)].as_slice())
        );
    }
    Ok(())
}

#[test]
fn rejects_partial_files_and_station_does_not_replace_base_tracks_on_failure() {
    let bad = [
        ("/built", json!("old")),
        ("/decks/1_2/3", json!([])),
        ("/decks/1_2", json!({"03":[]})),
        ("/approaches", Value::Null),
        ("/tracks/1_2/0/level", json!(0)),
        ("/tracks/1_2/0/pts", json!([[1, 2]])),
        ("/approaches/1_2/ground/0", json!([2, 700.01])),
        ("/approaches/1_2/pads", json!([1])),
        ("/spans/A", json!([[0, 1], [0, 3]])),
        ("/spans/A/0", json!([1, 0])),
    ];
    for (path, value) in bad {
        let mut v = sample();
        *v.pointer_mut(path).unwrap() = value;
        assert!(read(&v).is_none(), "{path}");
    }
    let mut invalid = sample();
    invalid["ground"] = json!([{}]);
    assert!(read(&invalid).is_none());
    let mut extra = sample();
    extra["tracks"]["1_x"] = json!([]);
    assert!(read(&extra).is_none());
    let invalid=br#"{"version":1,"area":"praha","built":"trial","tiles":{"1_2":{"rails":[],"platformEdges":[],"platforms":[]}}}"#;
    let preview = read(&sample()).unwrap().with_station(invalid);
    assert!(!preview.station_ready());
    assert_eq!(preview.tracks["1_2"].len(), 1);
}

#[test]
fn both_graphs_and_lattice_planes_change_only_after_credit() -> Result<()> {
    let index: MapIndex = serde_json::from_value(
        json!({"area":"praha","built":"trial","format":2,"size":[2.,3.],"origin":[0.,0.],"tile":1.,"cols":2,"rows":3,"tiles":[[1,2]],"terrain":{"n":2,"step":1.}}),
    )?;
    let station=br#"{"version":1,"area":"praha","built":"trial","tiles":{"1_2":{"rails":[[[1,2],[3,4]]],"platformEdges":[],"platforms":[],"bridgeTracks":[]}}}"#;
    let p = read(&sample()).unwrap().with_station(station);
    assert!(p.station_ready());
    let edge = json!({"id":"A","pts":[[0,0],[50,0]]});
    let mut t: TileMetadata = serde_json::from_value(json!({"i":1,"j":2,"box":[1,2,2,3],
        "structures":[{"level":1,"kind":"bridge","polys":[]},{"level":3,"kind":"bridge","polys":[]}],
        "terraces":[{"label":7,"polys":[]},{"label":6,"polys":[]}],"drive":[edge],"walk":[edge]}))?;
    let mut h = [0, 0, 0, 0, 0, 0, 0, 0, 7, 0, 6, 7];
    let mut l = [0; 16];
    assert!(
        p.apply(&index, &mut t, Some(&mut h), Some(&mut l), 0)
            .is_err()
    );
    assert!(!t.drive[0].bridge && t.station.is_none() && h[8] == 7 && l == [0; 16]);
    p.apply(&index, &mut t, Some(&mut h), Some(&mut l), 4096)?;
    assert_eq!(&h[..2], &958u16.to_le_bytes());
    assert_eq!(&h[2..], &[0, 0, 0, 0, 0, 0, 0, 0, 6, 7]);
    let mut expected = [0; 16];
    expected[10..12].copy_from_slice(&13456u16.to_le_bytes());
    assert_eq!(l, expected);
    assert_eq!(t.terraces.unwrap()[0].label, 6);
    assert_eq!(t.structures[1].polys[0][0][2], [5., 6.]);
    for e in [&t.drive[0], &t.walk[0]] {
        assert!(e.bridge);
        assert_eq!(e.level, Some(0));
        assert_eq!(e.levels.as_deref(), Some([(0., 0), (22.072, 3)].as_slice()));
    }
    assert_eq!(t.bridge_tracks.unwrap().len(), 1);
    assert!(t.station.unwrap().bridge_tracks.unwrap().is_empty());
    Ok(())
}

#[test]
#[ignore = "local Prague optional files, reader only"]
fn both_supplied_files_require_their_own_build() -> Result<()> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
    let index = MapIndex::decode(&std::fs::read(path.join("index.json"))?)?;
    let bridge = std::fs::read(path.join("bridge-surfaces.json"))?;
    let station = std::fs::read(path.join("station-tracks.json"))?;
    let built = "2026-11-06T00:13:10Z";
    let p = Preview::read(&bridge, "praha", built)
        .unwrap()
        .with_station(&station);
    assert_eq!(
        (
            p.decks.len(),
            p.tracks.len(),
            p.ground.patches().len(),
            p.approaches.len(),
            p.spans.len()
        ),
        (1, 4, 3, 1, 8)
    );
    assert_eq!(p.station.unwrap().len(), 14);
    if index.built != built {
        assert!(Preview::read(&bridge, &index.area, &index.built).is_none());
        assert!(document(&station, &index.area, &index.built).is_none());
    }
    Ok(())
}
