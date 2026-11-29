use sop_world::{
    HeightGrid, MapIndex, Mesh, TileMetadata,
    bounded::{Tile, World},
};
#[test]
fn surface_clipping_preserves_holes_and_follows_nonplanar_grid() {
    let index=MapIndex::decode(br#"{"format":2,"area":"ujezd","built":"test","size":[20,20],"origin":[10,10],"tile":20,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":3,"step":10}}"#).unwrap();
    let metadata=TileMetadata::decode(br#"{"i":0,"j":0,"box":[-10,-10,10,10],"roads":{"road":[[[[-8,-8],[8,-8],[8,8],[-8,8]],[[-2,-2],[-2,2],[2,2],[2,-2]]]]},"solid":[[[[3,3],[5,3],[5,5],[3,5]]]]}"#,&index,0,0).unwrap();
    let grid = HeightGrid {
        n: 3,
        step: 10.,
        heights: vec![0., 0., 0., 0., 1., 0., 0., 0., 0.],
        labels: None,
    };
    let w = World::new(index, vec![Tile { metadata, grid }], Mesh::default(), 0, 0).unwrap();
    let mut area = 0.;
    for tri in w.mesh.vertices[..w.surface_triangles * 3]
        .as_chunks::<3>()
        .0
    {
        let p = tri.map(|v| v.position);
        let a = ((p[1][0] - p[0][0]) * (p[2][2] - p[0][2])
            - (p[1][2] - p[0][2]) * (p[2][0] - p[0][0]))
            .abs()
            / 2.;
        area += a;
        let x = p.iter().map(|p| p[0]).sum::<f32>() / 3.;
        let y = -p.iter().map(|p| p[2]).sum::<f32>() / 3.;
        assert!(!(x.abs() < 2. && y.abs() < 2.));
        assert!(tri.iter().all(|v| v.normal[1] > 0.));
    }
    assert!((area - 240.).abs() < 0.001, "area {area}");
    assert!(w.blocked(4., 4.));
    assert!(!w.blocked(0., 0.));
    assert!(w.blocked(11., 0.));
}
