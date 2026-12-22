//! The native game's own Tatra T3R.P, in place of the T3 in the shared tram bank. Made by
//! assets/trams/t3.mjs. Both cars of a set share one copy of its vertices, so the larger
//! model fits the same graphics memory. Labels, layout, doors and draw order don't change.
use super::{Metadata, Vertex};
use crate::asset_hash::sha256;
use anyhow::{Context, Result, ensure};
use std::io::Read;

const PACKED: &[u8] = include_bytes!("../../../../../assets/tram-t3-v1.bin.gz");
const SHA: &str = "8b6967c56a3caa7cc2e91f8c97e22a52a1807fd0c5c75826019aeb1d28d66e21";
/// Far model, near body, glass, front, side and rear boards, numbers: vertices of each.
const PARTS: usize = 7;
pub const VERTICES: usize = 153600;
const BYTES: usize = 64 + VERTICES * 60;
const T3: usize = 1;

fn read() -> Result<Vec<u8>> {
    let mut raw = Vec::new();
    raw.try_reserve_exact(BYTES + 1)?;
    flate2::read::GzDecoder::new(PACKED).take((BYTES + 1) as u64).read_to_end(&mut raw)?;
    ensure!(
        raw.len() == BYTES && &raw[..8] == b"SOPT3RP1" && super::hex(sha256(&raw)) == SHA,
        "street T3 model identity"
    );
    Ok(raw)
}

/// Leaves every other tram's vertices as they are and closes the gap the old T3 left.
pub(super) fn install(old: Vec<Vertex>, metadata: &mut Metadata) -> Result<Vec<Vertex>> {
    let raw = read()?;
    let word = |o: usize| <[u8; 4]>::try_from(&raw[o..o + 4]).unwrap();
    let counts: [usize; PARTS] = std::array::from_fn(|i| u32::from_le_bytes(word(8 + 4 * i)) as usize);
    ensure!(
        counts.iter().all(|n| *n > 0 && n % 3 == 0) && counts.iter().sum::<usize>() == VERTICES,
        "street T3 part sizes"
    );
    let headlamp: [f64; 3] = std::array::from_fn(|i| f64::from(f32::from_le_bytes(word(36 + 4 * i))));
    let [compact, body, glass, front, side, numbers, back] = std::array::from_fn(|i| i);
    let sections = &mut metadata.kinds[T3].sections;
    ensure!(sections.len() == 2, "street T3 has two cars");
    // The bank keeps a leading car's boards as front, side and a trailing one's as front, rear, side.
    let mut parts = vec![None; metadata.draws.len()];
    for s in sections.iter() {
        let boards: &[usize] = match s.displays.len() {
            2 => &[front, side],
            3 => &[front, back, side],
            _ => anyhow::bail!("street T3 destination boards"),
        };
        let draws = [(s.compact, compact), (s.body, body), (s.glass, glass)];
        for (draw, part) in draws.into_iter()
            .chain(s.displays.iter().copied().zip(boards.iter().copied()))
            .chain(s.numbers.map(|d| (d, numbers)))
        {
            ensure!(parts[draw].replace(part).is_none(), "street T3 draw used twice");
        }
    }
    sections[0].headlamp = Some(headlamp);
    let replaced: usize = metadata.draws.iter().zip(&parts).filter(|(_, p)| p.is_some()).map(|(d, _)| d.count as usize).sum();
    let mut vertices = Vec::new();
    vertices
        .try_reserve_exact(old.len() - replaced + VERTICES)
        .context("street T3 vertices")?;
    for (d, part) in metadata.draws.iter_mut().zip(&parts) {
        if part.is_none() {
            let from = d.first as usize;
            d.first = vertices.len() as u32;
            vertices.extend_from_slice(&old[from..from + d.count as usize]);
        }
    }
    let first = vertices.len();
    for row in raw[64..].as_chunks::<60>().0 {
        let a: [f32; 15] = std::array::from_fn(|i| f32::from_le_bytes(row[i * 4..i * 4 + 4].try_into().unwrap()));
        ensure!(a.into_iter().all(f32::is_finite), "street T3 finite vertex");
        vertices.push(bytemuck::cast(a));
    }
    for (d, part) in metadata.draws.iter_mut().zip(&parts) {
        let Some(part) = *part else { continue };
        let start = first + counts[..part].iter().sum::<usize>();
        d.first = start as u32;
        d.count = counts[part] as u32;
        d.bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        for v in &vertices[start..start + counts[part]] {
            for k in 0..3 {
                d.bounds[0][k] = d.bounds[0][k].min(f64::from(v.position[k]));
                d.bounds[1][k] = d.bounds[1][k].max(f64::from(v.position[k]));
            }
        }
    }
    Ok(vertices)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The largest bank the renderer takes: 64 MiB with 184 labels and every pose.
    #[test]
    fn the_street_t3_fits_the_tram_memory_and_stands_on_the_rails() {
        let raw = read().unwrap();
        let counts: [usize; PARTS] = std::array::from_fn(|i| u32::from_le_bytes(raw[8 + 4 * i..12 + 4 * i].try_into().unwrap()) as usize);
        let rows: Vec<[f32; 15]> = raw[64..].as_chunks::<60>().0.iter()
            .map(|r| std::array::from_fn(|i| f32::from_le_bytes(r[i * 4..i * 4 + 4].try_into().unwrap()))).collect();
        const OLD_T3: usize = 92_496;
        let vertices = super::super::VERTICES - OLD_T3 + VERTICES;
        assert!(vertices * 60 + 31_641_376 + 1_357_824 <= 64 * 1024 * 1024, "{vertices}");
        let (compact, body) = rows.split_at(counts[0]);
        let body = &body[..counts[1]];
        for (name, part) in [("far", compact), ("near", body)] {
            let low = part.iter().map(|r| r[1]).fold(f32::MAX, f32::min);
            let high = part.iter().map(|r| r[1]).fold(f32::MIN, f32::max);
            let long = part.iter().map(|r| r[0].abs()).fold(0., f32::max);
            // Flanges run in the groove of the rail; the shoe touches the 5.6 m wire.
            assert!((-0.03..0.02).contains(&low) && (5.55..=5.601).contains(&high) && long <= 7.56, "{name} {low} {high} {long}");
            assert!(part.iter().all(|r| (r[3] * r[3] + r[4] * r[4] + r[5] * r[5] - 1.).abs() < 0.05), "{name} normals");
            assert!(part.iter().all(|r| (0. ..=12.).contains(&r[13]) && r[13].fract() == 0. && (0. ..=1.).contains(&r[14])), "{name} material");
        }
        // Only door leaves move, and only on the right, where the platforms are.
        assert!(compact.iter().all(|r| r[9..12] == [0.; 3]));
        assert!(body.iter().filter(|r| r[9..12] != [0.; 3]).all(|r| r[2] > 0.8));
        assert!(body.iter().filter(|r| r[9..12] != [0.; 3]).count() > 3_000);
    }
}
