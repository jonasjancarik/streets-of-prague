//! CPU-only, fresh-directory export for the source GPU oracle. Not wall readiness.
use anyhow::{Context, Result, ensure};
use flate2::read::GzDecoder;
use serde::Deserialize;
use serde_json::json;
use sop_world::Vertex;
use std::{collections::BTreeMap, fs, io::Read, path::PathBuf};
#[path = "../src/building_stone.rs"]
#[allow(dead_code)] // Standalone inclusion; remaining public CPU handoff APIs have dedicated tests.
mod building_stone;
use building_stone::{FacadeInput, Limits, SourceIdentity};
const NAMES: [&str; 12] = [
    "position",
    "normal",
    "color",
    "facade",
    "sky",
    "detail",
    "footShade",
    "steps",
    "plateMounts",
    "plaqueMounts",
    "doorPlates",
    "boards",
];
#[derive(Deserialize)]
struct Fixture {
    browser: String,
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    groups: Vec<Option<BTreeMap<String, Vec<u32>>>>,
}
fn main() -> Result<()> {
    ensure!(
        cfg!(target_endian = "little"),
        "reference export is explicitly little endian"
    );
    let out = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .context("NEW output directory required")?,
    );
    ensure!(!out.exists(), "output exists; preserve prior evidence");
    let bytes = include_bytes!("../../../tests/fixtures/building-stone.json.gz");
    let mut decoder = GzDecoder::new(&bytes[..]).take(64 * 1024 * 1024);
    // Streaming typed JSON avoids a 33 MiB inflated JSON/String/Value overlap.
    // Unknown original producer inputs are skipped, not retained or fabricated.
    let fixture: Fixture = serde_json::from_reader(&mut decoder)?;
    ensure!(
        fixture.browser == "158.0.8127.89" && fixture.cases.len() == 20,
        "canonical corpus changed"
    );
    fs::create_dir_all(&out)?;
    let mut manifest = Vec::new();
    let mut total = 0;
    for (c, case) in fixture.cases.iter().enumerate() {
        for (g, group) in case.groups.iter().enumerate() {
            let Some(group) = group else { continue };
            ensure!(group.len() == 12, "unknown or missing source field");
            let f: [&[f32]; 12] = std::array::from_fn(|i| bytemuck::cast_slice(&group[NAMES[i]]));
            let input = FacadeInput {
                position: f[0],
                normal: f[1],
                color: f[2],
                facade: f[3],
                sky: f[4],
                detail: f[5],
                foot_shade: f[6],
                steps: f[7],
                plate_mounts: f[8],
                plaque_mounts: f[9],
                door_plates: f[10],
                boards: f[11],
            };
            let prepared = building_stone::prepare(
                input,
                SourceIdentity {
                    key: (c * 4 + g) as u64,
                    generation: 1,
                },
                Limits::default(),
            )?;
            let stem = format!("wall-{c:02}-{g}");
            let mut raw = Vec::with_capacity(64 + f.iter().map(|x| x.len() * 4).sum::<usize>());
            raw.extend_from_slice(b"SOPWALL1");
            raw.extend_from_slice(&1u32.to_le_bytes());
            raw.extend_from_slice(&12u32.to_le_bytes());
            for a in f {
                raw.extend_from_slice(&u32::try_from(a.len())?.to_le_bytes());
            }
            for a in f {
                raw.extend_from_slice(bytemuck::cast_slice(a));
            }
            fs::write(out.join(format!("{stem}.packet")), &raw)?;
            let stone = prepared.stone();
            fs::write(
                out.join(format!("{stem}.v44")),
                bytemuck::cast_slice(stone.vertices()),
            )?;
            fs::write(
                out.join(format!("{stem}.a36")),
                bytemuck::cast_slice(stone.attributes()),
            )?;
            fs::write(
                out.join(format!("{stem}.indices")),
                bytemuck::cast_slice(stone.indices()),
            )?;
            // All complete packet fields and all 17 families survive this handoff.
            let a = prepared.accounting();
            manifest.push(json!({"stem":stem,"case":c,"group":g,"name":case.name,"vertices":f[4].len(),"stone_vertices":stone.vertices().len(),"stone_indices":stone.indices().len(),"triangle_counts":prepared.triangle_counts(),"preparation":{"borrowed_bytes":a.borrowed_bytes,"retained_bytes":a.retained_bytes,"peak_bytes":a.peak_bytes,"work":a.work},"packet_bytes":raw.len(),"source_identity":{"key":prepared.identity().key,"generation":1}}));
            total += f[4].len();
        }
    }
    ensure!(total == 181_014, "complete source vertex count changed");
    fs::write(
        out.join("manifest.json"),
        serde_json::to_vec_pretty(
            &json!({"version":1,"endian":"little","vertex_stride":44,"attribute_stride":36,"complete_vertices":total,"walls":manifest,"qualification":"CPU export only; complete wall retained. Stone families 2..4 do not admit replacement of any complete facade. No GPU/material/whole-wall readiness."}),
        )?,
    )?;
    println!(
        "Exported {total} complete source vertices to {}",
        out.display()
    );
    Ok(())
}
