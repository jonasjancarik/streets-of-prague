use super::*;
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
