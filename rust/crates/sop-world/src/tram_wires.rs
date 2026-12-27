//! Source src/wires.ts: the trams' standing overhead wires for one tile. Contact
//! wires over every tram track, span wires across the street every SPAN metres,
//! each end anchored to a building front (a wall rosette) or a traction pole.
//!
//! CPU preparation only. Inputs are the tile's actual tram rails, src/tiles.ts
//! `outlines`, road+sett+dirt polygons and box, the track height (bridge deck or
//! ground, source `trackAt`) and the terrain height (source `hAt`). Nothing here
//! touches the GPU, collision, physics or the live world. Poles stand: a knocked
//! pole (posts.ts/looseFurniture.ts) is later work; each pole keeps its source
//! vertex range and its span wire's range for that connection.
//!
//! The module depends on no crate-internal items, so a test carrier can compile
//! it by path before the crate exports it.
#[path = "tram_wires/fittings.rs"]
mod fittings;
pub(crate) use fittings::{MAX_SPAN_VERTICES, valid_span};
use serde::Deserialize;
use std::{ops::Range, sync::OnceLock};

/// m above the rails: where the trams' pantographs reach.
pub const WIRE: f64 = 5.6;
/// m between supports along a track.
pub const SPAN: f64 = 30.;
/// m either side of a track to look for the tracks beside it.
pub const ACROSS: f64 = 8.;
/// m from the outermost track to a building front a span may be anchored to.
pub const REACH: f64 = 11.;
/// A pole: how far out from the outermost track, and how tall.
pub const POLE_OUT: f64 = 3.3;
pub const KERB_SET: f64 = 0.8;
const ISLAND: f64 = 4.;
pub const POLE_H: f64 = 8.2;
/// m from the outermost track a pole may move to get off the carriageway.
pub const POLE_MAX_OUT: f64 = 40.;
/// m along the track a span may move to find room for its poles.
pub const SLIDE: [f64; 7] = [0., 3., -3., 6., -6., 9., -9.];
/// m up a building front.
pub const ANCHOR_H: f64 = 7.;
/// m the span wire sags in the middle.
pub const SAG: f64 = 0.35;
/// Drawn wire width: a little wider than real, or from above it thins out.
pub const THICK: f64 = 0.06;
/// Source posts.ts Post of a pole: foot radius, how hard a hit knocks it over,
/// how much it slows the car; and the loose body's mass (kg). Kept for the later
/// furniture/physics connection; this slice does not register posts.
pub const POLE_R: f64 = 0.18;
pub const TOUGH: f64 = 9.;
pub const GIVE: f64 = 0.5;
pub const POLE_MASS: f64 = 400.;
/// src/tiles.ts RAISED: a building part whose underside is this high is not ground.
pub const RAISED: f64 = 3.;
/// Source material colours (sRGB hex): the wires' MeshBasicMaterial and the
/// poles' and rosettes' MeshLambertMaterial (wear.ts GALVANISED, POLE_WEAR,
/// heightAttr: the wear height comes from each vertex's `wear_h`).
pub const WIRE_SRGB: u32 = 0x202223;
pub const POLE_SRGB: u32 = 0x959a99;
/// Source wearH of a rosette: above any grime at the foot.
pub const ROSETTE_WEAR_H: f32 = 9.;
/// Vertices of one source pole (cylinder 8x1 with caps, sphere 8x4), non-indexed.
pub const POLE_VERTICES: usize = 240;
/// Vertices of one rosette (BoxGeometry 0.3), non-indexed.
pub const ROSETTE_VERTICES: usize = 36;
/// Span wire segments between its two ends.
pub const SPAN_SEGMENTS: usize = 6;

/// Bounded input: rails, outlines and roads per tile, and their points.
pub const MAX_RAILS: usize = 4096;
pub const MAX_RAIL_POINTS: usize = 65536;
pub const MAX_OUTLINES: usize = 16384;
pub const MAX_OUTLINE_POINTS: usize = 1 << 20;
pub const MAX_ROADS: usize = 8192;
pub const MAX_ROAD_POINTS: usize = 1 << 20;
pub const MAX_DECK_RAILS: usize = 4096;
/// Bounded output: 262144 wire vertices (3 MiB) and pole vertices (7 MiB). The
/// densest real tile checked (praha 44_63) uses 1734 and 9120.
pub const MAX_WIRE_VERTICES: usize = 1 << 18;
pub const MAX_POLE_VERTICES: usize = 1 << 18;
/// Bounded work: segment tests, road probes and height samples.
pub const MAX_WORK: u64 = 400_000_000;
const MAX_COORD: f64 = 1e7;
const MAX_JSON_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Malformed or non-finite input, or a non-finite sampled height.
    Invalid(&'static str),
    /// An input or output cap or the work budget was exceeded.
    Limit(&'static str),
    Allocation,
    /// The caller's cancellation check fired; nothing partial is returned.
    Cancelled,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(what) => write!(f, "tram wires: invalid {what}"),
            Self::Limit(what) => write!(f, "tram wires: {what} exceeds its budget"),
            Self::Allocation => write!(f, "tram wires: allocation failed"),
            Self::Cancelled => write!(f, "tram wires: cancelled"),
        }
    }
}
impl std::error::Error for Error {}

pub type Point = [f64; 2];
pub type Polygon = Vec<Vec<Point>>;

/// TileJSON.deckRails: a stretch of tram track on a bridge and its level.
#[derive(Clone, Debug, Deserialize)]
pub struct DeckRail {
    pub level: i32,
    pub pts: Vec<Point>,
}

/// The source inputs of one tile, in source order.
#[derive(Clone, Debug)]
pub struct Source {
    /// TileJSON.box: [x0, y0, x1, y1]; a pole stands only where x0 <= x < x1, y0 <= y < y1.
    pub bounds: [f64; 4],
    /// `t.rails.filter(r => r.kind === 'tram').map(r => r.pts)`.
    pub tram: Vec<Vec<Point>>,
    /// TileJSON.deckRails. Absent and present-but-empty differ in the source.
    pub deck_rails: Option<Vec<DeckRail>>,
    /// `outlines.map(b => b.rings[0])`.
    pub outlines: Vec<Vec<Point>>,
    /// road, sett, dirt polygons (onRoad: inside any of them).
    pub roads: Vec<Polygon>,
}

