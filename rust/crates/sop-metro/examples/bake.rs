use sop_metro::{desc, layout::*, mesh, route, text};
fn main() {
    let atlas = text::Atlas::new();
    for id in std::env::args().skip(1) {
        let d = desc::by_id(&id).unwrap();
        let t = std::time::Instant::now();
        let s = Station::new(d);
        let a = t.elapsed();
        let b = mesh::build(&s, &atlas);
        let c = t.elapsed();
        let n = route::Nav::new(&s);
        println!("{} {}: layout {a:.0?}, light and mesh {:.0?}, routes {:.0?}; {} vertices, {} triangles, {} lamps, {} cells", d.id, d.name, c - a, t.elapsed() - c, b.mesh.vertices.len(), b.mesh.indices.len() / 3, s.lamps.len(), n.cells.len());
    }
}
