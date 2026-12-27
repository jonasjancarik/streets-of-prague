//! Letters for signs: one coverage atlas with every character the stations use.
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use std::collections::HashMap;

pub const SIDE: u32 = 1024;
const PX: f32 = 56.;
pub struct Glyph {
    /// Left, top, right, bottom in the atlas, 0..1.
    pub uv: [f32; 4],
    /// Left, bottom, right, top against the baseline, in units of the letter height.
    pub box_: [f32; 4],
    pub advance: f32,
}
pub struct Atlas {
    pub pixels: Vec<u8>,
    glyphs: HashMap<char, Glyph>,
}
impl Atlas {
    pub fn new() -> Self {
        let font = FontRef::try_from_slice(include_bytes!("../../../assets/fonts/Inter.ttf")).expect("bundled font");
        let scaled = font.as_scaled(PxScale::from(PX));
        let mut chars: Vec<char> = (' '..='~').collect();
        chars.extend("áčďéěíňóřšťúůýžÁČĎÉĚÍŇÓŘŠŤÚŮÝŽ–·×°←→↑↓↗↘↙↖".chars());
        let mut pixels = vec![0u8; (SIDE * SIDE) as usize];
        let (mut x, mut y, mut row) = (2u32, 2u32, 0u32);
        let mut glyphs = HashMap::new();
        for c in chars {
            let id = font.glyph_id(c);
            let advance = scaled.h_advance(id) / PX;
            let mut g = Glyph { uv: [0.; 4], box_: [0.; 4], advance };
            if let Some(o) = font.outline_glyph(id.with_scale_and_position(PX, point(0., 0.))) {
                let b = o.px_bounds();
                let (w, h) = (b.width() as u32, b.height() as u32);
                if x + w + 4 > SIDE {
                    x = 2;
                    y += row + 4;
                    row = 0;
                }
                assert!(y + h + 2 < SIDE, "sign atlas is full");
                o.draw(|i, j, v| {
                    let at = (y + j) * SIDE + x + i;
                    pixels[at as usize] = pixels[at as usize].max((v * 255.) as u8);
                });
                let s = SIDE as f32;
                g.uv = [(x as f32 - 1.) / s, (y as f32 - 1.) / s, (x + w + 1) as f32 / s, (y + h + 1) as f32 / s];
                g.box_ = [(b.min.x - 1.) / PX, -(b.max.y + 1.) / PX, (b.max.x + 1.) / PX, -(b.min.y - 1.) / PX];
                x += w + 4;
                row = row.max(h);
            }
            glyphs.insert(c, g);
        }
        Self { pixels, glyphs }
    }
    pub fn glyph(&self, c: char) -> &Glyph {
        self.glyphs.get(&c).unwrap_or_else(|| &self.glyphs[&'?'])
    }
    pub fn has(&self, c: char) -> bool {
        self.glyphs.contains_key(&c)
    }
    /// Width in units of the letter height.
    pub fn width(&self, text: &str) -> f32 {
        text.chars().map(|c| self.glyph(c).advance).sum()
    }
}
impl Default for Atlas {
    fn default() -> Self {
        Self::new()
    }
}
#[test]
fn every_station_can_be_written() {
    let a = Atlas::new();
    for d in &crate::desc::network().stations {
        let texts = d.nodes.iter().flat_map(|n| [&n.name, &n.street]).chain([&d.name]).chain(d.halls.iter().flat_map(|h| h.tracks.iter().map(|t| &t.to)));
        for t in texts {
            assert!(t.chars().all(|c| a.has(c)), "{}: {t}", d.name);
        }
    }
}
