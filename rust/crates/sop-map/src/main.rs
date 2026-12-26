//! Offline map producers. The two line-oriented workers keep the pipeline's
//! existing tile ordering and never publish partial tiles.
use anyhow::{Context, Result, bail, ensure};
use flate2::{
    Compression,
    write::{GzEncoder, ZlibEncoder},
};
use serde::de::DeserializeOwned;
use serde_json::{Value as V, json};
use sop_world::bounded::{Polygon, in_polygon};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, BufRead, Write},
    path::Path,
};
mod grades;
mod parking;
mod passages;
mod shops;
mod stairs;
mod survey;
mod terrain;
#[cfg(test)]
mod tests;
mod trams;
type Point = [f64; 2];
type Bounds = [f64; 4];
fn items(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn parse<T: DeserializeOwned>(v: &V) -> Result<T> {
    Ok(T::deserialize(v)?)
}
fn read<T: DeserializeOwned>(p: impl AsRef<Path>) -> Result<T> {
    let p = p.as_ref();
    serde_json::from_slice(&fs::read(p).with_context(|| p.display().to_string())?)
        .with_context(|| p.display().to_string())
}
fn optional(dir: &Path, name: &str) -> Result<V> {
    let p = dir.join(name);
    if p.try_exists()? {
        read(p)
    } else {
        Ok(V::Null)
    }
}
fn digest(b: &[u8]) -> String {
    sop_world::asset_hash::sha256(b)
        .iter()
        .map(|n| format!("{n:02x}"))
        .collect()
}
fn gzip(data: &[u8]) -> Result<Vec<u8>> {
    let mut g = GzEncoder::new(vec![], Compression::fast());
    g.write_all(data)?;
    Ok(g.finish()?)
}
fn write(path: &Path, data: &[u8]) -> Result<()> {
    let tmp = path.with_added_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, data)?;
    fs::rename(tmp, path)?;
    Ok(())
}
fn worker(mut process: impl FnMut(V) -> Result<V>) -> Result<()> {
    let mut out = io::stdout().lock();
    for (i, line) in io::stdin().lock().lines().enumerate() {
        let v =
            process(serde_json::from_str(&line?)?).with_context(|| format!("request {}", i + 1))?;
        serde_json::to_writer(&mut out, &v)?;
        writeln!(out)?;
        out.flush()?;
    }
    Ok(())
}
fn main() -> Result<()> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let arg = |i: usize| a.get(i).map(String::as_str).context("missing argument");
    let option = |key: &str| {
        arg(a
            .iter()
            .position(|v| v == key)
            .with_context(|| format!("missing {key}"))?
            + 1)
    };
    match arg(0)? {
        "parking" => worker(parking::project),
        "survey" => survey::run(Path::new(arg(1)?)),
        "shops" => shops::run(Path::new(arg(1)?)),
        "passages" => passages::run(Path::new(arg(1)?), &a[2..]),
        "terrain" => terrain::run(
            &Path::new(option("--data")?).join(format!("{}_now", arg(1)?)),
            &Path::new(option("--out")?).join(arg(1)?),
            option("--tiles")?,
            option("--compress-grid").ok() == Some("yes"),
        ),
        "grades" => grades::run(
            Path::new(arg(1)?),
            Path::new(arg(2)?),
            Path::new(arg(3)?),
            arg(4)?,
        ),
        _ => bail!("expected parking, survey, shops, passages, terrain or grades"),
    }
}