#[derive(Deserialize)]
struct TileJson {
    #[serde(rename = "box")]
    bounds: [f64; 4],
    #[serde(default)]
    rails: Vec<RailJson>,
    #[serde(default, rename = "deckRails")]
    deck_rails: Option<Vec<DeckRail>>,
    #[serde(default)]
    buildings: Vec<BuildingJson>,
    #[serde(default)]
    solid: Option<Vec<Polygon>>,
    #[serde(default)]
    roads: RoadsJson,
}
#[derive(Deserialize)]
struct RailJson {
    kind: String,
    pts: Vec<Point>,
}
#[derive(Deserialize)]
struct BuildingJson {
    rings: Polygon,
    #[serde(default)]
    minh: Option<f64>,
    #[serde(default, rename = "noIpr")]
    no_ipr: Option<bool>,
}
#[derive(Default, Deserialize)]
struct RoadsJson {
    #[serde(default)]
    road: Option<Vec<Polygon>>,
    #[serde(default)]
    sett: Option<Vec<Polygon>>,
    #[serde(default)]
    dirt: Option<Vec<Polygon>>,
}

fn finite_points(pts: &[Point]) -> bool {
    pts.iter()
        .flatten()
        .all(|v| v.is_finite() && v.abs() <= MAX_COORD)
}

impl Source {
    /// Decoded (un-gzipped) tile JSON. `with_ipr`: source tiles.ts `withIpr`
    /// (the tile has IPR, its bytes loaded, and OSM buildings are not forced).
    /// `landmark_solids`: the polygons of this tile's `solid` landmarks in
    /// landmarks.json order (see [`landmark_solids`]).
    pub fn decode(
        tile_json: &[u8],
        with_ipr: bool,
        landmark_solids: &[Polygon],
    ) -> Result<Self, Error> {
        if tile_json.len() > MAX_JSON_BYTES {
            return Err(Error::Limit("tile JSON bytes"));
        }
        let t: TileJson =
            serde_json::from_slice(tile_json).map_err(|_| Error::Invalid("tile JSON"))?;
        let tram = t
            .rails
            .into_iter()
            .filter(|r| r.kind == "tram")
            .map(|r| r.pts)
            .collect();
        // src/tiles.ts: the grounded buildings (all of them, or only those IPR
        // lacks when IPR's solid ground is used), IPR's solid, solid landmarks.
        let solid = if with_ipr { t.solid } else { None };
        let mut outlines = Vec::new();
        for b in &t.buildings {
            // Source !((minh ?? 0) >= RAISED); JSON numbers are never NaN.
            let grounded = b.minh.unwrap_or(0.) < RAISED;
            if grounded && (solid.is_none() || b.no_ipr == Some(true)) {
                outlines.push(outer(&b.rings)?);
            }
        }
        for p in solid.iter().flatten().chain(landmark_solids) {
            outlines.push(outer(p)?);
        }
        let r = t.roads;
        let roads = [r.road, r.sett, r.dirt]
            .into_iter()
            .flatten()
            .flatten()
            .collect();
        let source = Self {
            bounds: t.bounds,
            tram,
            deck_rails: t.deck_rails,
            outlines,
            roads,
        };
        source.validate()?;
        Ok(source)
    }
    /// Caps and finiteness; `prepare` calls it again for hand-built sources.
    pub fn validate(&self) -> Result<(), Error> {
        let [x0, y0, x1, y1] = self.bounds;
        if !finite_points(&[[x0, y0], [x1, y1]]) || x1 <= x0 || y1 <= y0 {
            return Err(Error::Invalid("tile box"));
        }
        fn count<'a>(
            lines: impl IntoIterator<Item = &'a Vec<Point>>,
            n: usize,
            p: usize,
            what: &'static str,
        ) -> Result<(), Error> {
            let (mut lines_n, mut points) = (0usize, 0usize);
            for l in lines {
                lines_n += 1;
                points += l.len();
                if lines_n > n || points > p {
                    return Err(Error::Limit(what));
                }
                if !finite_points(l) {
                    return Err(Error::Invalid(what));
                }
            }
            Ok(())
        }
        count(&self.tram, MAX_RAILS, MAX_RAIL_POINTS, "tram rails")?;
        count(
            &self.outlines,
            MAX_OUTLINES,
            MAX_OUTLINE_POINTS,
            "building outlines",
        )?;
        if self.roads.len() > MAX_ROADS {
            return Err(Error::Limit("road polygons"));
        }
        if self.roads.iter().any(Vec::is_empty) {
            return Err(Error::Invalid("road polygon without rings"));
        }
        count(
            self.roads.iter().flatten(),
            usize::MAX,
            MAX_ROAD_POINTS,
            "road polygons",
        )?;
        if let Some(d) = &self.deck_rails {
            count(
                d.iter().map(|r| &r.pts),
                MAX_DECK_RAILS,
                MAX_RAIL_POINTS,
                "deck rails",
            )?;
        }
        Ok(())
    }
}

fn outer(p: &Polygon) -> Result<Vec<Point>, Error> {
    p.first()
        .cloned()
        .ok_or(Error::Invalid("building outline without rings"))
}

#[derive(Deserialize)]
struct LandmarkJson {
    tiles: Vec<String>,
    polygons: Vec<Polygon>,
    #[serde(default)]
    solid: Option<bool>,
}

/// The polygons of the `solid` landmarks listing tile `i_j`, in landmarks.json
/// order (src/tiles.ts `marks.filter(l => l.solid).flatMap(l => l.polygons)`).
/// None: the optional manifest is positively absent.
pub fn landmark_solids(
    landmarks_json: Option<&[u8]>,
    i: u32,
    j: u32,
) -> Result<Vec<Polygon>, Error> {
    let Some(bytes) = landmarks_json else {
        return Ok(Vec::new());
    };
    if bytes.len() > 4 * 1024 * 1024 {
        return Err(Error::Limit("landmark bytes"));
    }
    let records: Vec<LandmarkJson> =
        serde_json::from_slice(bytes).map_err(|_| Error::Invalid("landmarks JSON"))?;
    if records.len() > 4096 {
        return Err(Error::Limit("landmark records"));
    }
    let key = format!("{i}_{j}");
    let mut out = Vec::new();
    for l in records {
        if l.solid == Some(true) && l.tiles.contains(&key) {
            for p in l.polygons {
                if !p.iter().all(|r| finite_points(r)) {
                    return Err(Error::Invalid("landmark polygon"));
                }
                out.push(p);
            }
        }
    }
    Ok(out)
}

