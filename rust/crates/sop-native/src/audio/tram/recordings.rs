use crate::audio::ambience::mp4;
use rodio::Source;
use sop_world::AssetSource;
use std::{fmt, sync::Arc};
pub const RATE: u32 = 44100;
pub const ENCODED_CLIP: usize = 512 * 1024;
pub const ENCODED_BANK: usize = 2 * 1024 * 1024;
pub const PCM_BANK: usize = 16 * 1024 * 1024;
const RAW_FRAMES: usize = RATE as usize * 16;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(usize)]
pub enum Name {
    #[serde(rename = "roll")]
    Roll,
    #[serde(rename = "motor")]
    Motor,
    #[serde(rename = "squeal")]
    Squeal,
    #[serde(rename = "bell-1")]
    Bell1,
    #[serde(rename = "bell-2")]
    Bell2,
    #[serde(rename = "bell-3")]
    Bell3,
    #[serde(rename = "depart-1")]
    Depart1,
    #[serde(rename = "depart-2")]
    Depart2,
    #[serde(rename = "arrive")]
    Arrive,
}
pub const NAMES: [Name; 9] = [
    Name::Roll,
    Name::Motor,
    Name::Squeal,
    Name::Bell1,
    Name::Bell2,
    Name::Bell3,
    Name::Depart1,
    Name::Depart2,
    Name::Arrive,
];
impl Name {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Roll => "roll",
            Self::Motor => "motor",
            Self::Squeal => "squeal",
            Self::Bell1 => "bell-1",
            Self::Bell2 => "bell-2",
            Self::Bell3 => "bell-3",
            Self::Depart1 => "depart-1",
            Self::Depart2 => "depart-2",
            Self::Arrive => "arrive",
        }
    }
    pub fn looping(self) -> bool {
        (self as usize) < 3
    }
    pub fn file(self) -> String {
        format!(
            "audio/{}.{}",
            self.tag(),
            if self.looping() { "wav" } else { "m4a" }
        )
    }
    pub fn source_frames(self) -> usize {
        [
            352800, 110250, 66150, 77175, 46305, 52921, 617400, 304290, 374850,
        ][self as usize]
    }
    pub fn original_rate(self) -> u32 {
        match self {
            Self::Roll => 22050,
            Self::Motor | Self::Squeal => 32000,
            _ => RATE,
        }
    }
    fn original_frames(self) -> usize {
        match self {
            Self::Roll => 176400,
            Self::Motor => 80000,
            Self::Squeal => 48000,
            _ => self.source_frames(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Read,
    EncodedBudget,
    DecodedBudget,
    Decode,
    Format,
    Edit,
    Frames,
    UnqualifiedResampling,
}
#[derive(Debug)]
pub struct Error {
    pub clip: Name,
    pub kind: Failure,
    pub detail: String,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "tram {:?} {:?}: {}", self.clip, self.kind, self.detail)
    }
}
impl std::error::Error for Error {}
fn error(clip: Name, kind: Failure, detail: impl Into<String>) -> Error {
    Error {
        clip,
        kind,
        detail: detail.into(),
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Metadata {
    pub original_rate: u32,
    pub original_frames: usize,
    pub source_frames: usize,
    pub priming_frames: usize,
    pub trailing_frames: usize,
    pub edit: Option<EditMetadata>,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct EditMetadata {
    pub movie_timescale: u32,
    pub media_timescale: u32,
    pub segment_duration: u64,
    pub media_time: u64,
}
pub struct Recording {
    name: Name,
    samples: Arc<[f32]>,
    encoded_bytes: usize,
    metadata: Metadata,
}
impl Recording {
    pub fn name(&self) -> Name {
        self.name
    }
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }
    pub fn pcm_bytes(&self) -> usize {
        self.samples.len() * 4
    }
    pub fn encoded_bytes(&self) -> usize {
        self.encoded_bytes
    }
    pub fn metadata(&self) -> Metadata {
        self.metadata
    }
}
pub struct Bank {
    recordings: [Recording; 9],
}
impl Bank {
    pub fn recordings(&self) -> &[Recording; 9] {
        &self.recordings
    }
    pub fn pcm_bytes(&self) -> usize {
        self.recordings.iter().map(Recording::pcm_bytes).sum()
    }
    pub fn get(&self, name: Name) -> &Recording {
        &self.recordings[name as usize]
    }
}

fn reserve(name: Name, frames: usize, remaining: usize) -> Result<(), Error> {
    if frames > RAW_FRAMES || frames.checked_mul(4).is_none_or(|n| n > remaining) {
        return Err(error(
            name,
            Failure::DecodedBudget,
            "decoded source frame/bank budget exceeded",
        ));
    }
    Ok(())
}
pub fn decode(name: Name, bytes: Vec<u8>) -> Result<Recording, Error> {
    decode_with_budget(name, bytes, PCM_BANK)
}
fn decode_with_budget(name: Name, bytes: Vec<u8>, remaining: usize) -> Result<Recording, Error> {
    let encoded_bytes = bytes.len();
    if encoded_bytes > ENCODED_CLIP {
        return Err(error(name, Failure::EncodedBudget, "clip exceeds 512 KiB"));
    }
    reserve(name, name.source_frames(), remaining)?;
    if name.looping() {
        return wav(name, bytes, encoded_bytes);
    }
    let edit = mp4::edit(&bytes, RATE, RAW_FRAMES)
        .map_err(|e| error(name, Failure::Edit, format!("{e:?}")))?;
    if edit.frames != name.source_frames() || edit.skip != 1024 {
        return Err(error(
            name,
            Failure::Frames,
            "edit differs from actual qualified current mono recording",
        ));
    }
    let mut decoder = rodio::Decoder::builder()
        .with_byte_len(encoded_bytes as u64)
        .with_seekable(true)
        .with_gapless(false)
        .with_hint("m4a")
        .with_data(std::io::Cursor::new(bytes))
        .build()
        .map_err(|e| error(name, Failure::Decode, e.to_string()))?;
    if decoder.channels().get() != 1 || decoder.sample_rate().get() != RATE {
        return Err(error(
            name,
            Failure::Format,
            "current 44100 Hz mono AAC required",
        ));
    }
    let mut samples = Vec::with_capacity(edit.frames);
    let mut raw = 0;
    for sample in decoder.by_ref() {
        if raw == RAW_FRAMES {
            return Err(error(
                name,
                Failure::DecodedBudget,
                "raw AAC exceeds 16 seconds",
            ));
        }
        if !sample.is_finite() {
            return Err(error(name, Failure::Decode, "nonfinite decoded sample"));
        }
        if raw >= edit.skip && raw < edit.skip + edit.frames {
            samples.push(sample);
        }
        raw += 1;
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
        samples: samples.into(),
        encoded_bytes,
        metadata: Metadata {
            original_rate: RATE,
            original_frames: raw,
            source_frames: edit.frames,
            priming_frames: edit.skip,
            trailing_frames: raw - edit.skip - edit.frames,
            edit: Some(EditMetadata {
                movie_timescale: edit.movie_timescale,
                media_timescale: edit.media_timescale,
                segment_duration: edit.segment_duration,
                media_time: edit.media_time,
            }),
        },
    })
}
fn wav(name: Name, bytes: Vec<u8>, encoded_bytes: usize) -> Result<Recording, Error> {
    let original = wav_pcm(name, &bytes)?;
    let samples =
        super::sinc::convert(name, &original, name.original_rate(), name.source_frames())?;
    drop(original);
    drop(bytes);
    Ok(Recording {
        name,
        samples: samples.into(),
        encoded_bytes,
        metadata: Metadata {
            original_rate: name.original_rate(),
            original_frames: name.original_frames(),
            source_frames: name.source_frames(),
            priming_frames: 0,
            trailing_frames: 0,
            edit: None,
        },
    })
}
fn wav_pcm(name: Name, bytes: &[u8]) -> Result<Vec<f32>, Error> {
    let bad = || {
        error(
            name,
            Failure::Format,
            "bounded current PCM16 mono RIFF profile required",
        )
    };
    if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err(bad());
    }
    let declared =
        u32::from_le_bytes(bytes.get(4..8).ok_or_else(bad)?.try_into().unwrap()) as usize;
    if declared.checked_add(8) != Some(bytes.len()) {
        return Err(bad());
    }
    let mut at = 12usize;
    let mut fmt = None;
    let mut data = None;
    let mut chunks = 0;
    while at < bytes.len() {
        chunks += 1;
        if chunks > 64 {
            return Err(bad());
        }
        let head = bytes
            .get(at..at.checked_add(8).ok_or_else(bad)?)
            .ok_or_else(bad)?;
        let len = u32::from_le_bytes(head[4..8].try_into().unwrap()) as usize;
        let start = at + 8;
        let end = start.checked_add(len).ok_or_else(bad)?;
        let body = bytes.get(start..end).ok_or_else(bad)?;
        match &head[..4] {
            b"fmt " if fmt.replace(body).is_some() => return Err(bad()),
            b"data" if data.replace(body).is_some() => return Err(bad()),
            _ => {}
        }
        at = end.checked_add(len % 2).ok_or_else(bad)?;
        if at > bytes.len() {
            return Err(bad());
        }
    }
    let fmt = fmt.ok_or_else(bad)?;
    let data = data.ok_or_else(bad)?;
    if fmt.len() != 16
        || fmt[..4] != [1, 0, 1, 0]
        || u32::from_le_bytes(fmt[4..8].try_into().unwrap()) != name.original_rate()
        || u32::from_le_bytes(fmt[8..12].try_into().unwrap()) != name.original_rate() * 2
        || fmt[12..] != [2, 0, 16, 0]
        || data.len() != name.original_frames() * 2
    {
        return Err(bad());
    }
    Ok(data
        .as_chunks::<2>()
        .0
        .iter()
        // Actual Chrome PCM16 conversion uses signed-range normalization:
        // positive reciprocal32767, negative reciprocal32768, both f32.
        .map(|b| {
            let v = i16::from_le_bytes(*b);
            f32::from(v) * if v >= 0 { 1f32 / 32767. } else { 1f32 / 32768. }
        })
        .collect())
}
pub async fn bank(source: &impl AssetSource) -> Result<Bank, Error> {
    let mut recordings = Vec::with_capacity(9);
    let mut encoded = 0usize;
    let mut pcm = 0usize;
    for name in NAMES {
        let bytes = source
            .read(&name.file())
            .await
            .map_err(|e| error(name, Failure::Read, e.to_string()))?;
        encoded = encoded
            .checked_add(bytes.len())
            .ok_or_else(|| error(name, Failure::EncodedBudget, "encoded bank overflow"))?;
        if encoded > ENCODED_BANK {
            return Err(error(
                name,
                Failure::EncodedBudget,
                "bank exceeds 2 MiB encoded",
            ));
        }
        let recording = decode_with_budget(name, bytes, PCM_BANK - pcm)?;
        pcm += recording.pcm_bytes();
        recordings.push(recording);
    }
    Ok(Bank {
        recordings: recordings
            .try_into()
            .ok()
            .expect("all nine source recordings decoded"),
    })
}
#[cfg(test)]
mod tests;
