//! Authentic CastleHorizon sparse survey views; no physical/tile membership.
use crate::{MapIndex, asset_hash};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{borrow::Cow, mem::size_of};
pub const VIEWS: usize = 8;
pub const VERTICES: usize = 19760;
pub const INDICES: usize = 76002;
pub const GLB_BYTES: usize = 1_040_756;
pub const BEARINGS: [f64; 8] = [0., 45., 90., 123.6, 165., 215., 265., 315.];
pub const ORIGIN: [f64; 2] = [14.40052, 50.09077];
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [i16; 4],
    pub uv: [u16; 2],
    pub view: u32,
}
const _: () = assert!(size_of::<Vertex>() == 16 && INDICES.is_multiple_of(3));
pub const GEOMETRY_BYTES: usize = VERTICES * 16 + INDICES * 2;
#[derive(Clone, Copy, Default)]
pub struct View {
    pub bearing: f64,
    pub first: u32,
    pub count: u32,
    pub base: i32,
    pub centre: [f64; 3],
    pub radius: f64,
}
pub struct Geometry {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
    pub views: [View; 8],
}
fn number(v: &Value, key: &str) -> Result<usize> {
    usize::try_from(
        v[key]
            .as_u64()
            .with_context(|| format!("castle actual {key}"))?,
    )
    .context("castle integer range")
}
fn data<'a>(
    json: &Value,
    bin: &'a [u8],
    accessor: usize,
    kind: &str,
    component: u64,
    width: usize,
) -> Result<(&'a [u8], usize, usize)> {
    let a = &json["accessors"][accessor];
    ensure!(
        a["type"] == kind && a["componentType"] == component && a.get("sparse").is_none(),
        "castle raw accessor profile"
    );
    let v = &json["bufferViews"][number(a, "bufferView")?];
    ensure!(v["buffer"] == 0, "castle embedded buffer owner");
    let count = number(a, "count")?;
    let stride = v
        .get("byteStride")
        .map(|_| number(v, "byteStride"))
        .transpose()?
        .unwrap_or(width);
    ensure!(stride >= width && count > 0, "castle actual stride/count");
    let view_begin = v
        .get("byteOffset")
        .map(|_| number(v, "byteOffset"))
        .transpose()?
        .unwrap_or(0);
    let view_len = number(v, "byteLength")?;
    let offset = a
        .get("byteOffset")
        .map(|_| number(a, "byteOffset"))
        .transpose()?
        .unwrap_or(0);
    let end = offset
        .checked_add(
            (count - 1)
                .checked_mul(stride)
                .context("castle stride range")?,
        )
        .and_then(|n| n.checked_add(width))
        .context("castle accessor range")?;
    ensure!(end <= view_len, "castle accessor exceeds actual view");
    let bytes = bin
        .get(
            view_begin
                ..view_begin
                    .checked_add(view_len)
                    .context("castle view range")?,
        )
        .context("castle view outside actual BIN")?;
    Ok((&bytes[offset..end], count, stride))
}
impl Geometry {
    pub fn decode(bytes: &[u8]) -> Result<(Self, &[u8])> {
        ensure!(
            bytes.len() == GLB_BYTES
                && asset_hash::sha256(bytes)
                    == asset_hash::digest(
                        b"af98d5a6900313d05cdb64df846df1158fb529c33bf13380c46efd120fb1204e"
                    ),
            "authentic Hradcany GLB length/SHA"
        );
        let glb = gltf::binary::Glb::from_slice(bytes)?;
        ensure!(glb.json.len() <= 5884, "castle authored JSON envelope");
        let json: Value = serde_json::from_slice(&glb.json)?;
        let bin = match glb.bin {
            Some(Cow::Borrowed(bin)) => bin,
            _ => anyhow::bail!("castle borrowed actual BIN"),
        };
        ensure!(
            json["asset"]["version"] == "2.0"
                && json["nodes"].as_array().is_some_and(|a| a.len() == VIEWS)
                && json["meshes"].as_array().is_some_and(|a| a.len() == VIEWS)
                && json["images"].as_array().is_some_and(|a| a.len() == 1),
            "castle complete authored catalogue"
        );
        let mut out = Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            views: [View::default(); 8],
        };
        out.vertices.try_reserve_exact(VERTICES)?;
        out.indices.try_reserve_exact(INDICES)?;
        for (i, &bearing) in BEARINGS.iter().enumerate() {
            let node = &json["nodes"][i];
            ensure!(
                node["mesh"] == i
                    && node["extras"]["bearing"] == bearing
                    && node["scale"] == serde_json::json!([0.05, 0.05, 0.05])
                    && node.get("matrix").is_none()
                    && node.get("translation").is_none()
                    && node.get("rotation").is_none(),
                "castle original sorted view transform"
            );
            let p = &json["meshes"][i]["primitives"][0];
            ensure!(
                json["meshes"][i]["primitives"]
                    .as_array()
                    .is_some_and(|a| a.len() == 1)
                    && p.get("mode").is_none_or(|m| m == 4),
                "castle original triangle primitive"
            );
            let pa = number(&p["attributes"], "POSITION")?;
            let uv = number(&p["attributes"], "TEXCOORD_0")?;
            ensure!(
                json["accessors"][uv]["normalized"] == true,
                "castle genuine normalized UV16"
            );
            let (positions, n, ps) = data(&json, bin, pa, "VEC3", 5122, 6)?;
            let (uvs, un, us) = data(&json, bin, uv, "VEC2", 5123, 4)?;
            let (indices, m, is) = data(&json, bin, number(p, "indices")?, "SCALAR", 5123, 2)?;
            ensure!(
                n == un
                    && m.is_multiple_of(3)
                    && out.vertices.len() + n <= VERTICES
                    && out.indices.len() + m <= INDICES,
                "castle complete geometry capacities"
            );
            let base = out.vertices.len() as i32;
            let first = out.indices.len() as u32;
            for k in 0..n {
                let pos = std::array::from_fn(|c| {
                    if c == 3 {
                        0
                    } else {
                        i16::from_le_bytes(
                            positions[k * ps + c * 2..k * ps + c * 2 + 2]
                                .try_into()
                                .unwrap(),
                        )
                    }
                });
                let uv = std::array::from_fn(|c| {
                    u16::from_le_bytes(uvs[k * us + c * 2..k * us + c * 2 + 2].try_into().unwrap())
                });
                out.vertices.push(Vertex {
                    position: pos,
                    uv,
                    view: i as u32,
                });
            }
            for k in 0..m {
                let index = u16::from_le_bytes(indices[k * is..k * is + 2].try_into().unwrap());
                ensure!(usize::from(index) < n, "castle view local index");
                out.indices.push(index);
            }
            let lo = std::array::from_fn::<_, 3, _>(|k| {
                json["accessors"][pa]["min"][k].as_f64().unwrap()
            });
            let hi = std::array::from_fn::<_, 3, _>(|k| {
                json["accessors"][pa]["max"][k].as_f64().unwrap()
            });
            let centre = std::array::from_fn(|k| (lo[k] + hi[k]) * 0.5);
            let radius =
                ((hi[0] - lo[0]).powi(2) + (hi[1] - lo[1]).powi(2) + (hi[2] - lo[2]).powi(2))
                    .sqrt()
                    * 0.5;
            out.views[i] = View {
                bearing,
                first,
                count: m as u32,
                base,
                centre,
                radius,
            };
        }
        ensure!(
            out.vertices.len() == VERTICES
                && out.indices.len() == INDICES
                && out.vertices.capacity() == VERTICES
                && out.indices.capacity() == INDICES,
            "castle exact complete retained geometry"
        );
        let v = &json["bufferViews"][number(&json["images"][0], "bufferView")?];
        ensure!(
            json["images"][0]["mimeType"] == "image/webp" && v["buffer"] == 0,
            "castle embedded GLTF photograph"
        );
        let start = number(v, "byteOffset")?;
        let day = bin
            .get(
                start
                    ..start
                        .checked_add(number(v, "byteLength")?)
                        .context("castle photograph range")?,
            )
            .context("castle photograph BIN")?;
        Ok((out, day))
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.vertices.capacity() * size_of::<Vertex>()
            + self.indices.capacity() * 2
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub at: [f64; 3],
    pub turn: f64,
    pub model: [[f32; 4]; 4],
}
impl Placement {
    pub fn for_map(index: &MapIndex) -> Result<Option<Self>> {
        let Some([w, s, e, n]) = index.bbox_wgs84 else {
            return Ok(None);
        };
        if e < 14.30 || w > 14.50 || n < 50.03 || s > 50.15 {
            return Ok(None);
        }
        let projection = index.projection()?;
        let [x, y] = projection.to_local(ORIGIN[0], ORIGIN[1])?;
        let [ex, ey] = projection.to_local(ORIGIN[0] + 0.001, ORIGIN[1])?;
        let turn = (ey - y).atan2(ex - x);
        let (c, s) = (turn.cos(), turn.sin());
        let at = [x, 180. - index.reference(), -y];
        let model = [
            [(c * 0.05) as f32, 0., (-s * 0.05) as f32, 0.],
            [0., 0.05, 0., 0.],
            [(s * 0.05) as f32, 0., (c * 0.05) as f32, 0.],
            [at[0] as f32, at[1] as f32, at[2] as f32, 1.],
        ];
        Ok(Some(Self { at, turn, model }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_hradcany_complete_raw_catalogue() -> Result<()> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public/hradcany-horizon.glb");
        let raw = std::fs::read(path)?;
        let (g, image) = Geometry::decode(&raw)?;
        assert_eq!(g.vertices.len(), VERTICES);
        assert_eq!(g.indices.len(), INDICES);
        assert_eq!(g.views.map(|v| v.bearing), BEARINGS);
        assert_eq!(
            g.views.iter().map(|v| v.count as usize).sum::<usize>(),
            INDICES
        );
        assert_eq!(image.len(), 645712);
        assert_eq!(GEOMETRY_BYTES, 468164);
        for (i, v) in g.views.iter().enumerate() {
            assert!(v.radius.is_finite() && v.radius > 0.);
            let end = if i + 1 < VIEWS {
                g.views[i + 1].base as usize
            } else {
                VERTICES
            };
            assert!(
                g.vertices[v.base as usize..end]
                    .iter()
                    .all(|p| p.view == i as u32)
            );
            assert!(
                g.indices[v.first as usize..(v.first + v.count) as usize]
                    .iter()
                    .all(|p| usize::from(*p) < end - v.base as usize)
            );
        }
        Ok(())
    }
}