/// The bridge decks of a tile for the source `trackAt`, the tile's levels above
/// the ground (`onLevels.filter(l => l.level > 0)`) sorted by level, stable.
pub trait Decks {
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn level(&self, deck: usize) -> i32;
    /// Source `l.grid.at(x, y)` is non-zero: the deck's own land mask.
    fn covers(&self, deck: usize, x: f64, y: f64) -> bool;
    /// Source `l.sample(x, y)`; NaN where the deck has no height.
    fn sample(&self, deck: usize, x: f64, y: f64) -> f64;
}
/// A tile without bridge decks.
pub struct NoDecks;
impl Decks for NoDecks {
    fn len(&self) -> usize {
        0
    }
    fn level(&self, _: usize) -> i32 {
        0
    }
    fn covers(&self, _: usize, _: f64, _: f64) -> bool {
        false
    }
    fn sample(&self, _: usize, _: f64, _: f64) -> f64 {
        f64::NAN
    }
}

/// Source tiles.ts deckRailLevel: the level of the deck-rail stretch within 2 m
/// of (x, y), the nearest; 0 for none.
pub fn deck_rail_level(stretches: &[DeckRail], x: f64, y: f64) -> i32 {
    let (mut level, mut best) = (0, 2.);
    for s in stretches {
        for w in s.pts.windows(2) {
            let ([ax, ay], [bx, by]) = (w[0], w[1]);
            let (dx, dy) = (bx - ax, by - ay);
            let dd = dx * dx + dy * dy;
            let k = js_max(
                0.,
                js_min(
                    1.,
                    ((x - ax) * dx + (y - ay) * dy) / if dd == 0. || dd.is_nan() { 1. } else { dd },
                ),
            );
            let d = hypot(x - ax - dx * k, y - ay - dy * k);
            if d < best {
                best = d;
                level = s.level;
            }
        }
    }
    level
}

/// Source tiles.ts trackAt: on the deck the map names for this stretch of track
/// (any covering deck when the map names none), else the ground.
pub fn track_height(
    deck_rails: Option<&[DeckRail]>,
    decks: &impl Decks,
    terrain: impl Fn(f64, f64) -> f64,
    x: f64,
    y: f64,
) -> f64 {
    let named = deck_rails.map(|s| deck_rail_level(s, x, y));
    for d in 0..decks.len() {
        if named.is_some_and(|n| decks.level(d) != n) || !decks.covers(d, x, y) {
            continue;
        }
        let h = decks.sample(d, x, y);
        if !h.is_nan() {
            return h;
        }
    }
    terrain(x, y)
}

/// A pole standing in the tile.
#[derive(Clone, Debug, PartialEq)]
pub struct StandingPole {
    /// Source Post x, y and z (its foot: terrain height).
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Its vertices in `PreparedWires::poles`.
    pub vertices: Range<u32>,
    /// Its span wire's vertices in `PreparedWires::wires` (shared by both ends).
    pub span: Range<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub contact_segments: u32,
    pub spans: u32,
    pub rosettes: u32,
    pub poles: u32,
    /// Span positions where no SLIDE offset had room for both ends.
    pub spans_without_room: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Preparation {
    pub work: u64,
    pub scratch_bytes: usize,
}

/// One tile's prepared wires: immutable, retained across GPU loss.
#[derive(Debug, Default)]
pub struct PreparedWires {
    /// Contact and suspension ribbons; non-indexed triangles in render space
    /// (east, height, -north). Source order: every contact wire, then the spans.
    /// Drawn unlit (MeshBasicMaterial WIRE_SRGB), both sides.
    pub wires: Vec<[f32; 3]>,
    /// Poles and rosettes, non-indexed, in build order: [position xyz, normal
    /// xyz, wear_h]. Lambert POLE_SRGB with POLE_WEAR, front faces.
    pub poles: Vec<[f32; 7]>,
    pub standing: Vec<StandingPole>,
    /// Centres of the opal lenses, in map coordinates (east, north, elevation).
    pub lamp_heads: Vec<[f64; 3]>,
    /// Source festive fixtures. Endpoints in render coordinates, then a bulb flag.
    pub garlands: Vec<[f32;7]>,
    /// Render-space AABB of both streams; None when the tile has neither.
    pub bounds: Option<[[f32; 3]; 2]>,
    pub counts: Counts,
}
impl PreparedWires {
    pub fn is_empty(&self) -> bool {
        self.wires.is_empty() && self.poles.is_empty() && self.garlands.is_empty()
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.wires.capacity() * 12
            + self.poles.capacity() * 28
            + self.lamp_heads.capacity() * size_of::<[f64; 3]>()
            + self.garlands.capacity() * 28
            + self.standing.capacity() * std::mem::size_of::<StandingPole>()
    }
    /// GPU bytes of the resident streams.
    pub fn gpu_bytes(&self) -> u64 {
        self.wires.len() as u64 * 12 + (self.poles.len() + self.garlands.len()) as u64 * 28
    }
}

/// Source math: Node v24 Math.hypot (V8 FastMathHypot) for two finite values.
// Copyright 2019 the V8 project authors. BSD terms retained under
// rust/third_party/v8/LICENSE.
pub(crate) fn hypot(a: f64, b: f64) -> f64 {
    let max = a.abs().max(b.abs());
    if max == 0. {
        return 0.;
    }
    let a = a.abs() / max;
    let b = b.abs() / max;
    (a * a + b * b).sqrt() * max
}
/// Math.max / Math.min of two values (NaN wins, +0 above -0).
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
    } else if a > b {
        a
    } else {
        b
    }
}
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

// Node v24.22.3 (V8) Math.sin/Math.cos of the source prototypes' angles, so the
// pole is the same on every platform: [sin, cos] of (x / 8) * (Math.PI * 2), and
// Math.cos((iy / 4) * Math.PI).
const TURN_8: [[u64; 2]; 9] = [
    [0x0000000000000000, 0x3ff0000000000000],
    [0x3fe6a09e667f3bcc, 0x3fe6a09e667f3bcd],
    [0x3ff0000000000000, 0x3c91a62633145c07],
    [0x3fe6a09e667f3bcd, 0xbfe6a09e667f3bcc],
    [0x3ca1a62633145c07, 0xbff0000000000000],
    [0xbfe6a09e667f3bcc, 0xbfe6a09e667f3bce],
    [0xbff0000000000000, 0xbcaa79394c9e8a0a],
    [0xbfe6a09e667f3bce, 0x3fe6a09e667f3bcb],
    [0xbcb1a62633145c07, 0x3ff0000000000000],
];
const HALF_TURN_4_COS: [u64; 5] = [
    0x3ff0000000000000,
    0x3fe6a09e667f3bcd,
    0x3c91a62633145c07,
    0xbfe6a09e667f3bcc,
    0xbff0000000000000,
];

