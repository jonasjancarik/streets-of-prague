use super::{Budget, Error, Limits, text_valid};
use serde::{Deserialize, Serialize};
use std::mem::size_of;
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PlateColour {
    Green,
    Blue,
    White,
    Brown,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct Branch {
    pub turn: f64,
    pub places: Vec<String>,
    pub refs: Vec<String>,
    pub symbol: String,
    pub colour: PlateColour,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct Panel {
    pub first: f64,
    pub last: f64,
    pub places: Vec<String>,
    pub refs: Vec<String>,
    pub symbol: String,
    pub colour: PlateColour,
    pub turns: Vec<String>,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct Gantry {
    pub panels: Vec<Panel>,
    pub lanes: f64,
    pub half: f64,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DirectionKind {
    Plates,
    Board,
    Gantry,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct DirectionSign {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub kind: DirectionKind,
    pub branches: Vec<Branch>,
    pub gantry: Option<Gantry>,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FaceKind {
    Plate,
    Board,
    Panel,
}
/// Labels resolve through the owned immutable source sign; no borrowed source
/// object survives preparation. A blank plate uses an empty source place range.
#[derive(Debug, Serialize)]
pub struct Face {
    pub kind: FaceKind,
    pub w: f64,
    pub h: f64,
    pub px: f64,
    pub point: i8,
    pub source_sign: usize,
    pub branch: Option<usize>,
    pub panel: Option<usize>,
    pub places: [usize; 2],
    pub blank: bool,
    pub refs: bool,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}
pub struct Layout {
    pub signs: Vec<DirectionSign>,
    pub faces: Vec<Face>,
    pub rects: Vec<Rect>,
    pub width: usize,
    pub height: usize,
    pub work: u64,
}
fn finite(v: f64) -> bool {
    v.is_finite() && v.abs() <= 1e6
}
fn text(s: &String, b: &mut Budget) -> Result<(), Error> {
    b.take(s.len())?;
    b.bytes(s.capacity())?;
    b.text = b.text.checked_add(s.len()).ok_or(Error::Limit)?;
    if b.text > b.limits.text || !text_valid(s) {
        return Err(Error::Limit);
    }
    Ok(())
}
fn texts(v: &Vec<String>, b: &mut Budget) -> Result<(), Error> {
    b.labels = b.labels.checked_add(v.len()).ok_or(Error::Limit)?;
    if b.labels > b.limits.labels {
        return Err(Error::Limit);
    }
    b.take(v.len())?;
    b.bytes(
        v.capacity()
            .checked_mul(size_of::<String>())
            .ok_or(Error::Limit)?,
    )?;
    for s in v {
        text(s, b)?;
    }
    Ok(())
}
pub(super) fn inspect(signs: &[DirectionSign], b: &mut Budget) -> Result<(), Error> {
    if signs.len() > b.limits.directions {
        return Err(Error::Limit);
    }
    b.bytes(std::mem::size_of_val(signs))?;
    for s in signs {
        b.take(1)?;
        if ![s.x, s.y, s.angle].into_iter().all(finite) {
            return Err(Error::Invalid);
        }
        b.branches = b
            .branches
            .checked_add(s.branches.len())
            .ok_or(Error::Limit)?;
        if b.branches > b.limits.branches {
            return Err(Error::Limit);
        }
        b.bytes(
            s.branches
                .capacity()
                .checked_mul(size_of::<Branch>())
                .ok_or(Error::Limit)?,
        )?;
        for branch in &s.branches {
            b.take(1)?;
            if !finite(branch.turn) {
                return Err(Error::Invalid);
            }
            texts(&branch.places, b)?;
            texts(&branch.refs, b)?;
            text(&branch.symbol, b)?;
        }
        if let Some(g) = &s.gantry {
            if !g.lanes.is_finite()
                || g.lanes <= 0.
                || g.lanes > 64.
                || !g.half.is_finite()
                || g.half <= 0.
                || g.half > 128.
            {
                return Err(Error::Invalid);
            }
            b.branches = b.branches.checked_add(g.panels.len()).ok_or(Error::Limit)?;
            if b.branches > b.limits.branches {
                return Err(Error::Limit);
            }
            b.bytes(
                g.panels
                    .capacity()
                    .checked_mul(size_of::<Panel>())
                    .ok_or(Error::Limit)?,
            )?;
            for p in &g.panels {
                b.take(1)?;
                if !p.first.is_finite()
                    || !p.last.is_finite()
                    || p.first < 0.
                    || p.last < p.first
                    || p.last >= g.lanes
                {
                    return Err(Error::Invalid);
                }
                texts(&p.places, b)?;
                texts(&p.refs, b)?;
                texts(&p.turns, b)?;
                text(&p.symbol, b)?;
            }
        }
    }
    Ok(())
}
fn copy_text(s: &str, b: &mut Budget) -> Result<String, Error> {
    b.take(s.len())?;
    b.bytes(s.len())?;
    let mut out = String::new();
    out.try_reserve_exact(s.len())
        .map_err(|_| Error::Allocation)?;
    out.push_str(s);
    Ok(out)
}
fn copy_texts(v: &[String], b: &mut Budget) -> Result<Vec<String>, Error> {
    b.take(v.len())?;
    let mut out = b.reserve(v.len())?;
    for s in v {
        out.push(copy_text(s, b)?);
    }
    Ok(out)
}
pub(super) fn copy_signs(
    signs: &[DirectionSign],
    b: &mut Budget,
) -> Result<Vec<DirectionSign>, Error> {
    let mut out = b.reserve(signs.len())?;
    for s in signs {
        b.take(1)?;
        let mut branches = b.reserve(s.branches.len())?;
        for v in &s.branches {
            b.take(1)?;
            branches.push(Branch {
                turn: v.turn,
                places: copy_texts(&v.places, b)?,
                refs: copy_texts(&v.refs, b)?,
                symbol: copy_text(&v.symbol, b)?,
                colour: v.colour,
            });
        }
        let gantry = if let Some(g) = &s.gantry {
            let mut panels = b.reserve(g.panels.len())?;
            for p in &g.panels {
                b.take(1)?;
                panels.push(Panel {
                    first: p.first,
                    last: p.last,
                    places: copy_texts(&p.places, b)?,
                    refs: copy_texts(&p.refs, b)?,
                    symbol: copy_text(&p.symbol, b)?,
                    colour: p.colour,
                    turns: copy_texts(&p.turns, b)?,
                });
            }
            Some(Gantry {
                panels,
                lanes: g.lanes,
                half: g.half,
            })
        } else {
            None
        };
        out.push(DirectionSign {
            x: s.x,
            y: s.y,
            angle: s.angle,
            kind: s.kind,
            branches,
            gantry,
        });
    }
    Ok(out)
}
fn push_face(out: &mut Vec<Face>, face: Face, b: &mut Budget) -> Result<(), Error> {
    b.take(1)?;
    b.grow(out, b.limits.faces)?;
    out.push(face);
    Ok(())
}
fn faces(signs: &[DirectionSign], b: &mut Budget) -> Result<Vec<Face>, Error> {
    let mut out = Vec::new();
    for (i, s) in signs.iter().enumerate() {
        b.take(1)?;
        if s.kind == DirectionKind::Gantry {
            if let Some(g) = &s.gantry {
                for (j, p) in g.panels.iter().enumerate() {
                    b.take(1)?;
                    let count = p.places.len().min(4);
                    let lines = count + usize::from(!p.refs.is_empty());
                    push_face(
                        &mut out,
                        Face {
                            kind: FaceKind::Panel,
                            w: ((1024. - 12.) / 80_f64)
                                .min(2.2_f64.max((p.last - p.first + 1.) * 3.3 - 0.3)),
                            h: 0.5 + lines as f64 * 0.4 + 0.55,
                            px: 80.,
                            point: 0,
                            source_sign: i,
                            branch: None,
                            panel: Some(j),
                            places: [0, count],
                            blank: false,
                            refs: true,
                        },
                        b,
                    )?;
                }
            }
            continue;
        }
        if s.kind == DirectionKind::Board {
            let mut lines = 0usize;
            for v in &s.branches {
                b.take(1)?;
                lines = lines
                    .checked_add(v.places.len().clamp(1, 3))
                    .ok_or(Error::Limit)?;
            }
            push_face(
                &mut out,
                Face {
                    kind: FaceKind::Board,
                    w: 2.6,
                    h: 2.2_f64.min(1.4_f64.max(0.9 + lines as f64 * 0.17)),
                    px: 150.,
                    point: 0,
                    source_sign: i,
                    branch: None,
                    panel: None,
                    places: [0, 0],
                    blank: false,
                    refs: false,
                },
                b,
            )?;
            continue;
        }
        for (j, v) in s.branches.iter().enumerate() {
            b.take(1)?;
            let point = if v.turn.abs() < 30. {
                0
            } else if v.turn > 0. {
                -1
            } else {
                1
            };
            let blank = v.places.is_empty();
            let count = v.places.len().max(1).div_ceil(2).min(2);
            for k in 0..count {
                let from = k * 2;
                let to = ((k + 1) * 2).min(v.places.len());
                let n = if blank { 1 } else { to - from };
                let mut chars = 0usize;
                for s in &v.places[from.min(v.places.len())..to] {
                    b.take(s.len())?;
                    chars = chars.max(s.encode_utf16().count());
                }
                let refs = if k == 0 { v.refs.len() } else { 0 };
                let h = if n > 1 { 0.52 } else { 0.32 };
                let w = 2.2_f64.min(0.9_f64.max(
                    chars as f64 * 0.1
                        + refs as f64 * 0.34
                        + if !v.symbol.is_empty() { 0.3 } else { 0. }
                        + if point != 0 { h / 2. } else { 0.3 }
                        + 0.2,
                ));
                push_face(
                    &mut out,
                    Face {
                        kind: FaceKind::Plate,
                        w,
                        h,
                        px: 150.,
                        point,
                        source_sign: i,
                        branch: Some(j),
                        panel: None,
                        places: [from.min(v.places.len()), to],
                        blank,
                        refs: k == 0,
                    },
                    b,
                )?;
            }
        }
    }
    Ok(out)
}
pub(super) fn layout_in(signs: &[DirectionSign], b: &mut Budget) -> Result<Layout, Error> {
    let signs = copy_signs(signs, b)?;
    let faces = faces(&signs, b)?;
    let mut rects = b.reserve(faces.len())?;
    let (mut x, mut y, mut shelf) = (8usize, 0usize, 8usize);
    for f in &faces {
        b.take(1)?;
        let w = (f.w * f.px).ceil() as usize + 4;
        let h = (f.h * f.px).ceil() as usize + 4;
        if x.checked_add(w).ok_or(Error::Limit)? > 1024 {
            x = 0;
            y = y.checked_add(shelf).ok_or(Error::Limit)?;
            shelf = 0;
        }
        rects.push(Rect {
            x: x + 2,
            y: y + 2,
            w: w - 4,
            h: h - 4,
        });
        x = x.checked_add(w).ok_or(Error::Limit)?;
        shelf = shelf.max(h);
    }
    let height = y
        .checked_add(shelf)
        .and_then(|v| v.checked_add(3))
        .ok_or(Error::Limit)?
        / 4
        * 4;
    Ok(Layout {
        signs,
        faces,
        rects,
        width: 1024,
        height: height.max(8),
        work: b.work,
    })
}
pub fn prepare_layout(signs: &[DirectionSign], limits: Limits) -> Result<Layout, Error> {
    let mut b = Budget::new(limits)?;
    b.bytes(size_of::<Layout>())?;
    inspect(signs, &mut b)?;
    layout_in(signs, &mut b)
}
fn strings_bytes(v: &Vec<String>) -> usize {
    v.capacity() * size_of::<String>() + v.iter().map(String::capacity).sum::<usize>()
}
impl Layout {
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.signs.capacity() * size_of::<DirectionSign>()
            + self.faces.capacity() * size_of::<Face>()
            + self.rects.capacity() * size_of::<Rect>()
            + self
                .signs
                .iter()
                .map(|s| {
                    s.branches.capacity() * size_of::<Branch>()
                        + s.branches
                            .iter()
                            .map(|v| {
                                strings_bytes(&v.places)
                                    + strings_bytes(&v.refs)
                                    + v.symbol.capacity()
                            })
                            .sum::<usize>()
                        + s.gantry.as_ref().map_or(0, |g| {
                            g.panels.capacity() * size_of::<Panel>()
                                + g.panels
                                    .iter()
                                    .map(|p| {
                                        strings_bytes(&p.places)
                                            + strings_bytes(&p.refs)
                                            + strings_bytes(&p.turns)
                                            + p.symbol.capacity()
                                    })
                                    .sum::<usize>()
                        })
                })
                .sum::<usize>()
    }
    pub fn face_places<'a>(&'a self, f: &Face) -> Result<&'a [String], Error> {
        let s = self.signs.get(f.source_sign).ok_or(Error::Invalid)?;
        let v = if let Some(i) = f.branch {
            &s.branches.get(i).ok_or(Error::Invalid)?.places
        } else if let Some(i) = f.panel {
            &s.gantry
                .as_ref()
                .ok_or(Error::Invalid)?
                .panels
                .get(i)
                .ok_or(Error::Invalid)?
                .places
        } else {
            return Ok(&[]);
        };
        v.get(f.places[0]..f.places[1]).ok_or(Error::Invalid)
    }
    pub fn face_refs<'a>(&'a self, f: &Face) -> Result<&'a [String], Error> {
        let s = self.signs.get(f.source_sign).ok_or(Error::Invalid)?;
        if !f.refs {
            return Ok(&[]);
        }
        if let Some(i) = f.branch {
            Ok(&s.branches.get(i).ok_or(Error::Invalid)?.refs)
        } else if let Some(i) = f.panel {
            Ok(&s
                .gantry
                .as_ref()
                .ok_or(Error::Invalid)?
                .panels
                .get(i)
                .ok_or(Error::Invalid)?
                .refs)
        } else {
            Ok(&[])
        }
    }
}
