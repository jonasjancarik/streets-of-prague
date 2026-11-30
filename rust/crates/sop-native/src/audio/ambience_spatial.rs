//! Worker-side current gray8 footfall PNG adapter. Shared metadata validation is
//! injected before PNG I/O; the world density module owns sampling, not this file.
use sop_world::AssetSource;
const META_BYTES: usize = 16 * 1024;
const PNG_BYTES: usize = 8 * 1024 * 1024;
const CELLS: usize = 4_194_304;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    ReadMeta,
    MetaBudget,
    InvalidMeta,
    ReadPng,
    PngBudget,
    Decode,
    UnqualifiedProfile,
}
#[derive(Debug)]
pub struct LoadError {
    pub phase: Phase,
    pub detail: String,
}
impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "footfall {:?}: {}", self.phase, self.detail)
    }
}
impl std::error::Error for LoadError {}
fn error(phase: Phase, detail: impl Into<String>) -> LoadError {
    LoadError {
        phase,
        detail: detail.into(),
    }
}
pub struct DensityRaster<M> {
    meta: M,
    size: [usize; 2],
    red: Vec<u8>,
}
impl<M> DensityRaster<M> {
    pub fn into_parts(self) -> (M, [usize; 2], Vec<u8>) {
        (self.meta, self.size, self.red)
    }
    pub fn size(&self) -> [usize; 2] {
        self.size
    }
    pub fn red(&self) -> &[u8] {
        &self.red
    }
}
pub async fn load<M, E: std::fmt::Display>(
    source: &impl AssetSource,
    decode_meta: impl FnOnce(&[u8]) -> Result<M, E>,
) -> Result<DensityRaster<M>, LoadError> {
    let bytes = source
        .read("footfall.json")
        .await
        .map_err(|e| error(Phase::ReadMeta, e.to_string()))?;
    if bytes.len() > META_BYTES {
        return Err(error(Phase::MetaBudget, "metadata exceeds 16 KiB"));
    }
    let meta = decode_meta(&bytes).map_err(|e| error(Phase::InvalidMeta, e.to_string()))?;
    drop(bytes);
    let bytes = source
        .read("footfall.png")
        .await
        .map_err(|e| error(Phase::ReadPng, e.to_string()))?;
    let (size, red) = decode_png(bytes)?;
    Ok(DensityRaster { meta, size, red })
}
fn decode_png(bytes: Vec<u8>) -> Result<([usize; 2], Vec<u8>), LoadError> {
    if bytes.len() > PNG_BYTES {
        return Err(error(Phase::PngBudget, "encoded PNG exceeds 8 MiB"));
    }
    let mut decoder = png::Decoder::new_with_limits(
        std::io::Cursor::new(bytes),
        png::Limits {
            bytes: 16 * 1024 * 1024,
        },
    );
    decoder.set_transformations(png::Transformations::IDENTITY);
    let mut reader = decoder
        .read_info()
        .map_err(|e| error(Phase::Decode, e.to_string()))?;
    let info = reader.info();
    let size = [info.width as usize, info.height as usize];
    let cells = size[0]
        .checked_mul(size[1])
        .filter(|n| *n > 0 && *n <= CELLS)
        .ok_or_else(|| error(Phase::PngBudget, "intrinsic raster exceeds 4194304 cells"))?;
    if info.color_type != png::ColorType::Grayscale
        || info.bit_depth != png::BitDepth::Eight
        || info.source_gamma.is_some()
        || info.source_chromaticities.is_some()
        || info.srgb.is_some()
        || info.icc_profile.is_some()
        || info.sbit.is_some()
        || info.trns.is_some()
        || info.palette.is_some()
        || info.animation_control.is_some()
        || info.coding_independent_code_points.is_some()
    {
        return Err(error(
            Phase::UnqualifiedProfile,
            "only current unprofiled opaque gray8 PNG is qualified",
        ));
    }
    if reader.output_buffer_size() != Some(cells) {
        return Err(error(
            Phase::UnqualifiedProfile,
            "unexpected decoded channel layout",
        ));
    }
    let mut red = vec![0; cells];
    let output = reader
        .next_frame(&mut red)
        .map_err(|e| error(Phase::Decode, e.to_string()))?;
    if output.buffer_size() != cells
        || output.color_type != png::ColorType::Grayscale
        || output.bit_depth != png::BitDepth::Eight
    {
        return Err(error(Phase::UnqualifiedProfile, "unexpected decoded frame"));
    }
    reader
        .finish()
        .map_err(|e| error(Phase::Decode, e.to_string()))?;
    Ok((size, red))
}

