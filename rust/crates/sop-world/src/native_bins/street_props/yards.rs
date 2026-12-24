//! Doors of garages, sheds and transformer houses, where building_shell/yards.rs found the wall
//! for them, and what hangs on the low walls of houses (building_shell/extensions.rs). The garages of one row were built together and mostly still match, but every
//! owner has painted, mended or replaced theirs.
use super::{garden::stretched, *};
use crate::building_shell::yards::{Front, Part, Yard};

/// The opening the garage doors are modelled for, with its frame; a small door; a large one.
const GARAGE: [f64; 2] = [2.52, 2.16];
const SMALL: [f64; 2] = [0.96, 2.01];
const POWER: [f64; 2] = [1.80, 2.26];
/// How long the modelled gutter and pipe are.
const EAVES: f64 = 3.;
const SPOUT: f64 = 2.6;

fn garage(u: f64, row: Option<f64>) -> Model {
    const OLD: [Model; 4] = [Model::GarageBoards, Model::GarageSheet, Model::GarageRibbed, Model::GarageZinc];
    match row {
        // What the row was built with, then what others chose.
        Some(first) if u < 0.62 => OLD[(first * 4.) as usize % 4],
        Some(_) if u < 0.92 => OLD[((u - 0.62) / 0.30 * 4.) as usize % 4],
        Some(_) => Model::GarageSections,
        None if u < 0.45 => Model::GarageSections,
        None if u < 0.70 => Model::GarageBoards,
        None if u < 0.90 => Model::GarageRibbed,
        None => Model::GarageSheet,
    }
}
/// One piece on the low wall of a house. All of one house are painted alike.
fn on_house(f: &Front, part: Part) -> Prop {
    let [x, y] = f.at;
    let angle = f.normal[0].atan2(-f.normal[1]);
    let tall = f.top - f.level;
    let u = unit(x, y, 0x6a6);
    let (model, z, by) = match part {
        Part::Garage => (garage(u, None), f.level, [f.width / GARAGE[0], tall / GARAGE[1], 1.]),
        Part::Door => (Model::YardDoor, f.level, [1., tall / SMALL[1], 1.]),
        Part::Window => (Model::YardWindow, f.level + 0.075, [1.; 3]),
        // The same bars before a hole in the wall, less than half as large.
        Part::Vent => (Model::YardWindow, f.level + 0.032, [0.42, 0.42, 0.55]),
        Part::Pipe => (Model::GarageSpout, f.level, [1., (tall + 0.085) / SPOUT, 1.]),
        Part::Gutter => (Model::GarageEaves, f.top, [f.width / EAVES, 1., 1.]),
        // Pressed flat, the gutter and its board are a folded sheet with a rounded drip.
        Part::Edge => (Model::GarageEaves, f.top, [f.width / EAVES, 0.4, 0.34]),
    };
    Prop { model, design: f.paint, matrix: stretched(x + f.normal[0] * 0.008, y + f.normal[1] * 0.008, z, angle, by) }
}
impl Placer<'_> {
    /// Nothing else may stand where a car has to get in, or before a small door.
    pub(super) fn keep_doors_clear(&mut self) {
        for f in self.around.yards.iter().filter(|f| !matches!(f.kind, Yard::House(p) if !matches!(p, Part::Garage | Part::Door))) {
            let r = if f.drive_in() { 2. } else { 1. };
            self.taken.push([f.at[0] + f.normal[0] * (r + 0.2), f.at[1] + f.normal[1] * (r + 0.2), r]);
        }
    }
    pub(super) fn yards(&mut self) {
        let all = self.around.yards;
        let mut sprayed = 0;
        for (i, f) in all.iter().enumerate() {
            if let Yard::House(part) = f.kind {
                self.props.push(on_house(f, part));
                continue;
            }
            let [x, y] = f.at;
            let angle = f.normal[0].atan2(-f.normal[1]);
            let height = f.top - f.level;
            // Off the wall by a finger, along it by `side`.
            let at = |side: f64| [x + f.normal[0] * 0.008 - f.normal[1] * side, y + f.normal[1] * 0.008 + f.normal[0] * side];
            let paint = design(x, y);
            let mut add = |model, side: f64, z: f64, design: u16, by: [f64; 3]| {
                let [u, v] = at(side);
                self.props.push(Prop { model, design, matrix: stretched(u, v, z, angle, by) });
            };
            // As large as the wall allows, and no more than a tenth over or a fifth under.
            let fit = |[w, h]: [f64; 2], room: f64| [((room - 0.22) / w).clamp(0.78, 1.12), ((height - 0.24) / h).clamp(0.78, 1.06), 1.];
            let beside = |o: &Front, r: f64| o.kind == Yard::Garage && (o.at[0] - x).hypot(o.at[1] - y) < r;
            if f.drive_in() {
                let row = all.iter().enumerate().filter(|(k, o)| *k != i && beside(o, 7.5)).count() > 1;
                let cell = |salt| unit((x / 60.).floor() * 60., (y / 60.).floor() * 60., salt);
                let mut model = garage(unit(x, y, 0x6a1), row.then(|| cell(0x6a2)));
                if model == Model::GarageZinc && row {
                    // Never the same picture on two doors in a row.
                    if unit(x, y, 0x6a3) < 0.45 {
                        model = [Model::GarageZincFirst, Model::GarageZincTags, Model::GarageZincSecond, Model::GarageZincTags][sprayed % 4];
                        sprayed += 1;
                    }
                }
                let same = row && unit(x, y, 0x6a4) < 0.55;
                let row_paint = (cell(0x6a5) * 1024.) as u16;
                add(model, 0., f.level, if same { row_paint } else { paint }, fit(GARAGE, f.width));
                if f.flat {
                    let roof = if row { row_paint / 7 } else { paint / 7 };
                    add(Model::GarageEaves, 0., f.top, roof, [f.width / EAVES, 1., 1.]);
                    if !row || (paint & 1) == 0 {
                        add(Model::GarageSpout, 0.06 - f.width / 2., f.level, roof, [1., (height - 0.115) / SPOUT, 1.]);
                    }
                }
                continue;
            }
            if f.kind == Yard::Service && f.width > 2.05 && height > 2.1 {
                add(Model::PowerDoor, 0., f.level, paint, fit(POWER, f.width));
            } else {
                // The door to one side, and a window if there is room for both.
                let window = f.width > 2.6 && height > 1.95;
                let side = if window { f.width * if paint & 2 == 0 { 0.24 } else { -0.24 } } else { 0. };
                let door = fit(SMALL, f.width.min(1.2));
                add(Model::YardDoor, side, f.level, paint, [door[0].min(1.), door[1], 1.]);
                if window {
                    add(Model::YardWindow, -side, f.level + 1.12f64.min(height - 0.95), paint, [1.; 3]);
                }
            }
        }
    }
}
