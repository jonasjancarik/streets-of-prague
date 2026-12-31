//! Source CSS type faces. Metrics and coverage are baked together by
//! scripts/rust-hud-fonts.mjs. No per-frame rasterization or font discovery.
use super::Vertex;
use wgpu::util::DeviceExt;

pub(super) const TURNS: [char; 8] = ['↰','↱','↖','↗','↶','↥','↑','◎'];
const TABLE: usize = (352 * 5 + TURNS.len()) * 16;
pub(crate) const BYTES: usize = 2048 * 1024;
static ATLAS: &[u8; TABLE + BYTES] = include_bytes!("../../../assets/fonts/hud-v1.bin");

pub(crate) fn layout(d: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding, ty, visibility: wgpu::ShaderStages::FRAGMENT, count: None,
    };
    d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("HUD font atlas"),
        entries: &[
            entry(0, wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2, multisampled: false,
            }),
            entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ],
    })
}

pub(crate) fn upload(d: &wgpu::Device, q: &wgpu::Queue) -> wgpu::BindGroup {
    let view = d.create_texture_with_data(q, &wgpu::TextureDescriptor {
        label: Some("Bebas Neue / Inter / IBM Plex Mono"),
        size: wgpu::Extent3d { width: 2048, height: 1024, depth_or_array_layers: 1 },
        mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    }, wgpu::util::TextureDataOrder::LayerMajor, &ATLAS[TABLE..]).create_view(&Default::default());
    let sampler = d.create_sampler(&wgpu::SamplerDescriptor {
        min_filter: wgpu::FilterMode::Linear, mag_filter: wgpu::FilterMode::Linear, ..Default::default()
    });
    d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("HUD type"), layout: &layout(d),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
        ],
    })
}

#[derive(Clone, Copy)]
pub(super) struct Font(usize, f32, f32);
impl Font {
    pub fn poster(size:f32,spacing:f32)->Self { Self(0,size,spacing*size) }
    pub fn display(size: f32) -> Self { Self(0, size, size * 0.04) }
    pub fn chip(size: f32) -> Self { Self(0, size, size * 0.05) }
    pub fn body(size: f32, bold: bool) -> Self { Self(if bold { 2 } else { 1 }, size, 0.) }
    pub fn mono(size: f32) -> Self { Self(3, size, 0.) }
    pub fn size(self) -> f32 { self.1 }
    pub fn scaled(self, by: f32) -> Self { Self(self.0, self.1 * by, self.2 * by) }

    fn metrics(self, ch: char) -> [f32; 8] {
        let c = match ch { '’' | '‘' => '\'', '“' | '”' => '"', '–' | '—' | '−' => '-', _ => ch };
        let code = if (' '..='ſ').contains(&c) { c as usize } else { '?' as usize };
        let index = if c > 'ſ' {
            TURNS.iter().position(|&symbol| symbol == c).map(|i| 5 * 352 + i)
        } else { None };
        let start = index.unwrap_or(self.0 * 352 + code - 32) * 16;
        std::array::from_fn(|i| {
            let at = start + i * 2;
            i16::from_le_bytes([ATLAS[at], ATLAS[at + 1]]) as f32
        })
    }

    pub fn advance(self, ch: char) -> f32 {
        let [_,_,_,_,_,_,advance,size] = self.metrics(ch);
        advance * self.1 / (64. * size) + self.2
    }

    pub fn draw(self, out: &mut Vec<Vertex>, extent: (u32,u32), ch: char, origin: [f32;2], color: [f32;3]) {
        self.draw_scaled(out,[2./extent.0 as f32,2./extent.1 as f32],ch,origin,color);
    }

    pub fn width(self, text: &str) -> f32 {
        text.chars().map(|ch|self.advance(ch)).sum()
    }

    pub fn draw_scaled(self, out:&mut Vec<Vertex>, scale:[f32;2], ch:char, origin:[f32;2], color:[f32;3]) {
        // Keep layout on the original advances. Only coverage changes for
        // district names, alerts and other titles larger than the normal bake.
        let raster = if self.0 == 0 && self.1 >= 52. { Self(4, self.1, self.2) } else { self };
        let [x,y,w,h,l,a,_,size]=raster.metrics(ch);
        let s=self.1/size;
        for (u,t) in [(0.,0.),(0.,1.),(1.,0.),(1.,0.),(0.,1.),(1.,1.)] {
            out.push(Vertex {
                position:[(origin[0]+(u*w-l)*s)*scale[0]-1.,1.-(origin[1]+(t*h-a)*s)*scale[1],0.],
                color, normal:[-1.-(x+u*w)/2048.,1.,(y+t*h)/1024.], uv:[0.;2],
            });
        }
    }
}