/// A three.js BufferGeometry with position and normal Float32 attributes. The
/// source translates before or after toNonIndexed; translation is per vertex,
/// so the generators here return expanded geometry.
#[derive(Clone, Default)]
struct Geometry {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
}
impl Geometry {
    fn push(&mut self, p: [f64; 3], n: [f64; 3]) {
        self.positions.push(p.map(|v| v as f32));
        self.normals.push(n.map(|v| v as f32));
    }
    /// BufferGeometry.translate: Matrix4.makeTranslation through
    /// Vector3.applyMatrix4, the identity normal matrix through
    /// applyNormalMatrix (applyMatrix3 then normalize), stored as Float32.
    fn translate(&mut self, tx: f64, ty: f64, tz: f64) {
        for p in &mut self.positions {
            let [x, y, z] = p.map(f64::from);
            let w = 1. / (0. * x + 0. * y + 0. * z + 1.);
            *p = [
                ((1. * x + 0. * y + 0. * z + tx) * w) as f32,
                ((0. * x + 1. * y + 0. * z + ty) * w) as f32,
                ((0. * x + 0. * y + 1. * z + tz) * w) as f32,
            ];
        }
        for n in &mut self.normals {
            let [x, y, z] = n.map(f64::from);
            *n = normalize([
                1. * x + 0. * y + 0. * z,
                0. * x + 1. * y + 0. * z,
                0. * x + 0. * y + 1. * z,
            ])
            .map(|v| v as f32);
        }
    }
    /// toNonIndexed.
    fn expand(&self, indices: &[usize]) -> Self {
        Self {
            positions: indices.iter().map(|&i| self.positions[i]).collect(),
            normals: indices.iter().map(|&i| self.normals[i]).collect(),
        }
    }
}
/// Vector3.normalize: divideScalar(length || 1), i.e. multiplyScalar(1 / l).
fn normalize(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let inv = 1. / if l == 0. || l.is_nan() { 1. } else { l };
    v.map(|c| c * inv)
}

/// CylinderGeometry(radiusTop, radiusBottom, height, radial, 1), closed, r187.
pub(crate) fn closed_tube(radius: f64, length: f64) -> impl Iterator<Item=([f32;3],[f32;3])> {
    let g = cylinder(radius, radius, length);
    g.positions.into_iter().zip(g.normals)
}
fn cylinder(top: f64, bottom: f64, height: f64) -> Geometry {
    round_tube(top,bottom,height,8)
}
fn round_tube(top:f64,bottom:f64,height:f64,radial:usize)->Geometry {
    let turn_at=|i:usize| if radial==8 { TURN_8[i].map(f64::from_bits) }
        else { let (s,c)=(i as f64/6.*std::f64::consts::TAU).sin_cos(); [s,c] };
    let half = height / 2.;
    let mut g = Geometry::default();
    let mut indices = Vec::new();
    let slope = (bottom - top) / height;
    for y in 0..=1 {
        let v = y as f64 / 1.;
        let radius = v * (bottom - top) + top;
        for i in 0..=radial {
            let [sin, cos] = turn_at(i);
            g.push(
                [radius * sin, -v * height + half, radius * cos],
                normalize([sin, slope, cos]),
            );
        }
    }
    for x in 0..radial {
        let (a, b, c, d) = (x, radial + 1 + x, radial + 1 + x + 1, x + 1);
        // radiusTop > 0 and radiusBottom > 0: both faces of the single row.
        indices.extend([a, b, d, b, c, d]);
    }
    for (radius, sign) in [(top, 1.), (bottom, -1.)] {
        let start = g.positions.len();
        for _ in 0..radial {
            g.push([0., half * sign, 0.], [0., sign, 0.]);
        }
        let end = g.positions.len();
        for i in 0..=radial {
            let [sin, cos] = turn_at(i);
            g.push([radius * sin, half * sign, radius * cos], [0., sign, 0.]);
        }
        for x in 0..radial {
            let (c, i) = (start + x, end + x);
            if sign > 0. {
                indices.extend([i, i + 1, c]);
            } else {
                indices.extend([i + 1, i, c]);
            }
        }
    }
    g.expand(&indices)
}
/// SphereGeometry(radius, 8, 4), full, r187 (ring radius from the height).
fn sphere(radius: f64) -> Geometry {
    const WIDTH: usize = 8;
    const HEIGHT: usize = 4;
    let mut g = Geometry::default();
    for cos_theta in HALF_TURN_4_COS {
        let y = radius * f64::from_bits(cos_theta);
        let ring = (radius * radius - y * y).sqrt();
        for turn in TURN_8 {
            let [sin, cos] = turn.map(f64::from_bits);
            let p = [-ring * cos, y, ring * sin];
            g.push(p, normalize(p));
        }
    }
    let at = |iy: usize, ix: usize| iy * (WIDTH + 1) + ix;
    let mut indices = Vec::new();
    for iy in 0..HEIGHT {
        for ix in 0..WIDTH {
            let (a, b, c, d) = (
                at(iy, ix + 1),
                at(iy, ix),
                at(iy + 1, ix),
                at(iy + 1, ix + 1),
            );
            if iy != 0 {
                indices.extend([a, b, d]);
            }
            if iy != HEIGHT - 1 {
                indices.extend([b, c, d]);
            }
        }
    }
    g.expand(&indices)
}
/// BoxGeometry(size, size, size), one segment per side, r187.
fn cube(size: f64) -> Geometry {
    let mut g = Geometry::default();
    let mut indices = Vec::new();
    let (width, height, depth) = (size, size, size);
    for (u, v, w, udir, vdir, pw, ph, pd) in [
        (2, 1, 0, -1., -1., depth, height, width),
        (2, 1, 0, 1., -1., depth, height, -width),
        (0, 2, 1, 1., 1., width, depth, height),
        (0, 2, 1, 1., -1., width, depth, -height),
        (0, 1, 2, 1., -1., width, height, depth),
        (0, 1, 2, -1., -1., width, height, -depth),
    ] {
        let base = g.positions.len();
        let (seg_w, seg_h) = (pw / 1., ph / 1.);
        let (half_w, half_h, half_d) = (pw / 2., ph / 2., pd / 2.);
        for iy in 0..2 {
            let y = iy as f64 * seg_h - half_h;
            for ix in 0..2 {
                let x = ix as f64 * seg_w - half_w;
                let mut p = [0.; 3];
                p[u] = x * udir;
                p[v] = y * vdir;
                p[w] = half_d;
                let mut n = [0.; 3];
                n[w] = if pd > 0. { 1. } else { -1. };
                g.push(p, n);
            }
        }
        let (a, b, c, d) = (base, base + 2, base + 3, base + 1);
        indices.extend([a, b, d, b, c, d]);
    }
    g.expand(&indices)
}

