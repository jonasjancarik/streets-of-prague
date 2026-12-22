#![cfg(not(target_arch = "wasm32"))]
use sop_core::vehicle::FourWheelClass;
use sop_world::models::{
    Model,
    headlights::Mount,
    near_traffic::{Body, PreparedNearTraffic, Surface},
    police::PreparedPolice,
    traffic::CLASSES,
};

fn door_pivots(body: &Body) -> [Option<[f32; 3]>; 4] {
    std::array::from_fn(|i| {
        let mut hinges = body
            .vertices
            .iter()
            .map(|v| v.hinge)
            .filter(|h| h[2] == (i + 1) as f32);
        let first = hinges.next()?;
        assert!(hinges.all(|h| h == first), "split door on {:?}", body.class);
        Some(first)
    })
}

fn check_finishes(body: &Body) {
    let mut finishes = [false; 9];
    let mut lenses = [false; 2];
    for draw in &body.draws {
        let indices = &body.indices[draw.indices.start as usize..draw.indices.end as usize];
        for tri in indices.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|i| body.vertices[i as usize]);
            // The shader interpolates local wheel coordinates and the authored
            // finish in one vector. A triangle must belong to one material.
            assert_eq!(a.painted, b.painted);
            assert_eq!(a.painted, c.painted);
            let code = (a.painted.fract() * 16.) as usize;
            if draw.surface == Surface::Glazing {
                assert!(matches!(code, 4 | 7 | 8));
                if code == 8 {
                    lenses[usize::from(a.position[0] > 0.)] = true;
                }
            } else {
                assert!(code < 7);
                if a.hinge[2] < 0. {
                    assert_eq!(a.hinge, b.hinge);
                    assert_eq!(a.hinge, c.hinge);
                }
            }
            finishes[code] = true;
        }
    }
    // The estate, taxi, SUV and patrols have exposed rear cells.
    let tail_cover = !matches!(
        body.class,
        FourWheelClass::Estate
            | FourWheelClass::Taxi
            | FourWheelClass::Suv
            | FourWheelClass::Police
    );
    assert_eq!(
        lenses,
        [tail_cover, true],
        "lens covers on {:?}",
        body.class
    );
    for code in [1, 2, 4, 5, 8] {
        assert!(finishes[code], "missing finish {code} on {:?}", body.class);
    }
}

