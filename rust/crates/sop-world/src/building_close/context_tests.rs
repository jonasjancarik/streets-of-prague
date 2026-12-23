use super::*;

fn index() -> Arc<MapIndex> {
    Arc::new(
        MapIndex::decode(include_bytes!(
            "../../../../tests/fixtures/ujezd/index.json"
        ))
        .unwrap(),
    )
}
fn specs() -> Vec<GroupSpec> {
    vec![
        GroupSpec {
            id: 99,
            parents: vec![1, 3],
            normal: [0., 0., 1.],
            foot: Vec::new(),
        },
        GroupSpec {
            id: 55,
            parents: vec![0],
            normal: [0., 0., 1.],
            foot: Vec::new(),
        },
    ]
}
fn vertices() -> Vec<Vertex> {
    (0..15)
        .map(|i| Vertex {
            position: [[0., 0., 0.], [4., 0., 0.], [4., 4., 0.]][i % 3],
            normal: [0., 0., 1.],
            color: [i as f32, 0., 0.],
            uv: [i as f32, 1.],
        })
        .collect()
}
#[test]
fn parent_ranges_preserve_full_scan_membership_order_and_work_refusal() {
    let p = [0, 0, 1, 3, 3, 7, 9, 9];
    for mask in 0..1024u32 {
        let parents = (0..10u32)
            .filter(|id| mask & (1u32 << *id) != 0)
            .collect::<Vec<_>>();
        let expected = p
            .iter()
            .enumerate()
            .filter_map(|(i, id)| parents.binary_search(id).is_ok().then_some(i))
            .collect::<Vec<_>>();
        let mut work = 0;
        validate_parent_order(&p, &mut work).unwrap();
        let mut actual = Vec::new();
        for id in parents {
            actual.extend(parent_range(&p, id, &mut work).unwrap());
        }
        assert_eq!(actual, expected);
        assert!(work < WORK);
    }
    let mut work = 0;
    assert_eq!(parent_range(&[], 3, &mut work).unwrap(), 0..0);
    assert_eq!(
        parent_range(&p, u32::MAX, &mut work).unwrap(),
        p.len()..p.len()
    );
    work = WORK;
    assert!(parent_range(&p, 3, &mut work).is_err());
    assert_eq!(work, WORK + 1);
}
#[test]
fn source_context_ranges_keep_group_triangle_vertex_and_label_order() {
    let index = index();
    let v = vertices();
    let a = v
        .iter()
        .map(|v| [v.position[0], v.position[1], 4., 1.])
        .collect::<Vec<_>>();
    let sky = (0..15).map(|i| i as f32 / 16.).collect::<Vec<_>>();
    let p = [0, 1, 1, 2, 3];
    let rays = [
        [2., -10., 2., 10., 20., 3., 7.],
        [2., -10., 2., 10., 12., 0., 0.],
        [2., -10., 2., 10., 20., 4., 8.],
    ];
    let (source, owners) = gather(
        &index,
        crate::streaming::TileId(1, 4),
        [7; 32],
        specs(),
        &v,
        &a,
        &p,
        &sky,
        &[],
        &rays,
    )
    .unwrap();
    assert_eq!(
        source.walls.iter().map(|w| w.id).collect::<Vec<_>>(),
        [99, 55]
    );
    assert_eq!(owners, BTreeMap::from([(0, 1), (1, 0), (3, 0)]));
    let expected = p
        .iter()
        .enumerate()
        .filter(|(_, id)| [1u32, 3].contains(*id))
        .flat_map(|(t, _)| t * 3..t * 3 + 3)
        .collect::<Vec<_>>();
    for (got, i) in source.walls[0].input.iter().zip(&expected) {
        assert_eq!(got.vertex.position, v[*i].position);
        assert_eq!(got.vertex.normal, v[*i].normal);
        assert_eq!(got.vertex.color, v[*i].color);
        assert_eq!(got.vertex.uv, v[*i].uv);
        assert_eq!(got.facade, a[*i]);
        assert_eq!(got.sky, sky[*i]);
    }
    assert_eq!(source.walls[0].input.len(), expected.len());
    for wall in &source.walls {
        assert_eq!(wall.shops, [[2., 3., 7.], [2., 4., 8.]]);
        assert_eq!(wall.plaques, [2.]);
    }
    assert!(source.owns(&index));
    assert_eq!(source.context_inputs, [2, 5, 3, 32]);
    assert!(source.context_work > 0 && source.context_work < WORK);
    assert!(source.bytes >= size_of::<Source>() + source.walls.capacity() * size_of::<Wall>());
    // The global origin query is conservative and keeps original ordinal order.
    let mut offered=rays.to_vec();
    offered.insert(1,[1000.,1000.,2.,10.,20.,9.,9.]);
    offered.push([24.,0.,0.,0.,20.,1.,1.]); // inclusive existing20m boundary
    offered.push([24.0000001,0.,0.,0.,20.,1.,1.]);
    offered.push([f64::NAN,0.,0.,0.,20.,1.,1.]); // unknown falls through unchanged
    let mut query_work=0;
    assert_eq!(rays::candidates(&v,&offered,&mut query_work).unwrap(),[0,2,3,4,6]);
    assert!(query_work>0&&query_work<WORK);
    let mut unknown=v.clone();unknown[0].position[0]=f32::NAN;
    assert_eq!(rays::candidates(&unknown,&offered,&mut 0).unwrap(),(0..offered.len()).collect::<Vec<_>>());
    assert_eq!(rays::candidates(&[],&offered,&mut 0).unwrap(),(0..offered.len()).collect::<Vec<_>>());
    let mut exhausted=WORK;assert!(rays::candidates(&v,&offered,&mut exhausted).is_err());
    assert!(context_ray_scratch_bytes(usize::MAX).is_err());
    assert_eq!(context_ray_scratch_bytes(offered.len()).unwrap(),size_of::<Option<Vec<usize>>>()+offered.len()*size_of::<usize>());
    let mut reordered=rays.to_vec();reordered.insert(1,[1000.,1000.,2.,10.,20.,9.,9.]);
    let (filtered,filtered_owners)=gather(&index,source.tile,[7;32],specs(),&v,&a,&p,&sky,&[],&reordered).unwrap();
    assert_eq!(filtered_owners,owners);
    assert_eq!(filtered.walls.len(),source.walls.len());
    for (got,old) in filtered.walls.iter().zip(&source.walls){
        assert_eq!(got.id,old.id);assert_eq!(got.parents,old.parents);
        assert_eq!(got.shops,old.shops);assert_eq!(got.plaques,old.plaques);
        assert_eq!(got.input.len(),old.input.len());
        for (got,old) in got.input.iter().zip(&old.input){assert_eq!(got.vertex.position,old.vertex.position);assert_eq!(got.vertex.normal,old.vertex.normal);assert_eq!(got.vertex.color,old.vertex.color);assert_eq!(got.vertex.uv,old.vertex.uv);assert_eq!(got.facade,old.facade);assert_eq!(got.sky,old.sky);}
    }
    let (hidden, owners) = gather(
        &index,
        source.tile,
        [7; 32],
        specs(),
        &v,
        &a,
        &p,
        &sky,
        &[0],
        &rays,
    )
    .unwrap();
    assert_eq!(hidden.walls.len(), 1);
    assert_eq!(hidden.walls[0].id, 99);
    assert_eq!(owners, BTreeMap::from([(1, 0), (3, 0)]));
}
#[test]
fn context_refuses_nonmonotone_source_before_walls_escape() {
    let index = index();
    let v = vertices();
    let a = vec![[0., 0., 4., 1.]; v.len()];
    let sky = vec![1.; v.len()];
    for mode in 0..3 {
        let mut groups = specs();
        let mut p = [0, 1, 1, 2, 3];
        let mut excluded = vec![0, 3];
        match mode {
            0 => p.swap(0, 4),
            1 => groups[0].parents.reverse(),
            _ => excluded.reverse(),
        }
        let error = gather(
            &index,
            crate::streaming::TileId(1, 4),
            [7; 32],
            groups,
            &v,
            &a,
            &p,
            &sky,
            &excluded,
            &[],
        )
        .err()
        .unwrap();
        let message = format!("{error:#}");
        assert!(
            message.contains("nonmonotone original parents"),
            "{message}"
        );
        assert!(
            message.contains("groups=2 split_triangles=5 rays=0"),
            "{message}"
        );
    }
    let mut groups = specs();
    groups[0].parents.insert(1, 1);
    let error = gather(
        &index,
        crate::streaming::TileId(1, 4),
        [7; 32],
        groups,
        &v,
        &a,
        &[0, 1, 1, 2, 3],
        &sky,
        &[],
        &[],
    )
    .err()
    .unwrap();
    assert!(format!("{error:#}").contains("close parent belongs to two groups"));
}