/// The source pole at its foot: [position, normal, wear_h] per vertex.
fn pole_prototype() -> &'static [[f32; 7]] {
    static POLE: OnceLock<Vec<[f32; 7]>> = OnceLock::new();
    POLE.get_or_init(|| {
        let mut shaft = cylinder(0.12, POLE_R, POLE_H);
        shaft.translate(0., POLE_H / 2., 0.);
        let mut top = sphere(0.18);
        top.translate(0., POLE_H, 0.);
        shaft
            .positions
            .iter()
            .chain(&top.positions)
            .zip(shaft.normals.iter().chain(&top.normals))
            .map(|(p, n)| [p[0], p[1], p[2], n[0], n[1], n[2], p[1]])
            .collect()
    })
}
fn rosette_prototype() -> &'static Geometry {
    static ROSETTE: OnceLock<Geometry> = OnceLock::new();
    ROSETTE.get_or_init(|| cube(0.3))
}

#[derive(Clone, Copy)]
struct Seg {
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
}
fn segments(lines: &[Vec<Point>], rings: bool) -> Vec<Seg> {
    let mut out = Vec::with_capacity(lines.iter().map(Vec::len).sum());
    for pts in lines {
        let mut add = |[ax, ay]: Point, [bx, by]: Point| out.push(Seg { ax, ay, bx, by });
        for w in pts.windows(2) {
            add(w[0], w[1]);
        }
        // Survey polygons commonly omit their repeated closing point. On a
        // long block the missing edge can be the entire street-facing wall.
        if rings && pts.len() >= 3 && pts.first() != pts.last() {
            add(pts[pts.len() - 1], pts[0]);
        }
    }
    out
}