#[test]
fn actual_source_forms_preserve_chassis_and_replace_optics() -> anyhow::Result<()> {
    let cars = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/e0af0444/cars.glb"),
    )?;
    let base = PreparedNearTraffic::from_portable(&cars)?;
    let id = base.identity();
    let pivots = base.bodies().iter().map(door_pivots).collect::<Vec<_>>();
    let road = base.with_street_forms(&cars)?;
    assert!(!road.owns(&id));
    let counts = [
        28972, 0, 33686, 31350, 0, 35287, 32000, 33674, 27458, 32472, 30291, 29097,
    ];
    assert_eq!(counts.len(), CLASSES.len());
    assert_eq!(road.bytes(), 24_024_520);
    assert!(road.retained_bytes() <= 24 * 1024 * 1024);
    // Taking control of a parked hatch switches renderers, so the two
    // loaders must agree about every baked colour and material marker.
    let hatch = Model::prepare_formed_hatch(
        &cars,
        &std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../public/e0af0444/hatch-street.glb"),
        )?,
    )?;
    let parked = road.get(FourWheelClass::Hatch).unwrap();
    assert_eq!(hatch.model.vertices.len(), parked.vertices.len());
    for (i, v) in parked.vertices.iter().enumerate() {
        assert_eq!(hatch.model.vertices[i].color, v.color);
        assert_eq!(hatch.markers[i].painted, v.painted);
        assert_eq!(hatch.markers[i].hinge, v.hinge);
    }
    for (i, n) in counts.into_iter().enumerate() {
        assert_eq!(road.fitted(i).is_some(), n != 0);
        if n != 0 {
            assert_eq!(road.bodies()[i].vertices.len(), n);
            check_finishes(&road.bodies()[i]);
        }
    }
    for (i, body) in road.bodies().iter().enumerate().skip(8) {
        assert_eq!(body.class, CLASSES[i]);
        assert_eq!(body.draws[0].surface, Surface::Opaque);
        assert_eq!(body.draws[1].surface, Surface::Glazing);
        let vertices = &body.vertices;
        // The small van's cargo doors are fixed. The rest have four hinged doors.
        let doors = door_pivots(body);
        assert_eq!(doors, pivots[i]);
        let rear = body.class != FourWheelClass::Smallvan;
        assert_eq!(doors.map(|p| p.is_some()), [true, true, rear, rear]);
        for wheel in body.wheel_mounts.chunks_exact(4) {
            let pivot = [wheel[0] as f32, wheel[2] as f32, -wheel[1] as f32];
            assert!(vertices.iter().any(|v| v.hinge == pivot));
        }
        // The light pool must originate within the actual illuminated cluster.
        // Car vertex tags distinguish the left and right lamp for crash damage.
        let mount = road.fitted(i).unwrap();
        for (tag, side) in [(2.3125, -1.), (4.3125, 1.)] {
            let lens = [mount.forward, mount.height, side * mount.across];
            assert!(vertices.iter().any(|v| {
                v.painted == tag
                    && v.position
                        .iter()
                        .zip(lens)
                        .map(|(&x, y)| (f64::from(x) - y).powi(2))
                        .sum::<f64>()
                        < 0.04_f64.powi(2)
            }));
        }
    }
    assert_eq!(road.fitted(6).unwrap().forward, 2.2110073566436768);
    let police = PreparedPolice::prepare(&cars)?.with_street_forms(&cars)?;
    // Both patrol liveries use the same front wings and optics. The source
    // GLBs export the same headlamp position, including on the ram variants.
    let patrol_mount = Mount::fitted([2.261007308959961, 0.7037944793701172, 0.6851680278778076])?;
    for (i, n) in [35265, 35481, 35193, 35409].into_iter().enumerate() {
        assert_eq!(police.bodies()[i].vertices.len(), n);
        assert_eq!(police.fitted(i), Some(patrol_mount));
        check_finishes(&police.bodies()[i]);
    }
    assert_eq!(police.distant().len(), 4);
    for (i, n) in [3912, 4128, 4544, 4760].into_iter().enumerate() {
        assert_eq!(police.distant()[i].vertices.len(), n);
        assert_eq!(police.distant()[i].draws.len(), 1);
    }
    Ok(())
}

/// The things owners add follow each body's metal, and nothing else about it moves.
#[test]
fn owner_kit_joins_every_road_body_between_metal_and_glass() {
    let cars = include_bytes!("../../../../public/e0af0444/cars.glb");
    let load = || {
        PreparedNearTraffic::from_portable(cars)
            .unwrap()
            .with_street_forms(cars)
            .unwrap()
    };
    let plain = load();
    let fitted = load().with_kit(cars).unwrap();
    for (a, b) in plain.bodies().iter().zip(fitted.bodies()) {
        let bytes = bytemuck::cast_slice::<_, u8>;
        assert!(bytes(&a.vertices) == bytes(&b.vertices[..a.vertices.len()]));
        assert!(!b.kit.is_empty() && b.kit.len().is_multiple_of(3));
        let (at, end) = (b.kit.start as usize, b.kit.end as usize);
        assert_eq!(a.indices[..at], b.indices[..at]);
        assert_eq!(a.indices[at..], b.indices[end..end + a.indices.len() - at]);
        assert_eq!(
            b.old.is_some(),
            matches!(b.class, FourWheelClass::Hatch | FourWheelClass::Estate)
        );
        for &i in &b.indices[at..end] {
            assert!(b.vertices[i as usize].painted >= 16.);
            assert!(i as usize >= a.vertices.len());
        }
        for d in &b.draws {
            assert!(d.surface != Surface::Glazing || d.indices.start >= b.kit.end);
        }
        if let Some([metal, glass]) = &b.old {
            assert_eq!((metal.end, glass.end as usize), (glass.start, b.indices.len()));
            let used = &b.indices[metal.start as usize..];
            assert!(used.iter().all(|&i| (i as usize) < b.vertices.len()));
            // It borrows the later hatch's wheels and cabin and brings its own doors.
            let tags = |own: bool| {
                let mut tags = [false; 14];
                for &i in used {
                    let v = b.vertices[i as usize];
                    if (i as usize >= a.vertices.len()) == own && v.painted < 16. && v.hinge[2] >= 0. {
                        tags[v.hinge[2] as usize] = true;
                    }
                }
                tags
            };
            assert!(tags(true)[..5].iter().all(|&t| t) && !tags(true)[13] && tags(false)[13]);
        }
    }
}