// Proportional advances for text rows. Keep tabular controls, aligned
// transport strips and the photo sliders on their authored grid.
#[derive(Clone, Copy)]
pub(super) struct Row {
    pub font: Font,
    pub widths: [u8; super::MAX_COLUMNS],
}

// Keep one entry per input scalar for pointer and selection indices.
// A decomposed Czech letter uses one baked glyph and a zero-width mark.
pub(super) fn cells(text: &str) -> impl Iterator<Item = Option<char>> + '_ {
    let mut chars = text.chars().peekable();
    let mut mark = false;
    std::iter::from_fn(move || {
        let c = chars.next()?;
        if std::mem::take(&mut mark) {
            return Some(None);
        }
        let (bases, letters) = match chars.peek() {
            Some('\u{301}') => ("AEIOUYaeiouy", "ÁÉÍÓÚÝáéíóúý"),
            Some('\u{30c}') => ("CDELNRSTZcdelnrstz", "ČĎĚĽŇŘŠŤŽčďěľňřšťž"),
            Some('\u{30a}') => ("Uu", "Ůů"),
            _ => return Some(Some(c)),
        };
        let composed = bases.find(c).and_then(|i| letters.chars().nth(i));
        mark = composed.is_some();
        Some(Some(composed.unwrap_or(c)))
    })
}

#[test]
fn decomposed_search_keeps_source_columns_and_the_same_visible_advances() {
    let input = "S\u{30c}ubertova ku\u{30a}n\u{30c} pi\u{301}s\u{30c}e";
    let shown = "Šubertova kůň píše";
    assert_eq!(cells(input).flatten().collect::<String>(), shown);
    let measure = |s| Row::measure(s, false, false, false).widths;
    assert_eq!(measure(input)[1], 0);
    let painted = |query: &str| {
        let mut hud = super::State::new();
        hud.update(&["Find a place".to_owned(), query.to_owned()], 960, 640).unwrap();
        assert_eq!(hud.lines().unwrap()[1], query);
        // Ignore the backing, which includes reserved input columns.
        bytemuck::cast_slice::<_, u8>(&hud.vertices()[6..]).to_vec()
    };
    assert_eq!(painted(input), painted(shown));
    assert!(measure(input).into_iter().filter(|w| *w > 0)
        .eq(measure(shown).into_iter().filter(|w| *w > 0)));
    assert_eq!(cells("X\u{301}").flatten().collect::<String>(), "X\u{301}");
}

impl Row {
    pub fn measure(text: &str, heading: bool, display: bool, fixed: bool) -> Self {
        let font = if heading { Font::display(22.) } else if display { Font::display(18.) }
            else if fixed { Font::mono(15.) } else { Font::body(13., true) };
        let mut widths = [0; super::MAX_COLUMNS];
        let mut x = 0_f32;
        for (w, c) in widths.iter_mut().zip(cells(text)) {
            let Some(c) = c else { continue };
            let advance = if fixed || !supported(c) { 12. } else { font.advance(c) };
            *w = ((x + advance).round() - x.round()).max(1.) as u8;
            x += advance;
        }
        Self { font, widths }
    }
}

pub(super) fn supported(ch: char) -> bool {
    matches!(ch,' '..='~'|'\u{a0}'..='ſ'|'’'|'‘'|'“'|'”'|'–'|'—'|'−')
}

#[test]
fn large_titles_keep_layout_and_sample_the_full_size_bake() {
    let title = Font::display(88.);
    let small = Font::display(40.);
    let mut out = Vec::new();
    for ch in "STARÉ MĚSTO · Žižkov".chars() {
        assert!((title.advance(ch) - small.advance(ch) * 2.2).abs() < 0.001);
        out.clear();
        title.draw(&mut out, (960,640), ch, [32.,100.], [1.;3]);
        let [x,y,w,h,_,_,_,size] = Font(4,88.,0.).metrics(ch);
        assert_eq!(size,88.);
        assert!(x+w <= 2048. && y+h <= 1024.);
        assert_eq!(out[0].normal, [-1.-x/2048.,1.,y/1024.]);
    }
}

