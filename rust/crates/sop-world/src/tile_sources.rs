//! Map-wide evidence for effective source tile inputs. Bridge preview remains
//! explicitly disabled; actual Hus polygons use authenticated Source output.
pub(crate) mod memorial;
use crate::{
    AssetSource,
    bounded::{Polygon, in_ring},
    sound_surface::{self, EffectiveSource, Override, SoundTile},
    streaming::TileId,
};
use anyhow::{Result, ensure};
use serde::Deserialize;

#[derive(Default)]
pub struct TileSources {
    pub(crate) road_signs: Option<std::sync::Arc<crate::traffic_signs::Source>>,
    pub(crate) road_signs_known: bool,
    shelters:std::sync::Arc<crate::stop_shelters::Runtime>,
    known: bool,
    pub(crate) paint_turns: Option<Vec<crate::sign_placement::raw::JunctionTurns>>,
    pub(crate) paint_turns_digest: [u8;32],
    manifest_digest: [u8;32],
    hus: Vec<Hus>,
    solid: Vec<LandmarkEntry>,
}

#[derive(Deserialize)]
struct Landmark {
    name: String,
    #[serde(default)]
    home:Option<String>,
    #[serde(default)]
    file:Option<String>,
    #[serde(default)]
    plain:bool,
    tiles: Vec<String>,
    polygons: Vec<Polygon>,
    solid: Option<bool>,
    face:Option<[f64;3]>,
}
pub struct LandmarkEntry {
    pub name:String,
    pub home:Option<TileId>,
    pub file:Option<String>,
    pub plain:bool,
    solid:bool,
    pub face:Option<[f64;3]>,
    pub placed:bool,
    divadlo:bool,
    pub tiles: Vec<TileId>,
    pub polygons: Vec<Polygon>,
}
impl LandmarkEntry{
    pub fn applies(&self,tile:&crate::TileMetadata)->bool{self.face.is_none_or(|face|crate::landmark_sites::face(&tile.step_lines,face))}
    pub fn shared(&self)->bool{self.home.is_some()&&self.tiles.len()>1&&(self.placed||crate::landmarks::coupled_neighbor(self).is_some())}
}
struct Hus {
    tiles: Vec<TileId>,
    center: [f64; 2],
}
impl TileSources {
    pub async fn fetch(source: &impl AssetSource) -> Result<Self> {
        let mut result=Self::decode(source.read_optional("landmarks.json").await?.as_deref())?;
        if !result.solid.is_empty(){
            let index=source.read("index.json").await?;
            result.extend_sites(&index)?;
        }
        let raw=source.read_optional("traffic-signs.json").await?;
        result.paint_turns=Some(if let Some(bytes)=raw.as_deref(){
            // Decode once: original UTF16 turns remain the paint input; the
            // complete admitted sign asset/catalogue is a separate paid owner.
            let limits=crate::sign_placement::raw::ReaderLimits::default();
            ensure!(bytes.len()<=limits.raw_bytes,"road-paint turn transport bound");
            result.paint_turns_digest=crate::asset_hash::sha256(bytes);
            if let Some(decoded)=crate::sign_placement::raw::decode_source(bytes,limits).map_err(|e|anyhow::anyhow!("Source signs/turns: {e:?}"))? {
                let index=source.read("index.json").await?;
                let (signs,turns)=crate::traffic_signs::Source::decode(&index,bytes,decoded,crate::traffic_signs::PREPARATION_BYTES)?;
                result.road_signs=Some(signs);
                turns
            }else{Vec::new()}
        }else{Vec::new()});
        result.road_signs_known=true;
        Ok(result)
    }
    fn extend_sites(&mut self,raw:&[u8])->Result<()>{
        #[derive(Deserialize)]
        struct Grid{bbox_wgs84:Option<[f64;4]>,origin:[f64;2],tile:f64}
        #[derive(Deserialize)]
        struct Sites<'a>{bbox:[f64;4],origin:[f64;2],tile:f64,#[serde(borrow)]placed:&'a serde_json::value::RawValue}
        let grid:Grid=serde_json::from_slice(raw)?;
        let sites:Sites<'_>=serde_json::from_slice(crate::landmark_sites::DATA)?;
        if grid.bbox_wgs84!=Some(sites.bbox)||grid.origin!=sites.origin||grid.tile!=sites.tile{return Ok(())}
        let mut extra=Self::decode(Some(sites.placed.get().as_bytes()))?;
        extra.solid.retain(|p|!self.solid.iter().any(|s|s.name==p.name));
        for p in &mut extra.solid{p.placed=true;}
        self.solid.append(&mut extra.solid);
        for p in &mut self.solid{p.placed=crate::landmark_sites::model(&p.name).is_some();}
        self.manifest_digest=crate::asset_hash::sha256(&[self.manifest_digest,crate::asset_hash::sha256(crate::landmark_sites::DATA)].concat());
        Ok(())
    }
    /// None is a positively absent optional manifest, never an arbitrary error.
    pub fn decode(bytes: Option<&[u8]>) -> Result<Self> {
        let Some(bytes) = bytes else {
            return Ok(Self {
                road_signs:None,road_signs_known:false,
                shelters:Default::default(),
                known: true,
                paint_turns: None, paint_turns_digest:[0;32],
                manifest_digest: [0;32],
                hus: Vec::new(),
                solid: Vec::new(),
            });
        };
        ensure!(
            bytes.len() <= 4 * 1024 * 1024,
            "landmark evidence exceeds byte budget"
        );
        let (mut string, mut escape, mut depth, mut containers) = (false, false, 0usize, 0usize);
        for &b in bytes {
            if string {
                if escape {
                    escape = false;
                } else if b == b'\\' {
                    escape = true;
                } else if b == b'"' {
                    string = false;
                }
            } else if b == b'"' {
                string = true;
            } else if b == b'[' || b == b'{' {
                depth += 1;
                containers += 1;
                ensure!(
                    depth <= 32 && containers <= 65536,
                    "landmark evidence exceeds structure budget"
                );
            } else if b == b']' || b == b'}' {
                depth = depth.saturating_sub(1);
            }
        }
        let records: Vec<Landmark> = serde_json::from_slice(bytes)?;
        ensure!(
            records.len() <= 4096,
            "landmark evidence exceeds record budget"
        );
        let mut hus = Vec::new();
        let mut solid = Vec::new();
        for record in records {
            ensure!(
                record.name.len() <= 4096 && record.tiles.len() <= 4096,
                "landmark evidence exceeds text/reference budget"
            );
            let tiles = record
                .tiles
                .into_iter()
                .map(|key| {
                    ensure!(key.len() <= 24, "landmark tile key exceeds budget");
                    let (i, j) = key
                        .split_once('_')
                        .ok_or_else(|| anyhow::anyhow!("invalid landmark tile key"))?;
                    let id = TileId(i.parse()?, j.parse()?);
                    ensure!(
                        key == format!("{}_{}", id.0, id.1),
                        "noncanonical landmark tile key"
                    );
                    Ok(id)
                })
                .collect::<Result<Vec<_>>>()?;
            if record.name == "hus" {
                ensure!(hus.len() < 16, "Hus evidence exceeds record budget");
                let ring = record
                    .polygons
                    .first()
                    .and_then(|p| p.first())
                    .filter(|r| !r.is_empty())
                    .ok_or_else(|| anyhow::anyhow!("Hus evidence has no outer ring"))?;
                ensure!(
                    ring.len() <= 65536
                        && ring
                            .iter()
                            .flatten()
                            .all(|v| v.is_finite() && v.abs() <= 1e9),
                    "invalid Hus evidence ring"
                );
                let mut center = [0., 0.];
                for p in ring {
                    center[0] += p[0];
                    center[1] += p[1];
                }
                center[0] /= ring.len() as f64;
                center[1] /= ring.len() as f64;
                hus.push(Hus {
                    tiles: tiles.clone(),
                    center,
                });
            }
            {
                ensure!(
                    record.polygons.len() <= 16384
                        && record.polygons.iter().all(|p| !p.is_empty()
                            && p.len() <= 16384
                            && p.iter().all(|r| r.len() <= 65536
                                && r.iter().flatten().all(|v| v.is_finite() && v.abs() <= 1e9))),
                    "invalid solid landmark geometry"
                );
                let home=record.home.as_deref().map(|key|->Result<TileId>{let(i,j)=key.split_once('_').ok_or_else(||anyhow::anyhow!("landmark home tile"))?;let id=TileId(i.parse()?,j.parse()?);ensure!(tiles.contains(&id)&&key==format!("{}_{}",id.0,id.1),"actual landmark home membership");Ok(id)}).transpose()?;
                if let Some(file)=&record.file{crate::validate_path(file)?;ensure!(file.len()<=256&&file.ends_with(".glb"),"actual landmark model path");}
                solid.push(LandmarkEntry {
                    divadlo:record.name=="divadlo",
                    name:record.name,
                    home,
                    file:record.file,
                    plain:record.plain,
                    face:record.face,placed:false,
                    solid:record.solid==Some(true),
                    tiles,
                    polygons: record.polygons,
                });
            }
        }
        let result = Self {
            road_signs:None,road_signs_known:false,
                shelters:Default::default(),
            known: true,
                paint_turns: None, paint_turns_digest:[0;32],
            manifest_digest: crate::asset_hash::sha256(bytes),
            hus,
            solid,
        };
        ensure!(
            result.retained_bytes() <= 16 * bytes.len() + std::mem::size_of::<Self>()+crate::stop_shelters::Runtime::reservation_bytes()+memorial::source_bytes(!result.hus.is_empty()),
            "landmark retained capacity budget"
        );
        Ok(result)
    }
    pub(crate) fn wire_solids(&self, id: TileId) -> Result<impl Iterator<Item = &Polygon> + Clone> {
        ensure!(self.known, "landmark solid manifest unavailable");
        Ok(self
            .solid
            .iter()
            .filter(move |s| s.solid&&s.tiles.contains(&id))
            .flat_map(|s| &s.polygons))
    }
    pub fn traffic_sign_source(&self)->Option<&std::sync::Arc<crate::traffic_signs::Source>>{self.road_signs.as_ref()}
    pub fn traffic_signs_known(&self)->bool{self.road_signs_known}
    pub fn known(&self) -> bool {
        self.known
    }
    /// Full ordered manifest metadata is shared once, including entries whose
    /// authored/survey producer is still unavailable. Nothing is hidden here.
    pub fn landmark_entries(&self,id:TileId)->Result<impl Iterator<Item=&LandmarkEntry>>{
        ensure!(self.known,"actual landmark manifest unavailable");
        Ok(self.solid.iter().filter(move|entry|entry.tiles.contains(&id)))
    }
    pub fn all_landmark_entries(&self)->Result<impl Iterator<Item=&LandmarkEntry>>{
        ensure!(self.known,"actual landmark manifest unavailable");Ok(self.solid.iter())
    }
    pub(crate) fn shelter_hides(&self,id:TileId)->Result<impl Iterator<Item=&Polygon>>{
        ensure!(self.known,"shelter actual landmark manifest unavailable");
        Ok(self.solid.iter().filter(move|s|s.tiles.contains(&id)).flat_map(|s|&s.polygons))
    }
    pub(crate) fn shelter_porch(&self,id:TileId)->bool{self.solid.iter().any(|s|s.divadlo&&s.tiles.contains(&id))}
    pub(crate) fn shelter_runtime(&self)->&std::sync::Arc<crate::stop_shelters::Runtime>{&self.shelters}
    pub(crate) fn requires_memorial(&self,id:TileId)->bool{self.hus.iter().any(|h|h.tiles.contains(&id))}
    pub(crate) fn memorial_center(&self,id:TileId)->Option<[f64;2]>{self.hus.iter().find(|h|h.tiles.contains(&id)).map(|h|h.center)}
    pub(crate) fn manifest_digest(&self)->[u8;32]{self.manifest_digest}
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            +self.road_signs.as_ref().map_or(0,|s|s.retained_bytes()+2*std::mem::size_of::<usize>())
            +self.paint_turns.as_ref().map_or(0,|rows|rows.capacity()*std::mem::size_of::<crate::sign_placement::raw::JunctionTurns>()+rows.iter().map(|r|r.key.capacity()*2+r.rows.capacity()*std::mem::size_of::<crate::sign_placement::raw::Turn>()+r.rows.iter().map(|t|t.text.capacity()*2).sum::<usize>()).sum::<usize>())
            +memorial::source_bytes(!self.hus.is_empty())
            +self.shelters.retained_bytes()
            + self.solid.capacity() * std::mem::size_of::<LandmarkEntry>()
            + self
                .solid
                .iter()
                .map(|s| {
                    s.name.capacity()+s.file.as_ref().map_or(0,String::capacity)
                        +s.tiles.capacity() * std::mem::size_of::<TileId>()
                        + s.polygons.capacity() * std::mem::size_of::<Polygon>()
                        + s.polygons
                            .iter()
                            .map(|p| {
                                p.capacity() * std::mem::size_of::<Vec<[f64; 2]>>()
                                    + p.iter().map(|r| r.capacity() * 16).sum::<usize>()
                            })
                            .sum::<usize>()
                })
                .sum::<usize>()
            + self.hus.capacity() * std::mem::size_of::<Hus>()
            + self
                .hus
                .iter()
                .map(|h| h.tiles.capacity() * std::mem::size_of::<TileId>())
                .sum::<usize>()
    }
    pub fn prepare_sound(
        &self,
        id: TileId,
        tile: SoundTile,
    ) -> Result<sound_surface::PreparedTile> {
        ensure!(self.known, "landmark selection is not ready");
        if let Some(hus) = self.hus.iter().find(|h| h.tiles.contains(&id)) {
            let affected = tile.areas.get("park").is_some_and(|parks| {
                parks.iter().any(|p| {
                    p.iter()
                        .skip(1)
                        .any(|hole| in_ring(hole, hus.center[0], hus.center[1]))
                })
            });
            ensure!(
                !affected,
                "effective Hus lawn polygon difference is not ready"
            );
        }
        Ok(sound_surface::PreparedTile::prepare(
            tile,
            EffectiveSource {
                bridge_preview: Override::CheckedNotAffected,
                hus_memorial: Override::CheckedNotAffected,
            },
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_source_manifest_cases_keep_actual_solid_geometry_and_order() {
        let fixture: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/tile-sources.json"))
                .unwrap();
        let mut selected = 0;
        for case in fixture["cases"].as_array().unwrap() {
            let manifest = (!case["landmarks"].is_null())
                .then(|| serde_json::to_vec(&case["landmarks"]).unwrap());
            let source = TileSources::decode(manifest.as_deref()).unwrap();
            let key = case["key"].as_str().unwrap();
            let (i, j) = key.split_once('_').unwrap();
            let expected: Vec<Polygon> = case["landmarks"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|l| {
                    l["solid"] == true && l["tiles"].as_array().unwrap().iter().any(|k| k == key)
                })
                .flat_map(|l| l["polygons"].as_array().unwrap())
                .map(|p| serde_json::from_value(p.clone()).unwrap())
                .collect();
            let actual: Vec<_> = source
                .wire_solids(TileId(i.parse().unwrap(), j.parse().unwrap()))
                .unwrap()
                .cloned()
                .collect();
            assert_eq!(actual, expected);
            selected += expected.len();
        }
        assert!(selected > 0);
        assert!(TileSources::default().wire_solids(TileId(0, 0)).is_err());
    }
}