pub const BRACE_VERTICES:usize=72;
// Each signed ray advances strictly more than half a metre in the
// eight metre search. Count the originating track once.
const MAX_CONTACTS:usize=1+2*16;
struct Arm {
    foot:[f64;3],tip:Point,origin:[f64;3],normal:Point,
    at:[f64;MAX_CONTACTS],count:usize,
}
struct Builder<'a, T, G, C> {
    decks: &'a dyn Decks,
    track: T,
    terrain: G,
    cancel: C,
    roads: &'a [Polygon],
    bounds: [f64; 4],
    work: u64,
    work_limit: u64,
    out: PreparedWires,
}
impl<T: Fn(f64, f64) -> f64, G: Fn(f64, f64) -> f64, C: Fn() -> bool> Builder<'_, T, G, C> {
    fn charge(&mut self, n: u64) -> Result<(), Error> {
        self.work = self.work.saturating_add(n);
        if self.work > self.work_limit {
            return Err(Error::Limit("work"));
        }
        Ok(())
    }
    fn height(v: f64) -> Result<f64, Error> {
        if v.is_finite() {
            Ok(v)
        } else {
            Err(Error::Invalid("sampled height"))
        }
    }
    fn ground(&mut self, x: f64, y: f64) -> Result<f64, Error> {
        self.charge(1)?;
        Self::height((self.track)(x, y))
    }
    fn terrain(&mut self, x: f64, y: f64) -> Result<f64, Error> {
        self.charge(1)?;
        Self::height((self.terrain)(x, y))
    }
    fn on_road(&mut self, x: f64, y: f64) -> Result<bool, Error> {
        let mut inside = false;
        for p in self.roads {
            self.work = self
                .work
                .saturating_add(p.iter().map(|r| r.len() as u64).sum());
            if in_ring(x, y, &p[0]) && !p[1..].iter().any(|h| in_ring(x, y, h)) {
                inside = true;
                break;
            }
        }
        self.charge(1)?;
        Ok(inside)
    }
    fn own(&self, x: f64, y: f64) -> bool {
        let [x0, y0, x1, y1] = self.bounds;
        x >= x0 && x < x1 && y >= y0 && y < y1
    }
    fn cast(
        &mut self,
        segs: &[Seg],
        px: f64,
        py: f64,
        dx: f64,
        dy: f64,
        max: f64,
    ) -> Result<f64, Error> {
        self.charge(segs.len() as u64)?;
        let mut best = f64::INFINITY;
        for s in segs {
            let (ex, ey) = (s.bx - s.ax, s.by - s.ay);
            let den = dx * ey - dy * ex;
            if den.abs() < 1e-9 {
                continue;
            }
            let (qx, qy) = (s.ax - px, s.ay - py);
            let t = (qx * ey - qy * ex) / den;
            let u = (qx * dy - qy * dx) / den;
            if t > 0. && t < max && t < best && (0. ..=1.).contains(&u) {
                best = t;
            }
        }
        Ok(best)
    }
    /// Add a vertical face on the slimmer native cables so they still read
    /// when sighted almost edge-on against a facade.
    fn line(&mut self, a: [f64; 3], b: [f64; 3], width: f64) -> Result<(), Error> {
        let ([ax, ay, az], [bx, by, bz]) = (a, b);
        let l = hypot(bx - ax, by - ay);
        if l < 1e-3 {
            return Ok(());
        }
        let count = if width == THICK { 6 } else { 12 };
        if self.out.wires.len() + count > MAX_WIRE_VERTICES {
            return Err(Error::Limit("wire vertices"));
        }
        self.out
            .wires
            .try_reserve(count)
            .map_err(|_| Error::Allocation)?;
        let ox = (-(by - ay) / l) * width / 2.;
        let oy = ((bx - ax) / l) * width / 2.;
        let v = |x: f64, z: f64, y: f64| [x as f32, z as f32, y as f32];
        self.out.wires.extend([
            v(ax + ox, az, -(ay + oy)),
            v(ax - ox, az, -(ay - oy)),
            v(bx + ox, bz, -(by + oy)),
            v(bx + ox, bz, -(by + oy)),
            v(ax - ox, az, -(ay - oy)),
            v(bx - ox, bz, -(by - oy)),
        ]);
        if count == 12 {
            let r = width / 2.;
            let (l,h) = (v(ax,az-r,-ay),v(ax,az+r,-ay));
            let (j,k) = (v(bx,bz-r,-by),v(bx,bz+r,-by));
            self.out.wires.extend([l,h,j,j,h,k]);
        }
        Ok(())
    }
    fn reserve_poles(&mut self, n: usize) -> Result<(), Error> {
        if self.out.poles.len() + n > MAX_POLE_VERTICES {
            return Err(Error::Limit("pole vertices"));
        }
        self.out.poles.try_reserve(n).map_err(|_| Error::Allocation)
    }
    fn pole(&mut self, x: f64, y: f64) -> Result<(), Error> {
        let z = self.terrain(x, y)?;
        self.reserve_poles(POLE_VERTICES)?;
        let from = self.out.poles.len() as u32;
        // poleGeometry().clone().translate(x, z, -y)
        let mut g = Geometry::default();
        for v in pole_prototype() {
            g.positions.push([v[0], v[1], v[2]]);
            g.normals.push([v[3], v[4], v[5]]);
        }
        g.translate(x, z, -y);
        for ((p, n), v) in g.positions.iter().zip(&g.normals).zip(pole_prototype()) {
            self.out
                .poles
                .push([p[0], p[1], p[2], n[0], n[1], n[2], v[6]]);
        }
        self.out.counts.poles += 1;
        self.out.standing.push(StandingPole {
            x,
            y,
            z,
            vertices: from..self.out.poles.len() as u32,
            span: 0..0,
        });
        Ok(())
    }
    fn rosette(&mut self, x: f64, y: f64, z: f64) -> Result<(), Error> {
        self.reserve_poles(ROSETTE_VERTICES)?;
        let mut g = rosette_prototype().clone();
        g.translate(x, z, -y);
        for (p, n) in g.positions.iter().zip(&g.normals) {
            self.out
                .poles
                .push([p[0], p[1], p[2], n[0], n[1], n[2], ROSETTE_WEAR_H]);
        }
        self.out.counts.rosettes += 1;
        Ok(())
    }
    fn roof(&self, x:f64, y:f64, z:f64) -> f64 {
        let mut h = f64::INFINITY;
        for d in 0..self.decks.len() {
            if self.decks.covers(d,x,y) {
                let top=self.decks.sample(d,x,y);
                if top > z+1.5 { h=h.min(top-1.2); }
            }
        }
        h
    }
    fn contact(&mut self, x:f64, y:f64) -> Result<f64,Error> {
        let z=self.ground(x,y)?;
        Ok((z+WIRE).min(self.roof(x,y,z)-0.1))
    }
    fn on_track(&mut self, tracks:&[Seg], x:f64, y:f64) -> Result<bool,Error> {
        self.charge(tracks.len() as u64)?;
        Ok(tracks.iter().any(|s| {
            let (dx,dy)=(s.bx-s.ax,s.by-s.ay);
            let d=dx*dx+dy*dy;
            let t=(((x-s.ax)*dx+(y-s.ay)*dy)/if d==0. {1.} else {d}).clamp(0.,1.);
            hypot(x-s.ax-dx*t,y-s.ay-dy*t)<2.2
        }))
    }
    fn brace(&mut self, a:[f64;3], b:[f64;3], radius:f64) -> Result<(),Error> {
        self.reserve_poles(BRACE_VERTICES)?;
        let axis=[b[0]-a[0],b[1]-a[1],b[2]-a[2]];
        let length=axis.iter().map(|d|d*d).sum::<f64>().sqrt();
        let [dx,dy,dz]=normalize(axis);
        // THREE.Quaternion.setFromUnitVectors(+Y, axis).
        let inv=1./(dz*dz+dx*dx+(1.+dy)*(1.+dy)).sqrt();
        let (x,z,w)=(dz*inv,-dx*inv,(1.+dy)*inv);
        let rotate=|p:[f32;3]|{
            let [u,v,t]=p.map(f64::from);
            [(1.-2.*z*z)*u-2.*w*z*v+2.*x*z*t,
             2.*w*z*u+(1.-2.*(x*x+z*z))*v-2.*w*x*t,
             2.*x*z*u+2.*w*x*v+(1.-2.*x*x)*t]
        };
        let mut g=round_tube(radius,radius,length,6);
        for p in &mut g.positions { *p=rotate(*p).map(|c|c as f32); }
        for n in &mut g.normals { *n=normalize(rotate(*n)).map(|c|c as f32); }
        g.translate((a[0]+b[0])/2.,(a[1]+b[1])/2.,(a[2]+b[2])/2.);
        for (p,n) in g.positions.into_iter().zip(g.normals) {
            self.out.poles.push([p[0],p[1],p[2],n[0],n[1],n[2],POLE_H as f32]);
        }
        Ok(())
    }
    fn build_arm(&mut self, arm:Arm) -> Result<(),Error> {
        let Arm { foot:[x,y,h],tip:[bx,by],origin:[px,py,z],normal:[nx,ny],at,count }=arm;
        self.pole(x,y)?;
        let top=z+WIRE+0.5;
        let tip=[bx,top,-by];
        self.brace([x,top,-y],tip,0.052)?;
        self.brace([x,h+POLE_H-0.35,-y],tip,0.03)?;
        for &d in &at[..count] {
            let (u,v)=(px+nx*d,-(py+ny*d));
            self.brace([u,z+WIRE,v],[u,top,v],0.025)?;
        }
        self.out.standing.last_mut().expect("arm pole").vertices.end=self.out.poles.len() as u32;
        Ok(())
    }
    /// Source `span`: the two ends at a point on the track; None where a pole
    /// has nowhere to stand.
    #[allow(clippy::too_many_arguments)]
    fn span(
        &mut self,
        tracks: &[Seg],
        walls: &[Seg],
        px: f64,
        py: f64,
        nx: f64,
        ny: f64,
        arm: &mut Option<Arm>,
    ) -> Result<Option<Span>, Error> {
        // The tracks this span crosses, as distances along the normal.
        let mut at=[0.;MAX_CONTACTS];
        let mut count=1;
        let (mut lo, mut hi) = (0f64, 0f64);
        for s in [1., -1.] {
            let mut from = 0.;
            loop {
                let t = self.cast(
                    tracks,
                    px + nx * s * (from + 0.5),
                    py + ny * s * (from + 0.5),
                    nx * s,
                    ny * s,
                    ACROSS - from,
                )?;
                if !t.is_finite() {
                    break;
                }
                from += 0.5 + t;
                *at.get_mut(count).ok_or(Error::Limit("track intersections"))?=s*from;
                count+=1;
                lo = js_min(lo, s * from);
                hi = js_max(hi, s * from);
            }
        }
        let z = self.ground(px, py)?;
        if self.roof(px,py,z)<z+POLE_H { return Ok(None); }
        let mut ends = [None, None];
        for (end, s) in ends.iter_mut().zip([-1., 1.]) {
            let edge = if s > 0. { hi } else { lo };
            let (ox, oy) = (px + nx * edge, py + ny * edge);
            let wall = self.cast(walls, ox, oy, nx * s, ny * s, REACH)?;
            if wall.is_finite() {
                let (x, y) = (ox + nx * s * wall, oy + ny * s * wall);
                let h = js_max(self.terrain(x, y)? + ANCHOR_H, z + WIRE + 0.8);
                *end = Some(End {
                    x,
                    y,
                    z: h,
                    pole: false,
                });
                continue;
            }
            // Scan the clear strip to its far boundary. Narrow refuges are
            // skipped unless the strip ends at a wall, seam or span limit.
            let at = |d: f64| (ox + nx * s * d, oy + ny * s * d);
            let mut out = POLE_OUT;
            while out <= POLE_MAX_OUT {
                let (x,y)=(ox+nx*s*out,oy+ny*s*out);
                if !self.own(x,y) { break; }
                if !self.decks.is_empty() && self.roof(x,y,z)<self.terrain(x,y)?+POLE_H { break; }
                if !self.on_road(x,y)? && !self.on_track(tracks,x,y)? {
                    let wall = self.cast(walls, x, y, nx*s, ny*s, POLE_MAX_OUT)?;
                    let mut w = 0.;
                    while out+w+0.25 <= POLE_MAX_OUT && w+0.25 < wall {
                        let (a,b) = at(out+w+0.25);
                        if !self.own(a,b) || self.on_road(a,b)? || self.on_track(tracks,a,b)? { break; }
                        w += 0.25;
                    }
                    let (ex,ey) = at(out+w+0.25);
                    if self.own(ex,ey) && w+0.25 < wall && out+w+0.25 <= POLE_MAX_OUT && w < ISLAND {
                        out += w + 0.25;
                        continue;
                    }
                    let (x,y) = at(out + KERB_SET.min(w/2.));
                    let h=js_max(self.terrain(x,y)?+POLE_H-0.6,z+WIRE+0.6);
                    *end=Some(End{x,y,z:h,pole:true});
                    break;
                }
                out+=0.25;
            }
        }
        if arm.is_none() && ends.iter().any(Option::is_none) && hi-lo<5. {
            for sign in [-1.,1.] {
                let (edge,far)=if sign>0. {(hi,lo)} else {(lo,hi)};
                let x=px+nx*(edge+sign*2.5);
                let y=py+ny*(edge+sign*2.5);
                if !self.own(x,y) || self.on_road(x,y)? || self.on_track(tracks,x,y)? { continue; }
                let h=self.terrain(x,y)?;
                if self.roof(x,y,z)<h+POLE_H || (h-z).abs()>1.
                    || self.cast(walls,px,py,nx*sign,ny*sign,edge.abs()+2.5)?.is_finite() { continue; }
                let tip=[px+nx*(far-sign*0.45),py+ny*(far-sign*0.45)];
                *arm=Some(Arm{foot:[x,y,h],tip,origin:[px,py,z],normal:[nx,ny],at,count});
                break;
            }
        }
        Ok(match ends {
            [Some(a), Some(b)] => Some(Span { ends:[a,b], at, count, origin:[px,py] }),
            _ => None,
        })
    }
}
struct Span {
    ends: [End;2], at:[f64;MAX_CONTACTS], count:usize, origin: Point,
}
#[derive(Clone, Copy)]
struct End {
    x: f64,
    y: f64,
    z: f64,
    pole: bool,
}

