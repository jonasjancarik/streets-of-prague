//! Actual source car-drivers.glb baked donors. No generated substitute wardrobe.
use super::{ModelIdentity, avatar::AvatarDriverSeats, decoder};
use anyhow::{Context, Result, ensure};
use std::{mem::size_of, sync::Arc};
pub const MAX_INPUT_BYTES: usize = 1024 * 1024;
pub const MAX_RETAINED_BYTES: usize = 2 * 1024 * 1024;
pub const NAMES: [&str; 3] = ["seated_driver_0", "seated_driver_1", "seated_driver_police"];
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct DriverVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [u16; 4],
}
const _: () = assert!(size_of::<DriverVertex>() == 32);
pub struct Donor {
    pub vertices: Vec<DriverVertex>,
    pub indices: Vec<u32>,
}
impl Donor {
    pub fn bytes(&self) -> usize {
        self.vertices.len() * 32 + self.indices.len() * 4
    }
}
pub struct PreparedTrafficDrivers {
    donors: Vec<Donor>,
    seats: AvatarDriverSeats,
    identity: ModelIdentity,
    pub source_sha256: [u8; 32],
}
fn accessor(
    a: gltf::Accessor<'_>,
    kind: gltf::accessor::Dimensions,
    ty: gltf::accessor::DataType,
    normalized: bool,
    limit: usize,
    bin: usize,
) -> Result<usize> {
    ensure!(
        a.dimensions() == kind
            && a.data_type() == ty
            && a.normalized() == normalized
            && a.sparse().is_none()
            && a.count() > 0
            && a.count() <= limit,
        "unsupported source driver accessor"
    );
    let view = a.view().context("source driver accessor view missing")?;
    ensure!(view.buffer().index() == 0, "source driver external buffer");
    let stride = view.stride().unwrap_or(a.size());
    ensure!(stride >= a.size(), "source driver accessor stride");
    let end = (a.count() - 1)
        .checked_mul(stride)
        .and_then(|n| n.checked_add(a.size()))
        .and_then(|n| n.checked_add(a.offset()))
        .context("source driver accessor overflow")?;
    ensure!(
        end <= view.length()
            && view
                .offset()
                .checked_add(view.length())
                .is_some_and(|n| n <= bin),
        "source driver accessor range"
    );
    Ok(a.count())
}
impl PreparedTrafficDrivers {
    pub fn donors(&self) -> &[Donor] {
        &self.donors
    }
    pub fn seats(&self) -> &AvatarDriverSeats {
        &self.seats
    }
    pub fn identity(&self) -> ModelIdentity {
        self.identity.clone()
    }
    pub fn owns(&self, owner: &ModelIdentity) -> bool {
        Arc::ptr_eq(&self.identity.0, &owner.0)
    }
    pub fn bytes(&self) -> usize {
        self.donors.iter().map(Donor::bytes).sum()
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.donors.capacity() * size_of::<Donor>()
            + self
                .donors
                .iter()
                .map(|d| d.vertices.capacity() * 32 + d.indices.capacity() * 4)
                .sum::<usize>()
    }
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= MAX_INPUT_BYTES, "source driver input budget");
        let container = gltf::binary::Glb::from_slice(bytes)?;
        ensure!(
            container.json.len() <= 128 * 1024,
            "source driver JSON budget"
        );
        let doc = decoder::load(bytes)?;
        ensure!(
            doc.nodes().count() == 3
                && doc.meshes().count() == 3
                && doc.skins().count() == 0
                && doc.animations().count() == 0
                && doc.textures().count() == 0
                && doc.images().count() == 0
                && doc.buffers().count() == 1
                && doc.extensions_required().next().is_none(),
            "unsupported source baked driver layout"
        );
        let mut total_v = 0usize;
        let mut total_i = 0usize;
        for name in NAMES {
            let node = doc
                .nodes()
                .find(|n| n.name() == Some(name))
                .context("source driver donor missing")?;
            ensure!(
                node.children().count() == 0
                    && node.skin().is_none()
                    && node.transform().matrix() == glam::Mat4::IDENTITY.to_cols_array_2d(),
                "source driver donor transform"
            );
            let mesh = node.mesh().context("source driver donor mesh missing")?;
            ensure!(
                mesh.primitives().count() == 1 && mesh.weights().is_none(),
                "source driver donor primitive layout"
            );
            let p = mesh.primitives().next().unwrap();
            ensure!(
                p.mode() == gltf::mesh::Mode::Triangles
                    && p.morph_targets().next().is_none()
                    && p.attributes().count() == 3,
                "unsupported source driver primitive"
            );
            let n = accessor(
                p.get(&gltf::Semantic::Positions)
                    .context("driver positions missing")?,
                gltf::accessor::Dimensions::Vec3,
                gltf::accessor::DataType::F32,
                false,
                20000,
                doc.bin().len(),
            )?;
            ensure!(
                accessor(
                    p.get(&gltf::Semantic::Normals)
                        .context("driver normals missing")?,
                    gltf::accessor::Dimensions::Vec3,
                    gltf::accessor::DataType::F32,
                    false,
                    20000,
                    doc.bin().len()
                )? == n
                    && accessor(
                        p.get(&gltf::Semantic::Colors(0))
                            .context("driver colors missing")?,
                        gltf::accessor::Dimensions::Vec4,
                        gltf::accessor::DataType::U16,
                        true,
                        20000,
                        doc.bin().len()
                    )? == n,
                "source driver attribute count mismatch"
            );
            let ni = accessor(
                p.indices().context("driver indices missing")?,
                gltf::accessor::Dimensions::Scalar,
                gltf::accessor::DataType::U16,
                false,
                100000,
                doc.bin().len(),
            )?;
            total_v += n;
            total_i += ni;
            ensure!(
                ni.is_multiple_of(3)
                    && total_v <= 20000
                    && total_i <= 100000
                    && total_v * 32 + total_i * 4 <= MAX_RETAINED_BYTES,
                "source driver expanded budget"
            );
        }
        let seats = AvatarDriverSeats::prepare(bytes)?;
        let mut donors = Vec::with_capacity(3);
        for name in NAMES {
            let node = doc.nodes().find(|n| n.name() == Some(name)).unwrap();
            let mesh = node.mesh().unwrap();
            let primitive = mesh.primitives().next().unwrap();
            let reader = primitive.reader(|_| Some(doc.bin()));
            let position = reader.read_positions().context("driver position data")?;
            let normal = reader.read_normals().context("driver normal data")?;
            let gltf::mesh::util::ReadColors::RgbaU16(color) =
                reader.read_colors(0).context("driver color data")?
            else {
                anyhow::bail!("source driver normalizedRGBA16 missing")
            };
            let mut vertices = Vec::with_capacity(position.len());
            for ((position, normal), color) in position.zip(normal).zip(color) {
                ensure!(
                    position.iter().chain(&normal).all(|v| v.is_finite()) && color[3] == 65535,
                    "source driver vertex/opaque alpha invalid"
                );
                vertices.push(DriverVertex {
                    position,
                    normal,
                    color,
                });
            }
            let indices: Vec<u32> = reader
                .read_indices()
                .context("driver index data")?
                .into_u32()
                .collect();
            ensure!(
                indices.iter().all(|i| (*i as usize) < vertices.len()),
                "source driver vertex index"
            );
            donors.push(Donor { vertices, indices });
        }
        let source = Self {
            donors,
            seats,
            identity: ModelIdentity(Arc::new(())),
            source_sha256: crate::asset_hash::sha256(bytes),
        };
        ensure!(
            source.retained_bytes() <= MAX_RETAINED_BYTES,
            "source driver retained CPU budget"
        );
        Ok(source)
    }
}
