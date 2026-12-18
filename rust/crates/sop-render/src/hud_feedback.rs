//! Source main.ts health, tank, payments and ticket validity. This packet
//! contains only visible results from the host's single progress sample.
use super::{MAX_VERTICES, Vertex, typeface::Font};
use std::fmt::{self, Write};

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Feedback {
    pub hp: Option<u8>,
    pub tank: Option<u8>,
    pub hurt: f32,
    pub earned: f64,
    pub paid: f64,
    /// Amount and whether the Source validity has switched to hours.
    pub ticket: Option<(u32, bool)>,
    pub czech: bool,
    pub stars: u8,
    pub blink_dim: bool,
    /// Wrecked, busted and wasted, omitted in the street-foot layout.
    pub tally: [u64; 3],
}
fn scale(width: u32) -> usize {
    if width < 600 { 1 } else { 2 }
}
impl Feedback {
    fn plate(self) -> bool {
        self.earned != 0. || self.paid != 0. || self.ticket.is_some()
    }
    // Reserve the same stack for both banner fallback and final placement.
    // The full-screen hit flash has no row of its own.
    pub(super) fn rows(self, width: u32) -> usize {
        let pixels = 23 * usize::from(self.stars > 0)
            + 16 * usize::from(self.hp.is_some())
            + 16 * usize::from(self.tank.is_some())
            + 18 * usize::from(self.tally != [0; 3])
            + (10 * scale(width) + 4) * usize::from(self.plate());
        pixels.div_ceil(20)
    }
}
const GREEN: [f32; 3] = [0.212, 0.694, 0.254];
const RED: [f32; 3] = [0.807, 0.051, 0.042];
const BLUE: [f32; 3] = [0.159, 0.456, 0.807];
const INK: [f32; 3] = [0.84, 0.776, 0.672];
const PAPER: [f32; 3] = [0.007, 0.004, 0.004];

