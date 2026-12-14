//! Bounded MVT protobuf decoder. Layer/feature order and integer geometry follow
//! @mapbox/vector-tile3/PbfReader used by Source countryside.ts.
use super::archive::{DECODE_LIMIT, varint};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::collections::BTreeMap;
pub type Point = [f64; 2];
pub(crate) struct Reader<'a> {
    b: &'a [u8],
    p: usize,
}
impl<'a> Reader<'a> {
    pub(crate) fn new(b: &'a [u8]) -> Self {
        Self { b, p: 0 }
    }
    pub(crate) fn n(&mut self) -> Result<u64> {
        varint(self.b, &mut self.p)
    }
    pub(crate) fn tag(&mut self) -> Result<Option<(u32, u8)>> {
        if self.p == self.b.len() {
            return Ok(None);
        }
        let t = self.n()?;
        ensure!(
            t >> 3 > 0 && t >> 3 <= u64::from(u32::MAX),
            "country protobuf field"
        );
        Ok(Some(((t >> 3) as u32, (t & 7) as u8)))
    }
    fn fixed<const N: usize>(&mut self) -> Result<[u8; N]> {
        let end = self.p.checked_add(N).context("country protobuf span")?;
        let a = self
            .b
            .get(self.p..end)
            .context("truncated country protobuf")?
            .try_into()
            .unwrap();
        self.p = end;
        Ok(a)
    }
    pub(crate) fn bytes(&mut self) -> Result<&'a [u8]> {
        let len = usize::try_from(self.n()?)?;
        let end = self.p.checked_add(len).context("country protobuf length")?;
        let b = self
            .b
            .get(self.p..end)
            .context("truncated country protobuf bytes")?;
        self.p = end;
        Ok(b)
    }
    pub(crate) fn skip(&mut self, wire: u8) -> Result<()> {
        match wire {
            0 => {
                self.n()?;
            }
            1 => {
                self.fixed::<8>()?;
            }
            2 => {
                self.bytes()?;
            }
            5 => {
                self.fixed::<4>()?;
            }
            _ => anyhow::bail!("unsupported country protobuf wire"),
        };
        Ok(())
    }
}
fn value(b: &[u8]) -> Result<Value> {
    let mut r = Reader::new(b);
    let mut out = Value::Null;
    while let Some((tag, wire)) = r.tag()? {
        out = match (tag, wire) {
            (1, 2) => Value::String(std::str::from_utf8(r.bytes()?)?.to_owned()),
            (2, 5) => serde_json::json!(f32::from_le_bytes(r.fixed()?)),
            (3, 1) => serde_json::json!(f64::from_le_bytes(r.fixed()?)),
            (4, 0) => serde_json::json!(r.n()? as i64),
            (5, 0) => serde_json::json!(r.n()?),
            (6, 0) => {
                let n = r.n()?;
                serde_json::json!(((n >> 1) as i64) ^ -((n & 1) as i64))
            }
            (7, 0) => Value::Bool(r.n()? != 0),
            _ => {
                r.skip(wire)?;
                out
            }
        };
    }
    Ok(out)
}
pub struct Layer<'a> {
    pub name: String,
    pub extent: u32,
    keys: Vec<&'a str>,
    values: Vec<Value>,
    features: Vec<&'a [u8]>,
}
pub struct Tile<'a> {
    pub layers: BTreeMap<String, Layer<'a>>,
}
impl<'a> Tile<'a> {
    /// Packed metadata contains borrowed feature bodies/keys. Even one-byte
    /// scalar values pay a full Value and geometric Vec growth is counted by
    /// command cardinality below, before any feature geometry is allocated.
    pub fn decode_limited(b: &'a [u8], available: usize) -> Result<Self> {
        Self::decode_filtered(
            b,
            available,
            &["roads", "landuse", "water", "buildings", "pois", "places"],
        )
    }
    pub fn decode_places(b: &'a [u8], available: usize) -> Result<Self> {
        Self::decode_filtered(b, available, &["places"])
    }
    fn decode_filtered(b: &'a [u8], available: usize, selected: &[&str]) -> Result<Self> {
        let metadata = b
            .len()
            .checked_mul(64)
            .and_then(|n| n.checked_add(8192))
            .context("country MVT metadata invoice overflow")?;
        ensure!(
            metadata <= available,
            "country MVT metadata before allocation"
        );
        let tile = Self::decode(b)?;
        let mut raw = metadata
            .checked_add(4096)
            .context("country single-feature scratch invoice")?;
        for (name, layer) in &tile.layers {
            if !selected.contains(&name.as_str()) {
                continue;
            }
            for body in &layer.features {
                let mut r = Reader::new(body);
                let mut points = 0usize;
                let mut props = 0usize;
                while let Some((tag, wire)) = r.tag()? {
                    match (tag, wire) {
                        (2, 2) => {
                            let mut tags = Reader::new(r.bytes()?);
                            while tags.p < tags.b.len() {
                                let k = usize::try_from(tags.n()?)?;
                                let v = usize::try_from(tags.n()?)?;
                                let key = layer
                                    .keys
                                    .get(k)
                                    .context("country preflight property key")?;
                                let value = layer
                                    .values
                                    .get(v)
                                    .context("country preflight property value")?;
                                if matches!(
                                    *key,
                                    "kind"
                                        | "kind_detail"
                                        | "name"
                                        | "oneway"
                                        | "is_bridge"
                                        | "is_tunnel"
                                        | "height"
                                ) {
                                    props = props
                                        .checked_add(key.len() + super::memory::value(value))
                                        .context("country property invoice overflow")?;
                                }
                            }
                        }
                        (4, 2) => points = geometry_points(r.bytes()?)?,
                        _ => r.skip(wire)?,
                    }
                }
                // A clipped polyline has at most one piece per input segment;
                // two boundary vertices, line/shape rows, geometries and copied
                // actual strings coexist with the original feature.
                let row = match name.as_str() {
                    "buildings" => 256usize,
                    "pois" | "places" => 128,
                    _ => 512,
                };
                let feature = points
                    .max(1)
                    .checked_mul(
                        row.checked_add(
                            props.checked_mul(4).context("country raw string invoice")?,
                        )
                        .context("country raw row invoice")?,
                    )
                    .context("country raw geometry invoice")?;
                raw = raw
                    .checked_add(feature)
                    .context("country raw tile invoice")?;
                ensure!(
                    raw <= available,
                    "country MVT/raw phase needs {raw} bytes, available {available}"
                );
            }
        }
        Ok(tile)
    }

