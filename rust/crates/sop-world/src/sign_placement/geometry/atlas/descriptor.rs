use super::*;
use crate::sign_placement::directions::{DirectionKind, DirectionSign, FaceKind, PlateColour};
struct Writer<'a, 'b> {
    out: Option<Vec<u8>>,
    size: usize,
    text: usize,
    limit: AtlasLimits,
    b: &'a mut Budget<'b>,
}
impl Writer<'_, '_> {
    fn bytes(&mut self, v: &[u8]) -> Result<(), Error> {
        self.b.take(v.len())?;
        self.size = add(self.size, v.len())?;
        if self.size > self.limit.descriptor_bytes {
            return Err(Error::Limit);
        }
        if let Some(out) = &mut self.out {
            out.extend_from_slice(v)
        }
        Ok(())
    }
    fn u8(&mut self, v: u8) -> Result<(), Error> {
        self.bytes(&[v])
    }
    fn u32(&mut self, v: usize) -> Result<(), Error> {
        self.bytes(&u32::try_from(v).map_err(|_| Error::Limit)?.to_le_bytes())
    }
    fn f64(&mut self, v: f64) -> Result<(), Error> {
        self.bytes(&v.to_bits().to_le_bytes())
    }
    fn text(&mut self, s: &str) -> Result<(), Error> {
        self.b.take(s.len())?;
        let n = s.encode_utf16().count();
        self.text = add(self.text, n)?;
        if self.text > self.limit.text_units {
            return Err(Error::Limit);
        }
        self.u32(n)?;
        for u in s.encode_utf16() {
            self.bytes(&u.to_le_bytes())?
        }
        Ok(())
    }
    fn texts(&mut self, s: &[String]) -> Result<(), Error> {
        self.u32(s.len())?;
        for v in s {
            self.text(v)?
        }
        Ok(())
    }
    fn colour(&mut self, c: PlateColour) -> Result<(), Error> {
        self.u8(match c {
            PlateColour::Green => 0,
            PlateColour::Blue => 1,
            PlateColour::White => 2,
            PlateColour::Brown => 3,
        })
    }
    fn optional(&mut self, v: Option<usize>) -> Result<(), Error> {
        if let Some(v) = v {
            self.u8(1)?;
            self.u32(v)
        } else {
            self.u8(0)
        }
    }
    fn sign(&mut self, s: &DirectionSign) -> Result<(), Error> {
        self.f64(s.x)?;
        self.f64(s.y)?;
        self.f64(s.angle)?;
        self.u8(match s.kind {
            DirectionKind::Plates => 0,
            DirectionKind::Board => 1,
            DirectionKind::Gantry => 2,
        })?;
        self.u32(s.branches.len())?;
        for v in &s.branches {
            self.f64(v.turn)?;
            self.texts(&v.places)?;
            self.texts(&v.refs)?;
            self.text(&v.symbol)?;
            self.colour(v.colour)?
        }
        if let Some(g) = &s.gantry {
            self.u8(1)?;
            self.f64(g.lanes)?;
            self.f64(g.half)?;
            self.u32(g.panels.len())?;
            for p in &g.panels {
                self.f64(p.first)?;
                self.f64(p.last)?;
                self.texts(&p.places)?;
                self.texts(&p.refs)?;
                self.text(&p.symbol)?;
                self.colour(p.colour)?;
                self.texts(&p.turns)?
            }
        } else {
            self.u8(0)?
        }
        Ok(())
    }
    fn packet(&mut self, p: &Packet, specs: [Option<Spec>; 3]) -> Result<(), Error> {
        self.bytes(b"SOPATRQ1")?;
        self.u32(1)?;
        self.bytes(&profile_version::PROFILE_SHA)?;
        let mask = specs
            .into_iter()
            .flatten()
            .fold(0, |n, s| n | (1 << (s.role as u8)));
        self.u8(mask)?;
        if let Some(recipe) = &p.data.traffic_atlas {
            self.u32(recipe.cols())?;
            self.texts(recipe.names())?;
        }
        let l = &p.data.worker.directions.layout;
        self.u32(l.width)?;
        self.u32(l.height)?;
        self.u32(l.signs.len())?;
        for s in &l.signs {
            self.sign(s)?
        }
        self.u32(l.faces.len())?;
        for f in &l.faces {
            self.u8(match f.kind {
                FaceKind::Plate => 0,
                FaceKind::Board => 1,
                FaceKind::Panel => 2,
            })?;
            self.f64(f.w)?;
            self.f64(f.h)?;
            self.f64(f.px)?;
            self.u8(f.point as u8)?;
            self.u32(f.source_sign)?;
            self.optional(f.branch)?;
            self.optional(f.panel)?;
            self.u32(f.places[0])?;
            self.u32(f.places[1])?;
            self.u8(u8::from(f.blank))?;
            self.u8(u8::from(f.refs))?;
        }
        self.u32(l.rects.len())?;
        for r in &l.rects {
            for v in [r.x, r.y, r.w, r.h] {
                self.u32(v)?
            }
        }
        Ok(())
    }
}
pub(super) fn encode(
    p: &Packet,
    specs: [Option<Spec>; 3],
    l: AtlasLimits,
    b: &mut Budget,
) -> Result<(Vec<u8>, usize), Error> {
    let mut w = Writer {
        out: None,
        size: 0,
        text: 0,
        limit: l,
        b,
    };
    w.packet(p, specs)?;
    let size = w.size;
    let out = w.b.reserve::<u8>(size)?;
    w.out = Some(out);
    w.size = 0;
    w.text = 0;
    w.packet(p, specs)?;
    if w.size != size {
        return Err(Error::Invalid);
    }
    w.out.take().map(|out| (out, w.text)).ok_or(Error::Invalid)
}
