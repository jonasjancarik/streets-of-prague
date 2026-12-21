//! Cold replacement of Source prepareStreetCar pages. Body identity changes as
//! a unit with all geometry, glass, wheel layout, bounds and headlamp optics.
use super::{CLASSES, FourWheelClass, MAX_RETAINED_BYTES, PreparedNearTraffic, hash_text, sha256};
use anyhow::{Context, Result, ensure};
use std::io::Read;

enum Forms {
    Road,
    Extra,
    Patrol,
}
const ROAD_DIGEST: &str = "8af483c1fd0ad2dbbdfc2534da5d42e7f5575dd031d19255955eeb5fb8d52019";

// Blender already shaded the shell. These per-vertex factors belong only to
// the procedural cabin and wheel meshes assembled after export. Match by
// digest so a revised model cannot accidentally receive another mesh's light.
fn part_light(packet: [u8; 32]) -> Result<&'static [u8]> {
    let mut records = &include_bytes!("../../../../../assets/street-occlusion-v1.bin")[..];
    while let Some((header, data)) = records.split_first_chunk::<36>() {
        let count = u32::from_le_bytes(header[32..].try_into()?) as usize;
        let (light, rest) = data
            .split_at_checked(count)
            .context("short car occlusion map")?;
        if header[..32] == packet {
            return Ok(light);
        }
        records = rest;
    }
    anyhow::bail!("street form has no matching occlusion map")
}

fn shade_parts<'a>(
    vertices: impl Iterator<Item = (f32, &'a mut [f32; 3])>,
    light: &[u8],
) -> Result<()> {
    let mut factors = light.iter();
    for (tag, color) in vertices {
        if tag < 0. || tag == 13. {
            let value = *factors.next().context("missing cabin or wheel shading")?;
            *color = color.map(|c| c * (f32::from(value) / 255.));
        }
    }
    ensure!(factors.len() == 0, "unused cabin or wheel shading");
    Ok(())
}

// The foreground loader reads just the authenticated hatch prefix of Road.
// The same prefix of the light map follows exactly that vertex order.
pub(in crate::models) fn shade_hatch(
    vertices: &mut [crate::models::ActorVertex],
    markers: &[crate::models::HatchVertex],
) -> Result<()> {
    let light = part_light(hash_text(ROAD_DIGEST)?)?;
    shade_parts(
        vertices
            .iter_mut()
            .zip(markers)
            .map(|(v, m)| (m.hinge[2], &mut v.color)),
        light
            .get(..8834)
            .context("short foreground hatch shading")?,
    )
}

#[test]
fn part_light_only_affects_wheels_calipers_and_cabins() {
    assert!(part_light([0; 32]).is_err());
    let tags = [0., -0.31, 1., -2.31, 5., 13.];
    let mut colors = [[1., 0.5, 0.]; 6];
    shade_parts(tags.into_iter().zip(&mut colors), &[204, 153, 102]).unwrap();
    for (color, factor) in colors.into_iter().zip([1., 0.8, 1., 0.6, 1., 0.4]) {
        assert_eq!(color, [factor, factor * 0.5, 0.]);
    }
    assert!(shade_parts(tags.into_iter().zip(&mut colors), &[255; 2]).is_err());
    assert!(shade_parts(tags.into_iter().zip(&mut colors), &[255; 4]).is_err());
}