#[test]
fn every_navigation_symbol_has_visible_dedicated_coverage() {
    let font = Font::body(26., false);
    for symbol in TURNS {
        let [x,y,w,h,_,_,_,_] = font.metrics(symbol).map(|n| n as usize);
        assert_eq!(font.advance(symbol), 26.);
        assert_ne!(font.metrics(symbol), font.metrics('?'));
        let ink = (y..y+h).flat_map(|row| &ATLAS[TABLE+row*2048+x..TABLE+row*2048+x+w]);
        assert!(ink.filter(|&&pixel| pixel > 100).count() > 20);
    }
}

/// The HUD shader on the CPU, for test pictures only.
#[cfg(test)]
pub(super) fn rasterise(vertices: &[Vertex], w: u32, h: u32, out: &mut [[f32; 3]]) {
    let texel = |x: f32, y: f32| {
        let (x, y) = (x - 0.5, y - 0.5);
        let at = |x: f32, y: f32| {
            let (x, y) = (x.clamp(0., 2047.) as usize, y.clamp(0., 1023.) as usize);
            f32::from(ATLAS[TABLE + y * 2048 + x]) / 255.
        };
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let (x, y) = (x.floor(), y.floor());
        (at(x, y) * (1. - fx) + at(x + 1., y) * fx) * (1. - fy)
            + (at(x, y + 1.) * (1. - fx) + at(x + 1., y + 1.) * fx) * fy
    };
    for t in vertices.chunks_exact(3) {
        let p = [0, 1, 2].map(|i| [
            (t[i].position[0] + 1.) * 0.5 * w as f32,
            (1. - t[i].position[1]) * 0.5 * h as f32,
        ]);
        let area = (p[1][0]-p[0][0])*(p[2][1]-p[0][1]) - (p[2][0]-p[0][0])*(p[1][1]-p[0][1]);
        if area == 0. { continue; }
        let low = |i: usize| p.iter().map(|v| v[i]).fold(f32::MAX, f32::min).max(0.) as u32;
        let high = |i: usize, end: u32| (p.iter().map(|v| v[i]).fold(0., f32::max).ceil() as u32).min(end);
        for y in low(1)..high(1, h) {
            for x in low(0)..high(0, w) {
                let q = [x as f32 + 0.5, y as f32 + 0.5];
                let edge = |a: usize, b: usize| {
                    let e = (p[b][0]-p[a][0])*(q[1]-p[a][1]) - (p[b][1]-p[a][1])*(q[0]-p[a][0]);
                    let (dx, dy) = ((p[b][0]-p[a][0])*area.signum(), (p[b][1]-p[a][1])*area.signum());
                    (e / area, dy < 0. || dy == 0. && dx > 0.)
                };
                let k = [edge(1, 2), edge(2, 0), edge(0, 1)];
                if k.iter().any(|&(v, top)| v < 0. || v == 0. && !top) { continue; }
                let n: [f32; 3] = std::array::from_fn(|i| (0..3).map(|j| t[j].normal[i] * k[j].0).sum());
                let mut alpha = n[1];
                if n[0] < 0. {
                    alpha *= texel((-n[0] - 1.) * 2048., n[2] * 1024.);
                } else if n[0] > 5.5 {
                    let k = ((n[0] - 7.).min(n[2]) / 1.3 + 0.5).clamp(0., 1.);
                    alpha *= k * k * (3. - 2. * k);
                } else if n[0] > 3.5 {
                    let reach = ((n[0]-4.)*2.-1.).hypot(n[2]*2.-1.);
                    let height = p.iter().map(|v| v[1]).fold(0., f32::max) - p.iter().map(|v| v[1]).fold(f32::MAX, f32::min);
                    alpha *= ((1. - reach) * height * 0.5).clamp(0., 1.);
                }
                let pixel = &mut out[(y * w + x) as usize];
                for i in 0..3 { pixel[i] += (t[0].color[i] - pixel[i]) * alpha; }
            }
        }
    }
}
