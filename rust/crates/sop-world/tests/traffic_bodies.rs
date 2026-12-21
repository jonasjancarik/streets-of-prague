use sop_core::vehicle::FourWheelClass;
use sop_world::models::traffic::{CLASSES, PreparedTrafficBodies};

#[test]
fn shipped_cars_prepare_every_distinct_shared_ordinary_bodies() {
    let bodies =
        PreparedTrafficBodies::decode(include_bytes!("../../../../public/e0af0444/cars.glb")).unwrap();
    assert_eq!(bodies.bodies().len(), CLASSES.len());
    assert!(bodies.retained_bytes() < 8 * 1024 * 1024);
    assert!(bodies.get(FourWheelClass::Police).is_none());
    let mut shapes = std::collections::BTreeSet::new();
    for class in CLASSES {
        let body = bodies.get(class).unwrap();
        assert!(body.vertices.iter().any(|v| v.painted == 1.));
        assert!(body.vertices.iter().any(|v| v.painted == 0.));
        for tag in [2., 4., 6., 8.] {
            let lamps = body.vertices.iter().filter(|v| v.painted == tag);
            assert!(lamps.clone().count() > 0, "{class:?} missing lamp {tag}");
            for v in lamps {
                assert_eq!(v.position[2] > 0., tag == 4. || tag == 8.);
                assert_eq!(v.position[0] > 0., tag <= 4.);
            }
        }
        assert!(
            body.indices
                .iter()
                .all(|&i| (i as usize) < body.vertices.len())
        );
        assert!(body.vertices.iter().all(|v| {
            v.position
                .iter()
                .chain(&v.normal)
                .chain(&v.color)
                .all(|n| n.is_finite())
        }));
        assert!(
            body.vertices
                .iter()
                .all(|v| v.normal.iter().map(|n| n * n).sum::<f32>() > 0.99)
        );
        assert!(body.bounds[1][0] - body.bounds[0][0] > 3.0);
        assert!(body.bounds[1][2] - body.bounds[0][2] > 1.4);
        shapes.insert((body.vertices.len(), body.indices.len()));
        eprintln!(
            "{}: {} vertices, {} indices, {:?}",
            class.body_key(),
            body.vertices.len(),
            body.indices.len(),
            body.bounds
        );
    }
    assert_eq!(
        shapes.len(),
        CLASSES.len(),
        "different source classes were replaced by a shared hatch shape"
    );
}
