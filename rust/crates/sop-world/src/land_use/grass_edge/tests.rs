use super::{super::SPECS, *};

fn edge(a: Point, b: Point, hard: Hard) -> Edge {
    Edge { a, b, hard, green: 0, low: false }
}
fn meter<'a>() -> Meter<'a> {
    Meter { work_limit: crate::land_use::WORK, limit: 64 << 20, retained: 0, stats: Default::default(), cancel: &|| false }
}
fn mesh(edges: &[Edge], bounds: [f64; 4]) -> g::Geometry {
    let next = chain(edges, &mut meter(), 0).unwrap();
    let mut all = Vec::new();
    lay(edges, &next, bounds, |m, _| {
        all.push(m);
        Ok(())
    })
    .unwrap();
    assert_eq!(all.len(), 1);
    all.pop().unwrap()
}
/// Twice the area of every triangle, positive when it is seen from above.
fn areas(m: &g::Geometry) -> Vec<f64> {
    m.indices
        .chunks(3)
        .map(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| [m.positions[i][0], -m.positions[i][2]]);
            (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        })
        .collect()
}
const FAR: [f64; 4] = [-100., -100., 100., 100.];

#[test]
fn the_layer_on_top_owns_an_outline_once_and_paving_ends_it() -> Result<()> {
    let square = |x: f64, y: f64, u: f64, v: f64| vec![vec![[x, y], [u, y], [u, v], [x, v]]];
    let (lawn, path, wood) = (square(0., 0., 20., 20.), square(8., 0., 11., 20.), square(0., 0., 8., 5.));
    let layers = [
        Layer { top: Top::Hard(Hard::Asphalt), polygons: vec![], kerbs: None },
        Layer { top: Top::Grass(3), polygons: vec![&lawn], kerbs: None },
        Layer { top: Top::Other, polygons: vec![&wood], kerbs: None },
        Layer { top: Top::Hard(Hard::Stone), polygons: vec![&path], kerbs: None },
    ];
    let b = [0., 0., 20., 20.];
    let mut m = meter();
    let mut map = Map::new(b, &mut m, 0)?;
    for (rank, layer) in layers.iter().enumerate() {
        for p in &layer.polygons {
            map.fill(p, rank as u8, &mut Vec::new(), &mut m)?;
        }
    }
    assert_eq!([[1., 1.], [9., 1.], [15., 1.], [1., 9.]].map(|p| map.at(p)), [Some(2), Some(3), Some(1), Some(1)]);
    let mut found = trace(&layers, &map, &[], b, &mut m, 0)?;
    found.sort_by(|a, b| a.a[0].total_cmp(&b.a[0]));
    // The lawn's own outline is the tile's. West of the path the wood takes the lowest 5 m.
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|e| e.hard == Hard::Stone && e.green == 3));
    let [w, e] = [found[0], found[1]];
    assert!(w.a[0] == 8. && w.b[0] == 8. && (w.length() - 15.).abs() < 0.5 && w.out()[0] < -0.99, "{w:?}");
    assert!(e.a[0] == 11. && e.b[0] == 11. && e.length() == 20. && e.out()[0] > 0.99, "{e:?}");
    Ok(())
}

#[test]
fn a_strip_faces_up_keeps_its_width_and_lies_behind_the_kerb() {
    for (hard, line) in [(Hard::Loose, 0.), (Hard::Kerb, KERB)] {
        let m = mesh(&[edge([-100., 3.], [100., 3.], hard)], FAR);
        assert!(areas(&m).iter().all(|a| *a > 0.));
        let extra = m.extra.as_ref().unwrap();
        let code = f64::from(hard as u8) * 4.;
        for (p, v) in m.positions.iter().zip(extra) {
            let want = [-hard.reach(), 0., GRASS][(v - code) as usize - 1] + line + 3.;
            assert!((-p[2] - want).abs() < 1e-9, "{hard:?} {p:?} {v}");
        }
    }
}

#[test]
fn corners_between_two_paths_are_trodden_and_nothing_folds_over() {
    // A lawn between ways, one corner of it where two outlines meet a hand's breadth apart.
    let lawn = [[0., 0.], [12., 0.], [12., 9.], [6., 4.], [0., 9.]];
    let mut edges: Vec<_> = (0..5).map(|i| edge(lawn[i], lawn[(i + 1) % 5], Hard::Stone)).collect();
    edges[0].b[0] -= 0.12;
    let m = mesh(&edges, FAR);
    let flat = areas(&m);
    assert!(flat.iter().all(|a| *a > -1e-9), "{flat:?}");
    let reach = |p: Point| m.positions.iter().zip(m.extra.as_ref().unwrap()).filter(|(_, v)| **v == 7.).map(|(q, _)| (q[0] - p[0]).hypot(-q[2] - p[1])).fold(f64::MAX, f64::min);
    // Cut across at the lawn's own corners, not at the one that points into the paving.
    assert!(reach([12., 0.]) > 0.6 && reach([0., 0.]) > 0.6, "{} {}", reach([12., 0.]), reach([0., 0.]));
    assert!(reach([6., 4.]) < 0.7);
    // Nobody cuts across a street's kerb.
    let kerbs: Vec<_> = edges.iter().map(|e| Edge { hard: Hard::Kerb, ..*e }).collect();
    assert!(kerbs.iter().zip(&kerbs[1..]).all(|(e, f)| trodden(e, f).is_none()));
}

#[test]
fn a_strip_runs_out_but_goes_on_into_the_next_tile() {
    let m = mesh(&[edge([-100., 3.], [10., 3.], Hard::Asphalt)], FAR);
    let wide = |x: f64| {
        let ys: Vec<_> = m.positions.iter().filter(|p| (p[0] - x).abs() < 1e-9).map(|p| -p[2]).collect();
        ys.iter().copied().fold(f64::MIN, f64::max) - ys.iter().copied().fold(f64::MAX, f64::min)
    };
    assert!((wide(-100.) - GRASS - Hard::Asphalt.reach()).abs() < 1e-9);
    assert!(wide(10.) < 1e-9);
}

#[test]
fn every_land_layer_is_sorted_into_grass_hard_ground_or_neither() {
    let named = |name: &str| of(SPECS.iter().find(|s| s.name == name).unwrap());
    assert_eq!(named("lawn"), Some(Top::Grass(2)));
    assert_eq!(named("cover_grass"), Some(Top::Grass(1)));
    assert_eq!(named("pitch_sand"), Some(Top::Hard(Hard::Loose)));
    assert_eq!(named("square"), Some(Top::Hard(Hard::Stone)));
    assert_eq!(named("wood"), Some(Top::Other));
    assert_eq!(named("worn"), None);
    assert_eq!(named("street_wear"), None);
}
