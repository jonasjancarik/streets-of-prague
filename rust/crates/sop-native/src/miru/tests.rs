use super::layout::*;
use glam::{Vec3, vec2};
fn go(l: &Layout, p: &mut Vec3, x: f32, y: f32) {
    let q = vec2(x, y);
    let start = *p;
    let d = q - p.truncate();
    l.walk(p, d);
    assert!(
        p.truncate().distance(q) < 0.12,
        "{start:?} to {q:?} stopped at {p:?}"
    );
}
#[test]
fn all_entrances_both_platforms_and_back() {
    let l = Layout::new();
    for (i, path) in [
        &[(138., 0.)][..],
        &[(118., -18.), (130., 0.)],
        &[(128., -25.), (118., -18.), (130., 0.)],
        &[(128., -25.), (118., -18.), (130., 0.)],
    ]
    .iter()
    .enumerate()
    {
        let r = l.0[i];
        let start = r.at(r.len - 0.8, 0.);
        let mut p = start;
        go(&l, &mut p, r.start.x, r.start.y);
        for &(x, y) in *path {
            go(&l, &mut p, x, y);
        }
        go(&l, &mut p, 184., 0.);
        go(&l, &mut p, 263., 0.);
        assert!((p.z - BOTTOM).abs() < 0.02);
        for y in [-7., 7.] {
            go(&l, &mut p, 263., y);
            for x in [214., 327., 263.] {
                go(&l, &mut p, x, y);
            }
        }
        go(&l, &mut p, 263., 3.);
        go(&l, &mut p, 184., 3.);
        go(&l, &mut p, 175., 0.);
        for &(x, y) in path.iter().rev() {
            go(&l, &mut p, x, y);
        }
        go(&l, &mut p, r.start.x, r.start.y);
        go(&l, &mut p, start.x, start.y);
        assert!(p.distance(start) < 0.1);
    }
}
#[test]
fn no_crossing_tracks_pillars_or_balustrades() {
    let l = Layout::new();
    for (mut p, y, limit) in [
        (glam::vec3(280., 7., BOTTOM), 5., 9.8),
        (glam::vec3(266., 0., BOTTOM), 7., 3.6),
        (glam::vec3(223.5, 0., BOTTOM * 0.5), 4., 1.25),
    ] {
        l.walk(&mut p, vec2(0., y));
        assert!(p.y < limit);
    }
}
