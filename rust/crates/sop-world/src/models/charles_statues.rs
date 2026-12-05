//! Original Source statues.ts geometry, placed only on current declared deck owners.
use super::{
    ModelIdentity,
    charles_arches::{Part, Vertex},
};
use crate::{MapIndex, asset_hash, bounded::World, streaming::Ticket};
use anyhow::{Context, Result, ensure};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
const BANK: &[u8] = include_bytes!("../../../../assets/charles-statues-v1.bin");
const RAW: &[u8] = include_bytes!("../../../../../src/charlesBridge.json");
pub const PREPARATION_BYTES: usize = 32 * 1024 * 1024;
pub const STATIC_CPU_BYTES: usize = BANK.len() + 64 * 1024;
pub const MAX_PARTS: usize = 64;
pub const BRONZE_FILE: &str = "street-nepomuk.glb";
pub const BRONZE_MAX_BYTES: usize = 1024 * 1024;
#[derive(serde::Deserialize)]
struct Raw {
    piers: Vec<RawPier>,
}
#[derive(serde::Deserialize)]
struct RawPier {
    base: [[f64; 2]; 2],
    outline: Vec<[f64; 2]>,
    #[serde(default)]
    cut: bool,
}
struct Template {
    vertices: Vec<Vertex>,
    point: [f64; 2],
    facing: f64,
    nepomuk: bool,
}
struct Pier {
    base: [[f64; 2]; 2],
    outline: Vec<[f64; 2]>,
    out: [f64; 2],
    cut: bool,
}
pub struct Templates {
    map: Weak<MapIndex>,
    statues: Vec<Template>,
    piers: Vec<Pier>,
}
fn inside(p: [f64; 2], b: [f64; 4]) -> bool {
    p[0] >= b[0] && p[1] >= b[1] && p[0] < b[2] && p[1] < b[3]
}
struct Read<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Read<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.at.checked_add(n).context("statue bank range")?;
        let v = self
            .bytes
            .get(self.at..end)
            .context("statue bank truncated")?;
        self.at = end;
        Ok(v)
    }
    fn u(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into()?))
    }
    fn d(&mut self) -> Result<f64> {
        Ok(f64::from_le_bytes(self.take(8)?.try_into()?))
    }
    fn f(&mut self) -> Result<f32> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into()?))
    }
}
impl Templates {
    pub fn owns(&self, index: &Arc<MapIndex>) -> bool {
        self.map.strong_count() > 0 && self.map.ptr_eq(&Arc::downgrade(index))
    }
    pub fn prepare(index: &Arc<MapIndex>) -> Result<Option<Self>> {
        if super::charles_arches::Frame::from_map(index)?.is_none() {
            return Ok(None);
        }
        ensure!(
            BANK.len() == 4507532
                && asset_hash::sha256(BANK)
                    == [
                        0xd2, 0x3b, 0xb5, 0x37, 0x71, 0x10, 0x79, 0x1f, 0xd9, 0x59, 0xf1, 0x92,
                        0xc5, 0x51, 0xba, 0x67, 0x05, 0xc6, 0x05, 0xf6, 0x25, 0xc3, 0x7e, 0x32,
                        0x1d, 0xa6, 0xda, 0xbf, 0x3b, 0xbc, 0x64, 0x60
                    ],
            "authentic complete Source statue bank"
        );
        ensure!(
            125148 * size_of::<Vertex>() + BANK.len() * 2 + 65536 < PREPARATION_BYTES,
            "statue template preallocation"
        );
        // The Source producer normalizes CRLF before parsing. Authenticate only
        // these two known byte-identical JSON recipes under their Git EOLs;
        // never normalize arbitrary source/data or relax coordinate ownership.
        let recipe_hash = match RAW.len() {
            15802 => asset_hash::digest(
                b"bb1c5df198c6384c9d183d9104aa6631e2e166db7d4c102a7e800b54ee80508a",
            ),
            17138 => asset_hash::digest(
                b"3f4e63f7e4edbc044dac1723ec1270504564ab1aea88a12c88bc91098cac9f12",
            ),
            _ => anyhow::bail!("Source Charles geographic recipe encoded size"),
        };
        ensure!(
            asset_hash::sha256(RAW) == recipe_hash,
            "Source Charles geographic recipe matches template producer"
        );
        let raw: Raw = serde_json::from_slice(RAW)?;
        ensure!(raw.piers.len() == 30, "Source thirty piers");
        let projection = index.projection()?;
        let mut piers = Vec::new();
        piers.try_reserve_exact(30)?;
        for p in raw.piers {
            let a = projection.to_local(p.base[0][0], p.base[0][1])?;
            let b = projection.to_local(p.base[1][0], p.base[1][1])?;
            let mut outline = Vec::new();
            outline.try_reserve_exact(p.outline.len())?;
            for q in p.outline {
                outline.push(projection.to_local(q[0], q[1])?);
            }
            let len = (b[0] - a[0]).hypot(b[1] - a[1]);
            ensure!(len > 0. && len < 100., "Source pier span");
            let u = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
            let centre = [
                outline.iter().map(|p| p[0]).sum::<f64>() / outline.len() as f64,
                outline.iter().map(|p| p[1]).sum::<f64>() / outline.len() as f64,
            ];
            let k = if (centre[0] - a[0]) * (-u[1]) + (centre[1] - a[1]) * u[0] > 0. {
                1.
            } else {
                -1.
            };
            piers.push(Pier {
                base: [a, b],
                out: [-u[1] * k, u[0] * k],
                outline,
                cut: p.cut,
            });
        }
        let mut r = Read { bytes: BANK, at: 0 };
        ensure!(
            r.take(8)? == b"SOPSTAT1" && r.u()? == 31,
            "Source statue version/count"
        );
        let mut statues = Vec::new();
        statues.try_reserve_exact(31)?;
        let mut total = 0;
        for _ in 0..31 {
            let name_len = r.u()? as usize;
            ensure!(name_len <= 128, "Source statue name");
            let _name = std::str::from_utf8(r.take(name_len)?)?;
            let n = r.u()? as usize;
            let kind = r.u()?;
            let pi = r.u()? as usize;
            let half = [r.d()?, r.d()?];
            let at = [r.d()?, r.d()?];
            ensure!(
                n <= 8000 && n.is_multiple_of(3) && pi < 30 && kind <= 2,
                "Source statue record"
            );
            total += n;
            ensure!(total <= 125148, "Source statue vertex budget");
            let p = &piers[pi];
            let point = if kind == 2 {
                projection.to_local(at[0], at[1])?
            } else {
                let q = projection.to_local(at[0], at[1])?;
                let [a, b] = p.base;
                let len = (b[0] - a[0]).hypot(b[1] - a[1]);
                let u = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
                let l = if kind == 1 { 2.2 } else { half[0] * 2. };
                let along = ((q[0] - a[0]) * u[0] + (q[1] - a[1]) * u[1]).clamp(
                    (l / 2. + 0.3).min(len / 2.),
                    (len - l / 2. - 0.3).max(len / 2.),
                );
                [
                    a[0] + u[0] * along + p.out[0] * 0.35,
                    a[1] + u[1] * along + p.out[1] * 0.35,
                ]
            };
            let facing = if kind == 2 {
                p.out[0].atan2(-p.out[1])
            } else {
                (-p.out[0]).atan2(p.out[1])
            };
            let mut vertices = Vec::new();
            vertices.try_reserve_exact(n)?;
            for _ in 0..n {
                let mut f = [0f32; 9];
                for v in &mut f {
                    *v = r.f()?;
                }
                ensure!(f.iter().all(|v| v.is_finite()), "Source finite template");
                vertices.push(Vertex {
                    position: f[0..3].try_into()?,
                    normal: f[3..6].try_into()?,
                    uv: [0.; 2],
                    color: [f[6], f[7], f[8], 1.],
                });
            }
            statues.push(Template {
                vertices,
                point,
                facing,
                nepomuk: kind == 1,
            });
        }
        ensure!(
            r.at == BANK.len() && total == 125148,
            "complete Source statue bank"
        );
        Ok(Some(Self {
            map: Arc::downgrade(index),
            statues,
            piers,
        }))
    }
    pub fn statue_count(&self) -> usize {
        self.statues.len()
    }
    pub fn template_vertices(&self) -> usize {
        self.statues.iter().map(|s| s.vertices.len()).sum()
    }
    pub fn relevant(&self, bounds: [f64; 4]) -> bool {
        self.statues.iter().any(|s| inside(s.point, bounds))
            || self
                .piers
                .iter()
                .any(|p| p.base.iter().any(|p| inside(*p, bounds)))
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.statues.capacity() * size_of::<Template>()
            + self
                .statues
                .iter()
                .map(|s| s.vertices.capacity() * size_of::<Vertex>())
                .sum::<usize>()
            + self.piers.capacity() * size_of::<Pier>()
            + self
                .piers
                .iter()
                .map(|p| p.outline.capacity() * 16)
                .sum::<usize>()
    }
}
#[derive(Clone)]
pub struct Witness {
    pub ticket: Ticket,
    pub world: Weak<World>,
}
#[derive(Clone, Copy)]
pub struct Group {
    pub part: Part,
    pub kind: u8,
    pub witness: usize,
}
pub struct Prepared {
    identity: ModelIdentity,
    map: Weak<MapIndex>,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub groups: Vec<Group>,
    pub witnesses: Vec<Witness>,
    pub nepomuk: Option<[f64; 3]>,
    pub bronze: Option<Arc<Bronze>>,
}
impl Prepared {
    pub fn identity(&self) -> ModelIdentity {
        self.identity.clone()
    }
    pub fn same_asset(&self, id: &ModelIdentity) -> bool {
        self.identity.same_asset(id)
    }
    pub fn owns(&self, index: &Arc<MapIndex>) -> bool {
        self.map.strong_count() > 0 && self.map.ptr_eq(&Arc::downgrade(index))
    }
    pub fn bind(
        templates: &Templates,
        index: &Arc<MapIndex>,
        worlds: &[(Ticket, Arc<World>)],
        bronze: Option<&Arc<Bronze>>,
    ) -> Result<Self> {
        ensure!(
            templates.owns(index) && worlds.len() <= 49,
            "Source statue map/bounded tile cohort"
        );
        ensure!(
            136000 * size_of::<Vertex>() + 156000 * 4 + 65536 < PREPARATION_BYTES,
            "statue bind preallocation"
        );
        let mut out = Self {
            identity: ModelIdentity(Arc::new(())),
            map: Arc::downgrade(index),
            vertices: Vec::new(),
            indices: Vec::new(),
            groups: Vec::new(),
            witnesses: Vec::new(),
            nepomuk: None,
            bronze: bronze.cloned(),
        };
        if worlds.is_empty() {
            return Ok(out);
        }
        out.vertices.try_reserve_exact(136000)?;
        out.indices.try_reserve_exact(156000)?;
        out.groups.try_reserve_exact(MAX_PARTS)?;
        out.witnesses.try_reserve_exact(worlds.len())?;
        for (ticket, w) in worlds {
            ensure!(
                Arc::ptr_eq(&w.index, index),
                "Source statue actual World map"
            );
            out.witnesses.push(Witness {
                ticket: *ticket,
                world: Arc::downgrade(w),
            });
        }
        for s in &templates.statues {
            let Some((wi, (_, w))) = worlds
                .iter()
                .enumerate()
                .find(|(_, (_, w))| inside(s.point, w.bounds))
            else {
                continue;
            };
            let Some(h) = w.charles_statue_deck(s.point)? else {
                continue;
            };
            let (sn, cs) = s.facing.sin_cos();
            let at = [s.point[0], h, -s.point[1]];
            let mut part = out.begin();
            for v in &s.vertices {
                let mut q = *v;
                let p = v.position.map(f64::from);
                q.position = [
                    (at[0] + cs * p[0] + sn * p[2]) as f32,
                    (h + p[1]) as f32,
                    (at[2] - sn * p[0] + cs * p[2]) as f32,
                ];
                let n = v.normal.map(f64::from);
                q.normal = [
                    (cs * n[0] + sn * n[2]) as f32,
                    n[1] as f32,
                    (-sn * n[0] + cs * n[2]) as f32,
                ];
                out.vertex(q, &mut part);
            }
            out.finish(part, u8::from(s.nepomuk), wi)?;
            if s.nepomuk {
                out.nepomuk = Some(at);
                if let Some(b) = bronze {
                    let base = out.vertices.len() as u32;
                    let mut p = out.begin();
                    for v in &b.vertices {
                        let mut q = *v;
                        let v = q.position.map(f64::from);
                        q.position = [
                            (at[0] + cs * v[0] + sn * v[2]) as f32,
                            (h + v[1]) as f32,
                            (at[2] - sn * v[0] + cs * v[2]) as f32,
                        ];
                        let n = q.normal.map(f64::from);
                        q.normal = [
                            (cs * n[0] + sn * n[2]) as f32,
                            n[1] as f32,
                            (-sn * n[0] + cs * n[2]) as f32,
                        ];
                        for a in 0..3 {
                            p.bounds[0][a] = p.bounds[0][a].min(q.position[a]);
                            p.bounds[1][a] = p.bounds[1][a].max(q.position[a]);
                        }
                        out.vertices.push(q);
                    }
                    for i in &b.indices {
                        out.indices.push(base + i);
                    }
                    out.finish(p, 2, wi)?;
                }
            }
        }
        for p in &templates.piers {
            if !p.cut {
                continue;
            }
            let centre = [
                (p.base[0][0] + p.base[1][0]) / 2.,
                (p.base[0][1] + p.base[1][1]) / 2.,
            ];
            let Some((wi, (_, w))) = worlds
                .iter()
                .enumerate()
                .find(|(_, (_, w))| inside(centre, w.bounds))
            else {
                continue;
            };
            if !templates.statues.iter().any(|s| inside(s.point, w.bounds))
                && !templates
                    .piers
                    .iter()
                    .any(|p| p.base.iter().any(|q| inside(*q, w.bounds)))
            {
                continue;
            }
            let Some(h) =
                w.charles_statue_deck([centre[0] - p.out[0] * 1.5, centre[1] - p.out[1] * 1.5])?
            else {
                continue;
            };
            out.pier(p, h, wi)?;
        }
        ensure!(
            out.vertices.len() <= 136000
                && out.indices.len() <= 156000
                && out.groups.len() <= MAX_PARTS,
            "complete Source statue geometry bound"
        );
        Ok(out)
    }
    fn begin(&self) -> Part {
        Part {
            first: self.indices.len() as u32,
            count: 0,
            bounds: [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]],
        }
    }
    fn vertex(&mut self, v: Vertex, p: &mut Part) {
        for a in 0..3 {
            p.bounds[0][a] = p.bounds[0][a].min(v.position[a]);
            p.bounds[1][a] = p.bounds[1][a].max(v.position[a]);
        }
        self.indices.push(self.vertices.len() as u32);
        self.vertices.push(v);
    }
    fn finish(&mut self, mut p: Part, kind: u8, witness: usize) -> Result<()> {
        p.count = self.indices.len() as u32 - p.first;
        ensure!(self.groups.len() < MAX_PARTS, "Source statue group bound");
        self.groups.push(Group {
            part: p,
            kind,
            witness,
        });
        Ok(())
    }
    fn pier(&mut self, p: &Pier, h: f64, wi: usize) -> Result<()> {
        let mut state = 7u32;
        let mut random = || {
            state = state.wrapping_add(0x6d2b79f5);
            let mut t = state;
            t = (t ^ (t >> 15)).wrapping_mul(t | 1);
            t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
            f64::from(t ^ (t >> 14)) / 4294967296.
        };
        let [a, b] = p.base;
        let reach = p
            .outline
            .iter()
            .map(|q| (q[0] - a[0]) * p.out[0] + (q[1] - a[1]) * p.out[1])
            .fold(1f64, f64::max);
        let inner = [
            a,
            b,
            [b[0] - p.out[0] * 5.6, b[1] - p.out[1] * 5.6],
            [a[0] - p.out[0] * 5.6, a[1] - p.out[1] * 5.6],
        ];
        let mut part = self.begin();
        for (ring, is_cap, color) in [
            (&p.outline[..], true, [0x8a, 0x82, 0x6f]),
            (&inner[..], false, [0x6f, 0x66, 0x56]),
        ] {
            let mut ring = ring.to_vec();
            let area = ring
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    let b = ring[(i + 1) % ring.len()];
                    a[0] * b[1] - b[0] * a[1]
                })
                .sum::<f64>();
            if area < 0. {
                ring.reverse();
            }
            let flat: Vec<f64> = ring.iter().flatten().copied().collect();
            let tris = earcutr::earcut(&flat, &[], 2)
                .map_err(|e| anyhow::anyhow!("Source pier triangulation {e:?}"))?;
            let height = |q: [f64; 2]| {
                if is_cap {
                    h - 4.3
                        - 1.1
                            * (((q[0] - a[0]) * p.out[0] + (q[1] - a[1]) * p.out[1]) / reach)
                                .clamp(0., 1.)
                } else {
                    h - 1.25
                }
            };
            let point = |q: [f64; 2], y: f64| [q[0] as f32, y as f32, -q[1] as f32];
            let scale = 0.94 + random() * 0.12;
            let rgb = color.map(|v| {
                let c = f64::from(v) / 255.;
                (if c < 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }) * scale
            });
            let mut triangle = |t: [[f32; 3]; 3]| {
                let u = glam::Vec3::from_array(t[1]) - glam::Vec3::from_array(t[0]);
                let v = glam::Vec3::from_array(t[2]) - glam::Vec3::from_array(t[0]);
                let n = u.cross(v).normalize_or_zero().to_array();
                let light = 0.82 + 0.38 * f64::from(n[1].max(0.));
                for position in t {
                    self.vertex(
                        Vertex {
                            position,
                            normal: n,
                            uv: [0.; 2],
                            color: [
                                (rgb[0] * light) as f32,
                                (rgb[1] * light) as f32,
                                (rgb[2] * light) as f32,
                                1.,
                            ],
                        },
                        &mut part,
                    );
                }
            };
            for t in tris.as_chunks::<3>().0 {
                triangle(t.map(|i| point(ring[i], height(ring[i]))));
            }
            for i in 0..ring.len() {
                let u = ring[i];
                let v = ring[(i + 1) % ring.len()];
                triangle([point(u, height(u)), point(u, h - 16.), point(v, h - 16.)]);
                triangle([point(u, height(u)), point(v, h - 16.), point(v, height(v))]);
            }
        }
        self.finish(part, 3, wi)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.vertices.capacity() * size_of::<Vertex>()
            + self.indices.capacity() * 4
            + self.groups.capacity() * size_of::<Group>()
            + self.witnesses.capacity() * size_of::<Witness>()
            + 2 * size_of::<usize>()
    }
    pub fn gpu_bytes(&self) -> usize {
        self.vertices.len() * size_of::<Vertex>()
            + self.indices.len() * 4
            + 64
            + if self.bronze.is_some() { 5941928 } else { 8 }
    }
}
pub struct Bronze {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub jpeg: Vec<u8>,
    pub metal: Vec<u8>,
}
impl Bronze {
    pub fn prepare(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() == 660568 && asset_hash::sha256(bytes) == BRONZE_SHA,
            "authentic Nepomuk asset"
        );
        ensure!(
            bytes.len() * 16 + 8306 * size_of::<Vertex>() + 25980 * 4 + 65536 < PREPARATION_BYTES,
            "Nepomuk decode before-allocation bound"
        );
        let g = gltf::Gltf::from_slice(bytes)?;
        ensure!(
            g.nodes().count() == 1
                && g.meshes().count() == 1
                && g.images().count() == 2
                && g.materials().count() == 1,
            "complete Nepomuk source"
        );
        let bin = g.blob.as_deref().context("Nepomuk embedded bin")?;
        let node = g.nodes().next().unwrap();
        ensure!(
            node.transform().matrix() == glam::Mat4::IDENTITY.to_cols_array_2d(),
            "Nepomuk rigid node"
        );
        let mesh = node.mesh().context("Nepomuk mesh")?;
        ensure!(
            mesh.primitives().count() == 1,
            "Nepomuk single genuine material"
        );
        let p = mesh.primitives().next().unwrap();
        let m = p.material();
        let mat = m.pbr_metallic_roughness();
        ensure!(
            m.double_sided()
                && mat.metallic_factor() == 1.
                && mat.roughness_factor() == 1.
                && mat.base_color_factor() == [1.; 4]
                && mat
                    .base_color_texture()
                    .is_some_and(|t| t.texture().source().index() == 0)
                && mat
                    .metallic_roughness_texture()
                    .is_some_and(|t| t.texture().source().index() == 1),
            "Nepomuk original textured metal/roughness"
        );
        let r = p.reader(|b| (b.index() == 0).then_some(bin));
        let pos = r.read_positions().context("Nepomuk positions")?;
        let normal = r.read_normals().context("Nepomuk normals")?;
        let uv = r.read_tex_coords(0).context("Nepomuk UV")?.into_f32();
        ensure!(
            pos.len() == 8306 && normal.len() == 8306 && uv.len() == 8306,
            "Nepomuk vertex domain"
        );
        let mut vertices = Vec::new();
        vertices.try_reserve_exact(8306)?;
        for ((position, normal), uv) in pos.zip(normal).zip(uv) {
            ensure!(
                position
                    .iter()
                    .chain(&normal)
                    .chain(&uv)
                    .all(|v| v.is_finite()),
                "Nepomuk finite vertices"
            );
            vertices.push(Vertex {
                position,
                normal,
                uv,
                color: [1.; 4],
            });
        }
        let mut indices = Vec::new();
        indices.try_reserve_exact(25980)?;
        for i in r.read_indices().context("Nepomuk indices")?.into_u32() {
            ensure!(i < 8306, "Nepomuk index");
            indices.push(i);
        }
        ensure!(indices.len() == 25980, "Nepomuk complete triangles");
        let image = |at: usize, mime: &str| -> Result<Vec<u8>> {
            let i = g.images().nth(at).unwrap();
            let gltf::image::Source::View { view, mime_type } = i.source() else {
                anyhow::bail!("Nepomuk embedded image")
            };
            ensure!(mime_type == mime, "Nepomuk source image encoding");
            Ok(bin
                .get(view.offset()..view.offset() + view.length())
                .context("Nepomuk image range")?
                .to_vec())
        };
        Ok(Self {
            vertices,
            indices,
            jpeg: image(0, "image/jpeg")?,
            metal: image(1, "image/png")?,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.vertices.capacity() * size_of::<Vertex>()
            + self.indices.capacity() * 4
            + self.jpeg.capacity()
            + self.metal.capacity()
            + 2 * size_of::<usize>()
    }
}
const BRONZE_SHA: [u8; 32] = [
    0x3b, 0x2e, 0x02, 0xf6, 0x9f, 0x77, 0x3a, 0x81, 0xe5, 0x37, 0x8e, 0xcf, 0xb9, 0x9f, 0x88, 0x78,
    0x48, 0x92, 0x11, 0x51, 0x2d, 0xc9, 0x45, 0xe9, 0xbd, 0xad, 0x53, 0xaa, 0x8c, 0x8a, 0x2b, 0xe2,
];
