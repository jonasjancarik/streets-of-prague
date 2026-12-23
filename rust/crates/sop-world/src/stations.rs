//! Native station fixtures from scripts/rust-generate-stations.mjs.
//! Keep mesh reads local to the streaming worker and the exact survey.
use crate::{Mesh, Vertex, bounded::World};
use anyhow::{Result, ensure};
use std::{
    io::{BufReader, Read},
    sync::LazyLock,
};

const BUILT: [&str; 2] = ["2026-12-19T13:53:33Z", "2026-12-23T14:47:00Z"];
/// The map edition whose grades and fixtures fit this world, if any does.
fn edition(w: &World) -> Option<usize> {
    let e = BUILT.iter().position(|b| w.index.built == *b)?;
    (w.index.area == "praha"
        && w.index.tile == 250.
        && w.index.origin == [17313.84, 13069.33]
        && w.index.reference() == 180.)
        .then_some(e)
}

#[derive(serde::Deserialize)]
struct Grades {
    tiles: std::collections::BTreeMap<String, Vec<(i32, Vec<[f64; 3]>)>>,
}
static GRADES: [LazyLock<Grades>; 2] = [
    LazyLock::new(|| read_grades(include_str!("../../../../src/map/railGrades.json"))),
    LazyLock::new(|| read_grades(include_str!("../../../assets/rail-grades-dec23.json"))),
];
fn read_grades(text: &str) -> Grades {
    serde_json::from_str(text).expect("embedded rail grade data")
}

pub(crate) fn grade(w: &World) -> impl Fn(f64, f64) -> f64 + '_ {
    let t = &w.tiles[0].metadata;
    let runs = edition(w).and_then(|e| GRADES[e].tiles.get(&format!("{}_{}", t.i, t.j)));
    move |x, y| {
        let mut h = w.deck_terrain(x, y);
        let mut best = 0.1 * 0.1;
        if let Some(lines) = runs {
            for (level, line) in lines {
                if *level != 0 {
                    continue;
                }
                for pair in line.windows(2) {
                    let [u, v, z] = pair[0];
                    let [a, b, g] = pair[1];
                    let (dx, dy) = (a - u, b - v);
                    let d = dx * dx + dy * dy;
                    let f = if d > 0. {
                        (((x - u) * dx + (y - v) * dy) / d).clamp(0., 1.)
                    } else {
                        0.
                    };
                    let dist = (x - u - dx * f).powi(2) + (y - v - dy * f).powi(2);
                    if dist < best {
                        best = dist;
                        h = z + (g - z) * f - w.index.reference();
                    }
                }
            }
        }
        h
    }
}

#[cfg(not(target_arch = "wasm32"))]
static INDEX: [LazyLock<Vec<[usize; 7]>>; 2] = [
    LazyLock::new(|| read_index(include_str!("../../../assets/stations-dec19.json"))),
    LazyLock::new(|| read_index(include_str!("../../../assets/stations-dec23.json"))),
];
#[cfg(not(target_arch = "wasm32"))]
fn read_index(text: &str) -> Vec<[usize; 7]> {
    serde_json::from_str(text).expect("station packet index")
}
#[cfg(not(target_arch = "wasm32"))]
const DATA: [&[u8]; 2] = [
    include_bytes!("../../../assets/stations-dec19.bin"),
    include_bytes!("../../../assets/stations-dec23.bin"),
];

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn prepare(
    w: &World,
    available: usize,
    cancel: Option<&dyn Fn() -> bool>,
) -> Result<Option<Mesh>> {
    let Some(edition) = edition(w) else {
        return Ok(None);
    };
    let tile = &w.tiles[0].metadata;
    let Some(&[_, _, offset, len, floor, solid, glass]) = INDEX[edition]
        .iter()
        .find(|r| r[0] as i32 == tile.i && r[1] as i32 == tile.j)
    else {
        return Ok(None);
    };
    let n = floor + solid + glass;
    ensure!(
        n <= 300_000 && n % 3 == 0 && n * size_of::<Vertex>() + 256 * 1024 <= available,
        "station mesh budget"
    );
    let mut input = BufReader::new(flate2::read::GzDecoder::new(&DATA[edition][offset..offset + len]));
    let mut mesh = Mesh::default();
    mesh.vertices.try_reserve_exact(n)?;
    for i in 0..n {
        if i % 1024 == 0 {
            ensure!(!cancel.is_some_and(|c| c()), "station cancelled");
        }
        let mut bytes = [0u8; 36];
        input.read_exact(&mut bytes)?;
        let [x, y, z, a, b, c, r, g, h] = std::array::from_fn(|j| {
            f32::from_le_bytes(bytes[j * 4..j * 4 + 4].try_into().unwrap())
        });
        mesh.vertices.push(Vertex {
            position: [x, y, z],
            normal: [a, b, c],
            color: [r, g, h],
            uv: [0.; 2],
        });
    }
    ensure!(input.read(&mut [0])? == 0, "station data length");
    mesh.double_sided.push(0..n);
    if glass > 0 {
        crate::render_roles::mark(&mut mesh, crate::render_roles::Role::StationGlass)?;
        mesh.render_roles[0].vertices.start = floor + solid;
    }
    Ok(Some(mesh))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn station_packets_match_the_map_and_worker_limit() {
    for (e, grades) in [(0, 101), (1, 99)] {
        let mut end = 0;
        for &[_, _, offset, len, a, b, c] in INDEX[e].iter() {
            assert_eq!(offset, end);
            assert!(a + b + c <= 300_000);
            assert_eq!(a % 3 + b % 3 + c % 3, 0);
            end = offset + len;
            let mut reader = flate2::read::GzDecoder::new(&DATA[e][offset..end]);
            assert_eq!(
                std::io::copy(&mut reader, &mut std::io::sink()).unwrap() as usize,
                (a + b + c) * 36
            );
        }
        assert_eq!(end, DATA[e].len());
        assert_eq!(GRADES[e].tiles.len(), grades);
    }
}
