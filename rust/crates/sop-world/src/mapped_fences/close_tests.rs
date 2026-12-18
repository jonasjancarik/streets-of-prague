use super::*;

// Previous Source spray output, independent of the packed record layout.
#[allow(clippy::approx_constant)]
fn original(
    rng: &mut Random,
    p: [f64; 3],
    normal: DVec3,
    depth: f64,
    height: f64,
) -> [[f32; 15]; 4] {
    let n = (normal
        + DVec3::new(
            (rng.next() - 0.5) * 0.8,
            (rng.next() - 0.5) * 0.8,
            (rng.next() - 0.5) * 0.8,
        ))
    .normalize_or_zero();
    let mut u = DVec3::Y - n * n.y;
    if u.length_squared() < 0.08 {
        u = DVec3::new(rng.next() - 0.5, 0., rng.next() - 0.5);
    }
    u = DQuat::from_axis_angle(n, rng.next() * 6.2832) * u.normalize_or_zero();
    let r = u.cross(n).normalize_or_zero();
    let size = 0.34 + 0.48 * rng.next();
    let tone = rng.next();
    let rank = rng.next();
    [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]].map(|[x, y]| {
        let corner = ((r * x + u * y) * size).to_array().map(|x| x as f32);
        [
            p[0] as f32,
            p[2] as f32,
            -p[1] as f32,
            corner[0],
            corner[1],
            corner[2],
            normal.x as f32,
            (normal.y + 0.3) as f32,
            normal.z as f32,
            (x + 0.5) as f32,
            (y + 0.5) as f32,
            tone as f32,
            height as f32,
            depth as f32,
            rank as f32,
        ]
    })
}

#[test]
fn packed_sprays_preserve_every_expanded_word_rng_and_resource_refusal() {
    for seed in [1, 97, 0xdeadbeef, u32::MAX] {
        for (p, n) in [
            ([-0., 0., -0.], DVec3::Y),
            (
                [-4244.933530456687, 3340.84, 189.75],
                DVec3::new(0.6, 0.8, -0.),
            ),
            ([1., -2., 3.], DVec3::ZERO),
        ] {
            let mut rng = Random(seed);
            let mut old = Random(seed);
            let expected = original(&mut old, p, n, 0.75, 0.25);
            let mut out = Prepared::default();
            let mut meter = Meter {
                work: 0,
                cap: 100,
                cancel: &|| false,
            };
            spray(&mut out, &mut rng, p, n, 0.75, 0.25, &mut meter).unwrap();
            assert_eq!(rng.0, old.0);
            assert_eq!(out.leaves.len(), 1);
            assert_eq!(meter.work, 4);
            let v = out.leaves[0];
            let uv = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
            for corner in QUAD_INDICES {
                let i = corner as usize;
                let actual = [
                    v.centre[0],
                    v.centre[1],
                    v.centre[2],
                    v.corners[i][0],
                    v.corners[i][1],
                    v.corners[i][2],
                    v.normal[0],
                    v.normal[1],
                    v.normal[2],
                    uv[i][0],
                    uv[i][1],
                    v.leaf[0],
                    v.leaf[1],
                    v.leaf[2],
                    v.leaf[3],
                ];
                assert_eq!(actual.map(f32::to_bits), expected[i].map(f32::to_bits));
            }
        }
    }
    let section = Section {
        endpoints: [-4230.28, 3340.84, -4227.28, 3341.],
        ground: 189.,
        height: 2.5,
        kind: Kind::Hedge as u32,
        first: 0,
    };
    let p = build(&[section], 32 * 1024 * 1024, 10_000_000, &|| false).unwrap();
    assert!(!p.leaves.is_empty());
    assert_eq!(p.patches[0].leaves, [0, p.leaves.len() as u32]);
    assert!(p.leaves.capacity() * size_of::<Leaf>() <= MAX_LEAF_BYTES);
    assert!(build(&[section], 1, 10_000_000, &|| false).is_err());
    assert!(build(&[section], 32 * 1024 * 1024, 1, &|| false).is_err());
    assert!(build(&[section], 32 * 1024 * 1024, 10_000_000, &|| true).is_err());
    let calls = std::cell::Cell::new(0);
    assert!(
        build(&[section], 32 * 1024 * 1024, 10_000_000, &|| {
            calls.set(calls.get() + 1);
            calls.get() > 32
        })
        .is_err()
    );
    assert!(
        reserve(
            &mut Vec::<Leaf>::new(),
            MAX_LEAVES + 1,
            MAX_LEAVES,
            0,
            32 * 1024 * 1024
        )
        .is_err()
    );
}

#[test]
fn dense_street_hedges_share_the_packet_budget() {
    let sections = (0..700).map(|i| {
        let x = (i % 100) as f32;
        let y = (i / 100) as f32 * 5.;
        Section {
            endpoints: [x, y, x + 1., y],
            ground: 189.,
            height: 1.1,
            kind: Kind::Hedge as u32,
            first: 0,
        }
    }).collect::<Vec<_>>();
    let cap = 32 * 1024 * 1024;
    let prepared = build(&sections, cap, 10_000_000, &|| false).unwrap();
    assert!(prepared.skin.len() > 65_536);
    assert_eq!(prepared.sprays.len(), sections.len());
    assert!(prepared.peak <= cap);
    assert!(build(&sections, prepared.heap_bytes() - 1, 10_000_000, &|| false).is_err());
}
