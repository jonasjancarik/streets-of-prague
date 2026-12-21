use super::*;
use sop_world::furniture_placement::models::{BOUNDS, BYTES, RANGES};
use wgpu::util::DeviceExt;

pub(super) const BUFFER: u64 = (BYTES + 6 * 44 + rubbish::BYTES + fittings::BYTES) as u64;
pub(super) const TEXTURES: u64 = 5_592_404 + 2 * 1_398_100 + 11_184_812 + 5_592_404 + 2 * 1_398_100;
pub(super) struct Bank {
    vertices: wgpu::Buffer,
    materials: Vec<(wgpu::Texture, wgpu::BindGroup)>,
    detail: [wgpu::Texture;3],
    minute: Option<u32>,
}
impl Bank {
    pub(super) fn bind(&self,renderer:&Renderer,layout:&wgpu::BindGroupLayout,sampler:&wgpu::Sampler,tex:&wgpu::Texture)->wgpu::BindGroup {
        let repeat=renderer.device.create_sampler(&crate::formed_sedan::textures::sampler(false));
        let views=[tex,&self.detail[0],&self.detail[1],&self.detail[2]].map(|t|t.create_view(&Default::default()));
        let [atlas,normal,steel,plastic]=[(0,0),(2,1),(3,2),(4,3)].map(|(binding,index)|wgpu::BindGroupEntry{
            binding,resource:wgpu::BindingResource::TextureView(&views[index]),
        });
        renderer.device.create_bind_group(&wgpu::BindGroupDescriptor{
            label:Some("Source furniture atlas, relief and local finishes"),
            layout,
            entries:&[
                atlas,normal,steel,plastic,
                wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::Sampler(sampler)},
                wgpu::BindGroupEntry{binding:5,resource:wgpu::BindingResource::Sampler(&repeat)},
            ],
        })
    }
    pub(super) fn prints(&self) -> &wgpu::BindGroup {
        &self.materials[0].1
    }
    pub(super) fn upload(
        renderer: &Renderer,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
    ) -> Result<Self> {
        let mut bytes = sop_world::furniture_placement::street_vertices()?;
        bytes.try_reserve_exact(6 * 44 + rubbish::BYTES + fittings::BYTES)?;
        // PlaneGeometry(1,1) and printRect(0). The instance supplies the
        // surveyed shelter dimensions, side, heading and edition.
        for [u, v] in [[0f32, 1.], [0., 0.], [1., 1.], [0., 0.], [1., 0.], [1., 1.]] {
            let point = [
                u - 0.5,
                v - 0.5,
                0.,
                0.,
                0.,
                1.,
                1.,
                1.,
                1.,
                (4.5 + 159. * u) / 1024.,
                1. - (4.5 + 239. * (1. - v)) / 1024.,
            ];
            bytes.extend_from_slice(bytemuck::bytes_of(&point));
        }
        rubbish::append(&mut bytes);
        fittings::append(&mut bytes);
        ensure!(bytes.len() as u64 == BUFFER, "street furniture bank size");
        let vertices = renderer
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Source street furniture and dials"),
                contents: &bytes,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            });
        let upload=|src:&[u8],size:u32| -> Result<wgpu::Texture> {
            let mut pixels=image::load_from_memory_with_format(src,image::ImageFormat::WebP)?.into_rgba8();
            ensure!(pixels.dimensions()==(size,size),"furniture finish dimensions");
            image::imageops::flip_vertical_in_place(&mut pixels);
            Ok(renderer.picture(pixels.as_raw(),[size,size],true)?.prepare_mips(wgpu::TextureFormat::Rgba8Unorm))
        };
        let detail=[
            upload(include_bytes!("../../../../../public/furniture-normal.webp"),1024)?,
            upload(include_bytes!("../../../../../public/painted-steel.webp"),512)?,
            upload(include_bytes!("../../../../../public/plastic-scuffs.webp"),512)?,
        ];
        let mut bank=Self{vertices,materials:Vec::with_capacity(4),minute:None,detail};
        for (size, source, light) in [
            (
                1024,
                &include_bytes!("../../../../../public/street-prints.webp")[..],
                Some(&include_bytes!("../../../../../public/street-print-light.webp")[..]),
            ),
            (
                512,
                &include_bytes!("../../../../../public/newsstand.webp")[..],
                None,
            ),
            (
                1024,
                &include_bytes!("../../../../../public/parcel-lockers.webp")[..],
                None,
            ),
            (
                512,
                &include_bytes!("../../../../../public/textile-container.webp")[..],
                None,
            ),
        ] {
            let height = size * if light.is_some() { 2 } else { 1 };
            let mut pixels = Vec::with_capacity((size * height * 4) as usize);
            for src in [Some(source), light].into_iter().flatten() {
                let image = image::load_from_memory_with_format(src, image::ImageFormat::WebP)?
                    .into_rgba8();
                ensure!(image.dimensions() == (size, size), "street print layout");
                for row in image.as_raw().chunks_exact(size as usize * 4).rev() {
                    pixels.extend_from_slice(row);
                }
            }
            let tex = renderer
                .picture(&pixels, [size, height], true)?
                .prepare_mips(wgpu::TextureFormat::Rgba8UnormSrgb);
            let bind=bank.bind(renderer,layout,sampler,&tex);
            bank.materials.push((tex,bind));
        }
        Ok(bank)
    }
    pub(super) fn texture_bytes(&self) -> u64 {
        self.materials
            .iter()
            .map(|(tex,_)|tex).chain(&self.detail)
            .map(crate::texture_resolution::rgba_texture_bytes)
            .sum()
    }
    // streetClockHands.ts rewrites just the two final quads on each dial.
    pub(super) fn tick(&mut self, queue: &wgpu::Queue, minute: u32) -> (u64, u64) {
        if self.minute == Some(minute) {
            return (0, 0);
        }
        let mut cost = (0, 0);
        for [kind, _, start, count, _, _] in RANGES {
            if !(26..=28).contains(&kind) {
                continue;
            }
            let faces = kind - 24;
            let first = start + count - 12 * faces;
            let depth = if faces == 2 {
                0.11
            } else {
                0.42 / (std::f64::consts::PI / f64::from(faces)).tan()
            } + 0.009;
            let mut data = [[0f32; 3]; 48];
            for face in 0..faces {
                let (sy, cy) =
                    (std::f64::consts::TAU * f64::from(face) / f64::from(faces)).sin_cos();
                for hand in 0..2 {
                    let (width, len, d, t) = if hand == 1 {
                        (0.012, 0.293, depth + 0.004, f64::from(minute % 60) / 60.)
                    } else {
                        (0.021, 0.205, depth + 0.002, f64::from(minute) / 720.)
                    };
                    let (s, c) = (std::f64::consts::TAU * t).sin_cos();
                    for (i, (a, b)) in [
                        (-width, len),
                        (-width, -0.033),
                        (width, len),
                        (-width, -0.033),
                        (width, -0.033),
                        (width, len),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let x = c * a + s * b;
                        data[(face * 12 + hand * 6) as usize + i] = [
                            (cy * x + sy * d) as f32,
                            (3.45 - s * a + c * b) as f32,
                            (-sy * x + cy * d) as f32,
                        ];
                    }
                }
            }
            for (i, p) in data[..(12 * faces) as usize].iter().enumerate() {
                queue.write_buffer(
                    &self.vertices,
                    44 * (u64::from(first) + i as u64),
                    bytemuck::bytes_of(p),
                );
                cost.0 += 12;
                cost.1 += 1;
            }
        }
        self.minute = Some(minute);
        cost
    }
}
fn seed(m: &[f32; 16], scale: f64) -> u32 {
    let round = |v: f32| ((f64::from(v) * scale + 0.5).floor() as i32) as u32;
    round(m[12]).wrapping_mul(73856093) ^ round(-m[14]).wrapping_mul(19349663)
}
impl Frame {
    pub(super) fn prepare_street(&mut self, clip: glam::Mat4, status: &mut Status) -> Result<()> {
        for (slot, [kind, edition, ..]) in RANGES.into_iter().enumerate() {
            let bounds = BOUNDS[kind as usize - 20].map(|p| p.map(|v| v as f32));
            for pin in &self.next_pins {
                let mut items = pin
                    .receipt
                    .mapped()
                    .iter()
                    .filter(|p| p.kind as u32 == kind)
                    .peekable();
                if matches!(kind, 20 | 21 | 24 | 25)
                    && items
                        .peek()
                        .is_none_or(|p| seed(&p.matrix, 1.) % 6 != edition)
                {
                    continue;
                }
                for p in items {
                    let mut m = p.matrix;
                    let transform = crate::city_cycles::affine(bytemuck::cast(m))?;
                    if !crate::city_cars::visible(bounds, clip * transform) {
                        continue;
                    }
                    ensure!(
                        self.paving.len() < paving::CAPACITY,
                        "street furniture pose capacity"
                    );
                    // Unused affine bottom row, restored by the vertex shader.
                    m[3] = kind as f32;
                    if kind == 39 {
                        m[7] = (seed(&m, 10.) % 4) as f32;
                    }
                    self.paving.push(m);
                    status.street_rows[slot / 22][slot % 22] += 1;
                    status.street_visible += 1;
                }
            }
        }
        for pin in &self.next_pins {
            let Some(shelters) = pin.receipt.world().shelters.as_ref() else {
                continue;
            };
            for [x, y, base, c, s, w, d] in shelters.lightboxes() {
                let width = w - 0.09;
                let height = (width * 1.5).min(1.95);
                for sign in [-1f32, 1.] {
                    let offset = sign * (d * 0.5 + 0.004);
                    let mut m = [
                        -s * width * sign,
                        0.,
                        -c * width * sign,
                        0.,
                        0.,
                        height,
                        0.,
                        0.,
                        c * sign,
                        0.,
                        -s * sign,
                        0.,
                        x + c * offset,
                        base + 1.4,
                        -y - s * offset,
                        1.,
                    ];
                    let bounds = [[-0.5, -0.5, 0.], [0.5, 0.5, 0.]];
                    if !crate::city_cars::visible(bounds, clip * glam::Mat4::from_cols_array(&m)) {
                        continue;
                    }
                    ensure!(
                        self.paving.len() < paving::CAPACITY,
                        "shelter print pose capacity"
                    );
                    let mut anchor = m;
                    anchor[12] = x;
                    anchor[14] = -y;
                    m[3] = 43.;
                    m[7] = ((seed(&anchor, 1.) % 6 + u32::from(sign < 0.)) % 6) as f32;
                    self.paving.push(m);
                    status.shelter_prints += 1;
                    status.street_visible += 1;
                }
            }
        }
        Ok(())
    }
}
impl ReadyBins {
    pub(super) fn draw_street<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        index: usize,
        shadow: bool,
    ) {
        let s = self.frame.status;
        if s.street_visible == 0 {
            return;
        }
        let pipeline = &self.pipelines[0];
        if shadow {
            p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(pipeline));
        } else {
            p.set_pipeline(pipeline);
        }
        p.set_bind_group(1, &self.pose_bind, &[]);
        p.set_vertex_buffer(0, self.street_bank.vertices.slice(..));
        let mut base = (MAX_INSTANCES
            + s.paving_visible.iter().sum::<usize>()
            + s.fixed_visible.iter().sum::<usize>()) as u32;
        for (slot, [kind, _, a, n, b, m]) in RANGES.into_iter().enumerate() {
            let instances = s.street_rows[slot / 22][slot % 22];
            if instances == 0 {
                continue;
            }
            let (start, count) = if index == 0 { (a, n) } else { (b, m) };
            let mat = match kind {
                20..=30 => Some(0),
                31 => Some(1),
                32 | 33 => Some(2),
                34 => Some(3),
                _ => None,
            };
            p.set_bind_group(
                2,
                mat.map_or(&self.material_bind, |i| &self.street_bank.materials[i].1),
                &[],
            );
            p.draw(start..start + count, base..base + instances);
            base += instances;
            stats.actor_draws += 1;
            stats.furniture_bin_draws += 1;
            stats.furniture_bin_instances += u64::from(instances);
            stats.triangles += u64::from(count / 3) * u64::from(instances);
        }
        if !shadow && s.shelter_prints > 0 {
            let first = (BYTES / 44) as u32;
            p.set_bind_group(2, self.street_bank.prints(), &[]);
            p.draw(first..first + 6, base..base + s.shelter_prints);
            stats.actor_draws += 1;
            stats.furniture_bin_draws += 1;
            stats.furniture_bin_instances += u64::from(s.shelter_prints);
            stats.triangles += u64::from(s.shelter_prints) * 2;
        }
        base += s.shelter_prints;
        for ((start, count), instances) in rubbish::ranges().zip(s.rubbish_visible) {
            if instances == 0 { continue; }
            p.set_bind_group(2, &self.material_bind, &[]);
            p.draw(start..start + count, base..base + instances);
            base += instances;
            stats.actor_draws += 1;
            stats.rubbish_draws += 1;
            stats.rubbish_instances += u64::from(instances);
            stats.triangles += u64::from(count / 3) * u64::from(instances);
        }
        for ((start, count), instances) in fittings::ranges().into_iter().zip(s.fittings_visible) {
            if instances == 0 { continue; }
            p.set_bind_group(2, &self.material_bind, &[]);
            p.draw(start..start + count, base..base + instances);
            base += instances;
            stats.actor_draws += 1;
            stats.fitting_draws += 1;
            stats.fitting_instances += u64::from(instances);
            stats.triangles += u64::from(count / 3) * u64::from(instances);
        }
    }
}
