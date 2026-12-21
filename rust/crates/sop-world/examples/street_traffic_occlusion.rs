//! Offline contact shading for the native fitted cars. Rebuild with
//! cargo run --release -p sop-world --example street_traffic_occlusion.
use anyhow::{Result, ensure};
use glam::Vec3;
use serde::Deserialize;
use sop_world::{asset_hash::sha256, models::near_traffic::NearTrafficVertex as Vertex};
use std::{fs, io::Read, path::Path};

const REACH: f32 = 0.23;
const RAYS: usize = 48;

#[derive(Clone, Copy)]
struct Triangle {
    a: Vec3,
    ab: Vec3,
    ac: Vec3,
}

impl Triangle {
    fn hit(self, origin: Vec3, ray: Vec3) -> f32 {
        let p = ray.cross(self.ac);
        let det = self.ab.dot(p);
        if det.abs() < 1e-10 {
            return REACH;
        }
        let delta = origin - self.a;
        let u = p.dot(delta) / det;
        if !(0. ..=1.).contains(&u) {
            return REACH;
        }
        let q = delta.cross(self.ab);
        let v = ray.dot(q) / det;
        let t = self.ac.dot(q) / det;
        if v >= 0. && u + v <= 1. && t > 0. {
            t
        } else {
            REACH
        }
    }
}

struct Tree {
    lo: Vec3,
    hi: Vec3,
    children: Option<Box<[Tree; 2]>>,
    faces: Vec<Triangle>,
}

impl Tree {
    fn build(faces: &mut [Triangle]) -> Self {
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = -lo;
        for &Triangle { a, ab, ac } in faces.iter() {
            lo = lo.min(a).min(a + ab).min(a + ac);
            hi = hi.max(a).max(a + ab).max(a + ac);
        }
        if faces.len() <= 8 {
            return Self {
                lo,
                hi,
                children: None,
                faces: faces.to_vec(),
            };
        }
        let axis = (hi - lo).max_position();
        let center = |t: &Triangle| (3. * t.a + t.ab + t.ac)[axis];
        let mid = faces.len() / 2;
        faces.select_nth_unstable_by(mid, |a, b| center(a).total_cmp(&center(b)));
        let (left, right) = faces.split_at_mut(mid);
        let children = Some(Box::new([Self::build(left), Self::build(right)]));
        Self {
            lo,
            hi,
            children,
            faces: Vec::new(),
        }
    }

    fn trace(&self, origin: Vec3, ray: Vec3, inv: Vec3, mut best: f32) -> f32 {
        let a = (self.lo - origin) * inv;
        let b = (self.hi - origin) * inv;
        if a.min(b).max_element().max(0.) > a.max(b).min_element().min(best) {
            return best;
        }
        if let Some(children) = &self.children {
            for child in children.iter() {
                best = child.trace(origin, ray, inv, best);
            }
        } else {
            for &triangle in &self.faces {
                best = best.min(triangle.hit(origin, ray));
            }
        }
        best
    }

    fn light(&self, vertex: Vertex, rays: &[Vec3; RAYS]) -> u8 {
        let normal = Vec3::from_array(vertex.normal).normalize_or_zero();
        if normal == Vec3::ZERO {
            return 255;
        }
        let (x, y) = normal.any_orthonormal_pair();
        let origin = Vec3::from_array(vertex.position) + normal * 0.002;
        let mut occlusion = 0.;
        for d in rays {
            let ray = x * d.x + y * d.y + normal * d.z;
            let t = self.trace(origin, ray, ray.recip(), REACH);
            occlusion += (1. - t / REACH).powf(1.4);
        }
        (255. * (1. - 0.60 * occlusion / RAYS as f32)).round() as u8
    }
}

// The shell and doors already have Blender's baked _CAVITY light. Complete
// the same 23 cm falloff on the procedural wheels and cabin only. Keep the
// stationary caliper's shadow off the rotating brake disc.
fn part(v: Vertex) -> usize {
    let tag = v.hinge[2];
    if tag < -1. {
        2
    } else if tag < 0. {
        1
    } else {
        0
    }
}

fn bake(vertices: &[Vertex], solid: &[u32]) -> Vec<u8> {
    // Cosine-weighted hemisphere, evenly spaced in projected disc area.
    let rays = std::array::from_fn(|i| {
        let r2 = (i as f32 + 0.5) / RAYS as f32;
        let (sin, cos) = (i as f32 * 2.3999631).sin_cos();
        Vec3::new(r2.sqrt() * cos, r2.sqrt() * sin, (1. - r2).sqrt())
    });
    let mut groups: [Vec<Triangle>; 3] = Default::default();
    for tri in solid.as_chunks::<3>().0 {
        let [a, b, c] = tri.map(|i| Vec3::from_array(vertices[i as usize].position));
        groups[part(vertices[tri[0] as usize])].push(Triangle {
            a,
            ab: b - a,
            ac: c - a,
        });
    }
    let scene = groups.map(|mut faces| Tree::build(&mut faces));
    vertices
        .iter()
        .filter(|v| v.hinge[2] < 0. || v.hinge[2] == 13.)
        .map(|&v| scene[part(v)].light(v, &rays))
        .collect()
}

#[derive(Deserialize)]
struct Packet {
    bodies: Vec<Body>,
}
#[derive(Deserialize)]
struct Body {
    class: String,
    vertex_offset: usize,
    index_offset: usize,
    groups: Vec<Group>,
}
#[derive(Deserialize)]
struct Group {
    material: u32,
    start: usize,
    count: usize,
}

fn main() -> Result<()> {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let mut output = Vec::new();
    for name in ["road", "extra", "patrol"] {
        let file = fs::File::open(assets.join(format!("street-{name}-v1.bin.gz")))?;
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(file).read_to_end(&mut raw)?;
        ensure!(
            raw.starts_with(b"SOPFORM1"),
            "expected a street form packet"
        );
        let offset = 64 + u32::from_le_bytes(raw[12..16].try_into()?) as usize;
        let packet: Packet = serde_json::from_slice(&raw[64..offset])?;
        let data = &raw[offset..];
        let mut light = Vec::new();
        for body in packet.bodies {
            let vertices: Vec<Vertex> = data[body.vertex_offset..body.index_offset]
                .chunks_exact(size_of::<Vertex>())
                .map(bytemuck::pod_read_unaligned)
                .collect();
            let solid = &body.groups[0];
            ensure!(
                solid.material == 0 && solid.start == 0,
                "opaque group moved"
            );
            let indices: Vec<u32> = data[body.index_offset..][..solid.count * 4]
                .chunks_exact(4)
                .map(|x| u32::from_le_bytes(x.try_into().unwrap()))
                .collect();
            println!("{name}/{}: {} vertices", body.class, vertices.len());
            light.extend(bake(&vertices, &indices));
        }
        output.extend(sha256(&raw));
        output.extend(u32::try_from(light.len())?.to_le_bytes());
        output.extend(light);
    }
    fs::write(assets.join("street-occlusion-v1.bin"), output)?;
    Ok(())
}