impl PreparedNearTraffic {
    pub(super) fn old_form(cars: &[u8]) -> Result<super::Body> {
        const SIZE: usize = 1961749;
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(SIZE + 1)?;
        flate2::read::GzDecoder::new(
            &include_bytes!("../../../../../assets/street-old-v1.bin.gz")[..],
        )
        .take((SIZE + 1) as u64)
        .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() == SIZE && sha256(&bytes) == hash_text("6d92707345da2bfd8945364f99f4a8cd4e852c50e2c6ad29337e4800e0abf0e7")?,
            "older hatch identity"
        );
        Self::decode_catalogue(
            &bytes,
            cars,
            b"SOPFORM1",
            "sop-street-forms-v1",
            "requestStreetForm-old",
            &[FourWheelClass::Hatch],
            None,
        )?
        .bodies
        .pop()
        .context("older hatch body")
    }
    pub fn with_street_forms(self, cars: &[u8]) -> Result<Self> {
        ensure!(
            self.provenance.source_stage == "source-street-wheels-pre-formed",
            "expected original road pages"
        );
        // The two road packets are each below the 16 MiB decode cap. Release
        // the first packet's scratch space before inflating the second one.
        self.install_forms(cars, Forms::Road)?
            .install_forms(cars, Forms::Extra)
    }
    pub(in crate::models) fn patrol_forms(self, cars: &[u8]) -> Result<Self> {
        ensure!(
            self.provenance.source_stage == "source-street-wheels-pre-formed-police",
            "expected original patrol pages"
        );
        self.install_forms(cars, Forms::Patrol)
    }
    pub(in crate::models) fn distant_patrol(cars: &[u8]) -> Result<Self> {
        const SIZE: usize = 1069643;
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(SIZE + 1)?;
        flate2::read::GzDecoder::new(
            &include_bytes!("../../../../../assets/street-distant-v1.bin.gz")[..],
        )
        .take((SIZE + 1) as u64)
        .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() == SIZE
                && sha256(&bytes)
                    == hash_text(
                        "e3708b44e159d258d647f0311dace1259fb4af2a0ef1ac75191f010aebe57f9a"
                    )?,
            "distant patrol identity"
        );
        Self::decode_catalogue(
            &bytes,
            cars,
            b"SOPFORM1",
            "sop-street-forms-v1",
            "carGeometry-distant",
            &[FourWheelClass::Police; 4],
            Some(["police", "police_ram", "police_city", "police_city_ram"]),
        )
    }
    fn install_forms(mut self, cars: &[u8], forms: Forms) -> Result<Self> {
        let patrol = matches!(forms, Forms::Patrol);
        let (encoded, size, hash, stage, slots): (&[u8], usize, &str, &str, &[usize]) = match forms
        {
            Forms::Patrol => (
                include_bytes!("../../../../../assets/street-patrol-v1.bin.gz"),
                9759783,
                "05d03efd07059b65bd133f68b502210930ecd937031cc5d451facbb823788122",
                "requestStreetForm-patrol",
                &[0, 1, 2, 3],
            ),
            Forms::Road => (
                include_bytes!("../../../../../assets/street-road-v1.bin.gz"),
                13210292,
                ROAD_DIGEST,
                "requestStreetForm-road",
                &[0, 2, 3, 5, 6, 7],
            ),
            Forms::Extra => (
                include_bytes!("../../../../../assets/street-extra-v1.bin.gz"),
                8204887,
                "70abd6c03b44a438c51c3ee3ebfbabe30abf9fa7cf213f91186f75a27f28e2a9",
                "requestStreetForm-extra",
                &[8, 9, 10, 11],
            ),
        };
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(size + 1)?;
        flate2::read::GzDecoder::new(encoded)
            .take((size + 1) as u64)
            .read_to_end(&mut bytes)?;
        let digest = hash_text(hash)?;
        ensure!(
            bytes.len() == size && sha256(&bytes) == digest,
            "street form identity"
        );
        let classes = slots
            .iter()
            .map(|&i| {
                if patrol {
                    FourWheelClass::Police
                } else {
                    CLASSES[i]
                }
            })
            .collect::<Vec<_>>();
        let mut forms = Self::decode_catalogue(
            &bytes,
            cars,
            b"SOPFORM1",
            "sop-street-forms-v1",
            stage,
            &classes,
            patrol.then_some(["police", "police_ram", "police_city", "police_city_ram"]),
        )?;
        drop(bytes);
        shade_parts(
            forms
                .bodies
                .iter_mut()
                .flat_map(|body| &mut body.vertices)
                .map(|v| (v.hinge[2], &mut v.color)),
            part_light(digest)?,
        )?;
        for (i, (body, &slot)) in forms.bodies.into_iter().zip(slots).enumerate() {
            let base = &self.bodies[slot];
            ensure!(
                base.class == body.class
                    && base.wheel_mounts == body.wheel_mounts
                    && base.cabin_layout == body.cabin_layout,
                "street form changes chassis"
            );
            self.bodies[slot] = body;
            self.fitted[slot] = forms.fitted[i];
        }
        // Keep the installed base cache provenance intact. The replacement
        // inputs are separately pinned by the decompressed digest above.
        self.identity = forms.identity;
        // Ten fitted road shells plus the sedan and coupe base pages occupy
        // 23,672,200 bytes before descriptors. Patrol still fits in one packet.
        let installed_limit = if patrol {
            MAX_RETAINED_BYTES
        } else {
            24 * 1024 * 1024
        };
        ensure!(
            self.retained_bytes() <= installed_limit,
            "street forms retained budget"
        );
        Ok(self)
    }
}