struct Canvas<'a> {
    out: &'a mut Vec<Vertex>,
    extent: [f32; 2],
    cursor: [f32; 2],
    colour: [f32; 3],
    scale: f32,
    font: Font,
}
impl Canvas<'_> {
    fn rect(&mut self, xy: [f32; 2], wh: [f32; 2], colour: [f32; 3], alpha: f32) -> fmt::Result {
        if self.out.len() + 6 > MAX_VERTICES {
            return Err(fmt::Error);
        }
        for [u, v] in [[0., 0.], [0., 1.], [1., 0.], [1., 0.], [0., 1.], [1., 1.]] {
            self.out.push(Vertex {
                position: [
                    2. * (xy[0] + u * wh[0]) / self.extent[0] - 1.,
                    1. - 2. * (xy[1] + v * wh[1]) / self.extent[1],
                    0.,
                ],
                color: colour,
                normal: [0., alpha, 0.],
                uv: [0.; 2],
            });
        }
        Ok(())
    }
    fn bar(&mut self, y: f32, n: u8, colour: [f32; 3], icon: [u8; 7]) -> fmt::Result {
        self.rect([10., y], [150., 16.], PAPER, 0.85)?;
        self.gauge([14., y], 151., n, colour, icon)
    }
    fn gauge(&mut self, [x, y]: [f32; 2], right: f32, n: u8, colour: [f32; 3], icon: [u8; 7]) -> fmt::Result {
        let width = right - x - 17.;
        let unit = 11. / 7.;
        for (row, bits) in icon.into_iter().enumerate() {
            for i in 0..7 {
                if bits & (64 >> i) != 0 {
                    self.rect(
                        [x + i as f32 * unit, y + 2. + row as f32 * unit],
                        [unit; 2],
                        colour,
                        1.,
                    )?;
                }
            }
        }
        self.rect([x + 17., y + 5.], [width, 5.], INK, 0.18)?;
        self.rect([x + 17., y + 5.], [width * f32::from(n.min(100)) / 100., 5.], colour, 1.)
    }
    fn wanted(&mut self, y: f32, f: Feedback) -> fmt::Result {
        self.rect([10., y], [120., 23.], PAPER, 0.85)?;
        self.stars(16., y, f)
    }
    fn stars(&mut self, left: f32, y: f32, f: Feedback) -> fmt::Result {
        // The text atlas covers Latin. Draw the five ★ slots at the Source
        // 20px size with .08em tracking, using the same winding as rect().
        const STAR: [[f32; 2]; 10] = [
            [0., -9.5], [2.13, -2.94], [9.04, -2.94], [3.45, 1.12], [5.59, 7.69],
            [0., 3.63], [-5.59, 7.69], [-3.45, 1.12], [-9.04, -2.94], [-2.13, -2.94],
        ];
        if self.out.len() + 5 * STAR.len() * 3 > MAX_VERTICES {
            return Err(fmt::Error);
        }
        for i in 0..5 {
            let on = i < f.stars;
            let alpha = if !on { 0.22 } else if f.blink_dim { 0.25 } else { 1. };
            let x = left + 10. + f32::from(i) * 21.6;
            for k in 0..STAR.len() {
                for [dx, dy] in [[0., 0.], STAR[(k + 1) % STAR.len()], STAR[k]] {
                    self.out.push(Vertex {
                        position: [
                            2. * (x + dx) / self.extent[0] - 1.,
                            1. - 2. * (y + 12. + dy) / self.extent[1],
                            0.,
                        ],
                        color: if on { RED } else { INK },
                        normal: [0., alpha, 0.],
                        uv: [0.; 2],
                    });
                }
            }
        }
        Ok(())
    }

    fn tally(&mut self, y: f32, f: Feedback) -> fmt::Result {
        let base = self.out.len();
        self.rect([10., y], [1., 18.], PAPER, 0.85)?;
        self.counts([16., y + 14.], f)?;
        let end = 2. * (self.cursor[0] + 4.) / self.extent[0] - 1.;
        for i in [2, 3, 5] {
            self.out[base + i].position[0] = end;
        }
        Ok(())
    }
    fn counts(&mut self, origin: [f32; 2], f: Feedback) -> fmt::Result {
        let [wrecked, busted, wasted] = f.tally;
        let base = self.out.len();
        self.cursor = origin;
        self.font = Font::body(12., false);
        let mut emit = |text: fmt::Arguments<'_>| -> fmt::Result {
            if self.out.len() > base {
                self.write_str(" · ")?;
            }
            self.write_fmt(text)
        };
        if wrecked > 0 {
            let label = match (f.czech, wrecked) {
                (true, 1) => "rozbité auto",
                (true, 2..=4) => "rozbitá auta",
                (true, _) => "rozbitých aut",
                (false, 1) => "car wrecked",
                _ => "cars wrecked",
            };
            emit(format_args!("{wrecked} {label}"))?;
        }
        if busted > 0 {
            let label = if f.czech { "dostali tě" } else { "busted" };
            emit(format_args!("{label} {busted}×"))?;
        }
        if wasted > 0 {
            let label = if f.czech { "zabit" } else { "wasted" };
            emit(format_args!("{label} {wasted}×"))?;
        }
        self.font = Font::display(9. * self.scale);
        for v in &mut self.out[base..] {
            v.normal[1] = 0.6;
        }
        Ok(())
    }
    fn draw(&mut self, f: Feedback) -> fmt::Result {
        if f.hurt > 0. {
            self.rect(
                [0., 0.],
                self.extent,
                [0.578, 0.007, 0.005],
                f.hurt.min(1.) * 0.55,
            )?;
            let n = self.out.len();
            for v in &mut self.out[n - 6..] {
                v.normal[0] = 1.;
            }
        }
        let mut y = self.cursor[1];
        if f.stars > 0 {
            self.wanted(y, f)?;
            y += 23.;
        }
        if let Some(hp) = f.hp {
            self.bar(
                y,
                hp,
                if hp <= 30 { RED } else { GREEN },
                [0, 54, 127, 127, 62, 28, 8],
            )?;
            y += 16.;
        }
        if let Some(water) = f.tank {
            self.bar(y, water, BLUE, [8, 8, 28, 62, 62, 62, 28])?;
            y += 16.;
        }
        if f.tally != [0; 3] {
            self.tally(y, f)?;
            y += 18.;
        }
        if !f.plate() {
            return Ok(());
        }
        // Reserve the plate first, then fit it to the exact localized width.
        let base = self.out.len();
        self.rect([10., y], [1., 10. * self.scale + 4.], PAPER, 0.87)?;
        self.cursor = [16., y + 2. + 8. * self.scale];
        if f.earned > 0. {
            self.colour = GREEN;
            write!(self, "+{} ", sop_core::money::kc(f.earned, f.czech))?;
        }
        if f.paid > 0. {
            self.colour = RED;
            write!(self, "-{} ", sop_core::money::kc(f.paid, f.czech))?;
        }
        if let Some((n, hours)) = f.ticket {
            self.colour = INK;
            write!(
                self,
                "{} {n} {}",
                if f.czech { "JÍZDENKA" } else { "TICKET" },
                if hours { "H" } else { "MIN" }
            )?;
        }
        let end = 2. * (self.cursor[0] + 4.) / self.extent[0] - 1.;
        for i in [2, 3, 5] {
            self.out[base + i].position[0] = end;
        }
        Ok(())
    }
}
/// Paint into the street panel before sizing its backing. The returned offsets
/// also drive hit testing, so controls follow the visible gauges.
pub(super) struct Street {
    pub right: f32,
    pub before_wallet: f32,
    pub before_task: f32,
}