#[test]
fn packed_source_empty_inventory_is_funded_bound_to_ordinal_and_source_lifetime() -> Result<()> {
    let owner = index();
    let walls = |n: usize| {
        (0..n)
            .map(|i| Wall {
                id: i as u32,
                parents: vec![i as u32],
                input: Vec::new(),
                links: Vec::new(),
                bounds: [[0.; 3], [1.; 3]],
                normal: [0., 0., 1.],
                shops: Vec::new(),
                plaques: Vec::new(),
                foot: Vec::new(),
            })
            .collect::<Vec<_>>()
    };
    for n in [0, 1, 7, 8, 9, 65] {
        let source = Arc::new(Source::new(
            &owner,
            crate::streaming::TileId(1, 1),
            [3; 32],
            walls(n),
        )?);
        assert_eq!(source.inventory_bytes(), n.div_ceil(8));
        assert_eq!(source.context_work, n.div_ceil(8));
        assert_eq!(source.bytes, source.owned_bytes()?);
        assert_eq!(source.empty_count(), 0);
        assert!(source.is_empty_ordinal(n).is_err());
        for ordinal in 0..n {
            let key = Key {
                ticket: Ticket {
                    tile: source.tile,
                    generation: 1,
                },
                wall: ordinal as u32,
                generation: 1,
                digest: source.digest,
            };
            let proof = SourceNone {
                source: Arc::downgrade(&source),
                key: key.clone(),
                ordinal,
                work: 0,
            };
            assert!(proof.publish_empty(&source, &key, &owner)?);
            assert!(!proof.publish_empty(&source, &key, &owner)?);
            for i in 0..n {
                assert_eq!(source.is_empty_ordinal(i)?, i <= ordinal);
            }
            let fresh = Arc::new(Source::new(&owner, source.tile, source.digest, walls(n))?);
            assert!(proof.publish_empty(&fresh, &key, &owner).is_err());
            assert_eq!(fresh.empty_count(), 0);
            let other_index = index();
            assert!(proof.publish_empty(&source, &key, &other_index).is_err());
        }
        println!(
            "SOURCE_EMPTY_INVENTORY walls={n} header={} capacity={} retained={} init_work={}",
            size_of::<Source>(),
            source.inventory_bytes(),
            source.bytes,
            source.context_work
        );
    }
    assert!(Source::inventory_bytes_for(usize::MAX).is_err());
    assert!(
        Source::new_funded(
            &owner,
            crate::streaming::TileId(1, 1),
            [0; 32],
            walls(9),
            0,
            1
        )
        .is_err()
    );
    assert!(
        Source::new_funded(
            &owner,
            crate::streaming::TileId(1, 1),
            [0; 32],
            walls(9),
            WORK,
            2
        )
        .is_err()
    );
    let mut huge = walls(1);
    huge[0]
        .input
        .try_reserve_exact(SOURCE_BYTES / size_of::<InputVertex>() + 1)?;
    assert!(Source::new(&owner, crate::streaming::TileId(1, 1), [0; 32], huge).is_err());
    Ok(())
}