/// Source in-ring test (parking.ts inRing; even-odd).
fn in_ring(x: f64, y: f64, ring: &[Point]) -> bool {
    let mut inside = false;
    let mut j = ring.len().wrapping_sub(1);
    for i in 0..ring.len() {
        let ([xi, yi], [xj, yj]) = (ring[i], ring[j]);
        if (yi > y) != (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Source overheadWires with the source trackAt: the deck the map names for
/// the stretch (or any covering deck when it names none), else `terrain`.
/// `terrain`: source `hAt`. `cancelled` is polled per track and per span.
pub fn prepare(
    source: &Source,
    decks: &impl Decks,
    terrain: impl Fn(f64, f64) -> f64,
    cancelled: impl Fn() -> bool,
) -> Result<PreparedWires, Error> {
    let rails = source.deck_rails.as_deref();
    prepare_surveyed(
        source,
        |x, y| track_height(rails, decks, &terrain, x, y),
        &terrain,
        cancelled,MAX_WORK,&[],decks,false,
    ).map(|p|p.0)
}

/// Source overheadWires(rails, buildings, ground, terrain, onRoad, own) with
/// explicit track (`ground`) and terrain heights.
pub fn prepare_with(
    source: &Source,
    track: impl Fn(f64, f64) -> f64,
    terrain: impl Fn(f64, f64) -> f64,
    cancelled: impl Fn() -> bool,
) -> Result<PreparedWires, Error> {
    prepare_with_work_limit(source, track, terrain, cancelled, MAX_WORK).map(|p| p.0)
}
/// Same source algorithm under a smaller host work envelope.
pub fn prepare_with_work_limit(
    source: &Source,
    track: impl Fn(f64, f64) -> f64,
    terrain: impl Fn(f64, f64) -> f64,
    cancelled: impl Fn() -> bool,
    work_limit: u64,
) -> Result<(PreparedWires, Preparation), Error> {
    prepare_surveyed(source,track,terrain,cancelled,work_limit,&[],&NoDecks,false)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn prepare_surveyed(
    source:&Source, track:impl Fn(f64,f64)->f64, terrain:impl Fn(f64,f64)->f64,
    cancelled:impl Fn()->bool, work_limit:u64, nearby:&[Vec<Point>], decks:&impl Decks, fittings:bool,
)->Result<(PreparedWires,Preparation),Error>{
    if work_limit > MAX_WORK {
        return Err(Error::Limit("host work"));
    }
    source.validate()?;
    if nearby.len()>MAX_RAILS || nearby.iter().map(Vec::len).sum::<usize>()>MAX_RAIL_POINTS {
        return Err(Error::Limit("nearby tram rails"));
    }
    if nearby.iter().any(|line| !finite_points(line)) { return Err(Error::Invalid("nearby tram rails")); }
    let mut b = Builder {
        decks,
        track,
        terrain,
        cancel: cancelled,
        roads: &source.roads,
        bounds: source.bounds,
        work: 0,
        work_limit,
        out: PreparedWires::default(),
    };
    let rails = &source.tram;
    // The contact wires, a point every 10 m or less so they follow the ground.
    for pts in rails {
        if (b.cancel)() {
            return Err(Error::Cancelled);
        }
        for w in pts.windows(2) {
            let ([ax, ay], [bx, by]) = (w[0], w[1]);
            let n = js_max(1., (hypot(bx - ax, by - ay) / 10.).ceil());
            if n * 6. > MAX_WIRE_VERTICES as f64 {
                return Err(Error::Limit("wire vertices"));
            }
            for k in 0..n as u32 {
                let k = f64::from(k);
                let x0 = ax + ((bx - ax) * k) / n;
                let y0 = ay + ((by - ay) * k) / n;
                let x1 = ax + ((bx - ax) * (k + 1.)) / n;
                let y1 = ay + ((by - ay) * (k + 1.)) / n;
                let (z0, z1) = (b.contact(x0, y0)?, b.contact(x1, y1)?);
                let before = b.out.wires.len();
                b.line([x0, y0, z0], [x1, y1, z1], if fittings { 0.029 } else { THICK })?;
                b.out.counts.contact_segments += u32::from(b.out.wires.len() > before);
            }
        }
    }

    let mut tracks = segments(rails, false);
    if !rails.is_empty() { tracks.extend(segments(nearby, false)); }
    // The native fitting pass reads footprint rings. The original Source
    // comparison path takes the same open polylines as wires.ts.
    let walls = segments(&source.outlines, fittings);
    let mut placed: Vec<Point> = Vec::new();
    for pts in rails {
        if (b.cancel)() {
            return Err(Error::Cancelled);
        }
        let mut next = SPAN / 2.;
        let mut along = 0.;
        for w in pts.windows(2) {
            let ([ax, ay], [bx, by]) = (w[0], w[1]);
            let len = hypot(bx - ax, by - ay);
            if len < 1e-6 {
                continue;
            }
            let (dx, dy) = ((bx - ax) / len, (by - ay) / len);
            let (nx, ny) = (-dy, dx);
            while next <= along + len {
                if (b.cancel)() {
                    return Err(Error::Cancelled);
                }
                let f = next - along;
                let (px, py) = (ax + dx * f, ay + dy * f);
                next += SPAN;
                b.charge(placed.len() as u64 + 1)?;
                // One span wire for the tracks side by side.
                if placed
                    .iter()
                    .any(|&[qx, qy]| hypot(qx - px, qy - py) < SPAN * 0.45)
                {
                    continue;
                }
                placed.try_reserve(1).map_err(|_| Error::Allocation)?;
                placed.push([px, py]);
                let mut arm=None;
                let mut ends = None;
                for o in SLIDE {
                    if f + o < 0. || f + o > len {
                        continue;
                    }
                    ends = b.span(&tracks, &walls, px + dx * o, py + dy * o, nx, ny, &mut arm)?;
                    if ends.is_some() {
                        break;
                    }
                }
                let Some(support) = ends else {
                    if let Some(support)=arm { b.build_arm(support)?; }
                    b.out.counts.spans_without_room += 1;
                    continue;
                };
                let ends = support.ends;
                let held = b.out.standing.len();
                for e in ends {
                    if e.pole {
                        b.pole(e.x, e.y)?;
                    } else {
                        b.rosette(e.x, e.y, e.z)?;
                    }
                }
                // The span wire, sagging a little.
                let [a, e] = ends;
                let pt = |k: usize| {
                    let u = k as f64 / SPAN_SEGMENTS as f64;
                    [
                        a.x + (e.x - a.x) * u,
                        a.y + (e.y - a.y) * u,
                        a.z + (e.z - a.z) * u - SAG * 4. * u * (1. - u),
                    ]
                };
                let first = b.out.wires.len() as u32;
                for k in 0..SPAN_SEGMENTS {
                    b.line(pt(k), pt(k + 1), if fittings { 0.017 } else { THICK })?;
                }
                if fittings {
                    b.fittings(&support, [nx,ny])?;
                }
                let span = first..b.out.wires.len() as u32;
                for s in &mut b.out.standing[held..] {
                    s.span = span.clone();
                }
                b.out.counts.spans += 1;
            }
            along += len;
        }
    }
    let preparation = Preparation {
        work: b.work,
        scratch_bytes: tracks.capacity() * std::mem::size_of::<Seg>()
            + walls.capacity() * std::mem::size_of::<Seg>()
            + placed.capacity() * std::mem::size_of::<Point>(),
    };
    let mut out = b.out;
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for p in out
        .wires
        .iter()
        .copied()
        .chain(out.poles.iter().map(|v| [v[0], v[1], v[2]]))
    {
        if !p.iter().all(|v| v.is_finite()) {
            return Err(Error::Invalid("vertex position"));
        }
        for c in 0..3 {
            lo[c] = lo[c].min(p[c]);
            hi[c] = hi[c].max(p[c]);
        }
    }
    out.bounds = (!out.is_empty()).then_some([lo, hi]);
    out.wires.shrink_to_fit();
    out.poles.shrink_to_fit();
    out.standing.shrink_to_fit();
    Ok((out, preparation))
}

/// sRGB hex to linear (three.js ColorManagement SRGBToLinear), as f32.
pub fn linear_rgb(hex: u32) -> [f32; 3] {
    let c = |shift: u32| {
        let s = f64::from((hex >> shift) & 255) / 255.;
        if s < 0.04045 {
            s * 0.0773993808
        } else {
            (s * 0.9478672986 + 0.0521327014).powf(2.4)
        }
    };
    [c(16) as f32, c(8) as f32, c(0) as f32]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_span_attaches_to_the_last_side_of_a_building() {
        let mut tile = Source {
            bounds: [-20., -10., 20., 40.],
            tram: vec![vec![[0., 0.], [0., 30.]]],
            deck_rails: None,
            outlines: vec![vec![[9., 0.], [16., 0.], [16., 30.], [9., 30.]]],
            roads: Vec::new(),
        };
        let build = |source: &Source| {
            prepare_surveyed(source, |_, _| 0., |_, _| 0., || false, MAX_WORK, &[], &NoDecks, true)
                .unwrap().0
        };
        let open = build(&tile);
        assert_eq!((open.counts.spans, open.counts.rosettes, open.counts.poles), (1, 1, 1));
        assert!(open.standing[0].x < 0.);
        tile.outlines[0].push([9., 0.]);
        let closed = build(&tile);
        assert_eq!(open.wires, closed.wires);
        assert_eq!(open.poles, closed.poles);
        assert_eq!(segments(&tile.outlines, true).len(), 4);
        assert_eq!(segments(&[vec![[0., 0.], [1., 1.], [2., 0.]]], false).len(), 2);
    }

    #[test]
    fn prototypes_have_source_vertex_counts() {
        assert_eq!(pole_prototype().len(), POLE_VERTICES);
        assert_eq!(rosette_prototype().positions.len(), ROSETTE_VERTICES);
    }
}