pub(super) fn street(
    out: &mut Vec<Vertex>, extent: (u32, u32), f: Feedback, mut right: f32,
    wallet_end: f32, baseline: f32,
) -> Option<Street> {
    let mut c = Canvas {
        out, extent: [extent.0 as f32, extent.1 as f32],
        cursor: [wallet_end, baseline], colour: INK, scale: 2., font: Font::display(18.),
    };
    let before_wallet = if f.stars > 0 {
        c.stars(34., baseline - 17., f).ok()?;
        right = right.max(142.);
        26.
    } else { 0. };
    c.cursor[1] += before_wallet;
    let start = c.out.len();
    if f.earned > 0. {
        c.cursor[0] += 9.;
        c.colour = [0.212, 0.694, 0.254];
        write!(c, "+{}", sop_core::money::kc(f.earned, f.czech)).ok()?;
    }
    if f.paid > 0. {
        c.cursor[0] += 9.;
        c.colour = RED;
        write!(c, "-{}", sop_core::money::kc(f.paid, f.czech)).ok()?;
    }
    for v in &mut c.out[start..] { v.normal[1] = 0.85; }
    if let Some((n, hours)) = f.ticket {
        let start = c.out.len();
        c.cursor[0] += 13.;
        c.colour = INK;
        c.font = Font::display(14.);
        let label = if f.czech { "jízdenka" } else { "ticket" };
        let unit = if hours { "h" } else { "min" };
        write!(c, "{label}: {n} {unit}").ok()?;
        for v in &mut c.out[start..] { v.normal[1] = 0.85 * 0.7; }
    }
    right = right.max(c.cursor[0]);
    let gauges = 13. * u8::from(f.hp.is_some()) as f32 + 14. * u8::from(f.tank.is_some()) as f32;
    let mut y = baseline + before_wallet;
    let mut before_task = before_wallet + gauges;
    if f.tally != [0; 3] {
        c.counts([34., y + gauges + 20.], f).ok()?;
        right = right.max(c.cursor[0]);
        before_task += 21.;
    }
    for (value, colour, icon, gap) in [
        (f.hp, if f.hp.is_some_and(|n| n <= 30) { RED } else { GREEN }, [0,54,127,127,62,28,8], 13.),
        (f.tank, BLUE, [8,8,28,62,62,62,28], 14.),
    ] {
        if let Some(n) = value {
            y += gap;
            c.gauge([34., y - 2.], right, n, colour, icon).ok()?;
        }
    }
    Some(Street { right, before_wallet, before_task })
}

