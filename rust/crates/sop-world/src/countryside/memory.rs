//! Country-only generation invoice. Native lends a real existing worker/Graph
//! credit before calling the producer; no independent persistent memory pool.
use super::{
    graph::Edge,
    joins::Stub,
    raw::{Line, Raw},
};
use serde_json::Value;
use std::mem::size_of;
pub const WORKING_BYTES: usize = 32 * 1024 * 1024;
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