    pub fn decode(b: &'a [u8]) -> Result<Self> {
        ensure!(b.len() <= DECODE_LIMIT, "country MVT payload bound");
        let mut r = Reader::new(b);
        let mut layers = BTreeMap::new();
        while let Some((tag, wire)) = r.tag()? {
            if (tag, wire) == (3, 2) {
                ensure!(layers.len() < 64, "country MVT layer bound");
                let layer = Layer::decode(r.bytes()?)?;
                if !layer.features.is_empty() {
                    layers.insert(layer.name.clone(), layer);
                }
            } else {
                r.skip(wire)?;
            }
        }
        Ok(Self { layers })
    }
}
impl<'a> Layer<'a> {
    fn decode(b: &'a [u8]) -> Result<Self> {
        let mut r = Reader::new(b);
        let mut l = Self {
            name: String::new(),
            extent: 4096,
            keys: Vec::new(),
            values: Vec::new(),
            features: Vec::new(),
        };
        let mut version = 1;
        while let Some((tag, wire)) = r.tag()? {
            match (tag, wire) {
                (1, 2) => {
                    let b = r.bytes()?;
                    ensure!(b.len() <= 256, "country layer name bound");
                    l.name = std::str::from_utf8(b)?.to_owned();
                }
                (2, 2) => {
                    ensure!(l.features.len() < 100000, "country feature count");
                    l.features.push(r.bytes()?);
                }
                (3, 2) => {
                    ensure!(l.keys.len() < 65536, "country property key count");
                    l.keys.push(std::str::from_utf8(r.bytes()?)?);
                }
                (4, 2) => {
                    ensure!(l.values.len() < 100000, "country property value count");
                    l.values.push(value(r.bytes()?)?);
                }
                (5, 0) => l.extent = u32::try_from(r.n()?)?,
                (15, 0) => version = r.n()?,
                _ => r.skip(wire)?,
            }
        }
        ensure!(
            (1..=2).contains(&version) && (1..=65536).contains(&l.extent) && !l.name.is_empty(),
            "country MVT layer version/extent/name"
        );
        Ok(l)
    }
    pub fn features(&self) -> impl Iterator<Item = Result<Feature>> + '_ {
        self.features.iter().map(|b| self.feature(b,false))
    }
    /// OpenMapTiles uses a distinct property vocabulary from the country
    /// producer. Decode one feature at a time, never expanding the whole tile.
    pub(crate) fn poster_features(&self) -> impl Iterator<Item=Result<Feature>>+'_ {
        self.features.iter().map(|b| self.feature(b,true))
    }
    fn feature(&self, b: &[u8], poster:bool) -> Result<Feature> {
        let mut r = Reader::new(b);
        let mut kind = 0;
        let mut props = BTreeMap::new();
        let mut geometry = &[][..];
        while let Some((tag, wire)) = r.tag()? {
            match (tag, wire) {
                (2, 2) => {
                    let mut tags = Reader::new(r.bytes()?);
                    while tags.p < tags.b.len() {
                        let k = usize::try_from(tags.n()?)?;
                        let v = usize::try_from(tags.n()?)?;
                        ensure!(props.len() < 256, "country feature property bound");
                        let key = *self.keys.get(k).context("country property key index")?;
                        let value = self.values.get(v).context("country property value index")?;
                        if poster && matches!(key,"class"|"brunnel"|"name"|"name:cs"){
                            ensure!(value.as_str().is_none_or(|s|s.len()<=1024),"poster property length");
                            props.insert(key.to_owned(),value.clone());
                        }else if !poster && matches!(
                            key,
                            "kind"
                                | "kind_detail"
                                | "name"
                                | "oneway"
                                | "is_bridge"
                                | "is_tunnel"
                                | "height"
                        ) {
                            props.insert(key.to_owned(), value.clone());
                        }
                    }
                }
                (3, 0) => kind = u8::try_from(r.n()?)?,
                (4, 2) => geometry = r.bytes()?,
                _ => r.skip(wire)?,
            }
        }
        ensure!((1..=3).contains(&kind), "country MVT feature type");
        if poster{ensure!(geometry_points(geometry)?<=131072,"poster feature vertex limit");}
        Ok(Feature {
            kind,
            props,
            geometry: decode_geometry(geometry)?,
        })
    }
}
pub struct Feature {
    pub kind: u8,
    pub props: BTreeMap<String, Value>,
    pub geometry: Vec<Vec<Point>>,
}
fn geometry_points(b: &[u8]) -> Result<usize> {
    let mut r = Reader::new(b);
    let mut points = 0usize;
    let mut paths = 0usize;
    while r.p < b.len() {
        let command = r.n()?;
        let id = command & 7;
        let n = usize::try_from(command >> 3)?;
        ensure!(n > 0 && n <= 1000000, "country geometry command bound");
        match id {
            1 | 2 => {
                if id == 1 {
                    paths = paths
                        .checked_add(n)
                        .context("country geometry path count")?;
                } else {
                    ensure!(paths > 0, "country LineTo before MoveTo");
                }
                for _ in 0..n {
                    r.n()?;
                    r.n()?;
                }
            }
            7 => ensure!(paths > 0, "country ClosePath before MoveTo"),
            _ => anyhow::bail!("unknown country geometry command"),
        }
        points = points
            .checked_add(n)
            .context("country geometry count overflow")?;
        ensure!(
            points <= 1000000 && paths <= 65536,
            "country geometry cardinality before allocation"
        );
    }
    Ok(points)
}
fn decode_geometry(b: &[u8]) -> Result<Vec<Vec<Point>>> {
    let mut r = Reader::new(b);
    let (mut x, mut y) = (0i64, 0i64);
    let mut paths: Vec<Vec<Point>> = Vec::new();
    let mut count = 0usize;
    while r.p < b.len() {
        let command = r.n()?;
        let id = command & 7;
        let n = usize::try_from(command >> 3)?;
        ensure!(n > 0 && n <= 1000000, "country geometry command bound");
        match id {
            1 | 2 => {
                ensure!(
                    count.checked_add(n).is_some_and(|v| v <= 1000000),
                    "country geometry point bound"
                );
                count += n;
                for _ in 0..n {
                    let dx = r.n()?;
                    let dy = r.n()?;
                    x = x
                        .checked_add(((dx >> 1) as i64) ^ -((dx & 1) as i64))
                        .context("country geometry x overflow")?;
                    y = y
                        .checked_add(((dy >> 1) as i64) ^ -((dy & 1) as i64))
                        .context("country geometry y overflow")?;
                    ensure!(
                        x.abs() <= 1 << 30 && y.abs() <= 1 << 30,
                        "country geometry coordinate bound"
                    );
                    if id == 1 {
                        ensure!(paths.len() < 65536, "country geometry path bound");
                        paths.push(Vec::new());
                    }
                    paths
                        .last_mut()
                        .context("country LineTo before MoveTo")?
                        .push([x as f64, y as f64]);
                }
            }
            7 => {
                for _ in 0..n {
                    let path = paths
                        .last_mut()
                        .context("country ClosePath before MoveTo")?;
                    let first = *path.first().context("country empty ring")?;
                    path.push(first);
                }
            }
            _ => anyhow::bail!("unknown country geometry command"),
        }
    }
    Ok(paths)
}
