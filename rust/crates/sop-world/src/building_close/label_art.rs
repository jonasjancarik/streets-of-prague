//! Plates and tablets on a detailed front, as painted triangles: no texture and no font engine.
use super::*;
use glam::DVec3;
mod enamel;
mod plaque;
#[derive(Clone, Copy)]
pub struct PaintVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    /// Metres on an enamelled plate, its kind and age, and which part of it this is.
    /// All zero is plain paint.
    pub plate: [f32; 4],
}
pub struct Draw {
    pub vertices: Vec<PaintVertex>,
    pub texts: Vec<String>,
    pub work: usize,
    pub peak_bytes: usize,
}
/// Native opaque vector paint needs distinct f32 depth planes. Source canvas
/// colors are flat; preserve their order without letting distant map-coordinate
/// rounding collapse consecutive layers onto the same enamel surface.
fn paint_layer_step(at: DVec3, n: DVec3, authored: f64) -> f64 {
    let axis = (0..3)
        .max_by(|&a, &b| n[a].abs().total_cmp(&n[b].abs()))
        .unwrap();
    // A one-metre envelope includes every actual panel corner and bowed face.
    let coordinate = (at[axis].abs() + 1.) as f32;
    let ulp = f64::from(coordinate.next_up() - coordinate);
    authored.max(2. * ulp / n[axis].abs())
}
fn color(hex: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| {
        let c = f64::from((hex >> s) & 255) / 255.;
        (if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }) as f32
    })
}
impl Draw {
    fn push(
        &mut self,
        points: &[[f64; 2]],
        at: DVec3,
        n: DVec3,
        right: DVec3,
        depth: f64,
        paint: u32,
    ) -> Result<()> {
        ensure!(
            self.vertices.len() + points.len() <= 32768,
            "whole label painted vertex cap"
        );
        let color = color(paint);
        for p in points {
            self.vertices.push(PaintVertex {
                position: (at + right * p[0] + DVec3::Y * p[1] + n * depth)
                    .to_array()
                    .map(|n| n as f32),
                normal: n.to_array().map(|n| n as f32),
                color,
                plate: [0.; 4],
            });
        }
        Ok(())
    }
}
/// The wall's local direction can run either way. Red goes on the viewer's left.
fn house_mounts(a: DVec3, b: DVec3, right: DVec3, both: bool) -> [DVec3; 2] {
    if !both {
        return [a, a];
    }
    if a == b {
        let [_, low, high] = tables().door_plates;
        let red = (high - low - enamel::Kind::Conscription.size()[1]) * 0.5;
        let blue = (high - low - enamel::Kind::Orientation.size()[1]) * 0.5;
        return [a + DVec3::Y * red, a - DVec3::Y * blue];
    }
    if (b - a).dot(right) > 0. { [a, b] } else { [b, a] }
}
pub fn prepare(
    w: &Wall,
    geometry: &crate::building_stone::CompleteFacade,
    opposite_doors: &[[f32; 3]],
    labels: &mut labels::Resolved,
) -> Result<Draw> {
    use enamel::Kind;
    let mut out = Draw { vertices: Vec::new(), texts: Vec::new(), work: 0, peak_bytes: 0 };
    ensure!(
        labels.streets.len() <= 4
            && labels.streets.iter().all(|s| s.key.len() <= 256
                && s.name.len() <= 160
                && s.caption.as_ref().is_some_and(|s| s.len() <= 160)),
        "complete street offer metadata envelope"
    );
    let n = DVec3::from_array(w.normal.map(f64::from));
    let right = DVec3::new(n.z, 0., -n.x);
    if !geometry.plaque_mounts().is_empty() {
        let [x, _, z] = w.bounds[0].map(f64::from);
        let seed = (x * 7. + z * 13.).abs().round();
        let outward = DVec3::new(n.x, 0., n.z);
        for (k, mount) in geometry.plaque_mounts().iter().enumerate() {
            let at = DVec3::from_array(mount.map(f64::from));
            out.plaque(at, outward, right, (seed + k as f64) % 2. != 0.)?;
        }
    }
    ensure!(opposite_doors.len() == geometry.door_plates().len(), "door mount count");
    for house in &labels.houses {
        let at = DVec3::from_array(geometry.door_plates()[house.mount].map(f64::from));
        let other = DVec3::from_array(opposite_doors[house.mount].map(f64::from));
        let both = !house.cp.is_empty() && !house.co.is_empty();
        let age = enamel::age(&house.cp, at);
        let [red, blue] = house_mounts(at, other, right, both);
        for (number, kind, at) in [
            (&house.cp, Kind::Conscription, red),
            (&house.co, Kind::Orientation, blue),
        ] {
            if number.is_empty() {
                continue;
            }
            ensure!(number.len() <= 32, "house number length");
            let lines = if kind == Kind::Conscription { &house.quarter[..] } else { &[] };
            // Now and then only one of the two was ever replaced.
            let age = if kind == Kind::Orientation && age > 0.35 { enamel::age(number, at).max(age * 0.6) } else { age };
            out.house_plate(kind, at, n, right, number, lines, age)?;
            out.texts.push(number.clone());
        }
    }
    for offer in &mut labels.streets {
        let caption = offer.caption.as_ref().context("actual street caption absent")?;
        let at = DVec3::from_array(geometry.plate_mounts()[offer.mount].map(f64::from));
        let start = out.vertices.len();
        out.street_plate(at, n, right, &offer.name, caption, enamel::age(&offer.name, at))?;
        offer.vertices = out.vertices.len() - start;
        out.texts.push(offer.name.to_uppercase() + "\n" + &caption.to_uppercase());
    }
    out.peak_bytes = out.vertices.capacity() * size_of::<PaintVertex>();
    ensure!(
        out.work <= WORK && out.vertices.len().is_multiple_of(3),
        "whole label work/complete triangles"
    );
    Ok(out)
}

#[test]
fn house_plates_read_from_the_street() {
    let a = DVec3::new(0., 3., 0.);
    let b = DVec3::new(2., 3., 0.);
    assert_eq!(house_mounts(a, b, DVec3::X, true), [a, b]);
    assert_eq!(house_mounts(a, b, -DVec3::X, true), [b, a]);
    assert_eq!(house_mounts(a, b, DVec3::X, false), [a, a]);
    let [red, blue] = house_mounts(a, a, DVec3::X, true);
    assert!(red.y - 0.125 > blue.y + 0.10);
}
