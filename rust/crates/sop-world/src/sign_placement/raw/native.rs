use super::*;
use crate::sign_placement::{self as target, Catalogue, DirectionSign, Limits};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmissionError {
    Unsupported,
    Resource(target::Error),
}
/// Cold global projection caps. Local tile-placement limits intentionally do
/// not apply to the complete asset (Praha has 69,812 point rows).
#[derive(Clone, Copy)]
pub struct AdmissionLimits {
    pub names: usize,
    pub text_bytes: usize,
    pub bytes: usize,
    pub work: u64,
}
impl Default for AdmissionLimits {
    fn default() -> Self {
        Self {
            names: 4096,
            text_bytes: 16 * 1024 * 1024,
            bytes: 128 * 1024 * 1024,
            work: 100_000_000,
        }
    }
}
pub struct NativeTurns {
    pub key: String,
    pub rows: Vec<(f64, String)>,
}
/// Native representation only; body/atlas/pipeline readiness is still absent.
pub struct Asset {
    catalogue: Catalogue,
    points: Vec<target::Point>,
    turns: Vec<NativeTurns>,
    directions: Vec<DirectionSign>,
    work: u64,
    retained_bytes_bound: usize,
}
impl Asset {
    pub fn catalogue(&self) -> &Catalogue {
        &self.catalogue
    }
    pub fn points(&self) -> &[target::Point] {
        &self.points
    }
    pub fn turns(&self) -> &[NativeTurns] {
        &self.turns
    }
    pub fn directions(&self) -> &[DirectionSign] {
        &self.directions
    }
    pub fn work(&self) -> u64 {
        self.work
    }
    pub(crate) fn retained_bytes_bound(&self) -> usize {
        self.retained_bytes_bound
    }
}
fn text(s: &[u16], b: &mut target::Budget) -> Result<String, AdmissionError> {
    if s.len() > 4096 || std::char::decode_utf16(s.iter().copied()).any(|c| c.is_err()) {
        return Err(AdmissionError::Unsupported);
    }
    let cap = s.len().checked_mul(3).ok_or(AdmissionError::Unsupported)?;
    b.bytes(cap).map_err(AdmissionError::Resource)?;
    b.take(3 * s.len() + 1).map_err(AdmissionError::Resource)?;
    let mut out = String::new();
    out.try_reserve_exact(cap)
        .map_err(|_| AdmissionError::Resource(target::Error::Allocation))?;
    for c in std::char::decode_utf16(s.iter().copied()) {
        out.push(c.expect("validated UTF16"));
    }
    b.text = b
        .text
        .checked_add(out.len())
        .ok_or(AdmissionError::Resource(target::Error::Limit))?;
    if b.text > b.limits.text {
        return Err(AdmissionError::Resource(target::Error::Limit));
    }
    Ok(out)
}
fn push<T>(v: &mut Vec<T>, value: T, b: &mut target::Budget) -> Result<(), AdmissionError> {
    b.grow(v, usize::MAX).map_err(AdmissionError::Resource)?;
    v.push(value);
    Ok(())
}
fn texts(rows: &[Text], b: &mut target::Budget) -> Result<Vec<String>, AdmissionError> {
    let mut out = Vec::new();
    for row in rows {
        let s = text(row, b)?;
        push(&mut out, s, b)?;
    }
    Ok(out)
}
fn colour(c: &Colour) -> Result<PlateColour, AdmissionError> {
    if c.array_depth != 0 {
        Err(AdmissionError::Unsupported)
    } else {
        Ok(c.name)
    }
}
fn finite(n: f64) -> Result<f64, AdmissionError> {
    if n.is_finite() && n.abs() <= 1e6 {
        Ok(n)
    } else {
        Err(AdmissionError::Unsupported)
    }
}
/// Entire receipt conversion is transactional. The caller retains the raw
/// receipt on any failure. No accepted row is silently filtered or repaired.
pub fn admit_native(
    raw: &DecodedSource,
    admission: AdmissionLimits,
) -> Result<Asset, AdmissionError> {
    let limits = Limits {
        names: admission.names,
        text: admission.text_bytes,
        bytes: admission.bytes,
        work: admission.work,
        ..Limits::default()
    };
    let mut b = target::Budget::new(limits).map_err(AdmissionError::Resource)?;
    // Charge the still-owned raw receipt conservatively alongside its projection.
    b.bytes(raw.peak_bytes).map_err(AdmissionError::Resource)?;
    if raw.names.len() > limits.names || raw.points.len() > 262144 || raw.directions.len() > 65536 {
        return Err(AdmissionError::Resource(target::Error::Limit));
    }
    let names = texts(&raw.names, &mut b)?;
    for name in &names {
        b.take(name.len() + 1).map_err(AdmissionError::Resource)?;
    }
    let catalogue = Catalogue::new(names, raw.cols, limits).map_err(AdmissionError::Resource)?;
    let mut points = b
        .reserve(raw.points.len())
        .map_err(AdmissionError::Resource)?;
    for p in &raw.points {
        b.take(4).map_err(AdmissionError::Resource)?;
        if !p.iter().all(|n| n.is_finite() && n.abs() <= 1e6)
            || p[0] < 0.0
            || p[0].fract() != 0.0
            || p[0] as usize >= raw.names.len()
        {
            return Err(AdmissionError::Unsupported);
        }
        points.push(*p);
    }
    let mut turns = Vec::new();
    for row in &raw.turns {
        let key = text(&row.key, &mut b)?;
        let mut rows = Vec::new();
        for r in &row.rows {
            if !r.angle.is_finite() {
                return Err(AdmissionError::Unsupported);
            }
            let t = text(&r.text, &mut b)?;
            push(&mut rows, (r.angle, t), &mut b)?;
        }
        push(&mut turns, NativeTurns { key, rows }, &mut b)?;
    }
    let mut directions = Vec::new();
    for d in &raw.directions {
        let (x, y, angle) = (finite(d.x)?, finite(d.y)?, finite(d.angle)?);
        let mut branches = Vec::new();
        for p in &d.branches {
            let branch = target::Branch {
                turn: finite(p.turn)?,
                places: texts(&p.places, &mut b)?,
                refs: texts(&p.refs, &mut b)?,
                symbol: text(&p.symbol, &mut b)?,
                colour: colour(&p.colour)?,
            };
            push(&mut branches, branch, &mut b)?;
        }
        let gantry = if let Some(g) = &d.gantry {
            let lanes = finite(g.lanes)?;
            let half = finite(g.half)?;
            if lanes <= 0.0 || lanes > 64.0 || half <= 0.0 || half > 128.0 {
                return Err(AdmissionError::Unsupported);
            }
            let mut panels = Vec::new();
            for p in &g.panels {
                let first = finite(p.first)?;
                let last = finite(p.last)?;
                if first < 0.0 || last < first || last >= lanes {
                    return Err(AdmissionError::Unsupported);
                }
                let panel = target::Panel {
                    first,
                    last,
                    places: texts(&p.places, &mut b)?,
                    refs: texts(&p.refs, &mut b)?,
                    symbol: text(&p.symbol, &mut b)?,
                    colour: colour(&p.colour)?,
                    turns: texts(&p.turns, &mut b)?,
                };
                push(&mut panels, panel, &mut b)?;
            }
            Some(target::Gantry {
                panels,
                lanes,
                half,
            })
        } else {
            None
        };
        push(
            &mut directions,
            DirectionSign {
                x,
                y,
                angle,
                kind: d.kind,
                branches,
                gantry,
            },
            &mut b,
        )?;
    }
    Ok(Asset {
        catalogue,
        points,
        turns,
        directions,
        work: b.work,
        retained_bytes_bound: b.bytes - raw.peak_bytes,
    })
}
