//! Source mount inputs, explicitly only original IPR and OSM-roof arrays.
//! Missing OSM extrusion is not an empty/absent wall certificate.
use crate::{
    MapIndex, Mesh,
    asset_hash::sha256,
    bounded::World,
    sign_placement::geometry::mount::{Slots, WallArrays},
};
use anyhow::{Context, Result, ensure};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RoofEvidence {
    SourceAbsent,
    SourceEmpty,
    UnavailableOsm(usize),
    PreparedOsm(usize),
}
pub struct Input {
    map: Weak<MapIndex>,
    tile: crate::streaming::TileId,
    bounds: [f64; 4],
    metadata: [u8; 32],
    ipr_digest: Option<[u8; 32]>,
    slots: Slots,
    models: Vec<Weak<crate::landmarks::Replacement>>,
    passage: Option<Weak<crate::passages::Prepared>>,
    osm:Option<Weak<crate::osm_buildings::Prepared>>,
    pub roof: RoofEvidence,
    bytes: usize,
}
impl Input {
    /// Called at the genuine pristine IPR append, before any material replacement,
    /// earth/barrier/shed append or publication. It is a visual Source ray input,
    /// never collider recovery from the displayed mesh.
    pub fn prepare(
        world: &World,
        raw_ipr: Option<&[u8]>,
        available: usize,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Self> {
        let index = &world.index;
        let tile = &world.tiles[0].metadata;
        let metadata = world.source_metadata_digest();
        ensure!(
            world.source_ground && world.tiles.len() == 1 && metadata != [0; 32] && !cancel(),
            "sign actual current Source world/cancel"
        );
        let osm_bytes=world.osm_buildings.as_ref().map_or(0,|p|p.vertices.len()*24);
        ensure!(osm_bytes+size_of::<Self>()+1024<=available,"sign actual complete OSM wall arrays before allocation");
        let owned;
        let ipr = if let Some(raw) = raw_ipr {
            ensure!(
                world.source_ipr_digest() == Some(sha256(raw)),
                "sign original IPR byte identity differs from World capture"
            );
            let counts = tile
                .ipr
                .as_ref()
                .context("sign actual IPR metadata absent")?;
            let n = counts.triangles as usize * 3;
            let cut = world.passages.prepared.as_ref().map_or(0, |p| {
                p.edits.iter().map(|e| e.vertices.len()).sum::<usize>()
            });
            ensure!(
                n <= 2_000_000 && n * 68 + cut * 24 + osm_bytes + size_of::<Self>() + 1024 <= available,
                "sign original IPR and wall copy before allocation"
            );
            owned = Mesh::ipr(raw, [tile.r#box[0], tile.r#box[1]], counts)?;
            Some((raw, &owned))
        } else {
            ensure!(
                world.source_ipr_digest().is_none(),
                "required original IPR input missing"
            );
            None
        };
        let extrude = tile
            .buildings
            .iter()
            .enumerate()
            .filter(|(i, b)| {
                b.own
                    && !world.landmarks.excludes_house(*i as u32)
                    && (tile.ipr.is_none() || b.no_ipr)
            })
            .count();
        let osm=world.osm_buildings.as_ref();
        let roof = if let Some(source)=osm {
            ensure!(source.belongs(world),"sign actual OSM roof source belongs to tile");
            if source.stats.built>0{RoofEvidence::PreparedOsm(source.stats.built)}else if tile.ipr.is_some(){RoofEvidence::SourceAbsent}else{RoofEvidence::SourceEmpty}
        }else if extrude>0{RoofEvidence::UnavailableOsm(extrude)}else if tile.ipr.is_some(){RoofEvidence::SourceAbsent}else{RoofEvidence::SourceEmpty};
        let (positions, digest) = match (ipr, tile.ipr.as_ref()) {
            (Some((raw, mesh)), Some(counts)) => {
                let n = mesh.vertices.len();
                ensure!(
                    n == counts.triangles as usize * 3 && n <= 2_000_000,
                    "sign original IPR source count"
                );
                let cut = world.passages.prepared.as_ref().map_or(0, |p| {
                    p.edits.iter().map(|e| e.vertices.len()).sum::<usize>()
                });
                let bound = size_of::<Self>() + (n + cut) * 24 + osm_bytes + 1024;
                ensure!(
                    bound <= available,
                    "sign actual wall arrays before allocation"
                );
                let mut position = Vec::new();
                let mut normal = Vec::new();
                position.try_reserve_exact((n + cut) * 3)?;
                normal.try_reserve_exact((n + cut) * 3)?;
                for (parent, tri) in mesh.vertices.as_chunks::<3>().0.iter().enumerate() {
                    if world.landmarks.excludes(parent as u32) {
                        continue;
                    }
                    ensure!(!cancel(), "sign original wall preparation cancelled");
                    let mut push = |points: [[f32; 3]; 3]| -> Result<()> {
                        for p in points {
                            ensure!(
                                p.iter().chain(tri[0].normal.iter()).all(|v| v.is_finite()),
                                "sign actual finite wall"
                            );
                            position.extend(p);
                            normal.extend(tri[0].normal);
                        }
                        Ok(())
                    };
                    if let Some(p) = &world.passages.prepared
                        && p.edits
                            .binary_search_by_key(&(parent as u32), |e| e.parent)
                            .is_ok()
                    {
                        let points = std::array::from_fn(|v| {
                            let at = 8 + parent * 18 + v * 6;
                            let word = |i| {
                                f64::from(i16::from_le_bytes([raw[at + i], raw[at + i + 1]])) / 100.
                            };
                            [tile.r#box[0] + word(0), tile.r#box[1] + word(4), word(2)]
                        });
                        p.cut(parent as u32, points, |t| {
                            push(t.map(|p| [p[0] as f32, p[2] as f32, -(p[1] as f32)]))
                        })?;
                    } else {
                        push(tri.map(|v| v.position))?;
                    }
                }
                (Some(WallArrays { position, normal }), Some(sha256(raw)))
            }
            (None, None) => (None, None),
            _ => anyhow::bail!("required actual IPR wall arrays unavailable"),
        };
        let roof_arrays=if matches!(roof,RoofEvidence::PreparedOsm(_)|RoofEvidence::SourceEmpty){
            let mut arrays=WallArrays{position:Vec::new(),normal:Vec::new()};
            if let Some(source)=osm {
                arrays.position.try_reserve_exact(source.vertices.len()*3)?;arrays.normal.try_reserve_exact(source.vertices.len()*3)?;
                for v in &source.vertices{arrays.position.extend(v.position);arrays.normal.extend(v.normal);}
            }
            Some(arrays)
        }else{None};
        let slots=Slots{ipr:positions,roof:roof_arrays};
        let mut models = Vec::new();
        models.try_reserve_exact(world.landmarks.replacements.len())?;
        models.extend(world.landmarks.replacements.iter().map(Arc::downgrade));
        let bytes = size_of::<Self>()
            + models.capacity() * size_of::<Weak<crate::landmarks::Replacement>>()
            + [slots.ipr.as_ref(), slots.roof.as_ref()]
                .into_iter()
                .flatten()
                .map(|a| (a.position.capacity() + a.normal.capacity()) * 4)
                .sum::<usize>();
        ensure!(bytes <= available, "sign complete wall owner");
        Ok(Self {
            map: Arc::downgrade(index),
            tile: crate::streaming::TileId(tile.i, tile.j),
            bounds: tile.r#box,
            metadata,
            ipr_digest: digest,
            slots,
            models,
            passage: world.passages.prepared.as_ref().map(Arc::downgrade),
            osm:world.osm_buildings.as_ref().map(Arc::downgrade),
            roof,
            bytes,
        })
    }
    pub fn belongs(&self, world: &Arc<World>, metadata: [u8; 32]) -> bool {
        self.map.strong_count() > 0
            && self.map.ptr_eq(&Arc::downgrade(&world.index))
            && self.tile
                == crate::streaming::TileId(world.tiles[0].metadata.i, world.tiles[0].metadata.j)
            && self.bounds == world.bounds
            && self.metadata == metadata
            && self.ipr_digest == world.source_ipr_digest()
            && self.metadata == world.source_metadata_digest()
            && self.models.len() == world.landmarks.replacements.len()
            && self
                .models
                .iter()
                .zip(&world.landmarks.replacements)
                .all(|(a, b)| a.ptr_eq(&Arc::downgrade(b)))
            && match (&self.osm,&world.osm_buildings){(None,None)=>true,(Some(a),Some(b))=>a.ptr_eq(&Arc::downgrade(b)),_=>false}
            && match (&self.passage, &world.passages.prepared) {
                (None, None) => true,
                (Some(a), Some(b)) => a.ptr_eq(&Arc::downgrade(b)),
                _ => false,
            }
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
    pub(crate) fn slots(&self) -> [Option<&WallArrays>; 2] {
        [self.slots.ipr.as_ref(), self.slots.roof.as_ref()]
    }
    pub(crate) fn ready_for_mounts(&self, mounts: usize) -> Result<()> {
        if mounts > 0 {
            ensure!(
                !matches!(self.roof, RoofEvidence::UnavailableOsm(_)),
                "required actual OSM/no-IPR roof wall array is unavailable"
            );
        }
        Ok(())
    }
    pub fn original_ipr_digest(&self) -> Result<[u8; 32]> {
        self.ipr_digest.context("sign Source IPR object absent")
    }
}
