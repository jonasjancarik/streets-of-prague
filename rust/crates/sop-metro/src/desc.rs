//! What the pipeline knows about each station (`pipeline/build_metro_stations.py`).
//! Local metres east/north of `origin`, heights above `asl`.
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Deserialize)]
pub struct Network {
    pub version: u32,
    pub feed: [String; 2],
    pub stations: Vec<Desc>,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Desc {
    pub id: String,
    pub name: String,
    pub origin: [f64; 2],
    pub asl: f64,
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    pub halls: Vec<HallDesc>,
}
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Exit,
    Node,
    Edge,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Node {
    pub id: String,
    pub kind: Kind,
    pub at: [f32; 2],
    pub z: f32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub street: String,
    #[serde(default)]
    pub hall: String,
    #[serde(default)]
    pub side: i8,
    #[serde(default)]
    pub leads: Leads,
    /// The pavement in front of the house, for an exit through its door.
    #[serde(default)]
    pub out: Option<[f32; 2]>,
    #[serde(default)]
    pub entrance: Entrance,
}
/// How the stairs look in the street, where that is modelled after photographs.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct Entrance {
    pub look: Look,
    /// On which side a glass house leans on a building: 1 left of whoever comes up, -1 right.
    pub wall: i8,
    /// Compass heading of the stairs on the way down, where a passage bends at their foot.
    pub down: Option<f32>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    /// A low wall of stone.
    #[default]
    Plain,
    /// Grey granite walls about an open pit.
    Granite,
    Travertine,
    /// Dark granite with yellow rails.
    Dark,
    /// A glass roof against a house.
    Glass,
}
/// What lies behind an exit: open sky, the door of a house on a street, or only a shop or a station hall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Leads {
    #[default]
    Street,
    Door,
    Shop,
}
/// GTFS pathway modes.
pub const STAIRS: u8 = 2;
pub const MOVING: u8 = 3;
pub const ESCALATOR: u8 = 4;
pub const LIFT: u8 = 5;
pub const GATE: u8 = 6;
pub const GATE_OUT: u8 = 7;
#[derive(Deserialize, Clone, Debug)]
pub struct Link {
    pub id: String,
    pub a: String,
    pub b: String,
    pub mode: u8,
    pub both: bool,
    #[serde(default)]
    pub steps: i32,
    #[serde(default)]
    pub time: f32,
    #[serde(default)]
    pub sign: String,
    #[serde(default)]
    pub back: String,
}
#[derive(Deserialize, Clone, Debug)]
pub struct HallDesc {
    pub line: String,
    pub at: [f32; 2],
    pub dir: [f32; 2],
    pub length: f32,
    pub gap: f32,
    pub island: bool,
    pub tracks: [TrackDesc; 2],
    #[serde(default)]
    pub style: Style,
}
#[derive(Deserialize, Clone, Debug)]
pub struct TrackDesc {
    pub id: String,
    /// Which side of the hall's axis (+1 is left of `dir`).
    pub side: i8,
    /// Trains run along `dir` (+1) or against it (-1).
    pub ahead: i8,
    /// The direction in which the line's stations are listed.
    pub forward: bool,
    pub to: String,
    pub z: f32,
}
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Style {
    pub form: String,
    pub columns: Option<u32>,
    pub column_shape: Option<String>,
    pub column_spacing: Option<f32>,
    pub short_hall: bool,
    /// Metres of the middle vault where it is shorter than the platforms.
    pub hall_length: Option<f32>,
    /// Slim columns instead of the thick pillars between the vaults.
    pub open_columns: bool,
    pub ceiling_height: Option<f32>,
    pub wall: Finish,
    pub pillar: Finish,
    pub ceiling: Finish,
    pub floor: Finish,
    pub daylight: bool,
    /// Metres across a glass ridge in the ceiling.
    pub skylight: Option<f32>,
    /// Colour of its ribs where it is half a barrel instead.
    pub barrel: Option<String>,
    /// Which wall the windows (`w` courses) are in, both if missing; 0 all of the wall behind a platform.
    pub glazed: Option<i8>,
    /// Courses of the wall behind the track from the platform up, `[!]kind#colour[:metres]`.
    pub rows: Vec<String>,
    /// The wall where the platforms run past the middle vault.
    pub blind: Finish,
    /// The sides of the passages between the vaults.
    pub jamb: Finish,
    /// Tubes that keep luggage off the pillars.
    pub bumpers: bool,
    /// Dark bars across the floor.
    pub stripes: bool,
    /// Colour of the darker rectangles along the middle of an island platform.
    pub fields: Option<String>,
    /// Colour of the strip above the lines of lamps.
    pub tray: Option<String>,
    /// Colour of the raised letters of the name.
    pub letters: Option<String>,
    /// A plate behind them.
    pub plate: Option<String>,
    /// Upright strips in front of the lower wall, over and over along it: `kind#colour:metres`,
    /// or `-:metres` where the wall itself shows. Two more numbers are a strip's own heights; a
    /// negative width steps back, to stack one above another.
    pub bands: Vec<String>,
    /// From where to where above the platform they reach.
    pub band_high: Option<[f32; 2]>,
    /// Short tubes lying across a low hall instead of lines along the platforms.
    pub lights_across: bool,
    /// Light panels rising from the walls to a dark middle with this colour of beams across it.
    pub hipped: Option<String>,
    /// Oval lamps set into both flanks of the middle vault.
    pub ovals: bool,
    /// A row of tall columns between the two tracks.
    pub track_columns: bool,
    /// Glass globes on steel posts with a round bench, along the middle of an island platform.
    pub globes: bool,
    /// Colour of the hollow squares standing on their corners along the middle of the floor.
    pub diamonds: Option<String>,
}
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Finish {
    pub finish: String,
    pub colour: String,
    pub accent: String,
}
impl Finish {
    pub fn rgb(&self, or: u32) -> u32 {
        hex(&self.colour).unwrap_or(or)
    }
    pub fn accent(&self, or: u32) -> u32 {
        hex(&self.accent).unwrap_or(or)
    }
}
fn hex(s: &str) -> Option<u32> {
    u32::from_str_radix(s.strip_prefix('#')?, 16).ok()
}
impl Desc {
    /// Gives stairs whose heading is known a foot of their own, and a passage from there.
    pub fn bend(&mut self) {
        for i in 0..self.nodes.len() {
            let Some(down) = self.nodes[i].entrance.down else { continue };
            let top = self.nodes[i].clone();
            let ways: Vec<usize> = (0..self.links.len()).filter(|&l| { let l = &self.links[l]; matches!(l.mode, STAIRS | ESCALATOR) && (l.a == top.id || l.b == top.id) }).collect();
            let Some(&l) = ways.first() else { continue };
            let other = if self.links[l].a == top.id { self.links[l].b.clone() } else { self.links[l].a.clone() };
            let z = self.nodes[self.node(&other)].z;
            let (e, n) = down.to_radians().sin_cos();
            let run = (top.z - z).abs() * if ways.iter().any(|&l| self.links[l].mode == ESCALATOR) { 1.75 } else { 1.95 };
            let foot = Node { id: format!("{}F", top.id), kind: Kind::Node, at: [top.at[0] + e * run, top.at[1] + n * run], z, name: String::new(), street: String::new(), entrance: Entrance::default(), out: None, ..top };
            let mut way = Link { id: format!("{}F", self.links[l].id), mode: 1, both: true, steps: 0, time: 0., ..self.links[l].clone() };
            if way.a == other { way.b = foot.id.clone() } else { way.a = foot.id.clone() }
            for l in ways {
                let l = &mut self.links[l];
                if l.a == other { l.a = foot.id.clone() } else if l.b == other { l.b = foot.id.clone() }
            }
            self.links.push(way);
            self.nodes.push(foot);
        }
    }
    pub fn node(&self, id: &str) -> usize {
        self.nodes.iter().position(|n| n.id == id).expect("link names a known node")
    }
}
pub fn network() -> &'static Network {
    static ALL: OnceLock<Network> = OnceLock::new();
    ALL.get_or_init(|| {
        serde_json::from_str(include_str!("../data/stations.json")).expect("embedded station data")
    })
}
pub fn by_name(name: &str) -> Option<&'static Desc> {
    network().stations.iter().find(|s| s.name == name)
}
pub fn by_id(id: &str) -> Option<&'static Desc> {
    network().stations.iter().find(|s| s.id == id)
}
