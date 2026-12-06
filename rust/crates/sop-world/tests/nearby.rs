use sop_world::{
    MapIndex,
    streaming::{Coverage, NearbyTiles},
};
#[test]
fn actual_source_tile_order_preserves_ties_partial_map_and_boundaries() {
    let fixture: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/nearby.json")).unwrap();
    for dataset in fixture["datasets"].as_array().unwrap() {
        let index = MapIndex::decode(&serde_json::to_vec(&dataset["index"]).unwrap()).unwrap();
        let coverage = Coverage::new(&index);
        let mut scratch = NearbyTiles::new(4096).unwrap();
        let bytes = scratch.retained_bytes();
        for case in dataset["cases"].as_array().unwrap() {
            let point = serde_json::from_value(case["point"].clone()).unwrap();
            coverage
                .around(point, case["radius"].as_f64().unwrap(), &mut scratch)
                .unwrap();
            let keys: Vec<_> = scratch
                .entries()
                .iter()
                .map(|(_, id)| format!("{}_{}", id.0, id.1))
                .collect();
            assert_eq!(
                serde_json::to_value(keys).unwrap(),
                case["keys"],
                "{} {case}",
                dataset["name"]
            );
            assert_eq!(scratch.retained_bytes(), bytes);
        }
        if index.tile==250.{
            for distance in [250,300,400,500,700,1000]{
                let view=sop_world::streaming::StreetView::new([0.,0.],[-1.,-0.01],55.,1.5,distance,index.tile,index.origin).unwrap();
                let mut out=sop_world::streaming::ViewTiles::default();coverage.street_view_tiles(view,&mut out).unwrap();
                coverage.around([0.,0.],f64::from(distance),&mut scratch).unwrap();
                assert_eq!(out.iter().collect::<Vec<_>>(),scratch.entries(),"same exact Source circle/order");assert!(out.len()<=sop_world::streaming::MAX_VIEW_SCAN);
                for (_,id) in out.iter(){assert_eq!(view.drawn(id,false),view.in_cone(id));assert!(view.drawn(id,true));}
                let mut foreign=view;foreign.origin[0]+=1.;assert!(coverage.street_view_tiles(foreign,&mut out).is_err());
            }
        }
        assert!(coverage.around([f64::NAN, 0.], 20., &mut scratch).is_err());
        assert!(scratch.entries().is_empty());
        assert!(coverage.around([0., 0.], f64::MAX, &mut scratch).is_err());
        assert!(coverage.around([0., 0.], -1., &mut scratch).is_err());
        let mut tiny = NearbyTiles::new(1).unwrap();
        assert!(
            coverage
                .around([0., 0.], index.tile * 2., &mut tiny)
                .is_err()
        );
        assert!(tiny.entries().is_empty());
    }
    assert!(NearbyTiles::new(0).is_err());
    assert!(NearbyTiles::new(4097).is_err());
}