impl Write for Canvas<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let font = self.font;
        for c in s.chars() {
            if !c.is_whitespace() {
                if self.out.len()+6>MAX_VERTICES {return Err(fmt::Error);}
                font.draw_scaled(self.out,self.extent.map(|v|2./v),c,self.cursor,self.colour);
            }
            self.cursor[0]+=font.advance(c);
        }
        Ok(())
    }
}
pub(super) fn append(out: &mut Vec<Vertex>, f: Feedback, width: u32, height: u32, rows: usize) {
    let before = out.len();
    let mut canvas = Canvas {
        out,
        extent: [width as f32, height as f32],
        cursor: [16., 18. + rows as f32 * 20.],
        colour: INK,
        scale: scale(width) as f32,
        font: Font::display(9. * scale(width) as f32),
    };
    if canvas.draw(f).is_err() {
        canvas.out.truncate(before);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn localized_tally_uses_separators_only_between_nonzero_counts() {
        for (czech, tally, label) in [
            (false, [0, 1, 0], "busted 1×"),
            (true, [2, 0, 1], "2 rozbitá auta · zabit 1×"),
            (false, [1, 2, 3], "1 car wrecked · busted 2× · wasted 3×"),
        ] {
            let mut v = Vec::new();
            append(&mut v, Feedback { czech, tally, ..Default::default() }, 960, 640, 0);
            let glyphs = &v[6..];
            assert_eq!(glyphs.len(), label.chars().filter(|c| !c.is_whitespace()).count() * 6);
            assert!(glyphs.iter().all(|v| v.normal[1] == 0.6));
            let edge = (v[2].position[0] + 1.) * 480.;
            assert!((edge - 20. - Font::body(12., false).width(label)).abs() < 0.01);
        }
    }

    #[test]
    fn five_wanted_slots_dim_only_during_search_and_hide_at_zero() {
        let mut v = Vec::new();
        append(&mut v, Feedback::default(), 640, 480, 3);
        assert!(v.is_empty());
        for stars in 1..=5 {
            for blink_dim in [false, true] {
                v.clear();
                append(
                    &mut v,
                    Feedback {
                        stars,
                        blink_dim,
                        ..Default::default()
                    },
                    640,
                    480,
                    3,
                );
                let slots = &v[6..];
                let per = slots.len() / 5;
                assert_eq!(per, 30);
                assert_eq!(per * 5, slots.len());
                for (i, chunk) in slots.chunks_exact(per).enumerate() {
                    let alpha = if i >= usize::from(stars) {
                        0.22
                    } else if blink_dim {
                        0.25
                    } else {
                        1.
                    };
                    assert!(chunk.iter().all(|v| v.normal[1] == alpha));
                }
            }
        }
    }

    #[test]
    fn same_hud_pipeline_for_opaque_letters_titles_and_hit_gradient() {
        use crate::source_shaders::{atmosphere_shader, shader, Family};
        for src in [shader(Family::Hud), atmosphere_shader(Family::Hud)] {
            let code = src.unwrap();
            assert!(code.contains("vec4(source_srgb_encode(in.color.rgb),alpha)"));
        }
        let code = include_str!("../../../shaders/hud.wgsl");
        let shader = wgpu::naga::front::wgsl::parse_str(code).unwrap();
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&shader)
        .unwrap();
        let mut v = Vec::new();
        let f = Feedback {
            hp: Some(30),
            tank: Some(47),
            hurt: 0.6,
            earned: 528.,
            paid: 46.,
            ticket: Some((89, false)),
            czech: true,
            stars: 3,
            blink_dim: true,
            tally: [2, 1, 1],
        };
        append(&mut v, f, 1280, 720, 5);
        assert!(
            v[..6]
                .iter()
                .all(|v| v.normal[0] == 1. && (v.normal[1] - 0.33).abs() < 0.0001)
        );
        for colour in [RED, GREEN, BLUE, INK] {
            assert!(v[6..].iter().any(|v| v.color == colour));
        }
        let original = v[0];
        v.resize(MAX_VERTICES - 36, original);
        append(&mut v, f, 1280, 720, 5);
        assert_eq!(v.len(), MAX_VERTICES - 36);
    }
}
