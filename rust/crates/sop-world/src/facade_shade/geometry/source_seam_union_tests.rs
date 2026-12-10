use super::*;
#[test]
fn actual_53_58_continuous_and_stepped_intervals_cover_the_whole_junction() {
    let raw=[
        [
            [-3953.9015333998777,11.007905237582065,-1448.752036733215],
            [-3953.584063253765,10.984709809639526,-1446.6634765804483],
            [-3953.4357666999385,10.984809792730829,-1446.6860183666074],
        ],
        [
            [-3953.7931210779375,10.999984271682024,-1448.0388179992783],
            [-3953.3116141187365,10.897904711672652,-1444.5680730184565],
            [-3953.2665931076526,10.895558599567579,-1444.5749164276817],
        ],
        [
            [-3953.7799999999997,10.985283576011597,-1446.6981250000001],
            [-3953.7931210779375,10.999984271682024,-1448.0388179992783],
            [-3953.918772072186,11.009164752488402,-1448.8654458348608],
        ],
    ];
    let tri=receivers(raw);
    let mut original=Cell::empty(None);
    for p in [
        [-3953.792880838852,-1448.036634237651,1.],
        [-3953.792812331917,-1448.0366444400786,1.],
        [-3953.793217727096,-1448.0393102016128,0.9813366059388202],
        [-3953.793212890625,-1448.038818359375,0.984708738121943],
    ] {original.push(p).unwrap();}
    let mut meter=Meter{limits:super::super::Limits::default(),work:0,bytes:0,cancelled:&||false};
    let (mut current,mut pending)=banks(&mut meter,original);
    pending.push(original); // Keep the original rollback witness in current.
    let bytes=meter.bytes;
    for _ in 0..4 {
    let before=pending.len();let mut progress=false;
    for (peer,edge) in [(1,2),(2,1)] {
        assert!(cast_matches(&tri[0],raw[0])&&cast_matches(&tri[peer],raw[peer]));
        let mut a=tri[0];a.points=a.points.map(flat);
        let mut b=tri[peer];b.points=b.points.map(flat);
        let bands=bands_overlapping(&a,0,raw[0].map(flat),&b,edge,raw[peer].map(flat)).unwrap();
        assert!(!bands.iter().any(|w|w.len>=3&&contains(w,&original)),"one finite interval cannot authorize this whole cell");
        for w in bands.iter().filter(|w|w.len>=3) {
            let first=current.len();
            progress|=subtract::<true>(&mut pending,&mut current,w,0,&mut meter).unwrap();
            let end=current.len();
            for at in first..end {partition(&mut current,at,0,peer,raw[0],0,&mut meter).unwrap();}
        }
    }
    if pending.is_empty()||!progress {break;}
    assert!(pending.len()<=before+4,"bounded exact partition");
    }
    assert!(pending.is_empty(),"both exact finite bands must cover every fragment");
    current.remove(0);
    assert!(current.iter().all(|c|c.winner.is_some()));
    assert!((current.iter().map(|c|c.area().abs()).sum::<f64>()-original.area().abs()).abs()<1e-13);
    assert_eq!(meter.bytes,bytes,"two existing paid banks only");
    for c in &current {for p in &c.points[..c.len] {assert!((0.981..=1.).contains(&p[2]),"interpolated actual Source alpha retained");}}
    for outside in [false,true] {
        let mut c=original;
        if outside {for p in &mut c.points[..c.len] {p[0]+=0.001;}}
        let mut meter=Meter{limits:super::super::Limits::default(),work:0,bytes:0,cancelled:&||false};
        let (mut current,mut pending)=banks(&mut meter,c);pending.push(c);
        for _ in 0..4 {
            let mut progress=false;
            for (peer,edge) in [(1,2),(2,1)] {
                if !outside&&peer==2 {continue;} // One missing finite certificate.
                let mut a=tri[0];a.points=a.points.map(flat);
                let mut b=tri[peer];b.points=b.points.map(flat);
                let bands=bands_overlapping(&a,0,raw[0].map(flat),&b,edge,raw[peer].map(flat)).unwrap();
                for w in bands.iter().filter(|w|w.len>=3) {
                    progress|=subtract::<true>(&mut pending,&mut current,w,0,&mut meter).unwrap();
                }
            }
            if pending.is_empty()||!progress {break;}
        }
        assert!(!pending.is_empty(),"missing interval or real outside footprint cannot pass");
        current.truncate(1); // Same whole-cell rollback as the actual caller.
        assert_eq!(current[0].points,c.points);
        assert!(current[0].winner.is_none());
    }
}
#[test]
fn actual_53_58_partial_xyz_join_uses_common_interval_without_a_height_step() {
    // Actual Kerb172/Road26708 Source coordinates from the failed native bank.
    // Neither edge contains the other; their XYZ line is continuous.
    let raw = [
        [
            [-3953.9015333998777, 11.007905237582065, -1448.752036733215],
            [-3953.584063253765, 10.984709809639526, -1446.6634765804483],
            [-3953.4357666999385, 10.984809792730829, -1446.6860183666074],
        ],
        [
            [-3953.7799999999997, 10.985283576011597, -1446.6981250000001],
            [-3953.7931210779375, 10.999984271682024, -1448.0388179992783],
            [-3953.918772072186, 11.009164752488402, -1448.8654458348608],
        ],
    ];
    let tri = raw.map(|p| p.map(|p| p.map(|v| f64::from(v as f32))));
    let candidate = std::array::from_fn::<_,2,_>(|i| GroundTriangle {
        points: tri[i], order: i as u32, source_code: i as u32 + 1,
    });
    assert!(bands(&candidate[0],0,raw[0],&candidate[1],1,raw[1]).is_none());
    assert!(bands(&candidate[1],1,raw[1],&candidate[0],0,raw[0]).is_none());
    // Independent interpolation strictly INSIDE the actual two cast edges.
    let station = |p:[f64;3]| (p[2]-raw[0][0][2])/(raw[0][1][2]-raw[0][0][2]);
    let (a,b)=(station(raw[1][1]),station(raw[1][2]));
    let at = |t:f64,mix:f64| {
        let u=(t-a)/(b-a);
        let p:[f64;3]=std::array::from_fn(|k| {
            let coarse=tri[0][0][k]+t*(tri[0][1][k]-tri[0][0][k]);
            let fine=tri[1][1][k]+u*(tri[1][2][k]-tri[1][1][k]);
            coarse+mix*(fine-coarse)
        });
        [p[0],p[2],0.5+0.01*(p[0]+3953.)+0.02*(p[2]+1448.)]
    };
    let mut original=Cell::empty(None);
    for p in [at(0.32,0.25),at(0.33,0.25),at(0.33,0.75),at(0.32,0.75)] { original.push(p).unwrap(); }
    assert!(original.area().abs()>0.);
    let mut actual=Cell::empty(None);
    for p in [
        [-3953.7939828558538,-1448.0438905427698,0.9490446717957162],
        [-3953.7939158102704,-1448.0439005948156,0.9490442174659642],
        [-3953.797918202604,-1448.0702191700764,0.7643241364357058],
        [-3953.797978356791,-1448.0702110995273,0.7643180358631547],
    ] {actual.push(p).unwrap();}
    let mut meter=Meter{limits:super::super::Limits::default(),work:0,bytes:0,cancelled:&||false};
    let (mut current,mut pending)=banks(&mut meter,actual);
    let bytes=meter.bytes;
    let mut cache=Cache::new(candidate.len(),&mut meter).unwrap();
    let proof=|t:&GroundTriangle| Ok(Some(raw[t.order as usize]));
    assert_eq!(repair_union(&mut current,&mut pending,&candidate,&proof,&mut cache,&mut meter).unwrap(),(0,0.),"original nested path reproduces refusal");
    assert_eq!(repair_partial(&mut current,&candidate,&proof,&mut cache,&mut meter).unwrap(),(1,actual.area().abs()));
    assert_eq!(current.len(),1);
    assert_eq!(current[0].points,actual.points,"every actual Source XY/alpha word retained");
    assert_eq!(current[0].winner,Some(0));
    assert_eq!(meter.bytes,bytes,"no new fragment bank");
    for variant in ["actual","missing","hole","height","cast","outside"] {
        let mut raw=raw;let mut tri=candidate;let mut c=original;
        if variant=="hole" { for p in &mut raw[1] {p[0]+=0.001;} }
        if variant=="height" { for p in &mut raw[1] {p[1]+=0.01;} }
        if matches!(variant,"hole"|"height") {tri[1].points=raw[1].map(|p|p.map(|v|f64::from(v as f32)));}
        if variant=="cast" {tri[1].points[1][0]+=0.001;}
        if variant=="outside" {for p in &mut c.points[..c.len] {p[1]+=3.;}}
        let mut meter=Meter{limits:super::super::Limits::default(),work:0,bytes:0,cancelled:&||false};
        let (mut current,_pending)=banks(&mut meter,c);
        let bytes=meter.bytes;
        let mut cache=Cache::new(tri.len(),&mut meter).unwrap();
        let proof=|t:&GroundTriangle| Ok(if variant=="missing"&&t.order==1 {None}else{Some(raw[t.order as usize])});
        assert_eq!(repair(&mut current,&tri,&proof,&mut cache,&mut meter).unwrap(),(0,0.));
        let result=repair_partial(&mut current,&tri,&proof,&mut cache,&mut meter).unwrap();
        assert_eq!(meter.bytes,bytes,"reuse both paid banks");
        if variant=="actual" {
            assert_eq!(result,(1,c.area().abs()));
            assert!(current.iter().all(|c|c.winner.is_some()));
            assert!((current.iter().map(|c|c.area().abs()).sum::<f64>()-c.area().abs()).abs()<1e-13);
            for c in &current {for p in &c.points[..c.len] {
                assert!((p[2]-(0.5+0.01*(p[0]+3953.)+0.02*(p[1]+1448.))).abs()<1e-12);
            }}
        } else {
            assert_eq!(result,(0,0.),"{variant}");
            assert_eq!(current.len(),1);
            assert_eq!(current[0].points,c.points,"refused footprint kept intact");
            assert!(current[0].winner.is_none());
        }
    }
}
fn sources() -> [[[f64; 3]; 3]; 3] {
    [
        [
            [-3961.8263496947225, 8.458900001069138, -3393.9696823986687],
            [-3962.1920455701334, 8.42936888140367, -3394.3764493693325],
            [-3962.1883485700328, 8.430217678015808, -3394.3602749938937],
        ],
        [
            [-3961.8263496947225, 8.458900001069138, -3393.9696823986687],
            [-3962.1883485700328, 8.430217678015808, -3394.3602749938937],
            [-3962.107594027697, 8.448758164921289, -3394.0069738711722],
        ],
        [
            [-3963.340267032883, 8.404307250976577, -3394.170419623102],
            [-3962.107594027697, 8.44875816492127, -3394.0069738711727],
            [-3962.1920455701334, 8.429368881403665, -3394.3764493693325],
        ],
    ]
}
fn receivers(raw: [[[f64; 3]; 3]; 3]) -> [GroundTriangle; 3] {
    std::array::from_fn(|i| GroundTriangle {
        points: raw[i].map(|p| p.map(|v| f64::from(v as f32))),
        order: i as u32,
        source_code: i as u32 + 1,
    })
}
fn footprint() -> Cell {
    let mut c = Cell::empty(None);
    for p in [
        [-3962.107666015625, -3394.007080078125, 0.7147763964050339],
        [-3962.188232421875, -3394.3603515625, 0.8537529174603588],
        [-3962.188499863105, -3394.360640297971, 0.8525218196538377],
    ] {
        c.push(p).unwrap();
    }
    c
}
fn banks(meter: &mut Meter<'_>, c: Cell) -> (Vec<Cell>, Vec<Cell>) {
    let mut a = Vec::new();
    let mut b = Vec::new();
    meter.reserve(&mut a, super::super::MAX_CELLS).unwrap();
    meter.reserve(&mut b, super::super::MAX_CELLS).unwrap();
    a.push(c);
    (a, b)
}
#[test]
fn exact_three_face_junction_uses_polygon_union_and_keeps_source_xy_alpha() {
    let raw = sources();
    let tri = receivers(raw);
    let c = footprint();
    let mut m = Meter {
        limits: super::super::Limits::default(),
        work: 0,
        bytes: 0,
        cancelled: &|| false,
    };
    let (mut a, mut b) = banks(&mut m, c);
    let mut cache=Cache::new(tri.len(),&mut m).unwrap();
    let bytes = m.bytes;
    assert_eq!(
        repair(&mut a, &tri, &|t| Ok(Some(raw[t.order as usize])), &mut cache, &mut m).unwrap(),
        (0, 0.)
    );
    assert_eq!(
        repair_union(
            &mut a,
            &mut b,
            &tri,
            &|t| Ok(Some(raw[t.order as usize])),
            &mut cache,
            &mut m
        )
        .unwrap(),
        (1, c.area().abs())
    );
    assert!(a.len() >= 2 && a.iter().all(|c| c.winner == Some(2)));
    assert!(b.is_empty());
    assert_eq!(
        m.bytes, bytes,
        "both existing paid banks reused without allocation"
    );
    assert!((a.iter().map(|p| p.area().abs()).sum::<f64>() - c.area().abs()).abs() < 1e-13);
    let p = c.points[0];
    let q = c.points[1];
    let r = c.points[2];
    let den = cross([q[0] - p[0], q[1] - p[1]], [r[0] - p[0], r[1] - p[1]]);
    for cell in &a {
        for v in &cell.points[..cell.len] {
            let u = cross([v[0] - p[0], v[1] - p[1]], [r[0] - p[0], r[1] - p[1]]) / den;
            let w = cross([q[0] - p[0], q[1] - p[1]], [v[0] - p[0], v[1] - p[1]]) / den;
            assert!(u >= -2e-8 && w >= -2e-8 && u + w <= 1. + 2e-8);
            assert!((v[2] - (p[2] + u * (q[2] - p[2]) + w * (r[2] - p[2]))).abs() < 2e-8);
        }
    }
}
#[test]
fn partial_union_cannot_quantize_away_thin_holes_missing_lineage_or_height_steps() {
    for variant in ["thin_hole", "missing", "height", "endpoint"] {
        let mut raw = sources();
        if variant == "thin_hole" {
            for k in 0..3 {
                raw[0][2][k] += (raw[0][1][k] - raw[0][2][k]) / 1024.;
            }
        }
        if variant == "height" {
            for p in &mut raw[0] {
                p[1] += 0.01;
            }
        }
        let tri = receivers(raw);
        let mut c = footprint();
        if variant == "endpoint" {
            c.points[2][1] -= 0.1;
        }
        let mut m = Meter {
            limits: super::super::Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        let (mut a, mut b) = banks(&mut m, c);
    let mut cache=Cache::new(tri.len(),&mut m).unwrap();
        let fixed = a[0];
        let result = repair_union(
            &mut a,
            &mut b,
            &tri,
            &|t| {
                Ok(if variant == "missing" && t.order == 0 {
                    None
                } else {
                    Some(raw[t.order as usize])
                })
            },
            &mut cache,
            &mut m,
        )
        .unwrap();
        assert_eq!(result, (0, 0.), "{variant}");
        assert_eq!(a.len(), 1, "{variant}");
        assert_eq!(a[0].points, fixed.points, "{variant}");
        assert!(a[0].winner.is_none(), "{variant}");
        assert!(
            matches!(
                super::super::finish_cells(&mut a, 0., false, 0, c.area().abs()),
                Err(super::super::Error::Uncovered { .. })
            ),
            "{variant}"
        );
    }
}
#[test]
fn union_refuses_foreign_cancelled_work_and_unfunded_fragment_banks() {
    let raw = sources();
    let tri = receivers(raw);
    let c = footprint();
    for variant in ["foreign", "cancelled", "work", "capacity", "bytes"] {
        let mut m = Meter {
            limits: super::super::Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        let (mut a, mut b) = banks(&mut m, c);
    let mut cache=Cache::new(tri.len(),&mut m).unwrap();
        if variant == "cancelled" {
            m.cancelled = &|| true;
        }
        if variant == "work" {
            m.limits.work = 1;
        }
        if variant == "capacity" {
            b = Vec::new();
        }
        if variant == "bytes" {
            m.limits.bytes = m.bytes - 1;
        }
        let e = repair_union(
            &mut a,
            &mut b,
            &tri,
            &|t| {
                if variant == "foreign" {
                    Err(super::super::Error::Foreign)
                } else {
                    Ok(Some(raw[t.order as usize]))
                }
            },
            &mut cache,
            &mut m,
        )
        .unwrap_err();
        assert!(
            match variant {
                "foreign" => e == super::super::Error::Foreign,
                "cancelled" => e == super::super::Error::Cancelled,
                "work" | "bytes" => e == super::super::Error::Limit,
                _ => matches!(e, super::super::Error::ProjectionLimit { .. }),
            },
            "{variant}: {e:?}"
        );
    }
}
#[test]
fn union_keeps_prepaid_cell_and_point_limits_and_existing_winners() {
    let raw = sources();
    let tri = receivers(raw);
    let c = footprint();
    let mut m = Meter {
        limits: super::super::Limits::default(),
        work: 0,
        bytes: 0,
        cancelled: &|| false,
    };
    let (mut a, mut b) = banks(&mut m, c);
    let mut cache=Cache::new(tri.len(),&mut m).unwrap();
    a[0].winner = Some(2);
    let prior = a[0];
    assert_eq!(
        repair_union(
            &mut a,
            &mut b,
            &tri,
            &|t| Ok(Some(raw[t.order as usize])),
            &mut cache,
            &mut m
        )
        .unwrap(),
        (0, 0.)
    );
    assert_eq!(a[0].points, prior.points);
    assert_eq!(a[0].winner, prior.winner);
    a.resize(super::super::MAX_CELLS, prior);
    a.last_mut().unwrap().winner = None;
    assert!(matches!(
        repair_union(
            &mut a,
            &mut b,
            &tri,
            &|t| Ok(Some(raw[t.order as usize])),
            &mut cache,
            &mut m
        ),
        Err(super::super::Error::ProjectionLimit { .. })
    ));
    let mut polygon = Cell::empty(None);
    for i in 0..super::super::MAX_POINTS {
        let angle = i as f64 * std::f64::consts::TAU / super::super::MAX_POINTS as f64;
        polygon.push([angle.cos(), angle.sin(), 0.5]).unwrap();
    }
    let mut clip = Cell::empty(None);
    for p in [
        [-2., -2., 0.],
        [0.99, -2., 0.],
        [0.99, 2., 0.],
        [-2., 2., 0.],
    ] {
        clip.push(p).unwrap();
    }
    assert!(matches!(
        overlap(polygon, &clip, &mut m),
        Err(super::super::Error::ProjectionLimit { .. })
    ));
}
