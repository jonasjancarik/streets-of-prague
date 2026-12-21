//! Distant and overhead bodies cut down from the close street models by
//! `assets/cars/far_bodies.mjs`, so a car keeps its shape when it changes model.
//! Tags of 16 and up number the optional parts of `near_traffic/kit.rs` that still show.
//! The closed underside of the original body stays (see `super::underside`).
use super::{Body, CLASSES, OLDER, TrafficVertex};
use crate::asset_hash::sha256;
use anyhow::{Context, Result, ensure};
use sop_core::vehicle::FourWheelClass;
use std::io::Read;

const SIZE: usize = 863754;
const DIGEST: &str = "a576d8968cf7d48f4cf24290d5e872a9962024557f3d73f8ff1a88060c82292c";
const VERTEX: usize = 14;
const UNDERSIDE: (usize, usize) = (24, 36);

fn take<'a>(data: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    let (head, rest) = data.split_at_checked(n).context("short far car bodies")?;
    *data = rest;
    Ok(head)
}

fn vertex(b: &[u8]) -> TrafficVertex {
    let short = |i: usize| f32::from(i16::from_le_bytes([b[i], b[i + 1]])) / 4096.;
    let normal = glam::Vec3::new(b[6] as i8 as f32, b[7] as i8 as f32, b[8] as i8 as f32);
    TrafficVertex {
        position: [short(0), short(2), short(4)],
        normal: normal.normalize_or(glam::Vec3::Y).to_array(),
        color: [b[9], b[10], b[11]].map(|c| (f32::from(c) / 255.).powi(2)),
        painted: f32::from(b[12]),
    }
}

fn shape(data: &mut &[u8]) -> Result<(Vec<TrafficVertex>, Vec<u32>)> {
    let head = take(data, 8)?;
    let count = |i: usize| u32::from_le_bytes(head[i..i + 4].try_into().unwrap()) as usize;
    let (n, m) = (count(0), count(4));
    ensure!(n > 0 && n <= 65536 && m > 0 && m.is_multiple_of(3), "far car body size");
    let vertices: Vec<_> = take(data, n * VERTEX)?.chunks_exact(VERTEX).map(vertex).collect();
    ensure!(
        vertices.iter().all(|v| matches!(v.painted, 0. | 1. | 2. | 4. | 6. | 8.)
                || (v.painted % 16. == 0. && v.painted <= 96.)),
        "far car body tags"
    );
    let indices: Vec<_> = take(data, m * 2)?
        .chunks_exact(2)
        .map(|i| u32::from(u16::from_le_bytes([i[0], i[1]])))
        .collect();
    ensure!(indices.iter().all(|&i| (i as usize) < n), "far car body index");
    Ok((vertices, indices))
}

/// Keep each class's place in the bank, and its headlamps, and give it the new shape.
pub(super) fn install(bodies: &mut [Body]) -> Result<()> {
    let mut raw = Vec::new();
    raw.try_reserve_exact(SIZE + 1)?;
    flate2::read::GzDecoder::new(
        &include_bytes!("../../../../../assets/traffic-far-v1.bin.gz")[..],
    )
    .take(SIZE as u64 + 1)
    .read_to_end(&mut raw)?;
    let hex: String = sha256(&raw).iter().map(|b| format!("{b:02x}")).collect();
    ensure!(raw.len() == SIZE && hex == DIGEST, "far car body identity");
    let mut data = raw.strip_prefix(b"SOPFAR01").context("far car body format")?;
    for (body, class) in bodies.iter_mut().zip(CLASSES) {
        ensure!(body.class == class, "far car body order");
        let (mut vertices, mut indices) = shape(&mut data)?;
        let (under, under_indices) = if class == FourWheelClass::Coupe { (0, 0) } else { UNDERSIDE };
        let (old, old_indices) = (body.vertices.len() - under, body.indices.len() - under_indices);
        let n = vertices.len() as u32;
        vertices.extend_from_slice(&body.vertices[old..]);
        indices.extend(body.indices[old_indices..].iter().map(|i| i - old as u32 + n));
        body.vertices = vertices;
        body.indices = indices;
    }
    // The hatch and the estate of about 2000 share the later ones' buffers and undersides.
    for class in OLDER {
        let body = bodies.iter_mut().find(|b| b.class == class).context("older far body")?;
        let (vertices, indices) = shape(&mut data)?;
        let (start, first) = (body.indices.len(), body.vertices.len() as u32);
        body.vertices.extend(vertices);
        body.indices.extend(indices.into_iter().map(|i| i + first));
        body.indices.extend_from_within(start - UNDERSIDE.1..start);
        body.old = start as u32..body.indices.len() as u32;
    }
    for body in bodies {
        body.vertices.shrink_to_fit();
        body.indices.shrink_to_fit();
        body.bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        for v in &body.vertices {
            for a in 0..3 {
                body.bounds[0][a] = body.bounds[0][a].min(v.position[a]);
                body.bounds[1][a] = body.bounds[1][a].max(v.position[a]);
            }
        }
    }
    ensure!(data.is_empty(), "far car body leftovers");
    Ok(())
}
