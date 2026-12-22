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

#[test]
fn far_bodies_come_in_two_sizes_that_fill_the_same_space() {
    let bodies =
        PreparedTrafficBodies::decode(include_bytes!("../../../../public/e0af0444/cars.glb")).unwrap();
    for body in bodies.bodies() {
        let reach = |part: &std::ops::Range<u32>| {
            let mut ends = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
            for &i in &body.indices[part.start as usize..part.end as usize] {
                let v = &body.vertices[i as usize];
                // The optional parts, such as a roof box, are not on every car.
                if v.painted >= 16. {
                    continue;
                }
                for a in 0..3 {
                    ends[0][a] = ends[0][a].min(v.position[a]);
                    ends[1][a] = ends[1][a].max(v.position[a]);
                }
            }
            ends
        };
        for age in 0..2 {
            let [full, small] = [&body.parts[age], &body.parts[age + 2]];
            assert_eq!((full.len() % 3, small.len() % 3), (0, 0));
            let triangles = small.len() / 3;
            assert!((1000..2800).contains(&triangles) && 5 * small.len() < 3 * full.len(), "{:?}: {triangles}", body.class);
            for (a, b) in reach(full).into_iter().flatten().zip(reach(small).into_iter().flatten()) {
                assert!((a - b).abs() < 0.08, "{:?} changes size: {a} to {b}", body.class);
            }
        }
    }
}
