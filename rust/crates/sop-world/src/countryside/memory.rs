//! Country-only generation invoice. Native lends a real existing worker/Graph
//! credit before calling the producer; no independent persistent memory pool.
use super::{
    graph::Edge,
    joins::Stub,
    raw::{Line, Raw},
};
use serde_json::Value;
use std::mem::size_of;
/// Baseline generation phase included in the existing worker invoice.
pub const WORKING_BYTES: usize = 32 * 1024 * 1024;
/// Additional scratch requires its own live loan. Does not change archive,
/// topology, vertex, decompression or encoded publication limits.
pub const MAX_WORKING_BYTES: usize = 128 * 1024 * 1024;
pub const EXTRA_BYTES: usize = MAX_WORKING_BYTES - WORKING_BYTES;
pub fn polygon(p: &Vec<Vec<[f64; 2]>>) -> usize {
    p.iter().map(|r| r.capacity() * 16).sum::<usize>() + p.capacity() * size_of::<Vec<[f64; 2]>>()
}
pub fn value(v: &Value) -> usize {
    match v {
        Value::String(s) => s.capacity(),
        Value::Array(a) => a.capacity() * size_of::<Value>() + a.iter().map(value).sum::<usize>(),
        Value::Object(o) => o
            .iter()
            .map(|(k, v)| k.capacity() + value(v) + size_of::<(String, Value)>() + 128)
            .sum(),
        _ => 0,
    }
}
pub fn line_heap(l: &Line) -> usize {
    l.pts.capacity() * 16 + l.hw.capacity() + l.name.as_ref().map_or(0, String::capacity)
}
pub fn raw(r: &Raw) -> usize {
    size_of::<Raw>()
        + r.lines.capacity() * size_of::<Line>()
        + r.lines.iter().map(line_heap).sum::<usize>()
        + (r.east.capacity() + r.south.capacity()) * size_of::<super::raw::Crossing>()
        + r.east
            .iter()
            .chain(&r.south)
            .map(|c| c.hw.capacity())
            .sum::<usize>()
        + (r.land.capacity() + r.water.capacity()) * size_of::<super::raw::Shape>()
        + r.land
            .iter()
            .chain(&r.water)
            .map(|s| s.kind.capacity() + polygon(&s.rings))
            .sum::<usize>()
        + r.buildings.capacity() * size_of::<super::raw::Building>()
        + r.buildings
            .iter()
            .map(|b| b.id.capacity() + polygon(&b.rings))
            .sum::<usize>()
        + r.trees.capacity() * 16
}
pub fn edge_heap(e: &Edge) -> usize {
    line_heap(&e.line)
        + e.u.capacity()
        + e.v.capacity()
        + e.widths.as_ref().map_or(0, |w| w.capacity() * 8)
}
pub fn stub_heap(s: &Stub) -> usize {
    value(&s.value)
        + s.id.capacity()
        + s.u.capacity()
        + s.v.capacity()
        + s.hw.capacity()
        + s.pts.capacity() * 16
        + s.outside.capacity() * size_of::<Vec<[f64; 2]>>()
        + s.outside.iter().map(|p| p.capacity() * 16).sum::<usize>()
        + s.ends.capacity() * size_of::<(String, [f64; 2])>()
        + s.ends.iter().map(|(id, _)| id.capacity()).sum::<usize>()
}

/// Conservative serde Value tree allocation, counted without parsing a tree.
/// Containers and scalars pay Vec growth/BTree nodes; string decode cannot
/// produce more UTF-8 bytes than the encoded document.
pub fn json_decode_bytes(bytes: &[u8]) -> anyhow::Result<usize> {
    use anyhow::{Context, ensure};
    let (mut string, mut escaped, mut depth, mut tokens, mut scalar) =
        (false, false, 0usize, 0usize, false);
    for &b in bytes {
        if string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                string = false;
            }
            continue;
        }
        match b {
            b'"' => {
                string = true;
                tokens = tokens.checked_add(1).context("country JSON token count")?;
                scalar = false;
            }
            b'[' | b'{' => {
                depth += 1;
                ensure!(depth <= 128, "country JSON depth");
                tokens = tokens.checked_add(1).context("country JSON token count")?;
                scalar = false;
            }
            b']' | b'}' => {
                depth = depth.saturating_sub(1);
                scalar = false;
            }
            b',' | b':' | b' ' | b'\n' | b'\r' | b'\t' => scalar = false,
            _ => {
                if !scalar {
                    tokens = tokens.checked_add(1).context("country JSON token count")?;
                }
                scalar = true;
            }
        }
    }
    ensure!(!string && depth == 0, "country JSON complete document");
    tokens
        .checked_mul(256)
        .and_then(|n| n.checked_add(bytes.len().checked_mul(2)?))
        .and_then(|n| n.checked_add(4096))
        .context("country JSON allocation invoice")
}

/// Count serialized bytes with no output allocation, then allocate exactly once.
/// The caller lends its actual remaining phase allowance, including all live
/// generator/made values and any earlier output packet.
pub fn encode<T: serde::Serialize>(
    value: &T,
    available: usize,
    limit: usize,
) -> anyhow::Result<Vec<u8>> {
    use anyhow::{Context, ensure};
    struct Count(usize);
    impl std::io::Write for Count {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0 = self
                .0
                .checked_add(b.len())
                .ok_or_else(|| std::io::Error::other("country serialized byte count overflow"))?;
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    serde_json::to_writer(&mut count, value)?;
    ensure!(
        count.0 <= limit && count.0 <= available,
        "country serialized output before allocation"
    );
    let mut out = Vec::new();
    out.try_reserve_exact(count.0)
        .context("country exact serialized output")?;
    ensure!(out.capacity() <= available, "country serialized capacity");
    serde_json::to_writer(&mut out, value)?;
    ensure!(out.len() == count.0, "country count/output consistency");
    Ok(out)
}