#[cfg(test)]
use sop_world::ambience_spatial as world_spatial;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_gray8_density_matches_source_canvas() {
        let source = crate::assets::Assets::new(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../public/data/praha_now")
                .to_str()
                .unwrap(),
        )
        .unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let raster = runtime
            .block_on(load(&source, world_spatial::FootfallMeta::decode))
            .unwrap();
        let (meta, size, red) = raster.into_parts();
        let map = world_spatial::FootfallMap::from_red(meta, size, &red).unwrap();
        assert_eq!(size, [1382, 1048]);
        assert_eq!(map.shares().unwrap().len(), 1448336);
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/ambience-spatial-audio.json"
        ))
        .unwrap();
        let actual = fixture["datasets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["name"] == "actual-praha")
            .unwrap();
        for s in actual["share_samples"].as_array().unwrap() {
            assert_eq!(
                map.shares().unwrap()[s["i"].as_u64().unwrap() as usize],
                s["value"].as_f64().unwrap() as f32
            );
        }
        let mut graph = sop_core::network::DriveGraph::default();
        let road = &fixture["roads"][0];
        let raw: Vec<sop_core::network::RawStreetEdge> =
            serde_json::from_value(road["raw"].clone()).unwrap();
        let batch = graph.add_batch(raw).unwrap();
        let rx = road["position"][0].as_f64().unwrap();
        let ry = road["position"][1].as_f64().unwrap();
        super::super::oneshot::audit_allocations(|| {
            for q in actual["queries"].as_array().unwrap() {
                let x = q["position"][0].as_f64().unwrap();
                let y = q["position"][1].as_f64().unwrap();
                let value = if q["op"] == "at" {
                    map.at(x, y, |_, _| world_spatial::Beyond::Missing)
                } else {
                    map.around_150(x, y, |_, _| world_spatial::Beyond::Missing)
                }
                .unwrap();
                assert!((value - q["output"].as_f64().unwrap()).abs() < 1e-12);
            }
            assert!(
                (world_spatial::road_noise(batch.edges().iter().map(AsRef::as_ref), rx, ry)
                    .unwrap()
                    - road["output"].as_f64().unwrap())
                .abs()
                    < 1e-12
            );
        });
    }
    #[test]
    fn raster_errors_are_explicit_and_metadata_precedes_png_io() {
        use std::cell::RefCell;
        struct Files {
            meta: Vec<u8>,
            png: Vec<u8>,
            fail_png: bool,
            seen: RefCell<Vec<String>>,
        }
        impl AssetSource for Files {
            async fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
                self.seen.borrow_mut().push(path.into());
                if path == "footfall.json" {
                    Ok(self.meta.clone())
                } else if self.fail_png {
                    anyhow::bail!("injected failed PNG attempt")
                } else {
                    Ok(self.png.clone())
                }
            }
        }
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let bad = Files {
            meta: b"{}".to_vec(),
            png: vec![],
            fail_png: false,
            seen: RefCell::new(Vec::new()),
        };
        assert_eq!(
            runtime
                .block_on(load(&bad, world_spatial::FootfallMeta::decode))
                .err()
                .unwrap()
                .phase,
            Phase::InvalidMeta
        );
        assert_eq!(*bad.seen.borrow(), ["footfall.json"]);
        let missing = Files {
            meta: br#"{"size":[1,1],"box":[0,0,25,25],"cell":25}"#.to_vec(),
            png: vec![],
            fail_png: true,
            seen: RefCell::new(Vec::new()),
        };
        assert_eq!(
            runtime
                .block_on(load(&missing, world_spatial::FootfallMeta::decode))
                .err()
                .unwrap()
                .phase,
            Phase::ReadPng
        );
        assert_eq!(missing.seen.borrow().len(), 2);
        let known_failure = world_spatial::FootfallMap::source_failed_load();
        assert!(known_failure.source_fallback());
        let over = Files {
            meta: vec![b' '; META_BYTES + 1],
            png: vec![],
            fail_png: false,
            seen: RefCell::new(Vec::new()),
        };
        assert_eq!(
            runtime
                .block_on(load(&over, |_| -> Result<(), &str> { panic!() }))
                .err()
                .unwrap()
                .phase,
            Phase::MetaBudget
        );
        assert_eq!(
            decode_png(vec![0; PNG_BYTES + 1]).err().unwrap().phase,
            Phase::PngBudget
        );
        assert_eq!(decode_png(vec![0; 40]).err().unwrap().phase, Phase::Decode);
        let mut rgb = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut rgb, 1, 1);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[128, 128, 128]).unwrap();
        }
        assert_eq!(
            decode_png(rgb).err().unwrap().phase,
            Phase::UnqualifiedProfile
        );
        let mut big = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut big, 2049, 2049);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&vec![0; 2049 * 2049]).unwrap();
        }
        assert_eq!(decode_png(big).err().unwrap().phase, Phase::PngBudget);
    }
}
