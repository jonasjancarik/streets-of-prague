use super::*;
fn fixture() -> Arc<Catalogue> {
    let index=Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"test","size":[20,20],"origin":[0,0],"tile":20,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":3,"step":10}}"#).unwrap());
    Arc::new(Catalogue::decode(index,br##"{"lines":[{"ref":"B","colour":"#F8B322","perHour":{},"stations":[{"name":"Station","at":[0,0],"t":0,"entrances":[[0,0],[1,0],[15,0]]}]},{"ref":"A","colour":"#00A562","perHour":{},"stations":[{"name":"Station","at":[1,2],"t":0,"entrances":[[999,999]]}]}]}"##).unwrap())
}
#[test]
fn actual_map_specific_coordinates_share_print_semantics_not_raw_identity() {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data");
    let mut previous: Option<Arc<Catalogue>> = None;
    for (area, in_map) in [("ujezd", 0), ("centrum", 90), ("praha", 331)] {
        let root = base.join(format!("{area}_now"));
        let index =
            Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
        let c = Arc::new(
            // Compare just the original Metro sheets in all three frames.
            Catalogue::decode_with_rail(
                index.clone(),
                &std::fs::read(root.join("metro.json")).unwrap(),
                Some(br#"{"lines":[],"transfers":[]}"#.to_vec().into_boxed_slice()),
            )
            .unwrap(),
        );
        assert!(Arc::ptr_eq(c.index(), &index));
        assert_eq!(c.lines().len(), 3);
        assert_eq!(c.stations().len(), 57);
        assert_eq!(c.entrances().len(), 331);
        assert_eq!(c.in_map_entrances(), in_map);
        if let Some(old) = previous {
            assert_eq!(c.print_hash(), old.print_hash());
            assert_ne!(c.source_hash(), old.source_hash());
        }
        if area == "centrum" {
            let st = c
                .stations()
                .iter()
                .find(|s| s.name == "Národní třída")
                .unwrap();
            assert_eq!(c.entrances()[st.entrances.start].point, [-14.3, -32.3]);
            let mustek = c.stations().iter().find(|s| s.name == "Můstek").unwrap();
            assert_eq!(
                mustek
                    .routes
                    .iter()
                    .map(|r| c.lines()[r.line].reference.as_str())
                    .collect::<Vec<_>>(),
                ["A", "B"]
            );
        }
        previous = Some(c);
    }
}
#[test]
fn same_map_rail_document_is_authoritative_for_both_consumers() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
    let index = Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
    let metro = std::fs::read(root.join("metro.json")).unwrap();
    let trains = include_bytes!("../../../../assets/praha-trains-e0af0444.json");
    let bundled = Catalogue::decode(index.clone(), &metro).unwrap();
    let supplied = Catalogue::decode_with_rail(index.clone(), &metro, Some(trains.to_vec().into_boxed_slice())).unwrap();
    assert_eq!(supplied.print_hash(), bundled.print_hash());
    assert_eq!(supplied.lines().len(), 19);
    assert_eq!(supplied.stations().len(), 71);
    assert_eq!(supplied.entrances().len(), 349);
    assert_eq!(supplied.retained_bytes(), bundled.retained_bytes() + trains.len());
    let invalid = Catalogue::decode_with_rail(index, &metro, Some(br#"{"lines":[{}]}"#.to_vec().into_boxed_slice())).unwrap();
    assert_eq!(invalid.stations().len(), 57);
}
#[test]
fn source_first_entrances_pavement_facing_merge_hysteresis_and_missing_support() {
    let c = fixture();
    assert_eq!(c.stations().len(), 1);
    assert_eq!(c.entrances().len(), 3);
    assert_eq!(c.stations()[0].routes.len(), 2);
    let mut p = Placements::new(c);
    let view = View {
        eye: [3., 0.],
        radius: 100.,
        street: true,
        few_reach: 1.,
    };
    p.sync(
        view,
        |_, _| None,
        |_, _| panic!("missing placement cannot query height"),
    )
    .unwrap();
    assert_eq!(p.status().pending_support, 3);
    assert!(p.rows().iter().all(|r| !r.placed && !r.shown));
    let cell = |x: f64, _: f64| {
        Some(if (2. ..=7.).contains(&x) || (14. ..=16.).contains(&x) {
            0
        } else {
            255
        })
    };
    p.sync(view, cell, |_, _| Some(5.)).unwrap();
    assert_eq!(p.rows()[0].point, [3., 0.]);
    assert_eq!(p.rows()[0].facing, std::f64::consts::FRAC_PI_2);
    assert!(p.rows()[1].gone);
    assert!(!p.rows()[2].gone);
    assert_eq!(p.status().shown, 2);
    p.sync(
        View {
            eye: [59., 0.],
            ..view
        },
        cell,
        |_, _| Some(5.),
    )
    .unwrap();
    assert!(p.rows()[0].detail);
    p.sync(
        View {
            eye: [67., 0.],
            ..view
        },
        cell,
        |_, _| Some(5.),
    )
    .unwrap();
    assert!(!p.rows()[0].detail);
    // The same actually placed entrance keeps strict Source thresholds across
    // every canonical scalar, including a quality change without movement.
    for few_reach in [1.,1.25,1.6,2.4]{
        let mut v=View{radius:512.,eye:[3.,0.],few_reach,..view};
        p.sync(v,cell,|_,_|Some(5.)).unwrap();assert!(p.rows()[0].detail);
        v.eye=[3.,55.*few_reach*1.15];
        p.sync(v,cell,|_,_|Some(5.)).unwrap();assert!(!p.rows()[0].detail,"strict retained threshold");
        v.eye=[3.,55.*few_reach];
        p.sync(v,cell,|_,_|Some(5.)).unwrap();assert!(!p.rows()[0].detail,"strict entry threshold");
        v.eye[1]-=1.;p.sync(v,cell,|_,_|Some(5.)).unwrap();assert!(p.rows()[0].detail);
        v.eye=[3.,55.*few_reach*1.15-1.];
        p.sync(v,cell,|_,_|Some(5.)).unwrap();assert!(p.rows()[0].detail);
    }
    let mut same=View{radius:512.,eye:[3.,80.],few_reach:1.,..view};
    p.sync(same,cell,|_,_|Some(5.)).unwrap();assert!(!p.rows()[0].detail);
    same.few_reach=2.4;p.sync(same,cell,|_,_|Some(5.)).unwrap();assert!(p.rows()[0].detail);
    same.few_reach=1.;p.sync(same,cell,|_,_|Some(5.)).unwrap();assert!(!p.rows()[0].detail);
    let positions = p.rows().iter().map(|r| r.point).collect::<Vec<_>>();
    p.sync(view, cell, |_, _| None).unwrap();
    assert_eq!(p.status().shown, 0);
    assert_eq!(p.status().pending_support, 2);
    assert_eq!(
        p.rows().iter().map(|r| r.point).collect::<Vec<_>>(),
        positions
    );
    p.reset();
    assert!(p.rows().iter().all(|r| !r.placed && !r.gone));
    assert_eq!(p.rows()[0].point, [0., 0.]);
}

