//! Independently readied source crash recordings. Empty/partial readiness is
//! intentional: selection still draws from the source list, then falls back.
use super::super::ambience::mp4;
use rodio::Source;
use sop_world::AssetSource;
use std::sync::{Arc, OnceLock};
const ENCODED_CLIP: usize = 256 * 1024;
const ENCODED_BANK: usize = 2 * 1024 * 1024;
const PCM_BANK: usize = 8 * 1024 * 1024;
const FRAMES: usize = 44100 * 4;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(usize)]
pub enum Name {
    #[serde(rename = "crash-car-1")]
    Car1,
    #[serde(rename = "crash-car-2")]
    Car2,
    #[serde(rename = "crash-car-3")]
    Car3,
    #[serde(rename = "crash-mid")]
    Mid,
    #[serde(rename = "crash-heavy")]
    Heavy,
    #[serde(rename = "crash-metal")]
    Metal,
    #[serde(rename = "crash-plastic")]
    Plastic,
    #[serde(rename = "bump-1")]
    Bump1,
    #[serde(rename = "bump-2")]
    Bump2,
    #[serde(rename = "bump-3")]
    Bump3,
    #[serde(rename = "bump-door")]
    Door,
    #[serde(rename = "body-1")]
    Body1,
    #[serde(rename = "body-2")]
    Body2,
}
pub const NAMES: [Name; 13] = [
    Name::Car1,
    Name::Car2,
    Name::Car3,
    Name::Mid,
    Name::Heavy,
    Name::Metal,
    Name::Plastic,
    Name::Bump1,
    Name::Bump2,
    Name::Bump3,
    Name::Door,
    Name::Body1,
    Name::Body2,
];
pub(in crate::audio) const COMMON_CARS: [Name; 7] = [
    Name::Car1,
    Name::Car2,
    Name::Car3,
    Name::Mid,
    Name::Bump1,
    Name::Bump2,
    Name::Bump3,
];
const COMMON_MASK: u16 = (1 << Name::Car1 as usize)
    | (1 << Name::Car2 as usize)
    | (1 << Name::Car3 as usize)
    | (1 << Name::Mid as usize)
    | (1 << Name::Bump1 as usize)
    | (1 << Name::Bump2 as usize)
    | (1 << Name::Bump3 as usize);
