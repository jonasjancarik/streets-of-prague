//! Cold replacement of Source prepareStreetCar pages. Body identity changes as
//! a unit with all geometry, glass, wheel layout, bounds and headlamp optics.
use super::{CLASSES, FourWheelClass, MAX_RETAINED_BYTES, PreparedNearTraffic, hash_text, sha256};
use anyhow::{Result, ensure};
use std::io::Read;

impl PreparedNearTraffic {
    pub fn with_street_forms(self, cars: &[u8]) -> Result<Self> {
        ensure!(
            self.provenance.source_stage == "source-street-wheels-pre-formed",
            "expected original road pages"
        );
        self.install_forms(cars, false)
    }
    pub(in crate::models) fn patrol_forms(self, cars: &[u8]) -> Result<Self> {
        ensure!(
            self.provenance.source_stage == "source-street-wheels-pre-formed-police",
            "expected original patrol pages"
        );
        self.install_forms(cars, true)
    }
    pub(in crate::models) fn distant_patrol(cars: &[u8]) -> Result<Self> {
        const SIZE: usize = 1069833;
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
                        "9675d1cd85dd20ffe1a859767a08b01462535a94a6a80c9dc26fd710f37723a1"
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
    fn install_forms(mut self, cars: &[u8], patrol: bool) -> Result<Self> {
        let (encoded, size, hash, stage, slots): (&[u8], usize, &str, &str, &[usize]) = if patrol {
            (
                include_bytes!("../../../../../assets/street-patrol-v1.bin.gz"),
                9778087,
                "596d32b449e8835cb4be33d08f251944f28b1d99a3472b2a33da16336320bb69",
                "requestStreetForm-patrol",
                &[0, 1, 2, 3],
            )
        } else {
            (
                include_bytes!("../../../../../assets/street-road-v1.bin.gz"),
                12285729,
                "8b2945398bf3135e011b14dfe9c5ea304c4acca8c5f38e3019810aa491adc125",
                "requestStreetForm-road",
                &[0, 2, 3, 5, 6, 7],
            )
        };
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(size + 1)?;
        flate2::read::GzDecoder::new(encoded)
            .take((size + 1) as u64)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() == size && sha256(&bytes) == hash_text(hash)?,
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
        let forms = Self::decode_catalogue(
            &bytes,
            cars,
            b"SOPFORM1",
            "sop-street-forms-v1",
            stage,
            &classes,
            patrol.then_some(["police", "police_ram", "police_city", "police_city_ram"]),
        )?;
        drop(bytes);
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
        ensure!(
            self.retained_bytes() <= MAX_RETAINED_BYTES,
            "street forms retained budget"
        );
        Ok(self)
    }
}
