//! Tram and bus shelters in 1.5 m bays from the props' mesh bank, over the frames, glass and
//! colliders that stop_shelters keeps. Frames stand where its posts and lightbox stand.
use super::*;
use crate::stop_shelters::Standing;
use std::f64::consts::FRAC_PI_2;

const BAY: f64 = 1.5;
/// The depth the modules are drawn for.
const DEPTH: f64 = 1.8;

/// The pieces of one shelter. `glass` numbers its back panes, which go when it is hit. The
/// survey's own benches keep their place under the roof.
pub(super) fn dress(s: &Standing, glass: u16, trees: bool, seated: bool, mut put: impl FnMut(Prop)) {
    let shape = s.shape;
    // The local x runs along the shelter and z out to the kerb.
    let angle = (shape.back * shape.s).atan2(shape.back * shape.c);
    let (sin, cos) = angle.sin_cos();
    let deep = shape.depth.clamp(1.5, 2.2) / DEPTH;
    let own = design(shape.x, shape.y);
    let draw = |k: f64| unit(shape.x + k * 0.7, shape.y, 0x5e17);
    let mut add = |model, design, along: f64, out: f64, turn: f64, wide: f64, deep: f64| {
        let mut m = matrix(shape.x + cos * along + sin * out, shape.y + sin * along - cos * out, s.base, angle + turn);
        for (i, v) in m.iter_mut().enumerate() {
            match i {
                0..=2 => *v *= wide as f32,
                8..=10 => *v *= deep as f32,
                _ => {}
            }
        }
        put(Prop { model, design, matrix: m });
    };
    let bays = (shape.length / BAY).round().max(1.);
    let width = shape.length / bays;
    // Each of these once at most: nobody writes the same tag on every pane.
    let mut dirty = vec![Model::ShelterGlassTagged, Model::ShelterGlassMarked, Model::ShelterGlassPapered];
    for i in 0..bays as usize {
        let at = (i as f64 + 0.5) * width - shape.length / 2.;
        let r = |k: f64| draw(3. * i as f64 + k);
        let mut bay = |model, design| add(model, design, at, 0., 0., width / BAY, deep);
        bay(if r(0.) < 0.4 { Model::ShelterBayWorn } else { Model::ShelterBay }, own);
        bay(if r(1.) < 0.45 && !dirty.is_empty() { dirty.remove((r(1.) / 0.45 * dirty.len() as f64) as usize) } else { Model::ShelterGlass }, glass);
        bay(if r(2.) < if trees { 0.75 } else { 0.35 } { Model::ShelterRoofLeaves } else { Model::ShelterRoofGlass }, own);
    }
    add(Model::ShelterEnd, own, shape.length / 2., 0., 0., 1., deep);
    // The lit poster keeps the place of the survey's lightbox, whose collider still stands.
    let end = shape.back * (shape.length / 2. - 0.15);
    let depth = shape.depth.clamp(1.5, 2.2);
    add(Model::ShelterCase, own, end, -0.1, FRAC_PI_2, ((depth - 0.3) / 1.4).min(1.), 1.);
    // Seats against the back, as many as fit beside the poster and the timetable.
    let room = shape.length - 1.4;
    let benches = (shape.length / 4.5).floor().max(1.);
    let wide = (room / 2.4).min(1.);
    if wide > 0.4 && !seated {
        for k in 0..benches as usize {
            let along = -0.2 * shape.back + (k as f64 - (benches - 1.) / 2.) * 3.6;
            add(Model::ShelterBench, own, along, 0.5 - depth / 2., 0., wide, 1.);
        }
    }
    let far = -shape.back * (shape.length - width) / 2.;
    add(Model::ShelterTimes, own, far, 0., 0., 1., deep);
    if s.tram && shape.length > 4. && draw(90.) < 0.6 {
        add(Model::ShelterBoard, own, far + shape.back * 0.85, 0.45, FRAC_PI_2, 1., 1.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stop_shelters::Shape;
    #[test]
    fn bays_fill_the_surveyed_length_and_the_case_stands_on_its_collider() {
        for (length, depth) in [(2.5, 0.8), (6., 1.8), (8.132, 2.143), (16., 2.8), (32., 5.6)] {
            for back in [-1., 1.] {
                let shape = Shape { x: -4379.799, y: 1316.203, c: 1.2_f64.cos(), s: 1.2_f64.sin(), back, length, depth };
                let mut props = Vec::new();
                dress(&Standing { shape, base: 200., tram: true, glass: None }, 7, false, false, |p| props.push(p));
                let local = |p: &Prop| {
                    let (dx, dy) = (f64::from(p.matrix[12]) - shape.x, -f64::from(p.matrix[14]) - shape.y);
                    [dx * shape.c + dy * shape.s, -dx * shape.s + dy * shape.c]
                };
                let of = |m: &[Model]| props.iter().filter(|p| m.contains(&p.model)).collect::<Vec<_>>();
                let frames = of(&[Model::ShelterBay, Model::ShelterBayWorn]);
                let panes = of(&[Model::ShelterGlass, Model::ShelterGlassTagged, Model::ShelterGlassMarked, Model::ShelterGlassPapered]);
                assert_eq!(frames.len(), (length / 1.5).round().max(1.) as usize);
                assert_eq!(frames.len(), panes.len());
                assert!((1..4).all(|k| panes.iter().filter(|p| p.model == [Model::ShelterGlass, Model::ShelterGlassTagged, Model::ShelterGlassMarked, Model::ShelterGlassPapered][k]).count() < 2));
                assert!(panes.iter().all(|p| p.design == 7));
                let wide = frames[0].matrix[0].hypot(frames[0].matrix[2]);
                assert!((f64::from(wide) * 1.5 * frames.len() as f64 - length).abs() < 1e-3);
                let [u, v] = local(of(&[Model::ShelterCase])[0]);
                let panel = shape.parts()[1];
                let old = [(panel.x - shape.x) * shape.c + (panel.y - shape.y) * shape.s, -(panel.x - shape.x) * shape.s + (panel.y - shape.y) * shape.c];
                assert!((u - old[0]).abs() < 2e-3 && (v - old[1]).abs() < 2e-3, "{u} {v} {old:?}");
                // Seats at the back, everything within the length.
                for p in of(&[Model::ShelterBench]) {
                    let [u, v] = local(p);
                    let half = 1.2 * f64::from(p.matrix[0].hypot(p.matrix[2]));
                    assert!(v * back > 0. && u.abs() + half < length / 2., "{length} {u} {half}");
                }
                assert!(props.iter().all(|p| p.matrix.iter().all(|v| v.is_finite())));
            }
        }
    }
}