impl Name {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Car1 => "crash-car-1",
            Self::Car2 => "crash-car-2",
            Self::Car3 => "crash-car-3",
            Self::Mid => "crash-mid",
            Self::Heavy => "crash-heavy",
            Self::Metal => "crash-metal",
            Self::Plastic => "crash-plastic",
            Self::Bump1 => "bump-1",
            Self::Bump2 => "bump-2",
            Self::Bump3 => "bump-3",
            Self::Door => "bump-door",
            Self::Body1 => "body-1",
            Self::Body2 => "body-2",
        }
    }
    pub fn level(self) -> f64 {
        match self {
            Self::Car1 => 0.54,
            Self::Car2 => 1.15,
            Self::Car3 => 0.68,
            Self::Mid => 1.07,
            Self::Heavy => 0.6,
            Self::Metal => 1.4,
            Self::Plastic => 1.3,
            Self::Bump1 => 1.02,
            Self::Bump2 => 0.99,
            Self::Bump3 => 1.23,
            Self::Door => 1.05,
            Self::Body1 => 1.17,
            Self::Body2 => 1.4,
        }
    }
    pub fn source_frames(self) -> usize {
        match self {
            Self::Car1 => 106722,
            Self::Car2 => 128772,
            Self::Car3 => 80262,
            Self::Mid => 102312,
            Self::Heavy => 93491,
            Self::Metal => 114660,
            Self::Plastic => 44100,
            Self::Bump1 => 16318,
            Self::Bump2 => 17640,
            Self::Bump3 => 18963,
            Self::Door => 22931,
            Self::Body1 => 23814,
            Self::Body2 => 13454,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Failure {
    Read,
    EncodedLimit,
    Edit,
    Format,
    Decode,
    Frames,
    BankFull,
    Duplicate,
}
#[derive(Debug)]
pub struct Error {
    pub name: Name,
    pub failure: Failure,
    pub detail: String,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "crash {} {:?}: {}",
            self.name.tag(),
            self.failure,
            self.detail
        )
    }
}
impl std::error::Error for Error {}
fn error(name: Name, failure: Failure, detail: impl Into<String>) -> Error {
    Error {
        name,
        failure,
        detail: detail.into(),
    }
}
#[derive(Clone)]
pub struct Recording {
    name: Name,
    samples: Arc<Vec<f32>>,
    encoded: usize,
    pub priming: usize,
    pub trailing: usize,
    pub edit: EditMetadata,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct EditMetadata {
    pub movie_timescale: u32,
    pub media_timescale: u32,
    pub segment_duration: u64,
    pub media_time: u64,
}
impl Recording {
    pub(in crate::audio) fn shared_samples(&self) -> Arc<Vec<f32>> {
        self.samples.clone()
    }
    pub fn name(&self) -> Name {
        self.name
    }
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }
    pub fn duration(&self) -> f64 {
        self.samples.len() as f64 / 44100.0
    }
    pub fn pcm_bytes(&self) -> usize {
        self.samples.len() * 4
    }
}
pub async fn prepare(source: &impl AssetSource, name: Name) -> Result<Recording, Error> {
    let bytes = source
        .read(&format!("audio/{}.m4a", name.tag()))
        .await
        .map_err(|e| error(name, Failure::Read, e.to_string()))?;
    decode(name, bytes)
}
pub fn decode(name: Name, bytes: Vec<u8>) -> Result<Recording, Error> {
    let encoded = bytes.len();
    if encoded > ENCODED_CLIP {
        return Err(error(name, Failure::EncodedLimit, "clip exceeds 256 KiB"));
    }
    let edit = mp4::edit(&bytes, 44100, FRAMES)
        .map_err(|e| error(name, Failure::Edit, format!("{e:?}")))?;
    if edit.frames != name.source_frames() {
        return Err(error(
            name,
            Failure::Frames,
            "edit differs from qualified current source recording",
        ));
    }
    let mut decoder = rodio::Decoder::builder()
        .with_byte_len(encoded as u64)
        .with_seekable(true)
        .with_gapless(false)
        .with_hint("m4a")
        .with_data(std::io::Cursor::new(bytes))
        .build()
        .map_err(|e| error(name, Failure::Decode, e.to_string()))?;
    if decoder.channels().get() != 1 || decoder.sample_rate().get() != 44100 {
        return Err(error(
            name,
            Failure::Format,
            "current 44100 Hz mono profile required",
        ));
    }
    let mut samples = Vec::with_capacity(edit.frames);
    let mut count = 0;
    for sample in decoder.by_ref() {
        if !sample.is_finite() {
            return Err(error(name, Failure::Decode, "nonfinite sample"));
        }
        if count == FRAMES {
            return Err(error(
                name,
                Failure::Frames,
                "raw decoded duration exceeds four seconds",
            ));
        }
        if count >= edit.skip && count < edit.skip + edit.frames {
            samples.push(sample);
        }
        count += 1;
    }
    if samples.len() != edit.frames {
        return Err(error(
            name,
            Failure::Frames,
            "raw AAC ends before complete edit",
        ));
    }
    drop(decoder);
    Ok(Recording {
        name,
        samples: Arc::new(samples),
        encoded,
        priming: edit.skip,
        trailing: count - edit.skip - edit.frames,
        edit: EditMetadata {
            movie_timescale: edit.movie_timescale,
            media_timescale: edit.media_timescale,
            segment_duration: edit.segment_duration,
            media_time: edit.media_time,
        },
    })
}
/// Immutable worker result, cheaply shared across actual context/device retry.
#[derive(Clone)]
pub(in crate::audio) struct Common {
    pub records: Arc<[Recording]>,
    pub failures: [Option<Failure>; 13],
    pub generic_mask: u16,
}
pub(in crate::audio) struct CommonBuilder {
    records: Vec<Recording>,
    pub failures: [Option<Failure>; 13],
    generic_mask: u16,
    encoded: usize,
    pcm: usize,
}
impl CommonBuilder {
    pub fn new() -> Self {
        Self {
            records: Vec::with_capacity(7),
            failures: [None; 13],
            generic_mask: 0,
            encoded: 0,
            pcm: 0,
        }
    }
    pub fn push(
        &mut self,
        recording: Recording,
        shared_generic: bool,
        remaining_unique: usize,
    ) -> Result<usize, Error> {
        let n = recording.name;
        let bytes = recording.pcm_bytes();
        let unique = if shared_generic { 0 } else { bytes };
        if !COMMON_CARS.contains(&n) || self.records.iter().any(|r| r.name == n) {
            return Err(error(
                n,
                Failure::Duplicate,
                "duplicate/unsupported common-car attachment",
            ));
        }
        if self.encoded.saturating_add(recording.encoded) > ENCODED_BANK
            || self.pcm.saturating_add(bytes) > PCM_BANK
            || unique > remaining_unique
        {
            return Err(error(
                n,
                Failure::BankFull,
                "common-car bank or shared64MiB unique PCM cap",
            ));
        }
        self.encoded += recording.encoded;
        self.pcm += bytes;
        if shared_generic {
            self.generic_mask |= 1 << n as usize;
        }
        self.records.push(recording);
        Ok(unique)
    }
    pub fn finish(self) -> Common {
        Common {
            records: self.records.into(),
            failures: self.failures,
            generic_mask: self.generic_mask,
        }
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Readiness {
    pub requested_mask: u16,
    pub ready_mask: u16,
    pub ready_count: usize,
    pub common_car_complete: bool,
    pub logical_pcm_bytes: usize,
    pub shared_generic_pcm_bytes: usize,
    pub additional_unique_pcm_bytes: usize,
    pub encoded_accepted_bytes: usize,
    pub failures: [Option<Failure>; 13],
}
impl Bank {
    pub(super) fn readiness(
        &self,
        requested_mask: u16,
        generic_mask: u16,
        failures: [Option<Failure>; 13],
    ) -> Readiness {
        let mut ready_mask = 0u16;
        let mut shared = 0;
        for n in NAMES {
            if let Some(r) = self.shared.clips[n as usize].get() {
                ready_mask |= 1 << n as usize;
                if generic_mask & (1 << n as usize) != 0 {
                    shared += r.pcm_bytes();
                }
            }
        }
        Readiness {
            requested_mask,
            ready_mask,
            ready_count: self.ready_count(),
            common_car_complete: ready_mask & COMMON_MASK == COMMON_MASK,
            logical_pcm_bytes: self.pcm,
            shared_generic_pcm_bytes: shared,
            additional_unique_pcm_bytes: self.pcm - shared,
            encoded_accepted_bytes: self.encoded,
            failures,
        }
    }
}
pub(super) fn common_mask() -> u16 {
    COMMON_MASK
}
struct Shared {
    clips: [OnceLock<Recording>; 13],
}
pub struct Bank {
    shared: Arc<Shared>,
    encoded: usize,
    pcm: usize,
}
pub struct View {
    shared: Arc<Shared>,
}
impl Default for Bank {
    fn default() -> Self {
        Self {
            shared: Arc::new(Shared {
                clips: std::array::from_fn(|_| OnceLock::new()),
            }),
            encoded: 0,
            pcm: 0,
        }
    }
}
impl Bank {
    pub fn view(&self) -> View {
        View {
            shared: self.shared.clone(),
        }
    }
    pub fn attach(&mut self, recording: Recording) -> Result<(), Error> {
        let n = recording.name;
        if self.shared.clips[n as usize].get().is_some() {
            return Err(error(n, Failure::Duplicate, "recording already published"));
        }
        let encoded = self.encoded.saturating_add(recording.encoded);
        let pcm = self.pcm.saturating_add(recording.pcm_bytes());
        if encoded > ENCODED_BANK || pcm > PCM_BANK {
            return Err(error(
                n,
                Failure::BankFull,
                "2 MiB encoded/8 MiB retained PCM bank cap",
            ));
        }
        assert!(
            self.shared.clips[n as usize].set(recording).is_ok(),
            "exclusive recording publication"
        );
        self.encoded = encoded;
        self.pcm = pcm;
        Ok(())
    }
    pub fn pcm_bytes(&self) -> usize {
        self.pcm
    }
    pub fn ready_count(&self) -> usize {
        self.shared
            .clips
            .iter()
            .filter(|s| s.get().is_some())
            .count()
    }
}
impl View {
    pub fn get(&self, name: Name) -> Option<&Recording> {
        self.shared.clips[name as usize].get()
    }
    pub fn durations(&self) -> [Option<f64>; 13] {
        std::array::from_fn(|i| self.shared.clips[i].get().map(Recording::duration))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fake(name: Name, encoded: usize, pcm: usize) -> Recording {
        Recording {
            name,
            samples: vec![0.0; pcm / 4].into(),
            encoded,
            priming: 1024,
            trailing: 0,
            edit: EditMetadata {
                movie_timescale: 44100,
                media_timescale: 44100,
                segment_duration: 1,
                media_time: 1024,
            },
        }
    }
    #[test]
    fn publication_is_monotonic_and_budget_failure_leaves_existing_views_intact() {
        let mut bank = Bank::default();
        let view = bank.view();
        for name in NAMES.into_iter().take(8) {
            bank.attach(fake(name, 256 * 1024, 4)).unwrap();
        }
        assert_eq!(
            bank.attach(fake(Name::Bump2, 1, 4)).err().unwrap().failure,
            Failure::BankFull
        );
        assert_eq!(bank.ready_count(), 8);
        assert!(view.get(Name::Bump2).is_none());
        assert!(view.get(Name::Car1).is_some());
        assert_eq!(bank.pcm_bytes(), 32);
        let mut bank = Bank::default();
        let view = bank.view();
        bank.attach(fake(Name::Car1, 1, PCM_BANK)).unwrap();
        assert_eq!(
            bank.attach(fake(Name::Car2, 1, 4)).err().unwrap().failure,
            Failure::BankFull
        );
        assert_eq!(bank.ready_count(), 1);
        assert!(view.get(Name::Car2).is_none());
        // Published owner stays alive when the mutable producer handle is dropped;
        // destruction is deliberately an owner-side context teardown operation.
        drop(bank);
        assert_eq!(view.get(Name::Car1).unwrap().samples().len(), PCM_BANK / 4);
    }
}
